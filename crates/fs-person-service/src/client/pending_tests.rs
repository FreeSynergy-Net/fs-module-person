//! Tests of the deprecated late owner `Pending` (kept until 0.7.0).
//!
//! Pattern: Test Fixture - a scripted source that finds "me" late, to prove the window and the lock of `Pending`.

#![allow(deprecated, reason = "tests of the deprecated types, kept until 0.7.0")]

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

use fs_kernel_types::{BasicValue, PersonArt, Reference};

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
