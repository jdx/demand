use std::sync::{Arc, Mutex};

/// Control a running prompt from another thread.
///
/// Get one from [`Select::handle`](crate::Select::handle), [`Input::handle`](crate::Input::handle)
/// or [`Confirm::handle`](crate::Confirm::handle) before calling
/// `run`, and move a clone to whichever thread produces the updates. The
/// prompt redraws as soon as an update arrives. On Windows, updates are
/// shown on the next keypress instead.
///
/// Calls made after the prompt has finished are ignored.
///
/// # Example
/// ```no_run
/// use std::{thread, time::Duration};
/// use demand::{DemandOption, Select};
///
/// let mut select = Select::new("Coins inserted: 0")
///     .option(DemandOption::new("Complete payment"))
///     .option(DemandOption::new("Quit"));
/// let handle = select.handle();
/// thread::spawn(move || {
///     for coins in 1.. {
///         thread::sleep(Duration::from_secs(1));
///         handle.set_title(format!("Coins inserted: {coins}"));
///     }
/// });
/// let choice = select.run().expect("error running select");
/// ```
#[derive(Clone)]
pub struct PromptHandle {
    shared: Arc<Shared>,
}

impl PromptHandle {
    /// Stop this prompt with `ConnectionAborted`. Unlike Escape this also
    /// stops a wizard. On Windows this takes effect on the next key.
    pub fn cancel(&self) {
        self.shared
            .cancelled
            .store(true, std::sync::atomic::Ordering::Release);
        self.shared.wake();
    }

    pub(crate) fn check(&self) -> std::io::Result<()> {
        if self
            .shared
            .cancelled
            .load(std::sync::atomic::Ordering::Acquire)
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::ConnectionAborted,
                "prompt cancelled",
            ));
        }
        Ok(())
    }

    /// Replace the prompt's title.
    pub fn set_title(&self, title: impl Into<String>) {
        self.shared.pending.lock().unwrap().title = Some(title.into());
        self.shared.wake();
    }

    /// Replace the prompt's description.
    pub fn set_description(&self, description: impl Into<String>) {
        self.shared.pending.lock().unwrap().description = Some(description.into());
        self.shared.wake();
    }
}

/// What a prompt with a handle keeps, to pick up updates from.
pub(crate) struct Updates {
    shared: Arc<Shared>,
}

impl Updates {
    pub(crate) fn new() -> Self {
        Self {
            shared: Arc::new(Shared::new()),
        }
    }

    pub(crate) fn handle(&self) -> PromptHandle {
        PromptHandle {
            shared: Arc::clone(&self.shared),
        }
    }

    pub(crate) fn apply(&self, title: &mut String, description: &mut String) {
        let pending = self.take();
        if let Some(value) = pending.title {
            *title = value;
        }
        if let Some(value) = pending.description {
            *description = value;
        }
    }

    /// Take the updates made since the last call.
    pub(crate) fn take(&self) -> Pending {
        std::mem::take(&mut *self.shared.pending.lock().unwrap())
    }

    /// A socket that becomes readable when an update is made.
    #[cfg(unix)]
    pub(crate) fn waker(&self) -> Option<&std::os::unix::net::UnixStream> {
        self.shared.socket.as_ref().map(|(read, _)| read)
    }
}

#[derive(Default)]
pub(crate) struct Pending {
    pub(crate) title: Option<String>,
    pub(crate) description: Option<String>,
}

struct Shared {
    cancelled: std::sync::atomic::AtomicBool,
    pending: Mutex<Pending>,
    /// The (read, write) ends of the wake-up socket. Both live here, so a
    /// handle outliving the prompt never writes to a closed socket. `None`
    /// if the socket couldn't be created, and updates wait for a key.
    #[cfg(unix)]
    socket: Option<(
        std::os::unix::net::UnixStream,
        std::os::unix::net::UnixStream,
    )>,
}

impl Shared {
    fn new() -> Self {
        Self {
            pending: Mutex::default(),
            cancelled: Default::default(),
            #[cfg(unix)]
            socket: Self::socket().ok(),
        }
    }

    #[cfg(unix)]
    fn socket() -> std::io::Result<(
        std::os::unix::net::UnixStream,
        std::os::unix::net::UnixStream,
    )> {
        let (read, write) = std::os::unix::net::UnixStream::pair()?;
        read.set_nonblocking(true)?;
        // A full socket already holds a pending wake-up; writing must
        // never block the updating thread.
        write.set_nonblocking(true)?;
        Ok((read, write))
    }

    fn wake(&self) {
        #[cfg(unix)]
        if let Some((_, write)) = &self.socket {
            use std::io::Write;
            let _ = (&*write).write(&[0]);
        }
    }
}

/// Replace the choices of a running [`Select`](crate::Select). Cloning an
/// existing [`DemandOption`](crate::DemandOption) preserves its identity.
pub struct OptionsHandle<T> {
    pub(crate) prompt: PromptHandle,
    pub(crate) pending: Arc<Mutex<Option<Vec<crate::DemandOption<T>>>>>,
}

impl<T> Clone for OptionsHandle<T> {
    fn clone(&self) -> Self {
        Self {
            prompt: self.prompt.clone(),
            pending: self.pending.clone(),
        }
    }
}

impl<T> OptionsHandle<T> {
    /// Publish a new list. Only the latest pending list is kept.
    pub fn set_options(&self, options: Vec<crate::DemandOption<T>>) {
        let old = self.pending.lock().unwrap().replace(options);
        drop(old);
        self.prompt.shared.wake();
    }
}
