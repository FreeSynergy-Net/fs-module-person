//! A start never births "me", whatever self caller (`Start::self_caller`) the composition root hands in or none: the one birth is
//! `me.create` with a name (K2; before it, review LS-5b F1 had it for a linked root).
//!
//! Pattern: Scenario test; every kind of caller (own user, none, a stranger) births nothing.
#![cfg(unix)]

mod at_support;
mod common;

use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::Actor;
use fs_kernel_way::Caller;
use fs_objects::{ActivityFilter, Store, TursoStore};
use fs_person::{MeRepo, PersonStore};
use fs_person_service::build_over;
use fs_rpc::{FixedActor, Made, OsUserIsPerson, Start};
use tokio::task::LocalSet;

/// The "me" a start with `start` leaves in an empty store; what is told to a root is the same or nothing.
async fn born_by(start: Start) -> bool {
    let repo = Arc::new(PersonStore(TursoStore::open_in_memory().await.unwrap()));
    let service = build_over(repo.clone(), &start).await.unwrap();
    let stored = repo.me().await.unwrap().map(|a| a.person_ref());
    assert_eq!(service.me(), stored);
    stored.is_some()
}

/// The service binary on an empty folder never makes "me" (F1): the anchor is born by the real account flow (`me.create`), so
/// after a start and a stop the store holds no person and nothing was written.
#[test]
fn the_service_binary_never_births_me_on_an_empty_folder() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let (socket, data) = (dir.path().join("p.sock"), dir.path().join("data"));
    let mut child = Command::new(env!("CARGO_BIN_EXE_fs-person-service"))
        .args(["serve", "--socket"])
        .arg(&socket)
        .arg("--data")
        .arg(&data)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    LocalSet::new().block_on(&runtime, async {
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            match fs_rpc::connect::<form_source::Client>(&at_support::at(&socket)).await {
                Ok(c) => {
                    c.client.hello_request().send().promise.await.unwrap();
                    break;
                }
                Err(e) => assert!(Instant::now() < until, "service did not start: {e}"),
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        fs_rpc::stop_server(&at_support::at(&socket)).await.unwrap();
    });
    child.wait().unwrap();
    runtime.block_on(async {
        let store = TursoStore::open(data.join("objects.db")).await.unwrap();
        let writes = store.activities(&ActivityFilter::default()).await.unwrap();
        let me = PersonStore(store).me().await.unwrap();
        assert!(
            me.is_none(),
            "the service binary made a \"me\" at its start"
        );
        assert!(writes.is_empty(), "the start wrote: {writes:?}");
    });
}

/// The user's own caller under "the OS user is the person": nothing is born (only `me.create` births).
#[tokio::test(flavor = "local")]
async fn the_own_user_gets_no_me_at_start() {
    let own = Caller::made_up(fs_rpc::own_user_id().unwrap(), None);
    assert!(
        !born_by(Start::new(common::unused_data(), OsUserIsPerson).with_self_caller(own)).await
    );
}

/// Without a self caller, or with a stranger's, a start births nothing either: no start ever does.
#[tokio::test(flavor = "local")]
async fn no_caller_and_no_stranger_gets_me() {
    assert!(!born_by(Start::new(common::unused_data(), FixedActor(Actor::Person))).await);
    assert!(!born_by(Start::new(common::unused_data(), OsUserIsPerson)).await);
    let own = fs_rpc::own_user_id().unwrap();
    for id in [format!("{own}1"), "fs-person-service".to_owned()] {
        let stranger = Caller::made_up(id, None);
        assert!(
            !born_by(Start::new(common::unused_data(), OsUserIsPerson).with_self_caller(stranger))
                .await
        );
    }
}
