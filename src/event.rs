use std::io;

use console::{Key, Term};

pub(crate) struct EventReader {
    handle: Option<crate::PromptHandle>,
    deadline: Option<std::time::Instant>,
    #[cfg(unix)]
    resize: unix::ResizeListener,
}

// Only keys can be read on Windows; resizes and updates need `select()`.
#[cfg_attr(not(unix), allow(dead_code))]
pub(crate) enum Event {
    Key(Key),
    /// The terminal was resized.
    Resize,
    /// A [`PromptHandle`](crate::PromptHandle) made an update.
    Update,
}

impl EventReader {
    pub(crate) fn new() -> io::Result<Self> {
        Self::with_updates(None, None)
    }

    /// Also wake up when `updates` receives one, so it can be drawn
    /// without waiting for a key.
    pub(crate) fn with_updates(
        updates: Option<&crate::handle::Updates>,
        deadline: Option<std::time::Instant>,
    ) -> io::Result<Self> {
        Ok(Self {
            handle: updates.map(crate::handle::Updates::handle),
            deadline,
            #[cfg(unix)]
            resize: unix::ResizeListener::new(
                updates
                    .map(|u| {
                        u.waker()
                            .ok_or_else(|| io::Error::other("prompt wake socket unavailable"))?
                            .try_clone()
                    })
                    .transpose()?,
            )?,
        })
    }

    /// The next key, or `None` if the terminal was resized.
    pub(crate) fn read_key(&mut self, term: &Term) -> io::Result<Option<Key>> {
        loop {
            match self.read(term)? {
                Event::Key(key) => return Ok(Some(key)),
                Event::Resize => return Ok(None),
                Event::Update => {}
            }
        }
    }

    fn check(&self) -> io::Result<()> {
        if let Some(handle) = &self.handle {
            handle.check()?;
        }
        if self
            .deadline
            .is_some_and(|d| d <= std::time::Instant::now())
        {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "prompt expired"));
        }
        Ok(())
    }

    pub(crate) fn read(&mut self, term: &Term) -> io::Result<Event> {
        self.next_event(term).inspect_err(|err| {
            // Don't leave queued answers for a later prompt or the shell.
            #[cfg(unix)]
            if matches!(
                err.kind(),
                io::ErrorKind::TimedOut | io::ErrorKind::ConnectionAborted
            ) {
                self.resize.discard_input();
            }
            #[cfg(not(unix))]
            let _ = err;
        })
    }

    fn next_event(&mut self, term: &Term) -> io::Result<Event> {
        self.check()?;
        #[cfg(unix)]
        let event = self.resize.read(term, self.deadline)?;
        #[cfg(not(unix))]
        let event = Event::Key(term.read_key()?);
        // Cancellation takes priority over a simultaneously submitted key.
        self.check()?;
        Ok(event)
    }
}

#[cfg(unix)]
mod unix {
    use std::fs::{File, OpenOptions};
    use std::io::{self, Read};
    use std::mem;
    use std::os::fd::{AsRawFd, RawFd};
    use std::os::unix::net::UnixStream;
    use std::time::{Duration, Instant};

    use console::{Key, Term};
    use signal_hook::{SigId, consts::SIGWINCH, low_level};

    use super::Event;

    pub(super) struct ResizeListener {
        input: Option<File>,
        read: UnixStream,
        updates: Option<UnixStream>,
        signal_id: SigId,
        utf8: Vec<u8>,
        escape: Option<(Instant, Vec<u8>)>,
    }

    impl ResizeListener {
        pub(super) fn new(updates: Option<UnixStream>) -> io::Result<Self> {
            let input = if unsafe { libc::isatty(libc::STDIN_FILENO) } == 1 {
                None
            } else {
                Some(OpenOptions::new().read(true).write(true).open("/dev/tty")?)
            };
            let (read, write) = UnixStream::pair()?;
            read.set_nonblocking(true)?;
            let signal_id = signal_hook::low_level::pipe::register(SIGWINCH, write)?;
            Ok(Self {
                input,
                read,
                updates,
                signal_id,
                utf8: Vec::new(),
                escape: None,
            })
        }

