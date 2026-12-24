//! A start never births "me" (`build_over`): the one birth is `me.create` WITH a name. Real stores (a file for the double start,
//! memory elsewhere), fixed steps.
//!
//! Pattern: Scenario test (given a folder, when the service starts, then "me" is still missing and nothing is written; when
//! `me.create` comes with a name, then "me" and its first profile are there once); counter-proofs: a refusing rule stops the
//! birth, a bot is refused `me.create`.
#![cfg(unix)]

mod at_support;
mod common;

use std::sync::Arc;

use common::{invoke, serve_service};
use fs_kernel_interfaces::decision::{Decide, Ruling};
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::{
    Allowed, Ask, Context, Denied, HiddenReason, RightsRules, Verdict,
};
use fs_objects::{ActivityFilter, Store, TursoStore};
use fs_person::{MeRepo, PersonStore};
use fs_person_service::{COMMAND_CREATE, Owner, PersonCore, PersonService, build_over};
use fs_rpc::{AllBots, Made as _, OsUserIsPerson, Ports, Start};
use tokio::task::LocalSet;

type Repo = Arc<PersonStore<TursoStore>>;

/// A start value of a test: the folder is not used by `build_over`.
fn start() -> Start {
    common::unused_start()
}

async fn memory() -> Repo {
    Arc::new(PersonStore(TursoStore::open_in_memory().await.unwrap()))
}

async fn writes(repo: &Repo) -> usize {
    repo.0
        .activities(&ActivityFilter::default())
        .await
        .unwrap()
        .len()
}

/// Strategy (a wrong variant of `RightsRules`): refuses everything.
struct DenyAll;

impl<'a> Decide<Ask<'a>> for DenyAll {
    type Yes = Allowed;
    type No = Denied;

    fn decide(&self, _: &Ask<'a>) -> Verdict {
        Ruling::No(Denied::fixed("no-way"))
    }
}

impl RightsRules for DenyAll {
    fn hidden(&self, _: &Context, _: &str, _: &str) -> Option<HiddenReason> {
        Some(HiddenReason::NoRight)
    }
}

/// An empty folder: the start leaves "me" missing, writes nothing, and the door still answers (no unnamed "me").
#[tokio::test(flavor = "local")]
async fn an_empty_folder_stays_without_me_at_start() {
    let repo = memory().await;
    assert!(repo.me().await.unwrap().is_none());
    let service = build_over(repo.clone(), &start()).await.unwrap();
    assert!(repo.me().await.unwrap().is_none(), "the start made a me");
    assert_eq!(service.me(), None, "no me is told to a root");
    assert_eq!(writes(&repo).await, 0, "the start wrote");
}

/// Two starts of the same file folder: still no "me", still no entry in the activity log.
#[tokio::test(flavor = "local")]
async fn two_starts_write_nothing() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let file = dir.path().join("objects.db");
    for _ in 0..2 {
        let repo: Repo = Arc::new(PersonStore(TursoStore::open(&file).await.unwrap()));
        build_over(repo.clone(), &start()).await.unwrap();
        assert!(repo.me().await.unwrap().is_none());
        assert_eq!(writes(&repo).await, 0);
    }
}

/// A folder that has a legacy "me" (born without a kind): a start leaves it exactly as it is (no mark, no entry); only `me.create`
/// marks it `core.human`, once.
#[tokio::test(flavor = "local")]
async fn an_existing_anchor_is_left_alone_by_the_start() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let repo = memory().await;
            let born = repo.create_me().await.unwrap();
            assert!(born.new);
            let service = build_over(repo.clone(), &start()).await.unwrap();
            assert_eq!(service.me(), Some(born.anchor.person_ref()));
            assert_eq!(repo.me().await.unwrap().unwrap().kind, None);
            assert_eq!(writes(&repo).await, 1, "only the legacy birth");
            let (socket, _stop) = serve_service(dir.path(), service).await;
            let connection = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let again = invoke(&connection.client, COMMAND_CREATE, "", &[]).await;
            assert!(!again.failed, "{again:?}");
            assert_eq!(again.text, "me-exists");
            assert_eq!(
                repo.me().await.unwrap().unwrap().kind,
                Some(fs_person::ActorKind::Human)
            );
            assert_eq!(writes(&repo).await, 2, "the birth and the one mark");
        })
        .await;
}

/// The one birth: `me.create` WITH a name on a started, empty service makes "me" and its first profile (`me-created`).
#[tokio::test(flavor = "local")]
async fn me_create_with_a_name_is_the_birth_after_the_start() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let repo = memory().await;
            let service = build_over(repo.clone(), &start()).await.unwrap();
            let (socket, _stop) = serve_service(dir.path(), service).await;
            let connection = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let made = invoke(&connection.client, COMMAND_CREATE, "", &[("name", "Ana")]).await;
            assert!(!made.failed, "{made:?}");
            assert_eq!(made.text, "me-created");
            let me = repo.me().await.unwrap().expect("me after me.create");
            assert_eq!(made.record, me.urn());
            let profiles = me.profiles(&*repo).await.unwrap();
            assert_eq!(profiles.len(), 1, "the first profile");
            assert_eq!(
                profiles[0]
                    .card
                    .name
                    .as_ref()
                    .and_then(|n| n.full.as_deref()),
                Some("Ana")
            );
            assert_eq!(writes(&repo).await, 2, "the birth and the first profile");
        })
        .await;
}

/// Counter-proof 1: the rules still guard the one birth; where they refuse `me.create`, nothing is written.
#[tokio::test(flavor = "local")]
async fn a_refusing_rule_stops_the_birth() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let repo = memory().await;
            let owner = Owner::read(&*repo).await.unwrap();
            let core = PersonCore::with_rules(repo.clone(), owner.clone(), Box::new(DenyAll));
            let service = PersonService::guarding(core, Ports::new(OsUserIsPerson, owner), |_| {});
            let (socket, _stop) = serve_service(dir.path(), service).await;
            let connection = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let denied = invoke(&connection.client, COMMAND_CREATE, "", &[("name", "Ana")]).await;
            assert!(denied.failed, "{denied:?}");
            assert!(repo.me().await.unwrap().is_none());
            assert_eq!(writes(&repo).await, 0);
        })
        .await;
}

/// Counter-proof 2: a stranger (a bot) is refused `me.create`, also with a name; nothing is born. The lock that refuses here is
/// the first one, the door of fs-rpc (a bot without a run).
#[tokio::test(flavor = "local")]
async fn a_stranger_is_refused_the_birth() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let repo = memory().await;
            let owner = Owner::read(&*repo).await.unwrap();
            let core = PersonCore::new(repo.clone(), owner.clone());
            let service = PersonService::guarding(core, Ports::new(AllBots, owner), |_| {});
            let (socket, _stop) = serve_service(dir.path(), service).await;
            let connection = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let denied = invoke(&connection.client, COMMAND_CREATE, "", &[("name", "Ana")]).await;
            assert!(denied.failed, "{denied:?}");
            assert!(repo.me().await.unwrap().is_none());
            assert_eq!(writes(&repo).await, 0);
        })
        .await;
}
