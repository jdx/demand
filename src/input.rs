use std::{
    char,
    io::{self, Write},
};

use console::{Key, Term};
use termcolor::{Buffer, WriteColor};

use crate::ctrlc;
use crate::{Theme, theme};

/// Trait for implementing autocompletion features for text inputs.
///
/// The `Autocomplete` trait has two provided methods: `get_suggestions` and `get_completion`.
///
/// - `get_suggestions` is called whenever the user's text input is modified, returning a `Vec<String>`.
///   The `Vec<String>` is the list of suggestions that the prompt displays to the user according to their
///   text input. The user can navigate through the list and if they submit while highlighting one of these
///   suggestions, the suggestion is treated as the final answer.
///
/// - `get_completion` is called whenever the user presses the autocompletion hotkey (tab by default),
///   with the current text input and the text of the currently highlighted suggestion, if any, as parameters.
///   This method should return whether any text replacement (an autocompletion) should be made.
///
/// # Example
/// ```rust
/// use demand::{Input, Autocomplete};
///
/// #[derive(Clone)]
/// struct FileExtensionCompleter;
///
/// impl Autocomplete for FileExtensionCompleter {
///     fn get_suggestions(&mut self, input: &str) -> Result<Vec<String>, Box<dyn std::error::Error>> {
///         let extensions = vec![".rs", ".toml", ".md", ".txt"];
///         Ok(extensions.iter()
///             .filter(|ext| ext.starts_with(input) || input.is_empty())
///             .map(|s| s.to_string())
///             .collect())
///     }
///
///     fn get_completion(
///         &mut self,
///         input: &str,
///         highlighted_suggestion: Option<&str>,
///     ) -> Result<Option<String>, Box<dyn std::error::Error>> {
///         if let Some(suggestion) = highlighted_suggestion {
///             Ok(Some(suggestion.to_string()))
///         } else {
///             Ok(None)
///         }
///     }
/// }
///
/// let input = Input::new("File extension:")
///     .autocomplete(FileExtensionCompleter)
///     .run();
/// ```
pub trait Autocomplete: AutocompleteClone {
    /// List of input suggestions to be displayed to the user upon typing the text input.
    ///
    /// If the user presses the autocompletion hotkey (tab as default) with a suggestion highlighted,
    /// the user's text input will be replaced by the content of the suggestion string.
    fn get_suggestions(&mut self, input: &str) -> Result<Vec<String>, Box<dyn std::error::Error>>;

    /// Standalone autocompletion that can be implemented based solely on the user's input.
    ///
    /// If the user presses the autocompletion hotkey (tab as default) and there are no suggestions
    /// highlighted, this function will be called in an attempt to autocomplete the user's input.
    ///
    /// If the returned value is of the Some variant, the text input will be replaced by the content
    /// of the string.
    fn get_completion(
        &mut self,
        input: &str,
        highlighted_suggestion: Option<&str>,
    ) -> Result<Option<String>, Box<dyn std::error::Error>>;
}

// Helper trait for cloning boxed Autocomplete trait objects
pub trait AutocompleteClone {
    fn clone_box(&self) -> Box<dyn Autocomplete>;
}

impl<T> AutocompleteClone for T
where
    T: 'static + Autocomplete + Clone,
{
    fn clone_box(&self) -> Box<dyn Autocomplete> {
        Box::new(self.clone())
    }
}

impl Clone for Box<dyn Autocomplete> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

/// No-op autocompleter that provides no suggestions or completions
#[derive(Clone)]
pub struct NoAutocompletion;

impl Autocomplete for NoAutocompletion {
    fn get_suggestions(&mut self, _input: &str) -> Result<Vec<String>, Box<dyn std::error::Error>> {
        Ok(Vec::new())
    }

    fn get_completion(
        &mut self,
        _input: &str,
        _highlighted_suggestion: Option<&str>,
    ) -> Result<Option<String>, Box<dyn std::error::Error>> {
        Ok(None)
    }
}

/// Simple function-based autocompleter
#[derive(Clone)]
pub struct FnAutocomplete<F>
where
    F: Fn(&str) -> Result<Vec<String>, Box<dyn std::error::Error>> + Clone + 'static,
{
    suggester: F,
}

impl<F> Autocomplete for FnAutocomplete<F>
where
    F: Fn(&str) -> Result<Vec<String>, Box<dyn std::error::Error>> + Clone + 'static,
{
    fn get_suggestions(&mut self, input: &str) -> Result<Vec<String>, Box<dyn std::error::Error>> {
        (self.suggester)(input)
    }

    fn get_completion(
        &mut self,
        _input: &str,
        highlighted_suggestion: Option<&str>,
    ) -> Result<Option<String>, Box<dyn std::error::Error>> {
        Ok(highlighted_suggestion.map(|s| s.to_string()))
    }
}

/// Single line text input
///
/// # Example
/// ```rust
/// use demand::Input;
///
/// let input = Input::new("What's your name?")
///   .description("We'll use this to personalize your experience.")
///   .placeholder("Enter your name");
/// let name = match input.run() {
///   Ok(value) => value,
///   Err(e) => {
///       if e.kind() == std::io::ErrorKind::Interrupted {
///           println!("Input cancelled");
///           return;
///       } else {
///           panic!("Error: {}", e);
///       }
///   }
/// };
/// ```
pub struct Input<'a> {
    /// The title of the input
    pub title: String,
    /// A description to display after the title
    pub description: String,
    /// A prompt to display after the description
    pub prompt: String,
    /// A placeholder to display in the input
    pub placeholder: String,
    /// A list of suggestions to autocomplete from (legacy, prefer using autocomplete())
    pub suggestions: Option<&'a [&'a str]>,
    /// Show the input inline
    pub inline: bool,
    /// Whether to mask the input while typing and after submit
    pub password: bool,
    /// Whether to mask the input only after submit (visible while typing)
    pub mask_on_submit: bool,
    /// Input entered by the user
    pub input: String,
    /// Colors/style of the input
    pub theme: &'a Theme,
    /// Validation function
    pub validation: Box<dyn InputValidator>,

    // Internal state
    cursor: usize,
    frame: crate::frame::Frame,
    term: Term,
    deadline: Option<std::time::Instant>,
    updates: Option<crate::handle::Updates>,
    err: Option<String>,
    suggestion: Option<String>,
    autocompleter: Box<dyn Autocomplete>,
    suggestions_list: Vec<String>,
    selected_suggestion_idx: Option<usize>,
    show_suggestions: bool,
    max_suggestions_display: usize,
    input_line_offset: usize,
    /// The (row, column) of the caret within the input row, which can
    /// wrap onto several rows.
    caret: (usize, usize),
    /// Physical rows the input row wraps into.
    input_rows: usize,
    /// Rows between where `set_cursor` parked the cursor and the end of
    /// the frame, so `reset_cursor_to_end` can walk back down. Recorded
    /// rather than recomputed: by the time the cursor goes back down, the
    /// next frame has been rendered and the layout fields describe it.
    rows_below_caret: usize,
    suggestions_scroll_offset: usize,
    /// Text removed by the last kill command, for ctrl-y to put back.
    kill_buffer: String,
}

const CTRL_B: char = '\u{02}';
const CTRL_D: char = '\u{04}';
const CTRL_F: char = '\u{06}';
const CTRL_K: char = '\u{0b}';
const CTRL_T: char = '\u{14}';
const CTRL_U: char = '\u{15}';
const CTRL_W: char = '\u{17}';
const CTRL_Y: char = '\u{19}';
pub(crate) const CTRL_N: char = '\u{e}';
pub(crate) const CTRL_P: char = '\u{10}';

