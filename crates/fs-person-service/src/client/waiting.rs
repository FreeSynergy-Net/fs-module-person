//! Waiting for the person "me": it is made by the person's first act (the form "This is you", `me.create`), never by the service, so a
//! missing one is "not yet" until the person has done that act.
//!
//! Pattern: Decorator (`LocalOwner`) - asks the inner source again until the window ends.

use std::time::{Duration, Instant};

use fs_kernel_interfaces::owner::{LocalOwner, OwnerProblem};
use fs_kernel_types::PersonRef;

/// Pattern: Value Object - how often a source is asked, and for how long at most.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetryWindow {
    every: Duration,
    within: Duration,
}

impl RetryWindow {
    /// Ask every `every`, give up after `within`.
    #[must_use]
    pub const fn new(every: Duration, within: Duration) -> Self {
        Self { every, within }
    }

    /// Ask `source` until it answers or the window has passed (at least once, and once more at the end).
    fn ask(self, source: &dyn LocalOwner) -> Result<PersonRef, OwnerProblem> {
        let end = Instant::now() + self.within;
        loop {
            match source.owner() {
                Ok(me) => return Ok(me),
                Err(why) if Instant::now() >= end => return Err(why),
                Err(_) => {
                    std::thread::sleep(
                        self.every
                            .min(end.saturating_duration_since(Instant::now())),
                    );
                }
            }
        }
    }
}

impl Default for RetryWindow {
    /// Every second, 30 seconds at most.
    fn default() -> Self {
        Self::new(Duration::from_secs(1), Duration::from_secs(30))
    }
}

/// Pattern: Decorator (`LocalOwner`) - the source `inner`, asked again until the window ends; then its LAST problem.
#[derive(Debug)]
pub struct Waiting<O: LocalOwner> {
    inner: O,
    window: RetryWindow,
}

impl<O: LocalOwner> Waiting<O> {
    /// `inner`, asked again within the usual window.
    #[must_use]
    pub fn new(inner: O) -> Self {
        Self {
            inner,
            window: RetryWindow::default(),
        }
    }

    /// The same source with another window.
    #[must_use]
    pub fn within(mut self, window: RetryWindow) -> Self {
        self.window = window;
        self
    }
}

impl<O: LocalOwner> LocalOwner for Waiting<O> {
    fn owner(&self) -> Result<PersonRef, OwnerProblem> {
        self.window.ask(&self.inner)
    }
}

/// The one sentence for the person (and for the host that shows the cause) when no "me" came.
#[must_use]
pub fn no_me_message(last: &OwnerProblem) -> String {
    format!(
        "person service has no \"me\" yet: \"me\" is made by your first act, not by the service: open the form \"This is you\" (start a program window, for example the people program) and confirm it ({last})"
    )
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use fs_kernel_types::{BasicValue, PersonArt, Reference};

    use super::*;

    /// Fails `fail` times (each time with its number), then answers.
    struct Late {
        asked: AtomicU32,
        fail: u32,
    }

    impl LocalOwner for &Late {
        fn owner(&self) -> Result<PersonRef, OwnerProblem> {
            let n = self.asked.fetch_add(1, Ordering::SeqCst);
            if n < self.fail {
                return Err(OwnerProblem::Unreachable {
                    reason: format!("try {n}"),
                });
            }
            Ok(PersonRef {
                id: Reference::parse("urn:uuid:01900000-0000-7000-8000-000000000000").unwrap(),
                art: PersonArt::Person,
                abzug: None,
            })
        }
    }

    fn late(fail: u32) -> Late {
        Late {
            asked: AtomicU32::new(0),
            fail,
        }
    }

    fn short(within: u64) -> RetryWindow {
        RetryWindow::new(Duration::from_millis(5), Duration::from_millis(within))
    }

    /// T10: answers at the first success.
    #[test]
    fn a_me_that_appears_after_some_tries_is_found() {
        let source = late(3);
        assert!(Waiting::new(&source).within(short(5000)).owner().is_ok());
        assert_eq!(source.asked.load(Ordering::SeqCst), 4, "asked 3 + 1 times");
    }

    /// T10: after the window the LAST problem, and it asked at least twice.
    #[test]
    fn a_me_that_never_comes_ends_with_the_last_problem() {
        let source = late(u32::MAX);
        let why = Waiting::new(&source).within(short(40)).owner().unwrap_err();
        let asked = source.asked.load(Ordering::SeqCst);
        assert!(asked >= 2, "{asked}");
        let text = no_me_message(&why);
        assert!(text.contains(&format!("try {}", asked - 1)), "{text}");
        assert!(text.contains("first act"), "{text}");
        assert!(text.contains("start a program window"), "{text}");
        assert!(
            !text.contains("creates the anchor at its first start"),
            "{text}"
        );
    }
}
