use std::io;
use std::io::Write;

use crate::{DemandOption, ctrlc, theme};
use crate::{
    input::{CTRL_N, CTRL_P},
    theme::Theme,
};
use console::{Alignment, Key, Term};
use fuzzy_matcher::skim::SkimMatcherV2;
use itertools::Itertools;
use termcolor::{Buffer, WriteColor};

/// Select a single option from a list
///
/// If multiple options are marked as selected, only the last one will be shown as selected.
///
/// # Example
/// ```rust
/// use demand::{DemandOption, Select};
///
/// let select = Select::new("Toppings")
///   .description("Select your topping")
///   .filterable(true)
///   .option(DemandOption::new("Lettuce"))
///   .option(DemandOption::new("Tomatoes").selected(true))
///   .option(DemandOption::new("Charm Sauce"))
///   .option(DemandOption::new("Jalapenos").label("Jalapeños"))
///   .option(DemandOption::new("Cheese"))
///   .option(DemandOption::new("Vegan Cheese"))
///   .option(DemandOption::new("Nutella"));
/// let topping = match select.run() {
///     Ok(value) => value,
///     Err(e) => {
///         if e.kind() == std::io::ErrorKind::Interrupted {
///             println!("Input cancelled");
///             return;
///         } else {
///             panic!("Error: {}", e);
///         }
///     }
/// };
/// ```
pub struct Select<'a, T> {
    /// The title of the selector
    pub title: String,
    /// The colors/style of the selector
    pub theme: &'a Theme,
    /// A description to display after the title
    pub description: String,
    /// The options which can be selected
    pub options: Vec<DemandOption<T>>,
    /// Whether the selector can be filtered with a query
    pub filterable: bool,

    cursor_x: usize,
    cursor_y: usize,
    frame: crate::frame::Frame,
    term: Term,
    deadline: Option<std::time::Instant>,
    replacements: Option<crate::OptionsHandle<T>>,
    filter: String,
    filtering: bool,
    pages: usize,
    cur_page: usize,
    capacity: usize,
    description_fit: crate::option::DescriptionFit,
    fuzzy_matcher: SkimMatcherV2,
    updates: Option<crate::handle::Updates>,
}

impl<'a, T> Select<'a, T> {
    /// Create a new select with the given title
    pub fn new<S: Into<String>>(title: S) -> Self {
        let mut s = Select {
            title: title.into(),
            description: String::new(),
            options: vec![],
            filterable: false,
            theme: &theme::DEFAULT,
            cursor_x: 0,
            cursor_y: 0,
            frame: Default::default(),
            term: Term::stderr(),
            deadline: None,
            replacements: None,
            filter: String::new(),
            filtering: false,
            pages: 0,
            cur_page: 0,
            capacity: 0,
            description_fit: Default::default(),
            fuzzy_matcher: SkimMatcherV2::default().use_cache(true).smart_case(),
            updates: None,
        };
        let max_height = s.term.size().0 as usize;
        s.capacity = max_height.max(8) - 6;
        s
    }

    /// Set the description of the selector
    pub fn description(mut self, description: &str) -> Self {
        self.description = description.to_string();
        self
    }

    /// Add an option to the selector
    pub fn option(mut self, option: DemandOption<T>) -> Self {
        self.options.push(option);
        self.pages = self.get_pages();
        self.cursor_y = self.get_selected_option_idx();
        self
    }

    /// Add multiple options to the selector
    pub fn options(mut self, options: Vec<DemandOption<T>>) -> Self {
        for option in options {
            self.options.push(option);
        }
        self.pages = self.get_pages();
        self.cursor_y = self.get_selected_option_idx();
        self
    }

    /// Update this prompt or cancel it from another thread. Requires an
    /// interactive terminal. Obtain the handle before calling `run`.
    pub fn handle(&mut self) -> crate::PromptHandle {
        self.updates
            .get_or_insert_with(crate::handle::Updates::new)
            .handle()
    }

    /// Stop waiting for input at this monotonic deadline with `TimedOut`.
    /// This bounds terminal waits, not user-provided validation callbacks.
    #[cfg(unix)]
    pub fn deadline(mut self, end: std::time::Instant) -> Self {
        self.deadline = Some(end);
        self
    }

    /// Change choices while the selector is running. Keep clones of
    /// unchanged options to preserve the highlighted item across reorders.
    pub fn options_handle(&mut self) -> crate::OptionsHandle<T> {
        let prompt = self.handle();
        self.replacements
            .get_or_insert_with(|| crate::OptionsHandle {
                prompt,
                pending: Default::default(),
            })
            .clone()
    }

