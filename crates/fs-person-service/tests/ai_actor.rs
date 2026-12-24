//! The AI section of the person module: the seed goes through the commands, the holder changes the settings, and the two kit rows
//! of the security line hold: an instance never changes its own settings, an AI seat never creates an instance.
//!
//! Pattern: Scenario test over the real store, the real core and the real door; the counter-proofs are the door (`human_only`) and
//! the second lock inside the commands (`holder_only`, kept by lax rules that let every caller through).
#![cfg(unix)]

mod at_support;
mod common;
#[macro_use]
mod crud_common;

use std::sync::Arc;

use common::{Repo, invoke, serve_service};
use fs_kernel_interfaces::decision::{Decide, Ruling};
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::{
    Allowed, Ask, Context, Denied, HiddenReason, RightsRules, Verdict,
};
use fs_person::{ActorKind, KindWrite, MeRepo, PersonRepo, PersonStore, ProfileRepo};
use fs_person_ai::shipped_seed;
use fs_person_service::{
    COMMAND_AI_CREATE, COMMAND_AI_RENAME, COMMAND_AI_SET_MODEL, COMMAND_AI_SET_ROLE,
    COMMAND_AI_SET_TRANSPORT, Owner, PersonCore, PersonService,
};
use fs_rpc::{AllBots, FixedPerson, OsUserIsPerson, Ports};
use tokio::task::LocalSet;

/// Pattern: Strategy (the wrong variant of `RightsRules`) - says yes to everything, so only the inner lock can refuse.
struct AllowAll;

impl<'a> Decide<Ask<'a>> for AllowAll {
    type Yes = Allowed;
    type No = Denied;

    fn decide(&self, _: &Ask<'a>) -> Verdict {
        Ruling::Yes(Allowed::new())
    }
}

impl RightsRules for AllowAll {
    fn hidden(&self, _: &Context, _: &str, _: &str) -> Option<HiddenReason> {
        None
    }
}

fn id_of(urn: &str) -> fs_objects::ObjectId {
    urn.strip_prefix("urn:uuid:").unwrap().parse().unwrap()
}

async fn make(source: &form_source::Client, name: &str, holder: &str) -> common::Answer {
    invoke(
        source,
        COMMAND_AI_CREATE,
        "",
        &[
            ("name", name),
            ("holder", holder),
            ("transport", "claude-code"),
            ("model", "anthropic/claude-opus-5"),
            ("role", "advisor"),
        ],
    )
    .await
}

/// The seed (our own instances) goes through the command with holder `me`, each becomes a `core.ai` record with settings; the holder
/// then changes one thing at a time, and a value that is not in the catalog, an AI holder and an unknown holder are refused.
#[tokio::test(flavor = "current_thread")]
async fn the_seed_and_the_holder_commands_work() {
    connected!(source, repo, {
        let rows = shipped_seed().unwrap();
        assert_eq!(rows.len(), 8);
        let mut advisor = String::new();
        for row in &rows {
            let a = invoke(
                source,
                COMMAND_AI_CREATE,
                "",
                &[
                    ("name", &row.name),
                    ("holder", &row.holder),
                    ("transport", &row.transport),
                    ("model", &row.model),
                    ("role", &row.role),
                ],
            )
            .await;
            assert!(!a.failed, "{}: {a:?}", row.name);
            if row.name == "advisor1" {
                advisor.clone_from(&a.record);
            }
        }
        let id = id_of(&advisor);
        let held = repo.ai().unwrap().of(id).await.unwrap().unwrap();
        assert_eq!(held.settings.model.as_str(), "anthropic/claude-opus-5");
        assert_eq!(
            held.settings.holder.account(),
            &repo.me().await.unwrap().unwrap().person_ref().id
        );
        assert_eq!(
            repo.get(id).await.unwrap().unwrap().kind(),
            Some(ActorKind::Ai)
        );
        // the list of people marks it as an AI by the kind its own card states (no account is described)
        let card = repo.get(id).await.unwrap().unwrap();
        assert_eq!(
            card.mark(&*repo).await.unwrap(),
            Some(fs_kernel_interfaces::forms::MarkKey::ai())
        );
        for (command, arg, value) in [
            (COMMAND_AI_SET_TRANSPORT, "transport", "anthropic-api"),
            (COMMAND_AI_SET_MODEL, "model", "anthropic/claude-haiku-5"),
            (COMMAND_AI_SET_ROLE, "role", "worker"),
            (COMMAND_AI_RENAME, "name", "advisor-one"),
        ] {
            let a = invoke(source, command, &advisor, &[(arg, value)]).await;
            assert!(!a.failed, "{command}: {a:?}");
        }
        let held = repo.ai().unwrap().of(id).await.unwrap().unwrap();
        assert_eq!(
            (
                held.settings.transport.as_str(),
                held.settings.model.as_str(),
                held.settings.role.as_str()
            ),
            ("anthropic-api", "anthropic/claude-haiku-5", "worker")
        );
        assert_eq!(
            repo.get(id).await.unwrap().unwrap().card.display_name(),
            "advisor-one"
        );
        // never free text, never a holder that is not a known human
        for (command, arg, value) in [
            (COMMAND_AI_SET_TRANSPORT, "transport", "carrier-pigeon"),
            (COMMAND_AI_SET_MODEL, "model", "gpt"),
            (COMMAND_AI_SET_ROLE, "role", "emperor"),
        ] {
            let a = invoke(source, command, &advisor, &[(arg, value)]).await;
            assert!(a.failed, "{command} took {value}: {a:?}");
        }
        for holder in [
            advisor.as_str(),
            "urn:uuid:01900000-0000-7000-8000-0000000000ff",
            "not a reference",
        ] {
            let a = make(source, "bad", holder).await;
            assert!(a.failed, "holder {holder}: {a:?}");
        }
        assert_eq!(
            repo.ai().unwrap().of(id).await.unwrap().unwrap().settings,
            held.settings
        );
    });
}

