<p align="center">
  <img src="./assets/logo.svg" alt="demand logo" width="128" height="128">
</p>

# demand

[![Crates.io](https://img.shields.io/crates/v/demand)
](https://crates.io/crates/demand)
[![docs.rs](https://img.shields.io/docsrs/demand)](https://docs.rs/demand)
[![GitHub License](https://img.shields.io/github/license/jdx/demand)](./LICENSE)
[![GitHub Workflow Status](https://img.shields.io/github/actions/workflow/status/jdx/demand/test.yml)](https://github.com/jdx/demand/actions/workflows/test.yml)
[![GitHub issues](https://img.shields.io/github/issues/jdx/demand)](http://github.com/jdx/demand/issues)

A prompt library for Rust. Based on [huh? for Go](https://github.com/charmbracelet/huh). Maintained by [@jdx](https://github.com/jdx) and [@roele](https://github.com/roele).

## Sponsors

<p align="center">
  Sponsored by<br><br>
  <a href="https://entire.io">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://jdx.dev/sponsors/entire-lockup.svg">
      <img src="https://jdx.dev/sponsors/entire-lockup-on-light.svg" alt="Entire" height="36">
    </picture>
  </a>
  &nbsp;&nbsp;&nbsp;
  <a href="https://omarchy.org/patrons/">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://jdx.dev/sponsors/omacom-foundation.svg">
      <img src="https://jdx.dev/sponsors/omacom-foundation-on-light.svg" alt="Omacom Foundation" height="36">
    </picture>
  </a>
  <br><br>
  <a href="https://jdx.dev/sponsors.html">View all sponsors</a>
</p>

## Try the demos

Run any example from the repository with `cargo run --example <name>`.
Start with `grid_select`, `input`, `select`, or `multiselect`; use `themes -- dracula`
to try a different theme. The animations below show the actual examples.
See [the recording guide](./assets/README.md) to regenerate them.

## Input

* Single-line text input with variable prompt and placeholder
* Complete suggestions with `TAB`
* Auto-complete API for custom suggestions
* Validate input with a custom closure

Run example with [`cargo run --example input`](./examples/input.rs).

![Input](./assets/input.gif)

```rust
use demand::Input;

fn main() {
    let notempty_minlen = |s: &str| {
        if s.is_empty() {
            return Err("Name cannot be empty");
        }
        if s.len() < 8 {
            return Err("Name must be at least 8 characters");
        }
        Ok(())
    };

    let t = Input::new("What's your name?")
        .description("We'll use this to personalize your experience.")
        .placeholder("Enter your name")
        .prompt("Name: ")
        .suggestions(vec![
            "Adam Grant",
            "Danielle Steel",
            "Eveline Widmer-Schlumpf",
            "Robert De Niro",
            "Ronaldo Rodrigues de Jesus",
            "Sarah Michelle Gellar",
            "Yael Naim",
            "Zack Snyder",
        ])
        .validation(notempty_minlen);
    let i = t.run().expect("error running input");
}
```

### Line editing

`Input` supports the common emacs-style (GNU Readline default) bindings:

| Keys                  | Action                                      |
| --------------------- | ------------------------------------------- |
| ←/→, ctrl-b/ctrl-f    | move one character                          |
| alt-b/alt-f           | move one word                               |
| home/end, ctrl-a/ctrl-e | move to start/end of line                 |
| backspace             | delete the character before the cursor      |
| delete, ctrl-d        | delete the character under the cursor       |
| ctrl-w, alt-backspace | delete the word before the cursor           |
| alt-d                 | delete the word after the cursor            |
| ctrl-u/ctrl-k         | delete to the start/end of the line         |
| ctrl-y                | paste the text last deleted with the above  |
| ctrl-t                | swap the two characters around the cursor   |

In password inputs, word commands act on the whole line so they don't reveal where the spaces are.

### Autocomplete

Run example with [`cargo run --example autocomplete_basic`](./examples/autocomplete_basic.rs).

![Autocomplete Input](./assets/input-autocomplete.gif)

### Password

Run example with [`cargo run --example input-password`](./examples/input-password.rs).

![Input](./assets/input-password.gif)

## Editor

Multi-line text, entered in the user's `$VISUAL` / `$EDITOR`. Press `e` to open the editor and `enter` to submit.
Run example with [`cargo run --example editor`](./examples/editor.rs).

```rust
use demand::Editor;

fn main() {
    let notes = Editor::new("Release notes")
        .description("Summarize what changed in this release.")
        .default_value("## Changes\n\n- \n")
        .extension("md")
        .run()
        .expect("error running editor");
}
```

## List

Shows a list of options. Run example with [`cargo run --example list`](./examples/list.rs).

![List](./assets/list.gif)

```rust
use demand::List;

fn main() {
    let list = List::new("Toppings")
        .description("List of available toppings")
        .item("Lettuce")
        .item("Tomatoes")
        .item("Charm Sauce")
        .item("Jalapenos")
        .item("Cheese")
        .item("Vegan Cheese")
        .item("Nutella")
        .item("Peanut Butter")
        .item("Banana")
        .filterable(true);
    list.run().expect("error running list")
}
```

## Select

Select from a list of options.

Run example with [`cargo run --example select`](./examples/select.rs).

![Select](./assets/select.gif)

The abbreviated example below shows a few countries; the runnable demo includes
more options to demonstrate pagination.

```rust
use demand::{DemandOption, Select};

fn main() {
    let select = Select::new("Country")
        .description("Pick a country")
        .filterable(true)
        .option(DemandOption::new("US").label("United States"))
        .option(DemandOption::new("DE").label("Germany"))
        .option(DemandOption::new("BR").label("Brazil").selected(true))
        .option(DemandOption::new("CA").label("Canada"))
        .option(DemandOption::new("GB").label("United Kingdom"));
    select.run().expect("error running select");
}
```

### Updating and stopping a running prompt

Call `handle()` on `Input`, `Confirm` or `Select` before `run()`. The handle lets another
thread update the title or description, or call `cancel()` to return
`io::ErrorKind::ConnectionAborted`. Escape still goes back in a wizard.
On Unix a handle wakes the waiting prompt. On Windows the next keypress
delivers the update or cancellation. Controlled prompts require a terminal.

On Unix, `.deadline(std::time::Instant)` limits the wait for input. It returns
`io::ErrorKind::TimedOut` even when a status update keeps arriving. For async
callers, run the prompt on a blocking worker and cancel it through its handle
before waiting for that worker to finish.
Run example with [`cargo run --example select_dynamic`](./examples/select_dynamic.rs).

```rust
let mut select = Select::new("Coins inserted: 0")
    .option(DemandOption::new("Complete payment"))
    .option(DemandOption::new("Quit"));
let handle = select.handle();
std::thread::spawn(move || handle.set_title("Coins inserted: 50"));
let choice = select.run()?;
```

Use `Select::options_handle()` for live choices. Reuse clones of unchanged
options to keep the highlight on the same item. Enter submits the item shown
on screen. Check it against the current source if it can go away.

```rust
let mut select = Select::new("Choose a device");
let devices = select.options_handle();
std::thread::spawn(move || devices.set_options(vec![DemandOption::new("cedar")]));
let device = select.run()?;
```

`Wizard::section_if(label, predicate, run)` skips a section when the
predicate is false. Both forward and backward navigation check the current
answers, so going back and changing an answer can change the next step.

## Multiselect

Select multiple options from a list.
Run example with [`cargo run --example multiselect`](./examples/multiselect.rs).

![Multiselect](./assets/multiselect.gif)

```rust
use demand::{DemandOption, MultiSelect};

fn main() {
    let ms = MultiSelect::new("Toppings")
        .description("Select your toppings")
        .min(1)
        .max(4)
        .filterable(true)
        .option(DemandOption::new("Lettuce").selected(true))
        .option(DemandOption::new("Tomatoes").selected(true))
        .option(DemandOption::new("Charm Sauce"))
        .option(DemandOption::new("Jalapenos").label("Jalapeños"))
        .option(DemandOption::new("Cheese"))
        .option(DemandOption::new("Vegan Cheese"))
        .option(DemandOption::new("Nutella"));
    ms.run().expect("error running multi select");
}
```

## Grid Select

Pick one column for each row of a table, e.g. which version to upgrade each
package to. ↑/↓ move between rows, ←/→ move the row's choice between its
cells. Empty cells aren't selectable.

Run example with [`cargo run --example grid_select`](./examples/grid_select.rs).

![Grid select](./assets/grid-select.gif)

```rust
use demand::{GridRow, GridSelect};

fn main() {
    let columns = ["Current", "Range", "Latest"];
    let grid = GridSelect::new("Pick the packages you want to upgrade")
        .columns(columns)
        .filterable(true)
        .row(GridRow::new("react").cell("^18.2.0").cell("^18.3.1").cell("^19.0.0"))
        .row(GridRow::new("chalk").cell("^4.1.2").empty_cell().cell("^5.0.0"))
        .row(GridRow::new("jest").cell("^27.4.7").cell("^27.5.1"));
    for (package, column) in grid.run().expect("error running grid select") {
        println!("{package}: {}", columns[column]);
    }
}
```

## Confirm

Confirm a question with a yes or no.
Run example with [`cargo run --example confirm`](./examples/confirm.rs).

![Confirm](./assets/confirm.gif)

```rust
use demand::Confirm;

fn main() {
    let ms = Confirm::new("Are you sure?")
        .affirmative("Yes!")
        .negative("No.");
    let yes = ms.run().expect("error running confirm");
}
```

## Dialog

Show a dialog with multiple buttons.
Run example with [`cargo run --example dialog`](./examples/dialog.rs).

![Dialog](./assets/dialog.gif)

```rust
use demand::{Dialog, DialogButton};

fn main() {
    let ms = Dialog::new("Are you sure?")
        .description("This will do a thing.")
        .buttons(vec![
            DialogButton::new("Ok"),
            DialogButton::new("Not sure"),
            DialogButton::new("Cancel"),
        ])
        .selected_button(1);
    ms.run().expect("error running confirm");
}
```

## Spinner

Spinners are used to indicate that a process is running.
Run example with [`cargo run --example spinner`](./examples/spinner.rs).

![Spinner](./assets/spinner.gif)

```rust
use std::{thread::sleep, time::Duration};

use demand::{Spinner, SpinnerStyle};

fn main() {
    Spinner::new("Loading Data...")
        .style(SpinnerStyle::line())
        .run(|| {
            sleep(Duration::from_secs(2));
        })
        .expect("error running spinner");
}
```

## Themes

Supply your own custom theme or choose from one of the predefined themes:

Derive a custom theme from the default theme.

```rust
let theme = Theme {
    selected_prefix: String::from(" •"),
    selected_prefix_fg: Theme::color_rgb(2, 191, 135),
    unselected_prefix: String::from("  "),
    ..Theme::default()
};

Input::new("What's your e-mail?")
        .description("Please enter your e-mail address.")
        .placeholder("name@domain.com")
        .theme(&theme)
        .run()
        .expect("error running input")?;
```

### Base 16

![base16](./assets/themes/base16.gif)

### Charm

Default if colors are enabled in the console.

![charm](./assets/themes/charm.gif)

### Catppuccin

![catppuccin](./assets/themes/catppuccin.gif)

### Dracula

![dracula](./assets/themes/dracula.gif)

### New

Default if colors are NOT enabled in the console.

![new](./assets/themes/new.gif)

### Theme Editor Example

Run with `cargo run --example theme_editor`.

## "demand"

The name of this library is inspired by a great [mistranslation](https://www.bbc.com/culture/article/20150202-the-greatest-mistranslations-ever)
that soured US-French relations in 1830. In French, the verb "demander" means "to ask".