impl<'a> Input<'a> {
    /// Creates a new input with the given title.
    pub fn new<S: Into<String>>(title: S) -> Self {
        Self {
            title: title.into(),
            description: String::new(),
            prompt: "> ".to_string(),
            placeholder: String::new(),
            suggestions: None,
            input: String::new(),
            inline: false,
            password: false,
            mask_on_submit: false,
            theme: &*theme::DEFAULT,
            validation: Box::new(NoValidation),

            // Internal state
            cursor: 0,
            frame: Default::default(),
            term: Term::stderr(),
            deadline: None,
            updates: None,
            err: None,
            suggestion: None,
            autocompleter: Box::new(NoAutocompletion),
            suggestions_list: Vec::new(),
            selected_suggestion_idx: None,
            show_suggestions: false,
            max_suggestions_display: 5,
            input_line_offset: 0,
            caret: (0, 0),
            input_rows: 1,
            rows_below_caret: 0,
            suggestions_scroll_offset: 0,
            kill_buffer: String::new(),
        }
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

    /// Sets the description of the input.
    ///
    /// If the input is inline, it is displayed to the right of the title. Otherwise, it is displayed below the title.
    pub fn description(mut self, description: &str) -> Self {
        self.description = description.to_string();
        self
    }

    /// Sets the inline flag of the input.
    ///
    /// If true, the input is displayed inline with the title
    pub fn inline(mut self, inline: bool) -> Self {
        self.inline = inline;
        self
    }

    /// Sets the password flag of the input.
    ///
    /// If true, the input is masked with asterisks while typing and after submit
    pub fn password(mut self, password: bool) -> Self {
        self.password = password;
        self
    }

    /// Sets the mask_on_submit flag of the input.
    ///
    /// If true, the input is visible while typing but masked with asterisks after submit.
    /// Note: has no effect when `password` is also `true` (password masking takes precedence).
    pub fn mask_on_submit(mut self, mask_on_submit: bool) -> Self {
        self.mask_on_submit = mask_on_submit;
        self
    }

    /// Sets the placeholder of the input.
    ///
    /// The placeholder is displayed in the input before the user enters any text
    pub fn placeholder(mut self, placeholder: &str) -> Self {
        self.placeholder = placeholder.to_string();
        self
    }

    /// Sets the suggestions of the input (legacy method)
    pub fn suggestions(mut self, suggestions: &'a [&'a str]) -> Self {
        self.suggestions = Some(suggestions);
        self
    }