    fn apply_updates(&mut self) {
        if let Some(updates) = &self.updates {
            updates.apply(&mut self.title, &mut self.description);
        }
        if let Some(options) = self
            .replacements
            .as_ref()
            .and_then(|h| h.pending.lock().unwrap().take())
        {
            let current = self.visible_options().get(self.cursor_y).map(|o| o.id);
            self.options = options;
            let filtered = self.filtered_options();
            let pos = filtered
                .iter()
                .position(|o| Some(o.id) == current)
                .or_else(|| filtered.iter().rposition(|o| o.selected))
                .unwrap_or(0);
            self.pages = filtered.len().div_ceil(self.capacity);
            self.cur_page = pos / self.capacity;
            self.cursor_y = pos % self.capacity;
        }
    }

    /// Set whether the selector can be filtered with a query
    pub fn filterable(mut self, filterable: bool) -> Self {
        self.filterable = filterable;
        self
    }

    /// Start filtering immediately
    pub fn filtering(mut self, filtering: bool) -> Self {
        self.filtering = filtering;
        self
    }

    /// Set the theme of the selector
    pub fn theme(mut self, theme: &'a Theme) -> Self {
        self.theme = theme;
        self
    }

    /// Displays the selector to the user and returns their selected options
    ///
    /// This function will block until the user submits the input. If the user cancels the input,
    /// an error of type `io::ErrorKind::Interrupted` is returned.
    pub fn run(mut self) -> io::Result<T> {
        let ctrlc_handle = ctrlc::show_cursor_after_ctrlc(&self.term)?;
        let mut events =
            crate::event::EventReader::with_updates(self.updates.as_ref(), self.deadline)?;
        let mut reset_viewport = false;

        loop {
            self.apply_updates();
            self.refresh_layout();
            let term = self.term.clone();
            crate::synchronized_output::run(&term, || {
                if reset_viewport {
                    self.frame.reset_after_resize(&self.term, 0)?;
                    reset_viewport = false;
                }
                self.draw()?;
                self.term.hide_cursor()
            })?;
            let enter = |mut select: Select<T>| {
                // Submit exactly the option drawn. A pending list must never
                // silently change what Enter means.
                if let Some(updates) = &select.updates {
                    updates.apply(&mut select.title, &mut select.description);
                }
                let id = select.visible_options().get(select.cursor_y).unwrap().id;
                let selected = select.options.iter().find(|o| o.id == id).unwrap();
                let output = select.render_success(&selected.label)?;
                let term = select.term.clone();
                crate::synchronized_output::run(&term, || {
                    select.clear()?;
                    select.term.show_cursor()?;
                    select.term.write_all(output.as_bytes())?;
                    select.term.clear_to_end_of_screen()
                })?;
                let selected = select.options.into_iter().find(|o| o.id == id).unwrap();
                Ok::<T, io::Error>(selected.item)
            };

            let key = match events.read(&self.term) {
                Ok(crate::event::Event::Key(key)) => key,
                Ok(crate::event::Event::Update) => continue,
                Ok(crate::event::Event::Resize) => {
                    reset_viewport = true;
                    continue;
                }
                Err(err) => {
                    let _ = self.clear();
                    let _ = self.term.show_cursor();
                    ctrlc_handle.close();
                    return Err(err);
                }
            };
            if self.filtering {
                match key {
                    Key::ArrowDown | Key::Char(CTRL_N) => self.handle_down()?,
                    Key::ArrowUp | Key::Char(CTRL_P) => self.handle_up()?,
                    Key::ArrowLeft => self.handle_left()?,
                    Key::ArrowRight => self.handle_right()?,
                    Key::Enter if !self.visible_options().is_empty() => {
                        return enter(self);
                    }
                    Key::Escape => self.handle_stop_filtering(false)?,
                    Key::Backspace => self.handle_filter_backspace()?,
                    Key::Char(c) if !c.is_control() => self.handle_filter_key(c)?,
                    _ => {}
                }
            } else {
                match key {
                    Key::ArrowDown | Key::Char('j') | Key::Char(CTRL_N) => self.handle_down()?,
                    Key::ArrowUp | Key::Char('k') | Key::Char(CTRL_P) => self.handle_up()?,
                    Key::ArrowLeft | Key::Char('h') => self.handle_left()?,
                    Key::ArrowRight | Key::Char('l') => self.handle_right()?,
                    Key::Char('/') if self.filterable => self.handle_start_filtering(),
                    Key::Escape => {
                        if self.filter.is_empty() {
                            self.clear()?;
                            self.term.show_cursor()?;
                            ctrlc_handle.close();
                            return Err(io::Error::new(
                                io::ErrorKind::Interrupted,
                                "user cancelled",
                            ));
                        }
                        self.handle_stop_filtering(false)?;
                    }
                    Key::Enter if !self.visible_options().is_empty() => {
                        ctrlc_handle.close();
                        return enter(self);
                    }
                    _ => {}
                }
            }
        }
    }

