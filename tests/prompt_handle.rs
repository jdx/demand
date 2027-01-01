//! Verifies that a `PromptHandle` update redraws an idle prompt without
//! requiring keyboard input.
#![cfg(unix)]

use std::io::{Read, Write};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use portable_pty::{CommandBuilder, PtySize, native_pty_system};

const CLEAR_SCREEN: &[u8] = b"\x1b[2J";

#[test]
fn prompt_handle_child_scenario() {
    if std::env::var_os("DEMAND_HANDLE_PTY_SCENARIO").is_none() {
        return;
    }

    use demand::{Confirm, DemandOption, Input, Select};
    let scenario = std::env::var("DEMAND_HANDLE_PTY_SCENARIO").unwrap();
    if matches!(scenario.as_str(), "escape-enter" | "escape-utf8") {
        let input = Input::new("Cancel input").deadline(Instant::now() + Duration::from_secs(5));
        assert_eq!(
            input.run().unwrap_err().kind(),
            std::io::ErrorKind::Interrupted
        );
        eprintln!("Cancelled input");
        let mut line = String::new();
        std::io::stdin().read_line(&mut line).unwrap();
        assert_eq!(line, "next\n");
        std::process::exit(0);
    }
    if matches!(scenario.as_str(), "plain" | "keys") {
        let mut input = Input::new("Navigation keys");
        if scenario == "keys" {
            let _ = input.handle();
        }
        assert_eq!(input.run().unwrap(), "abcd");
        std::process::exit(0);
    }
    if scenario == "queued" {
        eprintln!("Send stale answer");
        let mut fd = libc::pollfd {
            fd: libc::STDIN_FILENO,
            events: libc::POLLIN,
            revents: 0,
        };
        // Wait until the line is queued, without reading it.
        assert_eq!(unsafe { libc::poll(&mut fd, 1, 5000) }, 1);
        let mut first = Input::new("Previous prompt");
        first.handle().cancel();
        assert_eq!(
            first.run().unwrap_err().kind(),
            std::io::ErrorKind::ConnectionAborted
        );
        let value = Confirm::new("New prompt").selected(false).run().unwrap();
        assert!(!value);
        std::process::exit(0);
    }
    if scenario == "control" {
        let mut input = Input::new("Waiting for input");
        let handle = input.handle();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(100));
            handle.set_description("Peer disconnected");
            thread::sleep(Duration::from_millis(150));
            handle.cancel();
        });
        assert_eq!(
            input.run().unwrap_err().kind(),
            std::io::ErrorKind::ConnectionAborted
        );
        let mut confirm = Confirm::new("Allow?")
            .selected(false)
            .deadline(Instant::now() + Duration::from_millis(250));
        let handle = confirm.handle();
        let (stop, stopped) = mpsc::channel::<()>();
        let status = thread::spawn(move || {
            while stopped.recv_timeout(Duration::from_millis(20))
                == Err(mpsc::RecvTimeoutError::Timeout)
            {
                handle.set_description("Waiting for approval");
            }
        });
        assert_eq!(
            confirm.run().unwrap_err().kind(),
            std::io::ErrorKind::TimedOut
        );
        drop(stop);
        status.join().unwrap();
        let mut select = Select::new("Finding computers");
        let choices = select.options_handle();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(100));
            choices.set_options(vec![DemandOption::new("cedar")]);
        });
        assert_eq!(select.run().unwrap(), "cedar");
        std::process::exit(0);
    }

    let mut select = Select::new("Coins inserted: 0")
        .description("price: 100")
        .option(DemandOption::new("Complete payment"))
        .option(DemandOption::new("Quit"));
    let handle = select.handle();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(300));
        handle.set_title("Coins inserted: 50");
        handle.set_description("price: 100, 50 to go");
    });
    select.run().expect("run select");

    std::process::exit(0);
}

#[test]
fn handle_update_redraws_without_keyboard_input() {
    run_scenario("1", b"Coins inserted: 0", b"50 to go", "Coins inserted: 50");
}

#[test]
fn cancel_and_expire_without_keys_then_submit_an_updated_list() {
    let output = run_scenario(
        "control",
        b"Peer disconnected",
        b"cedar",
        "Waiting for approval",
    );
    assert!(
        occurrences(&output, b"\x1b[?25h") >= 3,
        "cursor left hidden"
    );
}

#[test]
fn cancellation_discards_queued_keys() {
    run_scenario("queued", b"Send stale answer", b"New prompt", "No");
}

#[test]
fn navigation_and_function_keys_do_not_insert_text() {
    for scenario in ["plain", "keys"] {
        run_scenario(scenario, b"Navigation keys", b"abcd", "abcd");
    }
}

#[test]
fn escape_before_enter_or_utf8_cancels() {
    for scenario in ["escape-enter", "escape-utf8"] {
        run_scenario(
            scenario,
            b"Cancel input",
            b"Cancelled input",
            "Cancelled input",
        );
    }
}