    /// Sets a custom autocompleter for the input.
    ///
    /// The autocompleter will be used to generate suggestions and completions based on user input.
    pub fn autocomplete<A: Autocomplete + 'static>(mut self, autocompleter: A) -> Self {
        self.autocompleter = Box::new(autocompleter);
        self
    }

    /// Sets a function-based autocompleter for the input.
    ///
    /// The function receives the current input and should return a list of suggestions.
    pub fn autocomplete_fn<F>(mut self, suggester: F) -> Self
    where
        F: Fn(&str) -> Result<Vec<String>, Box<dyn std::error::Error>> + Clone + 'static,
    {
        self.autocompleter = Box::new(FnAutocomplete { suggester });
        self
    }

    /// Sets the maximum number of suggestions to display
    pub fn max_suggestions_display(mut self, max: usize) -> Self {
        self.max_suggestions_display = max;
        self
    }

    /// Sets the prompt of the input.
    ///
    /// The prompt is displayed after the title and description. If empty, the default prompt `> ` is displayed.
    pub fn prompt(mut self, prompt: &str) -> Self {
        self.prompt = prompt.to_string();
        self
    }

    /// Sets the default value of the input.
    pub fn default_value(mut self, default_value: impl Into<String>) -> Self {
        self.input = default_value.into();
        self.cursor += self.input.chars().count(); // move cursor to the end of the text
        self
    }

    /// Sets the theme of the input
    pub fn theme(mut self, theme: &'a Theme) -> Self {
        self.theme = theme;
        self
    }

    /// Sets the validation for the input.
    ///
    /// If the input is valid, the Result is Ok(()). Otherwise, the Result is Err(&str).
    pub fn validation(self, validation: fn(&str) -> Result<(), &str>) -> Self {
        self.validator(FnValidator(validation))
    }

    /// Sets the validator for the input.
    ///
    /// This is similar to the [Input::validation] method, but it's more flexible.
    /// See [InputValidator] for examples
    pub fn validator(mut self, validation: impl InputValidator + 'static) -> Self {
        self.validation = Box::new(validation);
        self
    }

    /// Displays the input to the user and returns the response
    ///
    /// This function will block until the user submits the input. If the user cancels the input,
    /// an error of type `io::ErrorKind::Interrupted` is returned.
    pub fn run(self) -> io::Result<String> {
        self.run_parsed(|input: &str| Ok::<_, String>(input.to_string()))
    }

    /// Displays the input to the user and returns the response parsed by
    /// `parser`.
    ///
    /// The parser doubles as validation: while it returns an error, the
    /// error is shown and the input can't be submitted, just like a
    /// [validator](Input::validator). Any validator set on the input runs
    /// first. This saves parsing the input twice — once to validate it and
    /// again after `run` returns it as a string.
    ///
    /// Without a TTY, a parse error is returned as an
    /// `io::ErrorKind::InvalidInput` error, as validation errors are.
    ///
    /// ```no_run
    /// use demand::Input;
    ///
    /// let port: u16 = Input::new("Port")
    ///     .run_parsed(|s: &str| s.parse::<u16>())
    ///     .expect("a port");
    /// ```
    pub fn run_parsed<P: InputParser>(mut self, parser: P) -> io::Result<P::Output> {
        // If not a TTY (e.g., piped input or non-interactive environment),
        // write a simple prompt and read from stdin
        if !crate::tty::is_tty() {
            if self.deadline.is_some() || self.updates.is_some() {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    "controlled prompts require a terminal",
                ));
            }
            let prompt = if !self.prompt.is_empty() {
                &self.prompt
            } else {
                "> "
            };

            crate::tty::write_prompt(&self.title, &self.description, prompt)?;
            self.input = crate::tty::read_line()?;
            self.validate()?;

            if let Some(err) = self.err {
                return Err(io::Error::new(io::ErrorKind::InvalidInput, err));
            }
            return parser
                .parse(&self.input)
                .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err));
        }

        let mut events =
            crate::event::EventReader::with_updates(self.updates.as_ref(), self.deadline)?;
        let ctrlc_handle = ctrlc::show_cursor_after_ctrlc(&self.term)?;

        self.term.hide_cursor()?;
        self.update_suggestions()?;

        loop {
            if let Some(updates) = &self.updates {
                updates.apply(&mut self.title, &mut self.description);
            }
            let term = self.term.clone();
            crate::synchronized_output::run(&term, || self.draw())?;

            let key = match events.read(&self.term) {
                Ok(crate::event::Event::Key(key)) => key,
                Ok(crate::event::Event::Update) => continue,
                Ok(crate::event::Event::Resize) => {
                    self.frame
                        .reset_after_resize(&self.term, self.rows_below_caret)?;
                    self.rows_below_caret = 0;
                    continue;
                }
                Err(err) => {
                    let _ = self.clear();
                    let _ = self.term.show_cursor();
                    ctrlc_handle.close();
                    return Err(err);
                }
            };
            match key {
                Key::Char(CTRL_U) => self.handle_ctrl_u()?,
                Key::Char(CTRL_W) => self.handle_ctrl_w()?,
                Key::Char(CTRL_K) => self.kill_to_end()?,
                Key::Char(CTRL_Y) => self.yank()?,
                Key::Char(CTRL_T) => self.transpose_chars()?,
                Key::Char(CTRL_D) | Key::Del => self.delete_char()?,
                Key::Char(CTRL_B) => self.handle_arrow_left()?,
                Key::Char(CTRL_F) => self.handle_arrow_right()?,
                Key::Char(CTRL_P) => self.handle_arrow_up()?,
                Key::Char(CTRL_N) => self.handle_arrow_down()?,
                // Any other control char has no binding; inserting it
                // would put an invisible byte in the input.
                Key::Char(c) if c.is_control() => {}
                Key::Char(c) => self.handle_key(c)?,
                // The terminal sends alt+<key> as escape followed by the key.
                Key::UnknownEscSeq(ref seq) => match seq.as_slice() {
                    ['b'] => self.cursor = self.word_start_before(self.cursor),
                    ['f'] => self.cursor = self.word_end_after(self.cursor),
                    ['d'] => self.kill_word_forward()?,
                    ['\x7f'] | ['\x08'] => self.kill_word_backward()?,
                    _ => {}
                },
                Key::Backspace => self.handle_backspace()?,
                Key::ArrowLeft => self.handle_arrow_left()?,
                Key::ArrowRight => self.handle_arrow_right()?,
                Key::ArrowUp => self.handle_arrow_up()?,
                Key::ArrowDown => self.handle_arrow_down()?,
                Key::Home => self.handle_home()?,
                Key::End => self.handle_end()?,
                Key::Enter => {
                    self.clear_err()?;
                    self.validate()?;
                    if self.err.is_none() {
                        match parser.parse(&self.input) {
                            Ok(value) => {
                                self.reset_cursor_to_end()?;
                                self.term.clear_to_end_of_screen()?;
                                self.term.show_cursor()?;
                                ctrlc_handle.close();
                                self.handle_submit()?;
                                return Ok(value);
                            }
                            Err(err) => self.err = Some(err),
                        }
                    }
                }
                Key::Tab => self.handle_tab()?,
                Key::Escape => {
                    self.clear()?;
                    self.term.show_cursor()?;
                    ctrlc_handle.close();
                    return Err(io::Error::new(io::ErrorKind::Interrupted, "user cancelled"));
                }
                _ => {}
            }
            if key != Key::Enter {
                self.clear_err()?;
            }
        }
    }

    fn handle_key(&mut self, c: char) -> io::Result<()> {
        let idx = self.get_char_idx(&self.input, self.cursor);
        self.input.insert(idx, c);
        self.cursor += 1;
        self.update_suggestions()?;
        Ok(())
    }

    fn handle_ctrl_u(&mut self) -> io::Result<()> {
        self.kill(0, self.cursor)
    }

    fn handle_ctrl_w(&mut self) -> io::Result<()> {
        // is masked, delete whole line to not reveal whitespace
        if self.password {
            self.handle_ctrl_u()?;
            return Ok(());
        }
        let idx = self.get_char_idx(&self.input, self.cursor);
        let slice = &self.input[0..idx];
        let offset = slice
            .trim_end_matches(|c: char| c.is_ascii_punctuation() || c.is_ascii_whitespace())
            .char_indices()
            .rfind(|&(_, x)| x.is_ascii_punctuation() || x.is_ascii_whitespace())
            .map(|(i, _)| i)
            .unwrap_or(0);
        let from = match offset > 0 {
            true => offset + 1,
            false => offset,
        };
        // `from` is a byte index; the cursor counts chars.
        let from_char = self.input[..from].chars().count();
        self.kill(from_char, self.cursor)
    }

    /// Remove the chars in `from..to` into the kill buffer, leaving the
    /// cursor where they were.
    fn kill(&mut self, from: usize, to: usize) -> io::Result<()> {
        if from >= to {
            return Ok(());
        }
        let start = self.get_char_idx(&self.input, from);
        let end = self.get_char_idx(&self.input, to);
        self.kill_buffer = self.input[start..end].to_string();
        self.input.replace_range(start..end, "");
        self.cursor = from;
        self.update_suggestions()
    }

    /// ctrl-k: kill from the cursor to the end of the line.
    fn kill_to_end(&mut self) -> io::Result<()> {
        self.kill(self.cursor, self.input.chars().count())
    }

    /// alt-d: kill from the cursor to the end of the word.
    fn kill_word_forward(&mut self) -> io::Result<()> {
        if self.password {
            return self.kill_to_end();
        }
        self.kill(self.cursor, self.word_end_after(self.cursor))
    }

    /// alt-backspace: kill from the start of the word to the cursor.
    fn kill_word_backward(&mut self) -> io::Result<()> {
        if self.password {
            return self.handle_ctrl_u();
        }
        self.kill(self.word_start_before(self.cursor), self.cursor)
    }

    /// ctrl-y: insert the last killed text at the cursor.
    fn yank(&mut self) -> io::Result<()> {
        let idx = self.get_char_idx(&self.input, self.cursor);
        self.input.insert_str(idx, &self.kill_buffer);
        self.cursor += self.kill_buffer.chars().count();
        self.update_suggestions()
    }

    /// ctrl-d / delete: remove the char under the cursor.
    fn delete_char(&mut self) -> io::Result<()> {
        if self.cursor < self.input.chars().count() {
            let idx = self.get_char_idx(&self.input, self.cursor);
            self.input.remove(idx);
            self.update_suggestions()?;
        }
        Ok(())
    }

    /// ctrl-t: swap the character before the cursor with the one under it,
    /// moving the cursor forward. At the end of the line, swap the last
    /// two instead. Combining marks (zero-width chars such as the accent
    /// in `a\u{301}`) stay with the character they're drawn on.
    fn transpose_chars(&mut self) -> io::Result<()> {
        let mut clusters: Vec<String> = Vec::new();
        let mut buf = [0; 4];
        for c in self.input.chars() {
            match clusters.last_mut() {
                // A zero-width char (combining mark, variation selector,
                // joiner) belongs to the character before it. After a
                // zero-width joiner, an emoji continues the same emoji
                // sequence (`👩‍💻`); any other character starts a new one.
                Some(last)
                    if console::measure_text_width(c.encode_utf8(&mut buf)) == 0
                        || (last.ends_with('\u{200d}')
                            && last.chars().next().is_some_and(is_pictographic)
                            && is_pictographic(c)) =>
                {
                    last.push(c)
                }
                _ => clusters.push(c.to_string()),
            }
        }
        // Clusters that start before the cursor.
        let mut start = 0;
        let before = clusters
            .iter()
            .take_while(|cluster| {
                let starts_before = start < self.cursor;
                start += cluster.chars().count();
                starts_before
            })
            .count();
        if clusters.len() < 2 || before == 0 {
            return Ok(());
        }
        let at = before.min(clusters.len() - 1);
        clusters.swap(at - 1, at);
        self.cursor = clusters[..=at].iter().map(|c| c.chars().count()).sum();
        self.input = clusters.concat();
        self.update_suggestions()
    }

    /// Where alt-b lands: the start of the word before `cursor`. Words
    /// are runs of alphanumeric chars, as in readline. Password input has
    /// no visible words, so it jumps to the start.
    fn word_start_before(&self, cursor: usize) -> usize {
        if self.password {
            return 0;
        }
        let chars: Vec<char> = self.input.chars().collect();
        let mut i = cursor.min(chars.len());
        while i > 0 && !chars[i - 1].is_alphanumeric() {
            i -= 1;
        }
        while i > 0 && chars[i - 1].is_alphanumeric() {
            i -= 1;
        }
        i
    }

    /// Where alt-f lands: the end of the word after `cursor`.
    fn word_end_after(&self, cursor: usize) -> usize {
        let chars: Vec<char> = self.input.chars().collect();
        if self.password {
            return chars.len();
        }
        let mut i = cursor.min(chars.len());
        while i < chars.len() && !chars[i].is_alphanumeric() {
            i += 1;
        }
        while i < chars.len() && chars[i].is_alphanumeric() {
            i += 1;
        }
        i
    }

    fn handle_backspace(&mut self) -> io::Result<()> {
        let chars_count = self.input.chars().count();
        if chars_count > 0 && self.cursor > 0 {
            let idx = self.get_char_idx(&self.input, self.cursor - 1);
            self.input.remove(idx);
        }
        if self.cursor > 0 {
            self.cursor -= 1;
        }
        self.update_suggestions()?;
        Ok(())
    }

    fn handle_arrow_left(&mut self) -> io::Result<()> {
        if self.cursor > 0 {
            self.cursor -= 1;
        }
        Ok(())
    }

    fn handle_arrow_right(&mut self) -> io::Result<()> {
        if self.cursor < self.input.chars().count() {
            self.cursor += 1;
        }
        Ok(())
    }

    fn handle_arrow_up(&mut self) -> io::Result<()> {
        if self.show_suggestions && !self.suggestions_list.is_empty() {
            self.selected_suggestion_idx = match self.selected_suggestion_idx {
                Some(idx) if idx > 0 => Some(idx - 1),
                Some(_) => Some(self.suggestions_list.len() - 1),
                None => Some(self.suggestions_list.len() - 1),
            };
            self.update_scroll_offset();
        }
        Ok(())
    }

    fn handle_arrow_down(&mut self) -> io::Result<()> {
        if self.show_suggestions && !self.suggestions_list.is_empty() {
            self.selected_suggestion_idx = match self.selected_suggestion_idx {
                Some(idx) if idx < self.suggestions_list.len() - 1 => Some(idx + 1),
                Some(_) => Some(0),
                None => Some(0),
            };
            self.update_scroll_offset();
        }
        Ok(())
    }

    fn update_scroll_offset(&mut self) {
        if let Some(selected_idx) = self.selected_suggestion_idx {
            if selected_idx >= self.suggestions_scroll_offset + self.max_suggestions_display {
                self.suggestions_scroll_offset = selected_idx - self.max_suggestions_display + 1;
            } else if selected_idx < self.suggestions_scroll_offset {
                self.suggestions_scroll_offset = selected_idx;
            }
        }
    }

    fn handle_home(&mut self) -> io::Result<()> {
        self.cursor = 0;
        Ok(())
    }

    fn handle_end(&mut self) -> io::Result<()> {
        self.cursor = self.input.chars().count();
        Ok(())
    }

    fn handle_tab(&mut self) -> io::Result<()> {
        let highlighted = self
            .selected_suggestion_idx
            .and_then(|idx| self.suggestions_list.get(idx))
            .map(|s| s.as_str());

        match self.autocompleter.get_completion(&self.input, highlighted) {
            Ok(Some(completion)) => {
                self.input = completion;
                self.cursor = self.input.chars().count();
                self.show_suggestions = false;
                self.selected_suggestion_idx = None;
                self.suggestions_scroll_offset = 0;
                self.update_suggestions()?;
            }
            Ok(None) => {
                if let Some(suggestion) = &self.suggestion {
                    self.input.push_str(suggestion);
                    self.cursor = self.input.chars().count();
                    self.update_suggestions()?;
                }
            }
            Err(_) => {}
        }
        Ok(())
    }

    fn handle_submit(mut self) -> io::Result<String> {
        if let Some(updates) = &self.updates {
            updates.apply(&mut self.title, &mut self.description);
        }
        let term = self.term.clone();
        crate::synchronized_output::run(&term, || {
            self.clear()?;
            let output = self.render_success()?;
            self.term.write_all(output.as_bytes())
        })?;
        Ok(self.input)
    }

    fn render(&mut self) -> io::Result<String> {
        let mut out = Buffer::ansi();

        out.set_color(&self.theme.title)?;
        match self.inline {
            true => {
                write!(out, "{}", self.title)?;
            }
            false => {
                writeln!(out, "{}", self.title)?;
            }
        }

        out.set_color(&self.theme.description)?;
        if !self.description.is_empty() {
            match self.inline {
                true => write!(out, " {}", self.description)?,
                false => {
                    writeln!(out, "{}", self.description)?;
                }
            }
        }

        out.set_color(&self.theme.input_prompt)?;
        if !self.prompt.is_empty() {
            write!(out, "{}", self.prompt)?;
        }
        out.reset()?;

        // Rows above the input row. Everything written so far is the
        // header plus the prompt, and the prompt shares the input's row —
        // which is exactly what `rendered_height` excludes, so it gives
        // the header's height directly. Counting rows rather than lines
        // matters because `self.height` is in rows: subtracting a logical
        // line count from it would put the caret on the wrong row as soon
        // as a title or description wrapped. Inline mode writes no
        // newline at all and correctly comes out as 0.
        let width = self.term.size().1 as usize;
        let header = std::str::from_utf8(out.as_slice()).unwrap_or_default();
        self.input_line_offset = crate::height::rendered_height(header, width);
        let row_start = header.rfind('\n').map_or(0, |i| i + 1);
        let prefix = header[row_start..].to_string();

        let input = self.render_input(&mut out)?;
        // Lay the row out as the terminal will: an inline title, the
        // prompt and the input all share it, wide characters take two
        // columns, and one that doesn't fit at the edge moves to the next
        // row. The caret is where the char under it starts — or where the
        // cursor block after the input starts. A zero-width char adds no
        // columns, so the caret sits right where it would print.
        let written = std::str::from_utf8(out.as_slice()).unwrap_or_default();
        self.input_rows = crate::height::rows_for(&written[row_start..], width);
        let caret_idx = self.get_char_idx(&input, self.cursor);
        let under_caret = input[caret_idx..].chars().next().unwrap_or(' ');
        let through_caret = format!("{prefix}{}{under_caret}", &input[..caret_idx]);
        let (row, end) = crate::height::cursor_after(&through_caret, width);
        let start = end.saturating_sub(console::measure_text_width(&under_caret.to_string()));
        self.caret = if row < self.input_rows {
            (row, start)
        } else {
            // Nothing is drawn after a caret at the very edge of the last
            // row, so the terminal never wraps onto the row it'd be on.
            (self.input_rows - 1, width.saturating_sub(1))
        };
        writeln!(out)?;

        if self.show_suggestions && !self.suggestions_list.is_empty() {
            let end_idx = (self.suggestions_scroll_offset + self.max_suggestions_display)
                .min(self.suggestions_list.len());

            for (i, suggestion) in self.suggestions_list[self.suggestions_scroll_offset..end_idx]
                .iter()
                .enumerate()
            {
                let actual_idx = i + self.suggestions_scroll_offset;
                if Some(actual_idx) == self.selected_suggestion_idx {
                    out.set_color(&self.theme.selected_option)?;
                    write!(out, " → {}", suggestion)?;
                } else {
                    out.set_color(&self.theme.unselected_option)?;
                    write!(out, "   {}", suggestion)?;
                }
                writeln!(out)?;
            }

            if self.suggestions_list.len() > self.max_suggestions_display {
                out.set_color(&self.theme.description)?;
                let remaining = self.suggestions_list.len() - end_idx;
                if remaining > 0 {
                    writeln!(out, "   ↓ {} more", remaining)?;
                } else if self.suggestions_scroll_offset > 0 {
                    writeln!(out, "   ↑ scroll for more")?;
                }
            }
            out.reset()?;
        }

        if let Some(err) = &self.err {
            out.set_color(&self.theme.error_indicator)?;
            writeln!(out)?;
            writeln!(out)?;
            write!(out, "✗ {err}")?;
            out.reset()?;
        }

        out.reset()?;

        Ok(std::str::from_utf8(out.as_slice()).unwrap().to_string())
    }

    fn render_input(&mut self, out: &mut Buffer) -> io::Result<String> {
        let input = match self.password {
            true => self.input.chars().map(|_| '*').collect::<String>(),
            false => self.input.to_string(),
        };

        if !self.placeholder.is_empty() && self.input.is_empty() {
            out.set_color(
                &self
                    .theme
                    .real_cursor_color(Some(&self.theme.input_placeholder)),
            )?;
            let split = first_char_len(&self.placeholder);
            write!(out, "{}", &self.placeholder[..split])?;
            if self.placeholder.len() > split {
                out.set_color(&self.theme.input_placeholder)?;
                write!(out, "{}", &self.placeholder[split..])?;
                out.reset()?;
            }
            return Ok(input);
        }

        let cursor_idx = self.get_char_idx(&input, self.cursor);
        write!(out, "{}", &input[..cursor_idx])?;

        let after_cursor = cursor_idx + first_char_len(&input[cursor_idx..]);
        if cursor_idx < input.len() {
            out.set_color(&self.theme.real_cursor_color(None))?;
            write!(out, "{}", &input[cursor_idx..after_cursor])?;
            out.reset()?;
        }
        if after_cursor < input.len() {
            out.reset()?;
            write!(out, "{}", &input[after_cursor..])?;
        }

        if let Some(suggestion) = &self.suggestion {
            if !suggestion.is_empty() && !self.show_suggestions {
                if cursor_idx >= input.len() {
                    out.set_color(
                        &self
                            .theme
                            .real_cursor_color(Some(&self.theme.input_placeholder)),
                    )?;
                    let split = first_char_len(suggestion);
                    write!(out, "{}", &suggestion[..split])?;
                    if suggestion.len() > split {
                        out.set_color(&self.theme.input_placeholder)?;
                        write!(out, "{}", &suggestion[split..])?;
                    }
                } else {
                    out.set_color(&self.theme.input_placeholder)?;
                    write!(out, "{suggestion}")?;
                }
                out.reset()?;
            }
        } else if cursor_idx >= input.len() {
            out.set_color(&self.theme.real_cursor_color(None))?;
            write!(out, " ")?;
            out.reset()?;
        }

        Ok(input)
    }

    fn render_success(&mut self) -> io::Result<String> {
        let mut out = Buffer::ansi();
        out.set_color(&self.theme.title)?;
        write!(out, "{}", self.title)?;
        out.set_color(&self.theme.selected_option)?;
        writeln!(
            out,
            " {}",
            if self.password {
                "*".repeat(12)
            } else if self.mask_on_submit {
                "*".repeat(self.input.chars().count())
            } else {
                self.input.to_string()
            }
        )?;
        out.reset()?;
        Ok(std::str::from_utf8(out.as_slice()).unwrap().to_string())
    }

    fn update_suggestions(&mut self) -> io::Result<()> {
        match self.autocompleter.get_suggestions(&self.input) {
            Ok(suggestions) => {
                if !suggestions.is_empty() {
                    self.suggestions_list = suggestions;
                    self.show_suggestions = true;
                    if self.selected_suggestion_idx.is_none() {
                        self.selected_suggestion_idx = Some(0);
                    } else if let Some(idx) = self.selected_suggestion_idx
                        && idx >= self.suggestions_list.len()
                    {
                        self.selected_suggestion_idx = Some(0);
                        self.suggestions_scroll_offset = 0;
                    }
                } else {
                    self.show_suggestions = false;
                    self.selected_suggestion_idx = None;
                    self.suggestions_list.clear();
                    self.suggestions_scroll_offset = 0;
                }
            }
            Err(_) => {
                self.show_suggestions = false;
                self.selected_suggestion_idx = None;
                self.suggestions_list.clear();
                self.suggestions_scroll_offset = 0;
            }
        }

        self.suggest()?;
        Ok(())
    }

    fn suggest(&mut self) -> io::Result<()> {
        if self.input.is_empty() {
            self.suggestion = None;
            return Ok(());
        }
        if let Some(suggestions) = &self.suggestions {
            let input_lower = self.input.to_lowercase();
            let target_chars = input_lower.chars().count();
            self.suggestion = suggestions
                .iter()
                .find(|s| s.to_lowercase().starts_with(&input_lower))
                .and_then(|s| {
                    let mut matched_chars = 0;
                    let mut byte_offset = s.len();
                    for (i, c) in s.char_indices() {
                        matched_chars += c.to_lowercase().count();
                        if matched_chars >= target_chars {
                            byte_offset = i + c.len_utf8();
                            break;
                        }
                    }
                    let suggestion = s[byte_offset..].to_string();
                    (!suggestion.is_empty()).then_some(suggestion)
                });
        }
        Ok(())
    }

    fn validate(&mut self) -> io::Result<()> {
        self.err = self.validation.check(&self.input).err();
        Ok(())
    }

    fn get_char_idx(&self, input: &str, cursor: usize) -> usize {
        input
            .char_indices()
            .nth(cursor)
            .map(|(i, _)| i)
            .unwrap_or(input.len())
    }

    /// Park the terminal cursor on the caret. When the input row wraps,
    /// the caret can be on any of its rows: cursor movement stops at the
    /// right edge rather than wrapping, so the row has to be picked
    /// explicitly and only the remainder moved across.
    fn set_cursor(&mut self) -> io::Result<()> {
        let (row, col) = self.caret;
        let rows_up = self.frame.height(&self.term) - self.input_line_offset - row;
        self.rows_below_caret = rows_up;
        if rows_up > 0 {
            self.term.move_cursor_up(rows_up)?;
        }
        self.term.move_cursor_left(usize::MAX)?;
        if col > 0 {
            self.term.move_cursor_right(col)?;
        }
        Ok(())
    }

    fn reset_cursor_to_end(&mut self) -> io::Result<()> {
        if self.rows_below_caret > 0 {
            self.term.move_cursor_down(self.rows_below_caret)?;
        }
        self.rows_below_caret = 0;
        Ok(())
    }

    /// Draw a fresh frame over the previous one and park the cursor on the
    /// caret. A frame identical to the one on screen leaves everything,
    /// cursor included, where it is.
    fn draw(&mut self) -> io::Result<()> {
        let output = self.render()?;
        if self.frame.is_current(&self.term, &output) {
            return Ok(());
        }
        if self.frame.resized(&self.term) {
            self.frame
                .reset_after_resize(&self.term, self.rows_below_caret)?;
            self.rows_below_caret = 0;
        } else {
            self.reset_cursor_to_end()?;
        }
        self.frame.update(&self.term, output)?;
        self.set_cursor()
    }

    fn clear_err(&mut self) -> io::Result<()> {
        if self.err.is_some() {
            self.err = None;
        }
        Ok(())
    }

    fn clear(&mut self) -> io::Result<()> {
        if !self.frame.is_empty() {
            self.reset_cursor_to_end()?;
            self.frame.clear(&self.term)?;
        }
        Ok(())
    }
}

