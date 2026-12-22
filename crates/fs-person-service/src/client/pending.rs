//! A late owner: a module that waits for "me" stays up and says "not set up yet" until the person has done the first act.
//!
//! Pattern: Decorator (`LocalOwner`) with a Null Object answer - never exits; asks its source at most once per window.

#![allow(
    deprecated,
    reason = "the deprecated types use each other and are still tested until 0.7.0"
)]

use std::sync::Mutex;
use std::time::{Duration, Instant};

use fs_kernel_interfaces::owner::{LocalOwner, OwnerProblem};
use fs_kernel_types::PersonRef;

/// The stable code a module answers on a read or a write while there is no "me" yet.
#[deprecated(
    since = "0.6.6",
    note = "use fs_kernel_service_shell::serve_late with installation_source; removed in 0.7.0"
)]
pub const NOT_SET_UP_CODE: &str = "not-set-up-yet";

/// Pattern: Value Object - how long a failure of the source is remembered before the source is asked again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[deprecated(
    since = "0.6.6",
    note = "use fs_kernel_service_shell::serve_late with installation_source; removed in 0.7.0"
)]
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
#[deprecated(
    since = "0.6.6",
    note = "use fs_kernel_service_shell::serve_late with installation_source; removed in 0.7.0"
)]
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
#[deprecated(
    since = "0.6.6",
    note = "use fs_kernel_service_shell::serve_late with installation_source; removed in 0.7.0"
)]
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
#[path = "pending_tests.rs"]
mod pending_tests;
