//! Person says level 1 and still serves `invokeIf` (compare-and-set for its `expect` commands), `introduce`, `watch` and an empty
//! `changes`: none is `unsupported`/`unimplemented`. `revert` is not tested here: no change log exists (card in CHECKLIST.md). Each test names what a wrong implementation would get wrong.
//!
//! Pattern: Scenario test (given the real service over a socket, when a level 2 method is called, then it answers as declared).
#![cfg(unix)]

mod at_support;
mod common;
#[macro_use]
mod crud_common;

use std::cell::RefCell;
use std::rc::Rc;

use crud_common::{create, rev_of};
use fs_kernel_interfaces::formsource_capnp::{change_sink, form_source};
use fs_person_service::{COMMAND_UPDATE, FORM_ROWS, LEVEL};

/// `(failed, problem type, status, has change, activity of the change)` of an `invokeIf` or `revert` answer.
type Outcome = (bool, String, u16, bool, (u64, u64));

fn outcome(
    a: &fs_kernel_interfaces::formsource_capnp::write_result::Reader<'_>,
    failed: bool,
    p: &fs_kernel_interfaces::common_capnp::problem::Reader<'_>,
) -> Outcome {
    let act = if a.has_change() {
        let u = a.get_change().unwrap().get_activity().unwrap();
        (u.get_hi(), u.get_lo())
    } else {
        (0, 0)
    };
    (
        failed,
        p.get_type().unwrap().to_string().unwrap(),
        p.get_status(),
        a.has_change(),
        act,
    )
}

async fn invoke_if(
    s: &form_source::Client,
    record: &str,
    expect: &str,
    step: &str,
    name: &str,
) -> Outcome {
    let mut r = s.invoke_if_request();
    {
        let mut p = r.get();
        p.set_command(COMMAND_UPDATE);
        p.set_record(record);
        p.set_expect(expect);
        let mut st = p.reborrow().init_step();
        st.set_run("l2-run");
        st.set_step(step);
        let mut args = p.init_args(1);
        let mut a = args.reborrow().get(0);
        a.set_path("name");
        a.set_text(name);
    }
    let answer = r.send().promise.await.unwrap();
    let a = answer.get().unwrap();
    outcome(
        &a.get_result().unwrap(),
        a.get_failed(),
        &a.get_problem().unwrap(),
    )
}

struct Heard(Rc<RefCell<u32>>);

#[allow(clippy::unused_async_trait_impl)] // the generated server trait is async
impl change_sink::Server for Heard {
    async fn changed(self: Rc<Self>, _p: change_sink::ChangedParams) -> Result<(), capnp::Error> {
        *self.0.borrow_mut() += 1;
        Ok(())
    }
}

#[tokio::test(flavor = "current_thread")]
async fn hello_says_level_1_like_the_catalog() {
    connected!(source, _repo, {
        let hello = source.hello_request().send().promise.await.unwrap();
        let level = hello.get().unwrap().get_level();
        assert_eq!(level, 1);
        assert_eq!(level, LEVEL);
    });
}

/// `introduce` is answered (a wrong one: unimplemented, a capnp exception).
#[tokio::test(flavor = "current_thread")]
async fn introduce_is_answered() {
    connected!(source, _repo, {
        let mut r = source.introduce_request();
        {
            let mut p = r.get();
            p.set_program("level2-test");
            p.set_instance("inst-1");
            p.set_device("dev-1");
        }
        r.send().promise.await.expect("introduce is unsupported");
    });
}

/// `invokeIf` (served at level 1 for the commands that declare `expect`) applies the write when `expect` is the stored revision and
/// moves it, never applies the same step twice, and refuses a stale `expect` as a conflict 409 with the record unchanged.
#[tokio::test(flavor = "current_thread")]
async fn invoke_if_applies_once_and_refuses_stale() {
    connected!(source, repo, {
        let made = create(source, &[("name", "Ada")]).await;
        let rev = rev_of(&repo, &made.record).await;
        let first = invoke_if(source, &made.record, &rev, "s-1", "Ada L.").await;
        assert!(!first.0, "{first:?}");
        let moved = rev_of(&repo, &made.record).await;
        assert_ne!(moved, rev, "the write did not move the revision");
        // the same step again (no change log, so no replay of the answer): never applied a second time
        let _again = invoke_if(source, &made.record, &rev, "s-1", "Ada L.").await;
        assert_eq!(rev_of(&repo, &made.record).await, moved, "applied twice");
        // a stale expect (the one before the write), another step
        let stale = invoke_if(source, &made.record, &rev, "s-2", "Ada M.").await;
        assert!(stale.0, "{stale:?}");
        assert_eq!((stale.1.as_str(), stale.2), ("form-source-conflict", 409));
        assert_eq!(
            rev_of(&repo, &made.record).await,
            moved,
            "a stale call wrote"
        );
    });
}

/// `changes` is served: it answers (an empty page today, card in CHECKLIST.md), and an unknown scope is refused like the suite says.
#[tokio::test(flavor = "current_thread")]
async fn changes_is_served() {
    connected!(source, _repo, {
        let mut r = source.changes_request();
        r.get().set_limit(100);
        let answer = r.send().promise.await.expect("changes is unsupported");
        assert_eq!(answer.get().unwrap().get_items().unwrap().len(), 0);
        let mut r = source.changes_request();
        r.get().set_scope("nowhere");
        r.get().set_limit(1);
        assert!(
            r.send().promise.await.is_err(),
            "an unknown scope is served"
        );
    });
}

/// `watch` is served: a write after the subscription reaches the receiver (the real feed), also one made by another call.
#[tokio::test(flavor = "current_thread")]
async fn watch_hears_a_write() {
    connected!(source, _repo, {
        let heard = Rc::new(RefCell::new(0));
        let mut r = source.watch_request();
        {
            let mut p = r.get();
            p.set_form(FORM_ROWS);
            p.set_sink(capnp_rpc::new_client(Heard(heard.clone())));
        }
        let _sub = r.send().promise.await.expect("watch is unsupported");
        let made = create(source, &[("name", "Grace")]).await;
        assert!(!made.failed, "{made:?}");
        for _ in 0..50 {
            if *heard.borrow() > 0 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        assert!(
            *heard.borrow() > 0,
            "the receiver heard nothing of the write"
        );
    });
}