/// Whether `c` is an emoji that can take part in a zero-width-joiner
/// sequence. This is an approximation of Unicode's Extended_Pictographic
/// property, covering the blocks such sequences are built from.
fn is_pictographic(c: char) -> bool {
    matches!(
        c as u32,
        0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0x2300..=0x23FF | 0x2B00..=0x2BFF
    )
}

/// Byte length of the first char of `s`, or 0 if it's empty. Slicing off
/// one *byte* instead panics as soon as that char is multi-byte.
fn first_char_len(s: &str) -> usize {
    s.chars().next().map_or(0, char::len_utf8)
}

/// Input validator trait
///
/// ## Examples
///
/// Simple validation with a function pointer
///
/// ```rust
/// use demand::Input;
///
/// fn not_empty(s: &str) -> Result<(), &'static str> {
///      if s.is_empty() {
///          return Err("Name cannot be empty");
///      }
///      Ok(())
/// }
///
/// let input = Input::new("What's your name?")
///     .validation(not_empty);
/// // input.run() would block waiting for user input
/// ```
///
/// Dynamic validation
///
/// ```rust
/// use demand::{Input, InputValidator};
///
/// struct NameValidation {
///     max_length: usize,
/// }
///
/// impl InputValidator for NameValidation {
///     fn check(&self, input: &str) -> Result<(), String> {
///         if input.len() > self.max_length {
///             return Err(format!(
///                 "Name must be at most {} characters, got {}",
///                 self.max_length,
///                 input.len()
///             ));
///         }
///         Ok(())
///     }
/// }
///
/// let input = Input::new("What's your name?")
///     .validator(NameValidation { max_length: 50 });
/// // input.run() would block waiting for user input
/// ```
pub trait InputValidator {
    fn check(&self, input: &str) -> Result<(), String>;
}