    fn filtered_options(&self) -> Vec<&DemandOption<T>> {
        if self.filter.is_empty() {
            return self.options.iter().collect();
        }
        self.options
            .iter()
            .filter_map(|opt| {
                crate::fuzzy::score(&self.fuzzy_matcher, &opt.label, &self.filter)
                    .map(|score| (score, opt))
            })
            .sorted_by_key(|(score, _opt)| -1 * *score)
            .map(|(_score, opt)| opt)
            .collect()
    }

    fn visible_options(&self) -> Vec<&DemandOption<T>> {
        let filtered_options = self.filtered_options();
        let start = self.cur_page * self.capacity;
        filtered_options
            .into_iter()
            .skip(start)
            .take(self.capacity)
            .collect()
    }

    fn handle_down(&mut self) -> Result<(), io::Error> {
        let visible_options = self.visible_options();
        if self.cursor_y < visible_options.len().max(1) - 1 {
            self.cursor_y += 1;
        } else if self.pages > 0 && self.cur_page < self.pages - 1 {
            self.cur_page += 1;
            self.cursor_y = 0;
            self.term.clear_to_end_of_screen()?;
        }
        Ok(())
    }

    fn handle_up(&mut self) -> Result<(), io::Error> {
        if self.cursor_y > 0 {
            self.cursor_y -= 1;
        } else if self.cur_page > 0 {
            self.cur_page -= 1;
            self.cursor_y = self.visible_options().len().max(1) - 1;
            self.term.clear_to_end_of_screen()?;
        }
        Ok(())
    }

    fn handle_left(&mut self) -> Result<(), io::Error> {
        if self.filtering {
            if self.cursor_x > 0 {
                self.cursor_x -= 1;
            }
        } else if self.cur_page > 0 {
            self.cur_page -= 1;
            self.term.clear_to_end_of_screen()?;
        }
        Ok(())
    }

    fn handle_right(&mut self) -> Result<(), io::Error> {
        if self.filtering {
            if self.cursor_x < self.filter.chars().count() {
                self.cursor_x += 1;
            }
        } else if self.pages > 0 && self.cur_page < self.pages - 1 {
            self.cur_page += 1;
            if self.cursor_y > self.visible_options().len() - 1 {
                self.cursor_y = self.visible_options().len() - 1;
            }
            self.term.clear_to_end_of_screen()?;
        }
        Ok(())
    }

    fn handle_start_filtering(&mut self) {
        self.filtering = true;
    }

    fn handle_stop_filtering(&mut self, save: bool) -> Result<(), io::Error> {
        self.filtering = false;
        self.cur_page = 0;

        if !save {
            self.cursor_x = 0;
            self.filter.clear();
            self.pages = self.get_pages();
        }
        self.term.clear_to_end_of_screen()
    }

    fn handle_filter_key(&mut self, c: char) -> Result<(), io::Error> {
        let idx = self.get_char_idx(&self.filter, self.cursor_x);
        self.filter.insert(idx, c);
        self.cursor_x += 1;
        self.cursor_y = 0;
        self.cur_page = 0;
        self.pages = self.get_pages();
        self.term.clear_to_end_of_screen()
    }

    fn handle_filter_backspace(&mut self) -> Result<(), io::Error> {
        let chars_count = self.filter.chars().count();
        if chars_count > 0 && self.cursor_x > 0 {
            let idx = self.get_char_idx(&self.filter, self.cursor_x - 1);
            self.filter.remove(idx);
        }
        if self.cursor_x > 0 {
            self.cursor_x -= 1;
        }
        self.cursor_y = 0;
        self.cur_page = 0;
        self.pages = self.get_pages();
        self.term.clear_to_end_of_screen()
    }

    fn get_pages(&self) -> usize {
        ((self.filtered_options().len() as f64) / self.capacity as f64).ceil() as usize
    }

    fn refresh_layout(&mut self) {
        let (rows, width) = self.term.size();
        self.resize_layout(rows as usize, width as usize);
    }