        fn input_fd(&self) -> RawFd {
            self.input
                .as_ref()
                .map(AsRawFd::as_raw_fd)
                .unwrap_or(libc::STDIN_FILENO)
        }

        pub(super) fn discard_input(&self) {
            // SAFETY: the descriptor refers to stdin or our open terminal.
            unsafe {
                libc::tcflush(self.input_fd(), libc::TCIFLUSH);
            }
        }

        pub(super) fn read(&mut self, term: &Term, deadline: Option<Instant>) -> io::Result<Event> {
            let input = self.input_fd();
            let resize = self.read.as_raw_fd();
            let updates = self.updates.as_ref().map(AsRawFd::as_raw_fd);
            let _raw_mode = RawMode::new(input)?;

            let mut fds = vec![input, resize];
            fds.extend(updates);
            loop {
                // Distinguish a lone Escape from a sequence split across
                // terminal reads. Keep the prefix through update and resize
                // events, without extending the prompt's own deadline.
                let until = self
                    .escape
                    .as_ref()
                    .map(|(end, _)| *end)
                    .filter(|end| deadline.is_none_or(|d| *end < d));
                let ready = match wait_readable(&fds, until.or(deadline)) {
                    Err(e) if e.kind() == io::ErrorKind::TimedOut && until.is_some() => {
                        // A redraw may have used the remaining time while
                        // the terminal queued the rest of the key.
                        remaining(deadline)?;
                        let mut pending: libc::c_int = 0;
                        // SAFETY: FIONREAD writes one int to pending.
                        if unsafe { libc::ioctl(input, libc::FIONREAD, &mut pending) } < 0 {
                            return Err(io::Error::last_os_error());
                        }
                        if pending == 0 {
                            let (_, seq) = self.escape.take().unwrap();
                            return Ok(Event::Key(escape_key(seq)));
                        }
                        // Let poll/select report updates and resizes too.
                        wait_readable(&fds, deadline)?
                    }
                    result => result?,
                };
                if ready[1] {
                    drain(&mut self.read);
                    return Ok(Event::Resize);
                }
                // Keys before updates: a handle updating faster than frames
                // are drawn would otherwise keep the socket readable and
                // starve the keyboard. Every frame applies all pending
                // updates, so an update waiting behind a key isn't lost.
                if ready[0] {
                    if updates.is_none() && deadline.is_none() {
                        return term.read_key().map(Event::Key);
                    }
                    // console::Term may block for the rest of a UTF-8 key.
                    // Keep partial characters across resize/update events.
                    let byte = read_byte(input)?;
                    if byte == 3 {
                        // Preserve the normal Ctrl+C signal and restore the
                        // terminal before another handler can terminate us.
                        drop(_raw_mode);
                        unsafe {
                            libc::raise(libc::SIGINT);
                        }
                        return Err(io::ErrorKind::Interrupted.into());
                    }
                    // Consume the whole character after Escape before
                    // cancelling. Leaving a continuation byte in the tty
                    // would corrupt the next prompt's UTF-8 input.
                    if let Some((end, seq)) = self.escape.as_mut()
                        && ((!byte.is_ascii() && seq.is_empty()) || !seq.is_ascii())
                    {
                        seq.push(byte);
                        if matches!(std::str::from_utf8(seq), Err(e) if e.error_len().is_none()) {
                            *end = Instant::now() + Duration::from_millis(250);
                            continue;
                        }
                        self.escape = None;
                        return Ok(Event::Key(Key::Escape));
                    }
                    if self.escape.as_ref().is_some_and(|(_, seq)| seq.is_empty()) {
                        match byte {
                            // Both encodings of Alt+Backspace delete a word.
                            8 | 127 => {
                                self.escape = None;
                                return Ok(Event::Key(Key::UnknownEscSeq(vec![char::from(byte)])));
                            }
                            0x20..=0x7e => {}
                            // Escape followed by Enter still cancels.
                            _ => {
                                self.escape = None;
                                return Ok(Event::Key(Key::Escape));
                            }
                        }
                    }
                    if byte == 27 {
                        self.utf8.clear();
                        self.escape =
                            Some((Instant::now() + Duration::from_millis(60), Vec::new()));
                        continue;
                    }
                    if let Some((_, mut seq)) = self.escape.take()
                        && (0x20..=0x7e).contains(&byte)
                    {
                        // Retain only enough of a long sequence to classify
                        // it as unknown. Still consume through its final byte.
                        if seq.len() < 32 {
                            seq.push(byte);
                        }
                        let more = match seq.as_slice() {
                            b"[" | b"O" | b"[[" => true,
                            [_] => false,
                            _ => byte < 0x40,
                        };
                        if more {
                            self.escape = Some((Instant::now() + Duration::from_millis(250), seq));
                            if ready.get(2) == Some(&true) {
                                // Recheck cancellation even if a stream of
                                // parameter bytes keeps the keyboard ready.
                                return Ok(Event::Update);
                            }
                            continue;
                        }
                        return Ok(Event::Key(escape_key(seq)));
                    }
                    if byte.is_ascii() {
                        self.utf8.clear();
                        let key = match byte {
                            b'\n' | b'\r' => Key::Enter,
                            b'\t' => Key::Tab,
                            1 => Key::Home,
                            5 => Key::End,
                            8 | 127 => Key::Backspace,
                            _ => Key::Char(char::from(byte)),
                        };
                        return Ok(Event::Key(key));
                    }
                    self.utf8.push(byte);
                    let key = match std::str::from_utf8(&self.utf8) {
                        Ok(s) => Key::Char(s.chars().next().unwrap()),
                        Err(e) if e.error_len().is_none() => continue,
                        Err(_) => Key::Unknown,
                    };
                    self.utf8.clear();
                    return Ok(Event::Key(key));
                }
                if ready.get(2) == Some(&true) {
                    if let Some(stream) = self.updates.as_mut() {
                        drain(stream);
                    }
                    return Ok(Event::Update);
                }
            }
        }
    }