/// Turns the submitted text of an [Input] into a value, for
/// [Input::run_parsed].
///
/// Closures returning `Result<T, E>` for any `E: ToString` implement it,
/// so `|s: &str| s.parse::<u16>()` works as is. Implement it on a type for
/// parsers that carry configuration:
///
/// ```no_run
/// use demand::{Input, InputParser};
///
/// struct Percentage;
///
/// impl InputParser for Percentage {
///     type Output = u8;
///
///     fn parse(&self, input: &str) -> Result<u8, String> {
///         let n: u8 = input.trim_end_matches('%').parse().map_err(|_| "not a number")?;
///         if n > 100 {
///             return Err("must be at most 100%".to_string());
///         }
///         Ok(n)
///     }
/// }
///
/// let pct = Input::new("Discount").run_parsed(Percentage).expect("a percentage");
/// ```
pub trait InputParser {
    type Output;

    /// Parse the input, or return the error to show the user.
    fn parse(&self, input: &str) -> Result<Self::Output, String>;
}

impl<F, T, Err> InputParser for F
where
    F: Fn(&str) -> Result<T, Err>,
    Err: ToString,
{
    type Output = T;

    fn parse(&self, input: &str) -> Result<T, String> {
        self(input).map_err(|err| err.to_string())
    }
}