    fn resize_layout(&mut self, rows: usize, width: usize) {
        // The fixed 6 rows assume a one-row title and description. A
        // longer one — including one a handle just set — wraps onto more,
        // and those come out of the options, or the help line would be
        // pushed off the screen.
        // Each line of a multi-line title or description is its own row
        // (or rows), so count them all.
        let header_rows = crate::height::rendered_rows(&self.title, width)
            + if self.description.is_empty() {
                0
            } else {
                crate::height::rendered_rows(&self.description, width)
            };
        let available = (rows.max(8) - 6).saturating_sub(header_rows.saturating_sub(2));
        // An option whose label or description is wider than the terminal
        // wraps too.
        let indent = console::measure_text_width(&self.theme.cursor_str);
        let filtered_options = self.filtered_options();
        let option_count = filtered_options.len();
        let (capacity, fit) =
            crate::option::layout_options(&filtered_options, indent, width, available);
        drop(filtered_options);
        self.description_fit = fit;
        if capacity == self.capacity {
            return;
        }
        let cursor =
            (self.cur_page * self.capacity + self.cursor_y).min(option_count.saturating_sub(1));
        self.capacity = capacity;
        self.pages = self.get_pages();
        self.cur_page = cursor / self.capacity;
        self.cursor_y = cursor % self.capacity;
    }

    fn get_selected_option_idx(&mut self) -> usize {
        self.visible_options()
            .iter()
            .rposition(|o| o.selected)
            .unwrap_or(0)
    }

    fn render(&self) -> io::Result<String> {
        let mut out = Buffer::ansi();

        out.set_color(&self.theme.title)?;
        write!(out, "{}", self.title)?;

        writeln!(out)?;
        if !self.description.is_empty() || self.pages > 1 {
            out.set_color(&self.theme.description)?;
            write!(out, "{}", self.description)?;
            writeln!(out)?;
        }
        // Padded to the widest label in the list, not just on this page:
        // it's what the layout measured, and descriptions line up across
        // pages.
        let filtered_options = self.filtered_options();
        let max_label_len = crate::option::label_width(&filtered_options);
        let start = self.cur_page * self.capacity;
        for (i, option) in filtered_options
            .iter()
            .skip(start)
            .take(self.capacity)
            .enumerate()
        {
            if self.cursor_y == i {
                out.set_color(&self.theme.cursor)?;
                write!(out, "{}", self.theme.cursor_str)?;
            } else {
                write!(
                    out,
                    "{}",
                    " ".repeat(console::measure_text_width(&self.theme.cursor_str))
                )?;
            }
            out.set_color(&self.theme.unselected_option)?;
            if let Some(desc) = &option.description {
                let label = console::pad_str(&option.label, max_label_len, Alignment::Left, None);
                if self.filtering && !self.filter.is_empty() {
                    self.highlight_matches(&mut out, &label)?;
                } else {
                    write!(out, " {label}")?;
                }
                out.set_color(&self.theme.description)?;
                let indent = console::measure_text_width(&self.theme.cursor_str);
                let desc = self
                    .description_fit
                    .fit(&format!("{} {label}  ", " ".repeat(indent)), desc);
                writeln!(out, "  {desc}")?;
            } else if self.filtering && !self.filter.is_empty() {
                self.highlight_matches(&mut out, &option.label)?;
                writeln!(out)?;
            } else {
                writeln!(out, " {}", option.label)?;
            }
        }

        if !self.filtering && self.pages > 1 {
            out.set_color(&self.theme.description)?;
            writeln!(out, " (page {}/{})", self.cur_page + 1, self.pages)?;
        }

        if self.filtering {
            out.set_color(&self.theme.input_cursor)?;

            write!(out, "/")?;
            out.reset()?;

            let cursor_idx = self.get_char_idx(&self.filter, self.cursor_x);
            // the caret covers one char, which can be several bytes
            let after_cursor = self.get_char_idx(&self.filter, self.cursor_x + 1);
            write!(out, "{}", &self.filter[..cursor_idx])?;

            if cursor_idx < self.filter.len() {
                out.set_color(&self.theme.real_cursor_color(None))?;
                write!(out, "{}", &self.filter[cursor_idx..after_cursor])?;
                out.reset()?;
            }
            if after_cursor < self.filter.len() {
                out.reset()?;
                write!(out, "{}", &self.filter[after_cursor..])?;
            }
            if cursor_idx >= self.filter.len() {
                out.set_color(&self.theme.real_cursor_color(None))?;
                write!(out, " ")?;
                out.reset()?;
            }
            writeln!(out)?;
            out.reset()?;
        }

        self.print_help_keys(&mut out)?;

        writeln!(out)?;
        out.reset()?;

        Ok(std::str::from_utf8(out.as_slice()).unwrap().to_string())
    }