/// A bot (the door says `human_only`) changes nothing and creates nothing.
#[tokio::test(flavor = "current_thread")]
async fn a_bot_is_refused_at_the_door() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let repo: Repo = Arc::new(PersonStore(
        fs_objects::TursoStore::open_in_memory().await.unwrap(),
    ));
    repo.create_me().await.unwrap();
    LocalSet::new()
        .run_until(async {
            let owner = Owner::read(&*repo).await.unwrap();
            let service = PersonService::guarding(
                PersonCore::new(repo.clone(), owner.clone()),
                Ports::new(AllBots, owner),
                |_| {},
            );
            let (socket, _stop) = serve_service(dir.path(), service).await;
            let c = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let a = make(&c.client, "advisor1", "me").await;
            assert!(a.failed, "a bot created an instance: {a:?}");
            assert_eq!(repo.page(0, 10).await.unwrap().len(), 0);
        })
        .await;
}

/// Kit rows of the security line, with rules that let every caller through (only the inner lock can refuse): an AI seat creates
/// no instance, and an instance changes none of its own settings (nor those of another instance).
#[tokio::test(flavor = "current_thread")]
async fn an_instance_never_changes_itself_and_an_ai_seat_never_creates() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let repo: Repo = Arc::new(PersonStore(
        fs_objects::TursoStore::open_in_memory().await.unwrap(),
    ));
    repo.create_me().await.unwrap();
    repo.mark_me(ActorKind::Human).await.unwrap();
    // the holder makes the instance behind the door of the owner
    let (ai_urn, ai_ref) = LocalSet::new()
        .run_until(async {
            let (socket, _stop) = serve_service(dir.path(), common::open(repo.clone()).await).await;
            let c = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let a = make(&c.client, "advisor1", "me").await;
            assert!(!a.failed, "{a:?}");
            let ai_ref = fs_person_ai::HolderRef::parse(&a.record)
                .unwrap()
                .person()
                .clone();
            (a.record, ai_ref)
        })
        .await;
    let before = repo
        .ai()
        .unwrap()
        .of(id_of(&ai_urn))
        .await
        .unwrap()
        .unwrap();
    let dir2 = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let owner = Owner::read(&*repo).await.unwrap();
            let core = PersonCore::with_rules(repo.clone(), owner, Box::new(AllowAll));
            let service = PersonService::guarding(
                core,
                Ports::new(OsUserIsPerson, FixedPerson(ai_ref)),
                |_| {},
            );
            let (socket, _stop) = serve_service(dir2.path(), service).await;
            let c = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let own = invoke(
                &c.client,
                COMMAND_AI_SET_MODEL,
                &ai_urn,
                &[("model", "anthropic/claude-haiku-5")],
            )
            .await;
            assert!(own.failed, "an instance changed its own settings: {own:?}");
            let created = make(&c.client, "advisor2", "me").await;
            assert!(
                created.failed,
                "an AI seat created an instance: {created:?}"
            );
        })
        .await;
    assert_eq!(
        repo.ai()
            .unwrap()
            .of(id_of(&ai_urn))
            .await
            .unwrap()
            .unwrap(),
        before
    );
    assert_eq!(
        repo.page(0, 10).await.unwrap().len(),
        1,
        "a refused call wrote a card"
    );
}