/// No validation
///
/// Every input is accepted
pub struct NoValidation;
impl InputValidator for NoValidation {
    fn check(&self, _input: &str) -> Result<(), String> {
        Ok(())
    }
}

pub struct FnValidator(fn(&str) -> Result<(), &str>);
impl InputValidator for FnValidator {
    fn check(&self, input: &str) -> Result<(), String> {
        (self.0)(input).map_err(str::to_string)
    }
}

impl<F, Err> InputValidator for F
where
    F: Fn(&str) -> Result<(), Err>,
    Err: ToString,
{
    fn check(&self, input: &str) -> Result<(), String> {
        self(input).map_err(|err| err.to_string())
    }
}

impl InputValidator for fn(&str) -> Result<(), &str> {
    fn check(&self, input: &str) -> Result<(), String> {
        self(input).map_err(str::to_string)
    }
}

#[cfg(test)]
mod tests {
    use crate::test::without_ansi;
    #[cfg(unix)]
    use crate::test::{Parser, capture_term, replay, snapshot};

    use super::*;

    const NON_EMPTY: fn(&str) -> Result<(), &str> = |s| {
        if s.is_empty() {
            return Err("Name cannot be empty");
        }
        Ok(())
    };

    #[test]
    fn test_render() {
        let mut input = Input::new("Title")
            .description("Description")
            .prompt("$ ")
            .placeholder("Placeholder");

        assert_eq!(
            "Title\nDescription\n$ Placeholder\n",
            without_ansi(input.render().unwrap().as_str())
        );
    }

    #[test]
    fn test_render_title() {
        let mut input = Input::new("Title");

        assert_eq!(
            "Title\n>  \n",
            without_ansi(input.render().unwrap().as_str())
        );
    }

    #[test]
    fn test_render_description() {
        let mut input = Input::new("Title").description("Description");

        assert_eq!(
            "Title\nDescription\n>  \n",
            without_ansi(input.render().unwrap().as_str())
        );
    }

    #[test]
    fn test_render_prompt() {
        let mut input = Input::new("Title").prompt("$ ");

        assert_eq!(
            "Title\n$  \n",
            without_ansi(input.render().unwrap().as_str())
        );
    }

    #[test]
    fn test_render_placeholder() {
        let mut input = Input::new("Title").placeholder("Placeholder");

        assert_eq!(
            "Title\n> Placeholder\n",
            without_ansi(input.render().unwrap().as_str())
        );
    }

    #[test]
    fn test_render_inline() {
        let mut input = Input::new("Title?")
            .description("Description.")
            .prompt("Prompt:")
            .placeholder("Placeholder")
            .inline(true);

        assert_eq!(
            "Title? Description.Prompt:Placeholder\n",
            without_ansi(input.render().unwrap().as_str())
        );
    }

    #[test]
    fn test_render_validation() {
        let mut input = Input::new("Title")
            .description("Description")
            .validation(NON_EMPTY);

        input.input = "".to_string();
        input.validate().unwrap();
        assert_eq!(
            "Title\nDescription\n>  \n\n\n✗ Name cannot be empty",
            without_ansi(input.render().unwrap().as_str())
        );

        input.input = "non empty".to_string();
        input.validate().unwrap();
        assert_eq!(
            "Title\nDescription\n> non empty\n",
            without_ansi(input.render().unwrap().as_str())
        );
    }

    #[test]
    fn test_render_validation_inline() {
        let mut input = Input::new("Title?")
            .description("Description.")
            .inline(true)
            .validation(NON_EMPTY);

        input.input = "".to_string();
        input.validate().unwrap();
        assert_eq!(
            "Title? Description.>  \n\n\n✗ Name cannot be empty",
            without_ansi(input.render().unwrap().as_str())
        );

        input.input = "non empty".to_string();
        input.validate().unwrap();
        assert_eq!(
            "Title? Description.> non empty\n",
            without_ansi(input.render().unwrap().as_str())
        );
    }

    #[test]
    fn test_render_success_mask_on_submit() {
        let mut input = Input::new("PIN").mask_on_submit(true);
        input.input = "1234".to_string();
        assert_eq!(
            "PIN ****\n",
            without_ansi(input.render_success().unwrap().as_str())
        );
    }

    #[test]
    fn test_render_success_mask_on_submit_empty() {
        let mut input = Input::new("PIN").mask_on_submit(true);
        input.input = "".to_string();
        assert_eq!(
            "PIN \n",
            without_ansi(input.render_success().unwrap().as_str())
        );
    }

    #[test]
    fn test_render_success_password() {
        let mut input = Input::new("Password").password(true);
        input.input = "short".to_string();
        assert_eq!(
            "Password ************\n",
            without_ansi(input.render_success().unwrap().as_str())
        );
    }

    /// `input_line_offset` is subtracted from `self.height`, which counts
    /// physical rows — so it has to count rows too. A title that wraps
    /// occupies two of them, and counting it as one logical line would
    /// put the caret a row above where the input actually is.
    #[test]
    fn input_line_offset_counts_rows_not_lines() {
        let mut input = Input::new("t".repeat(200)).description("d");
        input.render().unwrap();
        let width = input.term.size().1 as usize;
        let title_rows = 200_usize.div_ceil(width);
        assert!(title_rows > 1, "test needs a title wider than the terminal");
        assert_eq!(input.input_line_offset, title_rows + 1);
    }

    /// Inline mode writes no newline before the input, so nothing sits
    /// above it.
    #[test]
    fn inline_input_has_no_rows_above_it() {
        let mut input = Input::new("Name").inline(true);
        input.render().unwrap();
        assert_eq!(input.input_line_offset, 0);
    }

    /// The cursor highlight used to slice one byte off the input, which
    /// panics when the char under the caret is multi-byte.
    #[test]
    fn renders_multibyte_char_under_the_caret() {
        let mut input = Input::new("Name").placeholder("éé");
        input.render().unwrap();
        input.input = "日本語".to_string();
        input.cursor = 1;
        let rendered = input.render().unwrap();
        assert!(without_ansi(&rendered).contains("> 日本語"));
    }

