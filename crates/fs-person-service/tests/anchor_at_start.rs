//! The anchor is born at the first start (`build_over`, `PersonCore::ensure_me`): once, by the rules, as the
//! anchor itself. Real stores (a file for the double start, memory elsewhere), fixed steps.
//!
//! Pattern: Scenario test (given a folder, when the service starts, then "me" is there once); counter-proofs: a refusing rule
//! stops the birth, a bot is still refused `me.create` after the autostart.
#![cfg(unix)]

mod common;

use std::sync::Arc;

use common::{invoke, serve_service};
use fs_kernel_interfaces::decision::{Decide, Ruling};
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::{
    Actor, Allowed, Ask, Context, Denied, HiddenReason, RightsRules, Verdict,
};
use fs_kernel_interfaces::object::Keyed as _;
use fs_objects::{ActivityFilter, Store, TursoStore};
use fs_person::{MeRepo, PersonStore};
use fs_person_service::{COMMAND_CREATE, Owner, PersonCore, PersonService, build_over};
use fs_rpc::{AllBots, Ports, Start};
use fs_types::Utc;
use tokio::task::LocalSet;

type Repo = Arc<PersonStore<TursoStore>>;

/// A start value of a test: the folder is not used by `build_over`.
fn start() -> Start {
    common::started("unused")
}

fn at() -> Utc {
    Utc::from_millis(0)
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

/// An empty folder: the start makes "me", with exactly one write.
#[tokio::test(flavor = "local")]
async fn an_empty_folder_gets_its_anchor_at_start() {
    let repo = memory().await;
    assert!(repo.me().await.unwrap().is_none());
    build_over(repo.clone(), &start()).await.unwrap();
    let me = repo.me().await.unwrap().expect("me after the start");
    assert_eq!(me.person_ref().art, fs_types::PersonArt::Person);
    assert_eq!(writes(&repo).await, 1);
}

/// The second start (same folder, new process in effect): the same person, no second write.
#[tokio::test(flavor = "local")]
async fn the_second_start_finds_the_same_person_and_writes_nothing() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let file = dir.path().join("objects.db");
    let first = {
        let repo: Repo = Arc::new(PersonStore(TursoStore::open(&file).await.unwrap()));
        build_over(repo.clone(), &start()).await.unwrap();
        assert_eq!(writes(&repo).await, 1);
        repo.me().await.unwrap().unwrap().urn()
    };
    let repo: Repo = Arc::new(PersonStore(TursoStore::open(&file).await.unwrap()));
    build_over(repo.clone(), &start()).await.unwrap();
    assert_eq!(repo.me().await.unwrap().unwrap().urn(), first);
    assert_eq!(writes(&repo).await, 1, "no second birth, no second entry");
}

/// A folder that has "me" (a legacy one: born without a kind): the start says `me-exists` and marks it `core.human` once (one more
/// entry), a second start writes nothing.
#[tokio::test(flavor = "local")]
async fn an_existing_anchor_is_left_alone() {
    let repo = memory().await;
    let born = repo.create_me().await.unwrap();
    assert!(born.new);
    let owner = Owner::read(&*repo).await.unwrap();
    let said = PersonCore::new(repo.clone(), owner)
        .ensure_me(&common::me(), Actor::Person, at())
        .await
        .unwrap();
    assert_eq!(
        (said.text.as_str(), said.record),
        ("me-exists", born.anchor.urn())
    );
    assert_eq!(repo.me().await.unwrap().unwrap().urn(), born.anchor.urn());
    assert_eq!(born.anchor.kind, None, "the legacy anchor says nothing");
    assert_eq!(
        repo.me().await.unwrap().unwrap().kind,
        Some(fs_person::ActorKind::Human)
    );
    assert_eq!(writes(&repo).await, 2, "the birth and the one mark");
    let owner = Owner::read(&*repo).await.unwrap();
    PersonCore::new(repo.clone(), owner)
        .ensure_me(&common::me(), Actor::Person, at())
        .await
        .unwrap();
    assert_eq!(writes(&repo).await, 2, "the mark is made once");
}

/// `me.create` stays and says `me-exists` after the autostart (over a real socket).
#[tokio::test(flavor = "local")]
async fn me_create_after_the_start_is_me_exists() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let repo = memory().await;
            let service = build_over(repo.clone(), &start()).await.unwrap();
            let (socket, _stop) = serve_service(dir.path(), service).await;
            let connection = fs_rpc::connect::<form_source::Client>(&socket)
                .await
                .unwrap();
            let again = invoke(&connection.client, COMMAND_CREATE, "", &[]).await;
            assert!(!again.failed, "{again:?}");
            assert_eq!(again.text, "me-exists");
            assert_eq!(again.record, repo.me().await.unwrap().unwrap().urn());
            assert_eq!(writes(&repo).await, 1);
        })
        .await;
}

/// Counter-proof 1: the birth asks the rules; where they refuse, nothing is written (no way round the rights).
#[tokio::test(flavor = "local")]
async fn a_refusing_rule_stops_the_birth() {
    let repo = memory().await;
    let owner = Owner::read(&*repo).await.unwrap();
    let core = PersonCore::with_rules(repo.clone(), owner, Box::new(DenyAll));
    let refused = core
        .ensure_me(&common::me(), Actor::Person, at())
        .await
        .unwrap_err();
    assert_eq!(
        (refused.kind().key(), refused.status().code()),
        ("form-source-forbidden", 403)
    );
    assert!(repo.me().await.unwrap().is_none());
    assert_eq!(writes(&repo).await, 0);
}

/// The birth carries the actor it is given to the rules: the rules of the module refuse the service as a bot.
#[tokio::test(flavor = "local")]
async fn the_birth_as_a_bot_is_refused() {
    let repo = memory().await;
    let owner = Owner::read(&*repo).await.unwrap();
    let core = PersonCore::new(repo.clone(), owner);
    let refused = core
        .ensure_me(&common::me(), Actor::Bot, at())
        .await
        .unwrap_err();
    assert_eq!(refused.status().code(), 403);
    assert_eq!(writes(&repo).await, 0);
}

/// Counter-proof 2: after the autostart a stranger (a bot) is still refused `me.create`; the anchor stays as it was. The lock
/// that refuses here is the first one, the door of fs-rpc (a bot without a run).
#[tokio::test(flavor = "local")]
async fn a_stranger_stays_refused_after_the_start() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let repo = memory().await;
            let owner = Owner::read(&*repo).await.unwrap();
            let core = PersonCore::new(repo.clone(), owner.clone());
            core.ensure_me(&common::me(), Actor::Person, at())
                .await
                .unwrap();
            let service = PersonService::guarding(core, Ports::new(AllBots, owner), |_| {});
            let (socket, _stop) = serve_service(dir.path(), service).await;
            let connection = fs_rpc::connect::<form_source::Client>(&socket)
                .await
                .unwrap();
            let denied = invoke(&connection.client, COMMAND_CREATE, "", &[]).await;
            assert!(denied.failed, "{denied:?}");
            assert_eq!(writes(&repo).await, 1);
        })
        .await;
}
