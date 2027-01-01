use std::io;
use std::io::Write;

use crate::theme::Theme;
use crate::{ctrlc, theme};
use console::{Key, Term};
use termcolor::{Buffer, WriteColor};

/// Navigation result from a wizard section
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Navigation {
    /// Go to the next section
    Next,
    /// Go to the previous enabled section. At a nonzero index with no
    /// enabled predecessor this cancels, as for Escape in a custom widget.
    Back,
    /// Jump to a specific section by index
    Jump(usize),
    /// Return to the hub (section 0) - for hub-and-spoke patterns
    Hub,
    /// Stay on the current section (re-render)
    Stay,
    /// Complete the wizard
    Done,
}

/// Type alias for the section run function
pub type SectionFn<'a, S> = Box<dyn Fn(&mut S, &Theme) -> io::Result<Navigation> + 'a>;

/// A section in a wizard flow
pub struct Section<'a, S> {
    /// The label shown in the breadcrumb
    pub label: String,
    /// The function to run when this section is active
    run: SectionFn<'a, S>,
    enabled: Box<dyn Fn(&S) -> bool + 'a>,
}

impl<'a, S> Section<'a, S> {
    /// Create a new section with a label and run function
    pub fn new<L, F>(label: L, run: F) -> Self
    where
        L: Into<String>,
        F: Fn(&mut S, &Theme) -> io::Result<Navigation> + 'a,
    {
        Self {
            label: label.into(),
            run: Box::new(run),
            enabled: Box::new(|_| true),
        }
    }
}

/// A multi-step wizard with clickable breadcrumb navigation
///
/// # Example
/// ```ignore
/// use demand::{Wizard, Section, Navigation, Input};
///
/// #[derive(Default)]
/// struct State {
///     name: String,
///     email: String,
/// }
///
/// let result = Wizard::new("Setup")
///     .section("Name", |state: &mut State, theme| {
///         let name = Input::new("Your name")
///             .theme(theme)
///             .run()?;
///         state.name = name;
///         Ok(Navigation::Next)
///     })
///     .section("Email", |state: &mut State, theme| {
///         let email = Input::new("Your email")
///             .theme(theme)
///             .run()?;
///         state.email = email;
///         Ok(Navigation::Next)
///     })
///     .section("Done", |_state, _theme| {
///         Ok(Navigation::Done)
///     })
///     .run(&mut State::default())?;
/// ```
pub struct Wizard<'a, S> {
    /// The title displayed above the breadcrumb
    title: String,
    /// The sections in the wizard
    sections: Vec<Section<'a, S>>,
    /// The current section index
    current: usize,
    /// The theme for styling
    theme: &'a Theme,
    /// Track which sections have been visited
    visited: Vec<bool>,
    /// Terminal handle
    term: Term,
}

impl<'a, S> Wizard<'a, S> {
    /// Create a new wizard with the given title
    pub fn new<T: Into<String>>(title: T) -> Self {
        Self {
            title: title.into(),
            sections: Vec::new(),
            current: 0,
            theme: &theme::DEFAULT,
            visited: Vec::new(),
            term: Term::stderr(),
        }
    }

    /// Add a section to the wizard
    pub fn section<L, F>(mut self, label: L, run: F) -> Self
    where
        L: Into<String>,
        F: Fn(&mut S, &Theme) -> io::Result<Navigation> + 'a,
    {
        self.sections.push(Section::new(label, run));
        self.visited.push(false);
        self
    }

    /// Add a step whose availability depends on earlier answers. Check
    /// the predicate again on every navigation, including Back and Escape.
    /// Section indices stay fixed even while a step is skipped.
    pub fn section_if<L, P, F>(mut self, label: L, enabled: P, run: F) -> Self
    where
        L: Into<String>,
        P: Fn(&S) -> bool + 'a,
        F: Fn(&mut S, &Theme) -> io::Result<Navigation> + 'a,
    {
        let mut section = Section::new(label, run);
        section.enabled = Box::new(enabled);
        self.sections.push(section);
        self.visited.push(false);
        self
    }

    fn next_from(&self, start: usize, state: &S) -> Option<usize> {
        (start..self.sections.len()).find(|&i| (self.sections[i].enabled)(state))
    }

    fn stay(&self, state: &S) -> Option<usize> {
        self.next_from(self.current, state)
            .or_else(|| self.previous(state))
    }

    fn previous(&self, state: &S) -> Option<usize> {
        (0..self.current)
            .rev()
            .find(|&i| (self.sections[i].enabled)(state))
    }