    #[test]
    fn multibyte_char_suggestion() {
        let mut input = Input::new("Language").suggestions(&["日本語", "日本語（会話）"]);
        input.input = "日本".to_string();
        input.suggest().unwrap();
        assert_eq!(input.suggestion.as_deref(), Some("語"));

        let mut input = Input::new("Unit").suggestions(&["\u{212a}elvin"]);
        input.input = "k".to_string();
        input.suggest().unwrap();
        assert_eq!(input.suggestion.as_deref(), Some("elvin"));

        let mut input = Input::new("City").suggestions(&["İstanbul"]);
        input.input = "i\u{307}".to_string();
        input.suggest().unwrap();
        assert_eq!(input.suggestion.as_deref(), Some("stanbul"));

        let mut input = Input::new("Greek").suggestions(&["ΟΣΑ"]);
        input.input = "οσ".to_string();
        input.suggest().unwrap();
        assert_eq!(input.suggestion.as_deref(), Some("Α"));
    }

    #[test]
    fn ctrl_n_and_ctrl_p_navigate_suggestions() {
        let mut input = Input::new("Select")
            .autocomplete_fn(|_| Ok(vec!["apple".into(), "banana".into(), "cherry".into()]));
        input.update_suggestions().unwrap();
        assert_eq!(input.selected_suggestion_idx, Some(0));

        input.handle_arrow_down().unwrap();
        assert_eq!(input.selected_suggestion_idx, Some(1));

        input.handle_arrow_down().unwrap();
        assert_eq!(input.selected_suggestion_idx, Some(2));

        input.handle_arrow_up().unwrap();
        assert_eq!(input.selected_suggestion_idx, Some(1));
    }

    /// Wide chars take two columns, so the caret has to be measured, not
    /// counted.
    #[test]
    fn caret_on_a_zero_width_char_stays_in_the_input() {
        let mut input = Input::new("Name");
        input.input = "\u{200b}abc".to_string();
        input.cursor = 0;
        input.render().unwrap();
        assert_eq!(input.caret, (0, "> ".len()));
    }

    #[test]
    fn caret_measures_wide_chars() {
        let mut input = Input::new("Name");
        input.input = "日本語".to_string();
        input.cursor = 2;
        input.render().unwrap();
        assert_eq!(input.caret, (0, "> ".len() + 4));
    }

    /// A wide char under the caret that doesn't fit at the end of a row is
    /// drawn at the start of the next one, and so is the caret. Checked
    /// against the terminal emulator, which wraps it for real.
    #[cfg(unix)]
    #[test]
    fn caret_follows_a_wide_char_wrapped_at_the_edge() {
        let (term, buf) = capture_term();
        let mut input = Input::new("Name");
        input.term = term;
        let width = input.term.size().1 as usize;
        // "> " plus enough `x` to leave one column before the edge.
        input.input = format!("{}日本", "x".repeat(width - 3));
        input.cursor = width - 3;
        input.draw().unwrap();
        assert_eq!(input.caret, (1, 0));

        let mut parser = Parser::new(24, width as u16, 0);
        replay(&mut parser, &snapshot(&buf));
        // Title on row 0, the input starts on row 1 and wraps onto row 2.
        assert_eq!(parser.screen().cursor_position(), (2, 0));
    }

    /// Regression for jdx/demand#7 in `Input`: an input row wider than the
    /// terminal wraps. Cursor movement stops at the right edge, so moving
    /// right by the caret's char offset used to pin the cursor to the edge
    /// of the input's first row, and the next clear started from there.
    #[cfg(unix)]
    #[test]
    fn a_wrapped_input_row_keeps_the_caret_and_redraws_cleanly() {
        let (term, buf) = capture_term();
        let mut input = Input::new("Command").description("run what?");
        input.term = term;
        let width = input.term.size().1 as usize;
        input.input = "x".repeat(width + 10);
        input.cursor = input.input.chars().count();

        for _ in 0..3 {
            input.draw().unwrap();
            input.handle_arrow_left().unwrap();
        }

        let mut parser = Parser::new(24, width as u16, 0);
        replay(&mut parser, &snapshot(&buf));
        let screen = parser.screen().contents();
        assert_eq!(
            screen.matches("Command").count(),
            1,
            "prompt drawn more than once:\n{screen}"
        );
        // Title and description take rows 0 and 1; the input starts on
        // row 2 and wraps onto row 3. After two left presses the caret is
        // 8 columns into the wrapped row ("> " + width + 10 - 2).
        assert_eq!(parser.screen().cursor_position(), (3, 10));
    }
    /// jdx/demand#123 for `Input`, where the cursor is parked on the caret
    /// rather than at the end of the frame: typing and moving through a
    /// wrapped row has to leave the screen, and the cursor, exactly where
    /// a fresh draw of the final state would.
    #[cfg(unix)]
    #[test]
    fn incremental_redraws_match_a_full_redraw() {
        let (term, buf) = capture_term();
        let mut input = Input::new("Command").description("run what?");
        input.term = term;
        let width = input.term.size().1;
        input.input = "x".repeat(width as usize - 3);
        input.cursor = input.input.chars().count();

        input.draw().unwrap();
        for c in "yyyy".chars() {
            input.handle_key(c).unwrap();
            input.draw().unwrap();
        }
        input.handle_arrow_left().unwrap();
        input.draw().unwrap();
        input.handle_backspace().unwrap();
        input.draw().unwrap();
        // A no-op key: the frame doesn't change and nothing is written.
        let before = snapshot(&buf).len();
        input.draw().unwrap();
        assert_eq!(snapshot(&buf).len(), before);

        let (fresh_term, fresh_buf) = capture_term();
        let mut fresh = Input::new("Command").description("run what?");
        fresh.input = input.input.clone();
        fresh.cursor = input.cursor;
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

    /// A prompt that wraps at neither width is redrawn where it was, and
    /// what was printed above it stays.
    #[cfg(unix)]
    #[test]
    fn a_resize_keeps_what_is_above_the_prompt() {
        for change in [-1, 1] {
            let (term, buf) = capture_term();
            let mut input = Input::new("New value").description("Leave empty to skip");
            input.term = term;
            let width = input.term.size().1;
            input.draw().unwrap();

            input
                .frame
                .set_width((width as isize + change * 20) as usize);
            input.handle_key('x').unwrap();
            input.draw().unwrap();

            let mut resized = Parser::new(24, width, 0);
            replay(&mut resized, b"[1/2] TOKEN\nnotes\n");
            replay(&mut resized, &snapshot(&buf));
            let mut fresh = Parser::new(24, width, 0);
            replay(&mut fresh, b"[1/2] TOKEN\nnotes\n");
            let (term, buf) = capture_term();
            input.term = term;
            input.frame.forget();
            input.rows_below_caret = 0;
            input.draw().unwrap();
            replay(&mut fresh, &snapshot(&buf));

            let contents = resized.screen().contents();
            assert!(contents.contains("[1/2] TOKEN\nnotes\n"), "{contents}");
            assert_eq!(contents, fresh.screen().contents());
            assert_eq!(
                resized.screen().cursor_position(),
                fresh.screen().cursor_position()
            );
        }
    }

    /// How far a tab reaches isn't measured, so a line with one may have
    /// wrapped.
    #[cfg(unix)]
    #[test]
    fn a_resize_clears_the_screen_for_a_prompt_with_a_tab() {
        // The second one is a change of height only
        for change in [20, 0] {
            let (term, buf) = capture_term();
            let mut input = Input::new("New\tvalue");
            input.term = term;
            let width = input.term.size().1 as usize;
            input.draw().unwrap();
            let before = snapshot(&buf).len();

            input.frame.set_width(width + change);
            input
                .frame
                .reset_after_resize(&input.term, input.rows_below_caret)
                .unwrap();
            let reset = String::from_utf8_lossy(&snapshot(&buf)[before..]).to_string();
            assert!(reset.contains("\x1b[2J"), "{}", reset.escape_debug());
        }
    }

    /// The terminal keeps the cursor on its row of the prompt, also when it
    /// gets shorter and scrolls or drops rows to fit.
    #[cfg(unix)]
    #[test]
    fn a_shorter_terminal_keeps_the_prompt_in_place() {
        for (above, rows) in [(2, 6), (2, 3), (7, 6), (7, 4), (30, 8), (30, 3)] {
            let (term, buf) = capture_term();
            let mut input = Input::new("New value").description("Leave empty to skip");
            input.term = term;
            let width = input.term.size().1;
            input.draw().unwrap();
            let mut screen = Parser::new(10, width + 20, 0);
            for i in 0..above {
                replay(&mut screen, format!("above {i}\n").as_bytes());
            }
            let before = snapshot(&buf).len();
            replay(&mut screen, &snapshot(&buf));

            screen.resize(rows, width);
            input.frame.set_width(width as usize + 20);
            input.handle_key('x').unwrap();
            input.draw().unwrap();
            replay(&mut screen, &snapshot(&buf)[before..]);

            let contents = screen.screen().contents();
            for text in ["New value", "Leave empty to skip"] {
                assert!(
                    contents.matches(text).count() <= 1,
                    "{above} above, {rows} rows: {contents}"
                );
            }
            assert!(
                contents.contains("> x"),
                "{above} above, {rows} rows: {contents}"
            );
            if rows > 4 {
                let last = format!("above {}\nNew value\nLeave empty to skip\n> x", above - 1);
                assert!(
                    contents.contains(&last),
                    "{above} above, {rows} rows: {contents}"
                );
            }
        }
    }

    /// After a resize, a prompt that wrapped can't be found by a row count
    /// measured at the old width: `Input` doesn't walk back down from the
    /// caret, but clears the screen and draws the frame fresh.
    #[cfg(unix)]
    #[test]
    fn a_resize_redraws_from_a_clear_screen() {
        let (term, buf) = capture_term();
        let mut input = Input::new("Command").description("run what?");
        input.term = term;
        let width = input.term.size().1 as usize;
        input.input = "x".repeat(width + 10);
        input.cursor = 0;
        input.draw().unwrap();
        let before = snapshot(&buf).len();

        input.frame.set_width(width + 20);
        input.draw().unwrap();
        let redraw = String::from_utf8_lossy(&snapshot(&buf)[before..]).to_string();
        assert!(
            redraw.contains("\x1b[2J"),
            "no clear screen: {}",
            redraw.escape_debug()
        );
        // Nothing moves the cursor down (`ESC [ n B`) before the clear.
        let before_clear = &redraw[..redraw.find("\x1b[2J").unwrap()];
        let moved_down = before_clear.split("\x1b[").skip(1).any(|seq| {
            let digits = seq.chars().take_while(char::is_ascii_digit).count();
            digits > 0 && seq[digits..].starts_with('B')
        });
        assert!(
            !moved_down,
            "moved down by a stale row count: {}",
            redraw.escape_debug()
        );
        assert!(redraw.contains("Command"), "frame not redrawn");
    }

    fn editing(text: &str, cursor: usize) -> Input<'static> {
        let mut input = Input::new("t");
        input.input = text.to_string();
        input.cursor = cursor;
        input
    }

