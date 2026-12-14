//! A late owner: a module that waits for "me" stays up and says "not set up yet" until the person has done the first act.
//!
//! Pattern: Decorator (`LocalOwner`) with a Null Object answer - never exits; asks its source at most once per window.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use fs_interfaces::owner::{LocalOwner, OwnerProblem};
use fs_types::PersonRef;

/// The stable code a module answers on a read or a write while there is no "me" yet.
pub const NOT_SET_UP_CODE: &str = "not-set-up-yet";

/// Pattern: Value Object - how long a failure of the source is remembered before the source is asked again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecheckAfter(Duration);

impl RecheckAfter {
    /// The default window, as data: a failure is remembered this long (seconds).
    const DEFAULT_SECONDS: u64 = 2;

    /// Remember a failure for `window`.
    #[must_use]
    pub const fn new(window: Duration) -> Self {
        Self(window)
    }
}

impl Default for RecheckAfter {
    /// Two seconds.
    fn default() -> Self {
        Self::new(Duration::from_secs(Self::DEFAULT_SECONDS))
    }
}

/// What a [`Pending`] knows: the found "me" (kept for the life of the process), the last failure with its time, and
/// whether somebody is asking the source right now.
#[derive(Debug, Default)]
struct Memory {
    found: Option<PersonRef>,
    last: Option<(Instant, OwnerProblem)>,
    asking: bool,
}

/// Pattern: Decorator (`LocalOwner`) - the source `inner`; only a success is kept, a failure only for a short window.
///
/// While there is no "me" it answers from the remembered problem of its source (`NoMe`) at once and asks the source
/// at most once per [`RecheckAfter`] window; the lock is never held across the (possibly slow) call of the source, so a
/// second caller gets the remembered problem and does not wait. When "me" exists, the first ask after the window
/// answers it, without a restart. A found "me" is kept for the life of the process (one store has one owner; a wiped
/// person folder changes "me" and needs a restart of the consumer). The module serves reads with [`NotSetUp`] and
/// refuses writes (fail closed).
#[derive(Debug)]
pub struct Pending<O: LocalOwner> {
    inner: O,
    recheck: RecheckAfter,
    memory: Mutex<Memory>,
}

impl<O: LocalOwner> Pending<O> {
    /// `inner`, asked at most once per usual window.
    #[must_use]
    pub fn new(inner: O) -> Self {
        Self {
            inner,
            recheck: RecheckAfter::default(),
            memory: Mutex::new(Memory::default()),
        }
    }

    /// The same source with another window.
    #[must_use]
    pub const fn recheck(mut self, recheck: RecheckAfter) -> Self {
        self.recheck = recheck;
        self
    }

    fn memory(&self) -> std::sync::MutexGuard<'_, Memory> {
        self.memory
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl<O: LocalOwner> LocalOwner for Pending<O> {
    fn owner(&self) -> Result<PersonRef, OwnerProblem> {
        {
            let mut memory = self.memory();
            if let Some(me) = &memory.found {
                return Ok(me.clone());
            }
            if memory.asking {
                return Err(memory.last.as_ref().map_or_else(
                    || OwnerProblem::Unreachable {
                        reason: "the person service is being asked right now".into(),
                    },
                    |(_, problem)| problem.clone(),
                ));
            }
            if let Some((at, problem)) = &memory.last
                && at.elapsed() < self.recheck.0
            {
                return Err(problem.clone());
            }
            memory.asking = true;
        }
        let answer = self.inner.owner();
        let mut memory = self.memory();
        memory.asking = false;
        match &answer {
            Ok(me) => {
                memory.found = Some(me.clone());
                memory.last = None;
            }
            Err(problem) => memory.last = Some((Instant::now(), problem.clone())),
        }
        answer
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
    use std::time::Duration;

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

    fn at_once() -> RecheckAfter {
        RecheckAfter::new(Duration::ZERO)
    }

    fn long() -> RecheckAfter {
        RecheckAfter::new(Duration::from_secs(3600))
    }

    /// While empty: `NoMe` from memory, the source is asked once per window.
    #[test]
    fn calls_inside_the_window_ask_the_source_once() {
        let s = source();
        let late = Pending::new(&s).recheck(long());
        for _ in 0..5 {
            assert!(matches!(late.owner(), Err(OwnerProblem::NoMe { .. })));
        }
        assert_eq!(s.asked.load(Ordering::SeqCst), 1, "asked once per window");
    }

    /// When the window has passed, the source is asked again.
    #[test]
    fn after_the_window_the_source_is_asked_again() {
        let s = source();
        let late = Pending::new(&s).recheck(at_once());
        for _ in 0..3 {
            assert!(late.owner().is_err());
        }
        assert_eq!(s.asked.load(Ordering::SeqCst), 3);
    }

    /// The default window is the data default (2 s), not zero.
    #[test]
    fn the_default_window_is_two_seconds() {
        assert_eq!(
            RecheckAfter::default(),
            RecheckAfter::new(Duration::from_secs(2))
        );
    }

    /// A slow source: the first caller is inside it; a second caller returns AT ONCE with the remembered problem.
    #[test]
    fn a_slow_source_never_makes_a_second_caller_wait() {
        use std::sync::mpsc;
        struct Slow {
            entered: Mutex<mpsc::Sender<()>>,
            release: Mutex<mpsc::Receiver<()>>,
        }
        impl LocalOwner for &Slow {
            fn owner(&self) -> Result<PersonRef, OwnerProblem> {
                self.entered.lock().unwrap().send(()).unwrap();
                let _ = self.release.lock().unwrap().recv();
                Err(OwnerProblem::NoMe {
                    hint: "slow".into(),
                })
            }
        }
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let slow = Slow {
            entered: Mutex::new(entered_tx),
            release: Mutex::new(release_rx),
        };
        let late = Pending::new(&slow).recheck(long());
        let (done_tx, done_rx) = mpsc::channel();
        std::thread::scope(|scope| {
            scope.spawn(|| late.owner());
            entered_rx.recv().unwrap();
            scope.spawn(|| done_tx.send(late.owner()).unwrap());
            let second = done_rx.recv_timeout(Duration::from_secs(2));
            release_tx.send(()).unwrap();
            let second = second.expect("the second caller waited for the slow source");
            assert!(second.is_err());
        });
        // After the slow call ended, its failure is remembered: no new call of the source inside the window.
        assert!(matches!(late.owner(), Err(OwnerProblem::NoMe { .. })));
    }

    /// The failure is never kept: "me" born later is found without a restart.
    #[test]
    fn a_me_born_later_is_found_without_a_restart() {
        let s = source();
        let late = Pending::new(&s).recheck(at_once());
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