    /// Set the theme for the wizard
    pub fn theme(mut self, theme: &'a Theme) -> Self {
        self.theme = theme;
        self
    }

    /// Run the wizard with the given state
    ///
    /// Returns the final state when Navigation::Done is received.
    /// Returns an error with `io::ErrorKind::Interrupted` if the user cancels.
    pub fn run(mut self, state: &mut S) -> io::Result<()> {
        let Some(first) = self.next_from(0, state) else {
            return Ok(());
        };
        self.current = first;
        let ctrlc_handle = ctrlc::show_cursor_after_ctrlc(&self.term)?;
        let result = loop {
            self.visited[self.current] = true;
            let step = &self.sections[self.current];
            let next = match (step.run)(state, self.theme) {
                Ok(Navigation::Next) => self
                    .next_from(self.current + 1, state)
                    .or_else(|| self.stay(state)),
                Ok(Navigation::Back) => match self.previous(state) {
                    Some(index) => Some(index),
                    None if self.current == 0 => self.stay(state),
                    None => {
                        break Err(io::Error::new(io::ErrorKind::Interrupted, "user cancelled"));
                    }
                },
                Ok(Navigation::Jump(i)) => {
                    if self.sections.get(i).is_some_and(|s| (s.enabled)(state)) {
                        Some(i)
                    } else {
                        self.stay(state)
                    }
                }
                Ok(Navigation::Hub) => self.next_from(0, state),
                Ok(Navigation::Stay) => self.stay(state),
                Ok(Navigation::Done) => None,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {
                    let Some(previous) = self.previous(state) else {
                        break Err(e);
                    };
                    Some(previous)
                }
                Err(e) => break Err(e),
            };
            let Some(next) = next else {
                break Ok(());
            };
            self.current = next;
        };
        ctrlc_handle.close();
        self.term.show_cursor()?;
        result
    }

    /// Render the breadcrumb navigation bar as a string.
    ///
    /// This method is available for consumers who want to display the breadcrumb
    /// in custom UI layouts. Note that sections receive only `(&mut S, &Theme)`
    /// and don't have direct access to the Wizard instance.
    ///
    /// Returns the rendered breadcrumb as a string that can be printed.
    pub fn render_breadcrumb(&self) -> io::Result<String> {
        let mut out = Buffer::ansi();

        // Title
        out.set_color(&self.theme.title)?;
        writeln!(out, "{}", self.title)?;

        // Breadcrumb: [1:Section] > 2:Section > 3:Section
        for (i, section) in self.sections.iter().enumerate() {
            if i > 0 {
                out.set_color(&self.theme.description)?;
                write!(out, "{}", self.theme.breadcrumb_separator)?;
            }

            let is_current = i == self.current;
            let is_visited = self.visited[i];

            if is_current {
                out.set_color(&self.theme.breadcrumb_active)?;
                write!(out, "[{}:{}]", i + 1, section.label)?;
            } else if is_visited {
                out.set_color(&self.theme.breadcrumb_clickable)?;
                write!(out, "{}:{}", i + 1, section.label)?;
            } else {
                out.set_color(&self.theme.breadcrumb_future)?;
                write!(out, "{}:{}", i + 1, section.label)?;
            }
        }
        writeln!(out)?;

        // Separator line
        out.set_color(&self.theme.description)?;
        let width = self.term.size().1 as usize;
        let line_width = width.min(50);
        writeln!(out, "{}", "─".repeat(line_width))?;
        writeln!(out)?;

        out.reset()?;
        Ok(std::str::from_utf8(out.as_slice()).unwrap().to_string())
    }
}