    #[test]
    fn ctrl_k_kills_to_end_and_ctrl_y_yanks_it_back() {
        let mut input = editing("hello world", 5);
        input.kill_to_end().unwrap();
        assert_eq!((input.input.as_str(), input.cursor), ("hello", 5));
        input.handle_home().unwrap();
        input.yank().unwrap();
        assert_eq!((input.input.as_str(), input.cursor), (" worldhello", 6));
    }

    #[test]
    fn ctrl_u_and_ctrl_w_fill_the_kill_buffer() {
        let mut input = editing("one two three", 7);
        input.handle_ctrl_w().unwrap();
        assert_eq!((input.input.as_str(), input.cursor), ("one  three", 4));
        assert_eq!(input.kill_buffer, "two");
        input.handle_ctrl_u().unwrap();
        assert_eq!((input.input.as_str(), input.cursor), (" three", 0));
        assert_eq!(input.kill_buffer, "one ");
    }

    /// The cursor counts chars; ctrl-w used to subtract the killed text's
    /// display width, which differs for wide chars.
    #[test]
    fn ctrl_w_keeps_the_cursor_in_chars_for_wide_text() {
        let mut input = editing("ab 日本語", 6);
        input.handle_ctrl_w().unwrap();
        assert_eq!((input.input.as_str(), input.cursor), ("ab ", 3));
    }

    #[test]
    fn alt_b_and_alt_f_move_by_words() {
        let input = editing("git commit --amend", 18);
        assert_eq!(input.word_start_before(18), 13);
        assert_eq!(input.word_start_before(13), 4);
        assert_eq!(input.word_start_before(4), 0);
        assert_eq!(input.word_end_after(0), 3);
        assert_eq!(input.word_end_after(3), 10);
        assert_eq!(input.word_end_after(10), 18);
    }

    #[test]
    fn alt_d_and_alt_backspace_kill_words() {
        let mut input = editing("foo bar baz", 4);
        input.kill_word_forward().unwrap();
        assert_eq!((input.input.as_str(), input.cursor), ("foo  baz", 4));
        let mut input = editing("foo bar baz", 7);
        input.kill_word_backward().unwrap();
        assert_eq!((input.input.as_str(), input.cursor), ("foo  baz", 4));
    }

    #[test]
    fn word_motions_in_a_password_do_not_reveal_word_boundaries() {
        let mut input = editing("hunter 2", 8);
        input.password = true;
        assert_eq!(input.word_start_before(8), 0);
        input.kill_word_backward().unwrap();
        assert_eq!(input.input, "");
    }

    #[test]
    fn ctrl_d_deletes_under_the_cursor() {
        let mut input = editing("abc", 1);
        input.delete_char().unwrap();
        assert_eq!((input.input.as_str(), input.cursor), ("ac", 1));
        let mut input = editing("abc", 3);
        input.delete_char().unwrap();
        assert_eq!(input.input, "abc");
    }

    #[test]
    fn ctrl_t_transposes() {
        let mut input = editing("abcd", 2);
        input.transpose_chars().unwrap();
        assert_eq!((input.input.as_str(), input.cursor), ("acbd", 3));
        // At the end of the line, the last two chars swap.
        let mut input = editing("abcd", 4);
        input.transpose_chars().unwrap();
        assert_eq!((input.input.as_str(), input.cursor), ("abdc", 4));
    }

    /// A combining accent moves with its letter rather than being swapped
    /// on its own.
    #[test]
    fn ctrl_t_keeps_combining_marks_with_their_letter() {
        let mut input = editing("a\u{301}b", 2);
        input.transpose_chars().unwrap();
        assert_eq!((input.input.as_str(), input.cursor), ("ba\u{301}", 3));
        let mut input = editing("xa\u{301}", 3);
        input.transpose_chars().unwrap();
        assert_eq!(input.input, "a\u{301}x");
    }

    /// An emoji joined with U+200D moves as one character.
    #[test]
    fn ctrl_t_keeps_joined_emoji_together() {
        let coder = "\u{1f469}\u{200d}\u{1f4bb}";
        let mut input = editing(&format!("{coder}x"), 3);
        input.transpose_chars().unwrap();
        assert_eq!(input.input, format!("x{coder}"));
        assert_eq!(input.cursor, 4);
        // ♀ from the Miscellaneous Symbols block joins too.
        let runner = "\u{1f3c3}\u{200d}\u{2640}\u{fe0f}";
        let mut input = editing(&format!("x{runner}"), 5);
        input.transpose_chars().unwrap();
        assert_eq!(input.input, format!("{runner}x"));
    }

    /// A joiner between letters doesn't make one character of them: the
    /// letter after it still transposes on its own.
    #[test]
    fn ctrl_t_does_not_join_letters_across_a_joiner() {
        let mut input = editing("xa\u{200d}b", 4);
        input.transpose_chars().unwrap();
        assert_eq!(input.input, "xba\u{200d}");
    }
}
