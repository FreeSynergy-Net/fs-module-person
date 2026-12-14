//! A late owner: a module that waits for "me" stays up and says "not set up yet" until the person has done the first act.
//!
//! Pattern: Decorator (`LocalOwner`) with a Null Object answer - asks the inner source on EVERY call, never blocks, never exits.

use std::sync::Mutex;

use fs_interfaces::owner::{LocalOwner, OwnerProblem};
use fs_types::PersonRef;

/// The stable code a module answers on a read or a write while there is no "me" yet.
pub const NOT_SET_UP_CODE: &str = "not-set-up-yet";

/// Pattern: Decorator (`LocalOwner`) - the source `inner`, asked again at every call; only a success is kept.
///
/// While there is no "me" it answers the problem of its inner source (`NoMe`), at once: it never sleeps and never
/// gives up. The module serves reads with [`NotSetUp`] and refuses writes (fail closed); when "me" exists, the very
/// next call answers it, without a restart.
#[derive(Debug)]
pub struct Pending<O: LocalOwner> {
    inner: O,
    found: Mutex<Option<PersonRef>>,
}

impl<O: LocalOwner> Pending<O> {
    /// `inner`, asked at every call.
    #[must_use]
    pub const fn new(inner: O) -> Self {
        Self {
            inner,
            found: Mutex::new(None),
        }
    }
}

impl<O: LocalOwner> LocalOwner for Pending<O> {
    fn owner(&self) -> Result<PersonRef, OwnerProblem> {
        let mut found = self
            .found
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(me) = found.as_ref() {
            return Ok(me.clone());
        }
        let me = self.inner.owner()?;
        *found = Some(me.clone());
        Ok(me)
    }
}

/// Pattern: Value Object - the answer of a module that is not set up yet: a stable code and the sentence for the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotSetUp {
    problem: OwnerProblem,
}

impl NotSetUp {
    /// The answer for `problem` when it means "no me yet" (`NoMe`); any other problem is not "not set up yet" (`None`):
    /// a missing or broken person service is a failure, and stays one.
    #[must_use]
    pub fn of(problem: &OwnerProblem) -> Option<Self> {
        matches!(problem, OwnerProblem::NoMe { .. }).then(|| Self {
            problem: problem.clone(),
        })
    }

    /// The stable code (`not-set-up-yet`).
    #[must_use]
    pub const fn code(&self) -> &'static str {
        NOT_SET_UP_CODE
    }

    /// The sentence for the person: what to do (open the form "This is you").
    #[must_use]
    pub fn message(&self) -> String {
        super::no_me_message(&self.problem)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::time::{Duration, Instant};

    use fs_types::{BasicValue, PersonArt, Reference};

    use super::*;

    const ME: &str = "urn:uuid:01900000-0000-7000-8000-000000000000";

    /// No "me" until `born` is set; counts the questions.
    struct Source {
        born: AtomicBool,
        asked: AtomicU32,
    }

    impl LocalOwner for &Source {
        fn owner(&self) -> Result<PersonRef, OwnerProblem> {
            self.asked.fetch_add(1, Ordering::SeqCst);
            if !self.born.load(Ordering::SeqCst) {
                return Err(OwnerProblem::NoMe {
                    hint: "open the form".into(),
                });
            }
            Ok(PersonRef {
                id: Reference::parse(ME).unwrap(),
                art: PersonArt::Person,
                abzug: None,
            })
        }
    }

    fn source() -> Source {
        Source {
            born: AtomicBool::new(false),
            asked: AtomicU32::new(0),
        }
    }

    /// While empty: `NoMe`, at once, asked again every call.
    #[test]
    fn while_there_is_no_me_it_answers_no_me_every_time_and_never_blocks() {
        let s = source();
        let late = Pending::new(&s);
        let start = Instant::now();
        for _ in 0..5 {
            assert!(matches!(late.owner(), Err(OwnerProblem::NoMe { .. })));
        }
        assert!(start.elapsed() < Duration::from_millis(500), "it blocked");
        assert_eq!(s.asked.load(Ordering::SeqCst), 5, "asked at every call");
    }

    /// The failure is never kept: "me" born later is found without a restart.
    #[test]
    fn a_me_born_later_is_found_without_a_restart() {
        let s = source();
        let late = Pending::new(&s);
        assert!(late.owner().is_err());
        s.born.store(true, Ordering::SeqCst);
        let me = late.owner().expect("the first failure was cached");
        assert_eq!(me.id, Reference::parse(ME).unwrap(), "not the born me");
    }

    /// A success is kept: the inner source is not asked again.
    #[test]
    fn a_found_me_is_kept() {
        let s = source();
        s.born.store(true, Ordering::SeqCst);
        let late = Pending::new(&s);
        assert!(late.owner().is_ok());
        assert!(late.owner().is_ok());
        assert_eq!(s.asked.load(Ordering::SeqCst), 1);
    }

    /// Only "no me yet" is "not set up yet"; the code is stable and the sentence names the form.
    #[test]
    fn only_no_me_is_not_set_up_yet() {
        let no_me = OwnerProblem::NoMe { hint: "x".into() };
        let answer = NotSetUp::of(&no_me).unwrap();
        assert_eq!(answer.code(), "not-set-up-yet");
        assert!(answer.message().contains("This is you"));
        let broken = OwnerProblem::Unreachable { reason: "x".into() };
        assert_eq!(NotSetUp::of(&broken), None);
    }
}