    fn read_byte(fd: RawFd) -> io::Result<u8> {
        let mut byte = 0u8;
        // SAFETY: the input fd is readable and byte holds one writable byte.
        match unsafe { libc::read(fd, std::ptr::from_mut(&mut byte).cast(), 1) } {
            1 => Ok(byte),
            0 => Err(io::ErrorKind::UnexpectedEof.into()),
            _ => Err(io::Error::last_os_error()),
        }
    }

    // CSI, application mode (SS3) and Linux console function keys.
    fn escape_key(seq: Vec<u8>) -> Key {
        match seq.as_slice() {
            [] => Key::Escape,
            _ if !seq.is_ascii() => Key::Escape,
            b"[A" | b"OA" => Key::ArrowUp,
            b"[B" | b"OB" => Key::ArrowDown,
            b"[C" | b"OC" => Key::ArrowRight,
            b"[D" | b"OD" => Key::ArrowLeft,
            b"[H" | b"OH" | b"[1~" | b"[7~" => Key::Home,
            b"[F" | b"OF" | b"[4~" | b"[8~" => Key::End,
            b"[3~" => Key::Del,
            b"[Z" | b"OZ" => Key::BackTab,
            b"[2~" => Key::Insert,
            b"[5~" => Key::PageUp,
            b"[6~" => Key::PageDown,
            _ => Key::UnknownEscSeq(seq.into_iter().map(char::from).collect()),
        }
    }

    // Recompute after signals and spurious wakeups. Cap long waits so
    // conversion to poll's signed millisecond count cannot overflow.
    fn remaining(deadline: Option<Instant>) -> io::Result<Option<Duration>> {
        deadline
            .map(|end| {
                end.checked_duration_since(Instant::now())
                    .map(|d| d.min(Duration::from_secs(86400)))
                    .ok_or_else(|| io::Error::new(io::ErrorKind::TimedOut, "prompt expired"))
            })
            .transpose()
    }