    fn print_help_keys(&self, out: &mut Buffer) -> io::Result<()> {
        let mut help_keys = vec![("↑/↓/k/j", "up/down")];
        if self.pages > 1 {
            help_keys.push(("←/→/h/l", "prev/next page"));
        }
        if self.filterable {
            if self.filtering {
                help_keys = vec![("esc", "clear filter")];
            } else {
                help_keys.push(("/", "filter"));
                if !self.filter.is_empty() {
                    help_keys.push(("esc", "clear filter"));
                }
            }
        }
        help_keys.push(("enter", "confirm"));
        for (i, (key, desc)) in help_keys.iter().enumerate() {
            if i > 0 || (!self.filtering && !self.filter.is_empty()) {
                out.set_color(&self.theme.help_sep)?;
                write!(out, " • ")?;
            }
            out.set_color(&self.theme.help_key)?;
            write!(out, "{key}")?;
            out.set_color(&self.theme.help_desc)?;
            write!(out, " {desc}")?;
        }
        Ok(())
    }

    fn get_char_idx(&self, input: &str, cursor: usize) -> usize {
        input
            .char_indices()
            .nth(cursor)
            .map(|(i, _)| i)
            .unwrap_or(input.len())
    }

    fn highlight_matches(
        &self,
        out: &mut dyn WriteColor,
        label: &str,
    ) -> Result<(), std::io::Error> {
        if let Some(indices) = crate::fuzzy::indices(&self.fuzzy_matcher, label, &self.filter) {
            for (j, c) in label.chars().enumerate() {
                if indices.contains(&j) {
                    out.set_color(&self.theme.selected_option)?;
                } else {
                    out.set_color(&self.theme.unselected_option)?;
                }
                if j == 0 {
                    write!(out, " ")?;
                }
                write!(out, "{c}")?;
            }
        } else {
            write!(out, " {label}")?;
        }
        Ok(())
    }

    fn render_success(&self, selected: &str) -> io::Result<String> {
        let mut out = Buffer::ansi();
        out.set_color(&self.theme.title)?;
        write!(out, "{}", self.title)?;
        out.set_color(&self.theme.selected_option)?;
        writeln!(out, " {selected}")?;
        out.reset()?;
        Ok(std::str::from_utf8(out.as_slice()).unwrap().to_string())
    }

    /// Render a frame and draw it over the previous one.
    fn draw(&mut self) -> io::Result<()> {
        let output = self.render()?;
        self.frame.update(&self.term, output)
    }

    fn clear(&mut self) -> io::Result<()> {
        self.frame.clear(&self.term)
    }
}

#[cfg(test)]
mod tests {
    use crate::test::without_ansi;
    #[cfg(unix)]
    use crate::test::{Parser, capture_term, replay, snapshot};

    use super::*;
    use indoc::indoc;

    #[test]
    fn test_render() {
        let select = Select::new("Country")
            .description("Select your Country")
            .option(DemandOption::new("United States"))
            .option(DemandOption::new("Germany"))
            .option(DemandOption::new("Brazil").selected(true))
            .option(DemandOption::new("Canada"))
            .option(DemandOption::new("Mexico"));

        assert_eq!(
            indoc! {
              "Country
            Select your Country
              United States
              Germany
            ❯ Brazil
              Canada
              Mexico
            ↑/↓/k/j up/down • enter confirm
            "
            },
            without_ansi(select.render().unwrap().as_str())
        );
    }

    #[test]
    fn non_display() {
        struct Thing {
            num: u32,
            _thing: Option<()>,
        }
        let things = [
            Thing {
                num: 1,
                _thing: Some(()),
            },
            Thing {
                num: 2,
                _thing: None,
            },
        ];
        let select = Select::new("things").description("pick a thing").options(
            things
                .iter()
                .enumerate()
                .map(|(i, t)| {
                    if i == 0 {
                        DemandOption::with_label("First", t).selected(true)
                    } else {
                        DemandOption::new(t.num).item(t)
                    }
                })
                .collect(),
        );
        assert_eq!(
            indoc! {
              "things
            pick a thing
            ❯ First
              2
            ↑/↓/k/j up/down • enter confirm
            "
            },
            without_ansi(select.render().unwrap().as_str())
        );
    }

