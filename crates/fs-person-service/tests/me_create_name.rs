//! `me.create` with its one optional argument `name`: the birth also makes the first profile of "me", once. Each test names what a
//! wrong implementation would get wrong.
//!
//! Pattern: Scenario test over the real store, the real core and the real door.
#![cfg(unix)]

mod at_support;
mod common;

use common::{invoke, serve};
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_person::MeRepo;
use fs_person_service::COMMAND_CREATE;
use tokio::task::LocalSet;

async fn names(repo: &common::Repo) -> Vec<String> {
    let me = repo.me().await.unwrap().expect("me is born");
    me.profiles(&**repo)
        .await
        .unwrap()
        .into_iter()
        .filter_map(|p| p.card.name.and_then(|n| n.full))
        .collect()
}

/// A name makes the first profile of "me"; a second call (with another name) writes nothing more: no second profile.
#[tokio::test(flavor = "local")]
async fn the_name_makes_the_first_profile_once() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let (socket, repo, _stop) = serve(dir.path()).await;
            let connection = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let c: &form_source::Client = &connection.client;
            let made = invoke(c, COMMAND_CREATE, "", &[("name", "Ana")]).await;
            assert!(!made.failed, "{made:?}");
            assert_eq!(made.text, "me-created");
            assert_eq!(names(&repo).await, ["Ana"]);
            let again = invoke(c, COMMAND_CREATE, "", &[("name", "Bo")]).await;
            assert!(!again.failed, "{again:?}");
            assert_eq!(again.text, "me-exists");
            assert_eq!(names(&repo).await, ["Ana"]);
        })
        .await;
}

/// An empty name or any other argument is refused before anything is written.
#[tokio::test(flavor = "local")]
async fn without_a_name_no_profile_and_other_arguments_are_refused() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let (socket, repo, _stop) = serve(dir.path()).await;
            let connection = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let c: &form_source::Client = &connection.client;
            for pairs in [&[("name", "  ")][..], &[("actor", "x")][..]] {
                let refused = invoke(c, COMMAND_CREATE, "", pairs).await;
                assert!(refused.failed, "{pairs:?}");
                assert!(repo.me().await.unwrap().is_none(), "nothing was written");
            }
        })
        .await;
}

/// The declaration says `name` is required: a bare call where "me" does not exist is refused `name-required` (400) and writes nothing.
#[tokio::test(flavor = "local")]
async fn a_bare_birth_is_refused_with_name_required_and_writes_nothing() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let (socket, repo, _stop) = serve(dir.path()).await;
            let connection = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let c: &form_source::Client = &connection.client;
            let bare = invoke(c, COMMAND_CREATE, "", &[]).await;
            assert!(bare.failed, "{bare:?}");
            assert!(format!("{bare:?}").contains("name-required"), "{bare:?}");
            assert!(repo.me().await.unwrap().is_none(), "nothing was written");
        })
        .await;
}

/// A bare call where "me" exists stays idempotent: `me-exists`, no refusal, no second profile.
#[tokio::test(flavor = "local")]
async fn a_bare_call_on_an_existing_me_stays_me_exists() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let (socket, repo, _stop) = serve(dir.path()).await;
            let connection = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let c: &form_source::Client = &connection.client;
            assert!(
                !invoke(c, COMMAND_CREATE, "", &[("name", "Ana")])
                    .await
                    .failed
            );
            let bare = invoke(c, COMMAND_CREATE, "", &[]).await;
            assert!(!bare.failed, "{bare:?}");
            assert_eq!(bare.text, "me-exists");
            assert_eq!(names(&repo).await, ["Ana"]);
        })
        .await;
}