    /// Block until at least one of `fds` is readable, and say which are.
    /// Retries when interrupted by a signal.
    ///
    /// `poll` has no limit on descriptor numbers, unlike `select`'s
    /// fixed-size `fd_set`. macOS's `poll` doesn't support terminal
    /// devices, though, so there it's `select` with every descriptor
    /// checked against `FD_SETSIZE` first.
    #[cfg(not(target_os = "macos"))]
    fn wait_readable(fds: &[RawFd], deadline: Option<Instant>) -> io::Result<Vec<bool>> {
        let mut pollfds: Vec<libc::pollfd> = fds
            .iter()
            .map(|&fd| libc::pollfd {
                fd,
                events: libc::POLLIN,
                revents: 0,
            })
            .collect();
        loop {
            let ms = remaining(deadline)?.map_or(-1, |d| d.as_nanos().div_ceil(1_000_000) as i32);
            let result =
                unsafe { libc::poll(pollfds.as_mut_ptr(), pollfds.len() as libc::nfds_t, ms) };
            if result == 0 {
                continue;
            }
            if result < 0 {
                let err = io::Error::last_os_error();
                if err.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(err);
            }
            // A hung-up or errored descriptor counts as readable, so the
            // read that follows reports the problem instead of spinning.
            return Ok(pollfds
                .iter()
                .map(|p| p.revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR) != 0)
                .collect());
        }
    }

    #[cfg(target_os = "macos")]
    fn wait_readable(fds: &[RawFd], deadline: Option<Instant>) -> io::Result<Vec<bool>> {
        if let Some(&fd) = fds
            .iter()
            .find(|&&fd| fd < 0 || fd as usize >= libc::FD_SETSIZE)
        {
            return Err(io::Error::other(format!(
                "file descriptor {fd} is out of range for select()"
            )));
        }
        loop {
            let mut read_fds = unsafe { mem::zeroed::<libc::fd_set>() };
            unsafe {
                libc::FD_ZERO(&mut read_fds);
                for &fd in fds {
                    libc::FD_SET(fd, &mut read_fds);
                }
            }
            let nfds = fds.iter().copied().max().unwrap_or(0) + 1;
            let mut timeout = remaining(deadline)?.map(|d| libc::timeval {
                tv_sec: d.as_secs() as _,
                tv_usec: d.subsec_micros() as _,
            });
            let result = unsafe {
                libc::select(
                    nfds,
                    &mut read_fds,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    timeout
                        .as_mut()
                        .map_or(std::ptr::null_mut(), std::ptr::from_mut),
                )
            };
            if result == 0 {
                continue;
            }
            if result < 0 {
                let err = io::Error::last_os_error();
                if err.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(err);
            }
            return Ok(fds
                .iter()
                .map(|&fd| unsafe { libc::FD_ISSET(fd, &read_fds) })
                .collect());
        }
    }

    fn drain(stream: &mut UnixStream) {
        let mut bytes = [0; 64];
        while matches!(stream.read(&mut bytes), Ok(n) if n > 0) {}
    }

    impl Drop for ResizeListener {
        fn drop(&mut self) {
            low_level::unregister(self.signal_id);
        }
    }

    struct RawMode {
        fd: RawFd,
        original: libc::termios,
    }

    impl RawMode {
        fn new(fd: RawFd) -> io::Result<Self> {
            let mut original = unsafe { mem::zeroed::<libc::termios>() };
            if unsafe { libc::tcgetattr(fd, &mut original) } != 0 {
                return Err(io::Error::last_os_error());
            }

            let mut raw = original;
            unsafe { libc::cfmakeraw(&mut raw) };
            raw.c_oflag = original.c_oflag;
            if unsafe { libc::tcsetattr(fd, libc::TCSADRAIN, &raw) } != 0 {
                return Err(io::Error::last_os_error());
            }

            Ok(Self { fd, original })
        }
    }

    impl Drop for RawMode {
        fn drop(&mut self) {
            unsafe {
                libc::tcsetattr(self.fd, libc::TCSADRAIN, &self.original);
            }
        }
    }
}