    #[test]
    fn filter_matches_space_separated_terms() {
        let mut select = Select::new("Tasks")
            .option(DemandOption::new("node:@acme/api#test"))
            .option(DemandOption::new("node:@acme/api#lint"));
        select.filter = "api test".to_string();

        let matches = select.filtered_options();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].label, "node:@acme/api#test");
    }

    /// Regression for the wrapped-line redraw bug (jdx/aube#1107): an
    /// option wider than the terminal wraps into physical rows that
    /// `clear_last_lines` never erased, because the height was counted in
    /// logical lines. Every keypress then drew a fresh frame below the
    /// leftovers, so the prompt visibly duplicated itself.
    ///
    /// Drives three redraw cycles through a captured `Term`, replays the
    /// bytes through a terminal emulator, and asserts the screen holds one
    /// copy of the prompt.
    #[cfg(unix)]
    #[test]
    fn a_wrapped_option_does_not_stack_copies_of_the_frame() {
        let (term, buf) = capture_term();
        let mut select = Select::new("Pick a script")
            .option(DemandOption::new("long").label(&"x".repeat(140)))
            .option(DemandOption::new("short"));
        select.term = term;
        let width = select.term.size().1 as usize;
        // The label has to actually exceed the terminal for this to test
        // anything.
        assert!(width < 140, "test needs a label wider than the terminal");

        for i in 0..3 {
            select.clear().unwrap();
            select.draw().unwrap();
            // Move the cursor so consecutive frames differ and the redraw
            // path has real work to do.
            select.cursor_y = i % select.options.len();
        }

        let mut parser = Parser::new(24, width as u16, 0);
        replay(&mut parser, &snapshot(&buf));
        let screen = parser.screen().contents();
        assert_eq!(
            screen.matches("Pick a script").count(),
            1,
            "prompt drawn more than once:\n{screen}"
        );
    }

    /// jdx/demand#123: pressing ↓ on the last option changes nothing, so
    /// nothing is written.
    #[cfg(unix)]
    #[test]
    fn an_unchanged_frame_writes_nothing() {
        let (term, buf) = capture_term();
        let mut select = Select::new("Pick")
            .option(DemandOption::new("one"))
            .option(DemandOption::new("two"));
        select.term = term;
        select.handle_down().unwrap();
        select.draw().unwrap();
        let written = snapshot(&buf).len();

        select.handle_down().unwrap();
        select.draw().unwrap();
        assert_eq!(snapshot(&buf).len(), written);
    }

    /// Drawing only the changed lines has to leave the same screen as
    /// drawing the final frame from scratch, through moves, filtering that
    /// shrinks the frame, and an option that wraps.
    #[cfg(unix)]
    #[test]
    fn incremental_redraws_match_a_full_redraw() {
        let options = || {
            vec![
                DemandOption::new("alpha"),
                DemandOption::new("beta").label(&"b".repeat(120)),
                DemandOption::new("gamma"),
            ]
        };
        let (term, buf) = capture_term();
        let mut select = Select::new("Pick").description("one").options(options());
        select.term = term;
        let width = select.term.size().1;

        select.draw().unwrap();
        select.handle_down().unwrap();
        select.draw().unwrap();
        select.handle_down().unwrap();
        select.draw().unwrap();
        select.handle_start_filtering();
        select.draw().unwrap();
        select.handle_filter_key('g').unwrap();
        select.draw().unwrap();

        let (fresh_term, fresh_buf) = capture_term();
        let mut fresh = Select::new("Pick").description("one").options(options());
        fresh.cursor_y = select.cursor_y;
        fresh.filtering = select.filtering;
        fresh.filter = select.filter.clone();
        fresh.term = fresh_term;
        fresh.draw().unwrap();

        let mut patched = Parser::new(24, width, 0);
        replay(&mut patched, &snapshot(&buf));
        let mut full = Parser::new(24, width, 0);
        replay(&mut full, &snapshot(&fresh_buf));
        assert_eq!(patched.screen().contents(), full.screen().contents());
        assert_eq!(
            patched.screen().cursor_position(),
            full.screen().cursor_position()
        );
    }

    #[test]
    fn live_defaults_use_the_last_selected_option() {
        let mut s = Select::new("pick");
        s.options_handle().set_options(vec![
            DemandOption::new("a").selected(true),
            DemandOption::new("b").selected(true),
        ]);
        s.apply_updates();
        assert_eq!(s.cursor_y, 1);
    }

    #[test]
    fn replacing_options_preserves_identity_and_filter() {
        let a = DemandOption::new("alpha");
        let b = DemandOption::with_label("beta", "beta");
        let mut s = Select::new("pick").options(vec![a.clone(), b.clone()]);
        let h = s.options_handle();
        s.cursor_y = 1;
        h.set_options(vec![b.clone(), a.clone()]);
        s.apply_updates();
        assert_eq!(s.visible_options()[s.cursor_y].item, "beta");
        s.filter = "alp".into();
        h.set_options(vec![b.clone()]);
        s.apply_updates();
        assert!(s.visible_options().is_empty());
        h.set_options(vec![]);
        h.set_options(vec![b, a]);
        s.apply_updates();
        assert_eq!(s.visible_options()[s.cursor_y].item, "alpha");
    }

    #[test]
    fn handle_updates_apply_before_the_next_frame() {
        let mut select = Select::new("Coins: 0")
            .description("price: 100")
            .option(DemandOption::new("Pay"));
        let handle = select.handle();
        let from_thread = handle.clone();
        std::thread::spawn(move || from_thread.set_title("Coins: 50"))
            .join()
            .unwrap();
        handle.set_description("50 to go");

        select.apply_updates();
        let rendered = select.render().unwrap();
        let rendered = without_ansi(&rendered);
        assert!(rendered.starts_with("Coins: 50\n50 to go\n"), "{rendered}");

        // Once taken, an update doesn't apply again over later changes.
        select.title = "changed".to_string();
        select.apply_updates();
        assert_eq!(select.title, "changed");
    }

    /// A title that wraps onto more rows leaves fewer for the options.
    #[test]
    fn a_wrapping_title_takes_rows_from_the_options() {
        let mut select = Select::new("Pick")
            .description("one row")
            .option(DemandOption::new("a"));
        select.resize_layout(20, 80);
        assert_eq!(select.capacity, 14);

        select.title = "t".repeat(80 * 2 + 1);
        select.resize_layout(20, 80);
        // Three rows of title instead of one.
        assert_eq!(select.capacity, 12);

        // Lines of a multi-line header each take a row.
        select.title = "one\ntwo\nthree".to_string();
        select.resize_layout(20, 80);
        assert_eq!(select.capacity, 12);
    }

    /// jdx/demand#235: options whose descriptions wrap take more than one
    /// row each, so fewer of them fit on a page.
    #[test]
    fn wrapping_descriptions_take_rows_from_the_page() {
        let mut select = Select::new("Pick").options(
            (0..40)
                .map(|i| DemandOption::new(i.to_string()).description("short"))
                .collect(),
        );
        select.resize_layout(24, 80);
        assert_eq!(select.capacity, 18);

        select.options[7].description = Some("d".repeat(80));
        select.resize_layout(24, 80);
        // One option wraps onto a second row, so every option is given two.
        assert_eq!(select.capacity, 9);
        assert_eq!(select.pages, 5);

        // Filtering it out gives the rows back.
        select.filter = "3".to_string();
        select.resize_layout(24, 80);
        assert_eq!(select.capacity, 18);
    }

    /// jdx/demand#235: with every description wrapping, a full page used to
    /// be twice the height of the terminal, scrolling the title and the
    /// cursor off the top of the screen.
    #[cfg(unix)]
    #[test]
    fn a_page_of_wrapping_descriptions_fits_the_terminal() {
        let (term, buf) = capture_term();
        let (rows, width) = term.size();
        let mut select = Select::new("Pick a tool").options(
            (0..40)
                .map(|i| {
                    DemandOption::new(format!("tool-{i}"))
                        .description(&format!("{i} {}", "d".repeat(width as usize)))
                })
                .collect(),
        );
        select.term = term;
        select.resize_layout(rows as usize, width as usize);
        select.cursor_y = select.visible_options().len() - 1;
        select.draw().unwrap();

        let mut parser = Parser::new(rows, width, 0);
        replay(&mut parser, &snapshot(&buf));
        let screen = parser.screen().contents();
        assert!(
            screen.starts_with("Pick a tool"),
            "title scrolled off:\n{screen}"
        );
        let last = select.visible_options().last().unwrap().label.clone();
        assert!(
            screen.contains(&format!("❯ {last}")),
            "cursor not on screen:\n{screen}"
        );
        assert!(screen.contains("enter confirm"), "help missing:\n{screen}");
    }

    /// An option too tall for the screen even alone has its description
    /// cut short, instead of pushing the title and cursor off it. Only its
    /// own: the rest still print whole.
    #[test]
    fn a_description_taller_than_the_screen_is_cut_short() {
        let mut select = Select::new("Pick").options(vec![
            DemandOption::new("a").description("short"),
            DemandOption::new("b").description(&"d".repeat(80 * 30)),
            DemandOption::new("c").description(&"c".repeat(100)),
        ]);
        select.resize_layout(24, 80);
        // "c" wraps onto two rows, so every option gets two, and "b" is cut
        // down to them.
        assert_eq!(select.description_fit.rows, Some(2));
        assert_eq!(select.capacity, 9);
        let rendered = select.render().unwrap();
        let rendered = without_ansi(&rendered);
        let b = rendered.lines().find(|l| l.contains(" b ")).unwrap();
        assert_eq!(console::measure_text_width(b), 160, "{b}");
        assert!(b.ends_with('…'), "{b}");
        assert!(rendered.contains(&"c".repeat(100)), "{rendered}");

        // Once it fits, descriptions print whole again.
        select.options[1].description = Some("d".repeat(80 * 3));
        select.resize_layout(24, 80);
        assert_eq!(select.description_fit.rows, None);
        assert_eq!(select.capacity, 4);
    }

    /// Cutting a description short measures rows the way the terminal
    /// wraps them: a wide character that would straddle the edge moves to
    /// the next row, so columns alone would overfill the last one.
    #[test]
    fn a_cut_description_of_wide_characters_fits_its_rows() {
        let mut select = Select::new("Pick").options(vec![
            DemandOption::new("a").description("short"),
            DemandOption::new("b").description(&"日".repeat(80 * 30)),
        ]);
        select.resize_layout(24, 80);
        let rendered = select.render().unwrap();
        let b = without_ansi(&rendered)
            .lines()
            .find(|l| l.contains(" b "))
            .unwrap()
            .to_string();
        assert_eq!(crate::height::rows_for(&b, 80), 1, "{b}");
        assert!(b.ends_with('…'), "{b}");
    }

    /// Labels spanning two lines give every option two rows, whether or not
    /// a description had to be cut.
    #[test]
    fn multi_line_labels_count_when_a_description_is_cut() {
        let mut select = Select::new("Pick").options(
            (0..20)
                .map(|i| DemandOption::new(i).label(&format!("{i}\nsecond line")))
                .chain([DemandOption::new(99).description(&"d".repeat(80 * 30))])
                .collect(),
        );
        select.resize_layout(24, 80);
        assert_eq!(select.description_fit.rows, Some(2));
        assert_eq!(select.capacity, 9);
    }

    /// Labels are padded to the widest in the list, as the layout measured
    /// them, so a description starts in the same column on every page and
    /// isn't cut for padding it wouldn't be drawn with.
    #[test]
    fn descriptions_line_up_across_pages() {
        let mut select = Select::new("Pick").options(
            (0..40)
                .map(|i| {
                    let label = if i == 0 { "a much longer label" } else { "x" };
                    DemandOption::new(i).label(label).description("desc")
                })
                .collect(),
        );
        select.resize_layout(24, 80);
        let column = |select: &Select<i32>| {
            let rendered = select.render().unwrap();
            let line = without_ansi(&rendered)
                .lines()
                .find(|l| l.ends_with("desc"))
                .unwrap()
                .to_string();
            console::measure_text_width(&line) - "desc".len()
        };
        let first = column(&select);
        select.cur_page = 1;
        assert_eq!(column(&select), first);
    }

    #[test]
    fn resize_preserves_focused_option() {
        let mut select = Select::new("Pick").options(
            (0..20)
                .map(|value| DemandOption::new(value.to_string()))
                .collect(),
        );
        select.capacity = 10;
        select.pages = 2;
        select.cur_page = 1;
        select.cursor_y = 5;

        select.resize_layout(10, 80);

        assert_eq!(select.capacity, 4);
        assert_eq!(select.pages, 5);
        assert_eq!(select.cur_page, 3);
        assert_eq!(select.cursor_y, 3);
        assert_eq!(select.visible_options()[select.cursor_y].label, "15");
    }

    /// The caret is drawn over one char of the filter. Slicing one byte
    /// instead panics as soon as that char is multi-byte.
    #[test]
    fn filter_caret_on_multibyte_char() {
        let mut select = Select::new("Pick")
            .option(DemandOption::new("café"))
            .filtering(true);
        for c in "aé✓b".chars() {
            select.handle_filter_key(c).unwrap();
        }
        // step the caret back over every char, the 2-byte and 3-byte ones included
        for _ in 0..4 {
            select.handle_left().unwrap();
            let rendered = select.render().unwrap();
            assert!(without_ansi(&rendered).contains("/aé✓b\n"), "{rendered:?}");
        }
    }
}