fn run_scenario(scenario: &str, initial: &[u8], updated: &[u8], expected: &str) -> Vec<u8> {
    let pair = native_pty_system()
        .openpty(PtySize {
            rows: 24,
            cols: 80,
            pixel_width: 0,
            pixel_height: 0,
        })
        .expect("openpty");

    let mut cmd = CommandBuilder::new(std::env::current_exe().expect("current_exe"));
    cmd.args(["--exact", "prompt_handle_child_scenario", "--nocapture"]);
    cmd.env("DEMAND_HANDLE_PTY_SCENARIO", scenario);

    let mut child = pair.slave.spawn_command(cmd).expect("spawn child");
    drop(pair.slave);

    let mut writer = pair.master.take_writer().expect("take writer");
    let mut reader = pair.master.try_clone_reader().expect("clone reader");
    let (tx, rx) = mpsc::channel();
    let reader_thread = thread::spawn(move || {
        let mut chunk = [0; 4096];
        while let Ok(count) = reader.read(&mut chunk) {
            if count == 0 || tx.send(chunk[..count].to_vec()).is_err() {
                break;
            }
        }
    });

    let mut output = Vec::new();
    let drew_initial = wait_for(&rx, &mut output, initial);
    if scenario == "control" {
        // Never finish this multi-byte key. Cancellation must still wake
        // the reader and leave the terminal ready for the next prompt.
        writer.write_all(&[0xe2]).unwrap();
        writer.flush().unwrap();
    }
    if scenario == "queued" {
        writer.write_all(b"y\n").unwrap();
        writer.flush().unwrap();
    }
    if scenario.starts_with("escape-") {
        writer
            .write_all(if scenario == "escape-enter" {
                b"\x1b\r"
            } else {
                "\x1bé".as_bytes()
            })
            .unwrap();
        writer.flush().unwrap();
    }
    if matches!(scenario, "plain" | "keys") {
        if scenario == "keys" {
            // Split a modified arrow across reads. Neither part should
            // insert text or swallow the next ordinary character.
            writer.write_all(b"\x1b[1;").unwrap();
            writer.flush().unwrap();
            thread::sleep(Duration::from_millis(30));
            writer.write_all(b"5Aone\x1b\x7ftwo\x1b\x08").unwrap();
        }
        let mut keys = b"\x1b[[A\x1b[[B\x1b[[C\x1b[[D\x1b[[E".to_vec();
        keys.extend(if scenario == "keys" {
            b"\x1b[15~\x1b[1;5Cb\x1bOHa\x1bOFd\x1bODc\x1bOC".as_slice()
        } else {
            b"abcd"
        });
        writer.write_all(&keys).unwrap();
        writer.flush().unwrap();
    }
    let drew_update = wait_for(&rx, &mut output, updated);

    if scenario.starts_with("escape-") {
        writer.write_all(b"next\n").unwrap();
        writer.flush().unwrap();
    } else {
        writer.write_all(b"\r").expect("submit prompt");
        writer.flush().expect("flush input");
    }
    drop(writer);
    // If the prompt missed the update or the Enter, it's still waiting for
    // input and would never exit: stop it so the assertions below can say
    // what went wrong instead of hanging.
    let deadline = Instant::now() + Duration::from_secs(10);
    while child.try_wait().expect("poll child").is_none() {
        if Instant::now() >= deadline {
            child.kill().expect("kill child");
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    let status = child.wait().expect("wait child");
    drop(pair.master);
    reader_thread.join().expect("join reader");
    while let Ok(chunk) = rx.try_recv() {
        output.extend(chunk);
    }

    let shown = String::from_utf8_lossy(&output).escape_debug().to_string();
    assert!(drew_initial, "prompt did not render: {shown}");
    assert!(
        drew_update,
        "prompt did not redraw after a handle update without keyboard input: {shown}"
    );
    assert!(
        String::from_utf8_lossy(&output).contains(expected),
        "title update missing: {shown}"
    );
    // An update is drawn in place, not by resetting the viewport as a
    // resize does.
    assert_eq!(
        occurrences(&output, CLEAR_SCREEN),
        0,
        "update cleared the screen: {shown}"
    );
    assert!(status.success(), "child failed: {shown}");
    output
}

fn wait_for(rx: &Receiver<Vec<u8>>, output: &mut Vec<u8>, needle: &[u8]) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);
    while occurrences(output, needle) == 0 {
        let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
            return false;
        };
        match rx.recv_timeout(remaining) {
            Ok(chunk) => output.extend(chunk),
            Err(_) => return false,
        }
    }
    true
}

fn occurrences(haystack: &[u8], needle: &[u8]) -> usize {
    haystack
        .windows(needle.len())
        .filter(|window| *window == needle)
        .count()
}