/// Helper to check if a key is a navigation key and return the navigation action.
///
/// This utility function is provided for library consumers who want to implement
/// custom widgets that support wizard navigation shortcuts. It checks for:
/// - Number keys (1-9): Jump to that section
/// - Escape: Go back to the previous section (returns `None` if at first section)
///
/// # Example
/// ```ignore
/// use demand::{handle_navigation_key, Navigation};
/// use console::Key;
///
/// // In your custom widget's key handling loop:
/// if let Some(nav) = handle_navigation_key(key, current_section, total_sections) {
///     return Ok(nav);
/// }
/// // ... handle other keys
/// ```
pub fn handle_navigation_key(key: Key, current: usize, section_count: usize) -> Option<Navigation> {
    match key {
        Key::Escape => {
            if current > 0 {
                Some(Navigation::Back)
            } else {
                None // Let the widget handle cancel
            }
        }
        Key::Char(c) if c.is_ascii_digit() && c != '0' => {
            let idx = (c as usize) - ('1' as usize);
            if idx < section_count {
                Some(Navigation::Jump(idx))
            } else {
                None
            }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_navigation_enum() {
        assert_eq!(Navigation::Next, Navigation::Next);
        assert_eq!(Navigation::Back, Navigation::Back);
        assert_eq!(Navigation::Jump(0), Navigation::Jump(0));
        assert_ne!(Navigation::Jump(0), Navigation::Jump(1));
        assert_eq!(Navigation::Hub, Navigation::Hub);
        assert_eq!(Navigation::Stay, Navigation::Stay);
        assert_eq!(Navigation::Done, Navigation::Done);
    }

    #[test]
    fn test_handle_navigation_key() {
        // Test number keys
        assert_eq!(
            handle_navigation_key(Key::Char('1'), 2, 4),
            Some(Navigation::Jump(0))
        );
        assert_eq!(
            handle_navigation_key(Key::Char('3'), 0, 4),
            Some(Navigation::Jump(2))
        );
        assert_eq!(
            handle_navigation_key(Key::Char('5'), 0, 4),
            None // Index out of range
        );
        assert_eq!(
            handle_navigation_key(Key::Char('0'), 0, 4),
            None // 0 is not a valid navigation key
        );

        // Test escape
        assert_eq!(
            handle_navigation_key(Key::Escape, 2, 4),
            Some(Navigation::Back)
        );
        assert_eq!(
            handle_navigation_key(Key::Escape, 0, 4),
            None // Can't go back from first section
        );

        // Test other keys
        assert_eq!(handle_navigation_key(Key::Enter, 0, 4), None);
        assert_eq!(handle_navigation_key(Key::ArrowDown, 0, 4), None);
    }

    #[test]
    fn test_section_creation() {
        let section: Section<'_, i32> = Section::new("Test", |_state, _theme| Ok(Navigation::Next));
        assert_eq!(section.label, "Test");
    }

    #[test]
    fn disabled_steps_cannot_repeat() {
        for nav in [
            Navigation::Stay,
            Navigation::Jump(9),
            Navigation::Back,
            Navigation::Next,
        ] {
            let mut active = true;
            Wizard::new("Test")
                .section_if(
                    "Once",
                    |s| *s,
                    |s, _| {
                        assert!(*s);
                        *s = false;
                        Ok(nav.clone())
                    },
                )
                .run(&mut active)
                .unwrap();
            assert!(!active);
        }
    }

    #[test]
    fn next_on_last_step_waits_for_done() {
        let mut count = 0;
        Wizard::new("Test")
            .section("Final", |count, _| {
                *count += 1;
                Ok(if *count == 1 {
                    Navigation::Next
                } else {
                    Navigation::Done
                })
            })
            .run(&mut count)
            .unwrap();
        assert_eq!(count, 2);
    }

    #[test]
    fn back_from_first_visible_step_cancels() {
        let mut visits = 0;
        let result = Wizard::new("Test")
            .section_if("Hidden", |_| false, |_, _| unreachable!())
            .section("First", |visits, _| {
                *visits += 1;
                assert_eq!(*visits, 1);
                Ok(handle_navigation_key(Key::Escape, 1, 2).unwrap())
            })
            .run(&mut visits);
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::Interrupted);
    }

    #[test]
    fn back_and_escape_skip_inactive_steps() {
        let mut visits = vec![];
        Wizard::new("Test")
            .section_if("Inactive", |_| false, |_, _| unreachable!())
            .section("Source", |visits: &mut Vec<u8>, _| {
                visits.push(1);
                Ok(Navigation::Next)
            })
            .section_if(
                "Extra",
                |visits| visits.len() > 4,
                |visits, _| {
                    visits.push(2);
                    Ok(Navigation::Next)
                },
            )
            .section("Finish", |visits, _| {
                visits.push(3);
                match visits.len() {
                    2 => Ok(Navigation::Back),
                    4 => Err(io::ErrorKind::Interrupted.into()),
                    _ => Ok(Navigation::Done),
                }
            })
            .run(&mut visits)
            .unwrap();
        assert_eq!(visits, [1, 3, 1, 3, 1, 2, 3]);
    }

    #[test]
    fn test_wizard_builder() {
        let wizard: Wizard<'_, i32> = Wizard::new("Test Wizard")
            .section("Step 1", |_state, _theme| Ok(Navigation::Next))
            .section("Step 2", |_state, _theme| Ok(Navigation::Done));

        assert_eq!(wizard.sections.len(), 2);
        assert_eq!(wizard.sections[0].label, "Step 1");
        assert_eq!(wizard.sections[1].label, "Step 2");
    }
}
