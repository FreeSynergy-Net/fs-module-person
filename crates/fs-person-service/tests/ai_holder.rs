//! The holder lock of the AI section: only the holder changes an AI actor, only the caller is the holder of a new one, a foreign AI
//! account and the self check are refused each on their own.
//!
//! Pattern: Scenario test over the real store, the real core and the real door, with rules that let every caller through (so only
//! the inner locks `holder_only` and the holder compare can refuse); each row has its counter-proof (the holder is let through).
#![cfg(unix)]

mod at_support;
mod common;
#[macro_use]
mod crud_common;

use std::sync::Arc;

use common::{Answer, Repo, invoke, serve_service};
use fs_kernel_interfaces::decision::{Decide, Ruling};
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::{
    Allowed, Ask, Context, Denied, HiddenReason, RightsRules, Verdict,
};
use fs_objects::By;
use fs_person::{
    ActorKind, KindWrite, MeRepo, NewProfile, PersonRepo, PersonStore, ProfileRepo, ProfileWrite,
};
use fs_person_ai::{AiCatalogs, AiSettings, HolderRef};
use fs_person_service::{
    COMMAND_AI_CREATE, COMMAND_AI_RENAME, COMMAND_AI_SET_MODEL, COMMAND_AI_SET_ROLE,
    COMMAND_AI_SET_TRANSPORT, Owner, PersonCore, PersonService,
};
use fs_rpc::{FixedPerson, OsUserIsPerson, Ports};
use tokio::task::LocalSet;

/// Pattern: Strategy (the wrong variant of `RightsRules`) - says yes to everything, so only the inner locks can refuse.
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

/// The five change values, one per command.
const CHANGES: [(&str, &str, &str); 4] = [
    (COMMAND_AI_RENAME, "name", "renamed"),
    (COMMAND_AI_SET_TRANSPORT, "transport", "local"),
    (COMMAND_AI_SET_MODEL, "model", "anthropic/claude-haiku-5"),
    (COMMAND_AI_SET_ROLE, "role", "reviewer"),
];

/// A person as the caller: its profile describes a made-up account of the given kind, as the store knows kinds of accounts.
async fn account_of(
    repo: &Repo,
    name: &str,
    kind: ActorKind,
) -> (String, fs_kernel_types::PersonRef) {
    let me = repo.me().await.unwrap().unwrap();
    let by = By::new(me.urn(), me.person_ref());
    let account = format!("urn:uuid:{}", fs_objects::ObjectId::new());
    let mut new = NewProfile::named(name);
    new.describes = Some(account.clone());
    let card = repo.create_profile(&by, new).await.unwrap();
    let kinds = repo.kinds().unwrap();
    kinds
        .mark_profile(&by, card.id, card.rev, kind, "test")
        .await
        .unwrap();
    let person = HolderRef::parse(&account).unwrap().person().clone();
    (account, person)
}

/// What a call as `caller` (the owner when `None`) says.
async fn call<F, Fut, T>(repo: &Repo, caller: Option<fs_kernel_types::PersonRef>, run: F) -> T
where
    F: FnOnce(form_source::Client) -> Fut,
    Fut: std::future::Future<Output = T>,
{
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let owner = Owner::read(&**repo).await.unwrap();
            let core = PersonCore::with_rules(repo.clone(), owner, Box::new(AllowAll));
            let ports = match caller {
                Some(p) => Ports::new(OsUserIsPerson, FixedPerson(p)),
                None => Ports::new(OsUserIsPerson, Owner::read(&**repo).await.unwrap()),
            };
            let (socket, _stop) =
                serve_service(dir.path(), PersonService::guarding(core, ports, |_| {})).await;
            let c = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            run(c.client).await
        })
        .await
}

async fn create(c: &form_source::Client, name: &str, holder: &str) -> Answer {
    invoke(
        c,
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

async fn born_repo() -> Repo {
    let repo: Repo = Arc::new(PersonStore(
        fs_objects::TursoStore::open_in_memory().await.unwrap(),
    ));
    repo.create_me().await.unwrap();
    repo.mark_me(ActorKind::Human).await.unwrap();
    repo
}

/// An instance of the owner (made through the door), and its urn.
async fn instance_of_me(repo: &Repo) -> String {
    call(repo, None, |c| async move {
        let a = create(&c, "advisor1", "me").await;
        assert!(!a.failed, "{a:?}");
        a.record
    })
    .await
}

/// Every change command as the caller: all refused (or, for the holder, all let through).
async fn changes(c: &form_source::Client, urn: &str, refused: bool) {
    for (command, arg, value) in CHANGES {
        let a = invoke(c, command, urn, &[(arg, value)]).await;
        assert_eq!(a.failed, refused, "{command}: {a:?}");
        if refused {
            assert!(a.kind == "form-source-forbidden", "{command}: {a:?}");
        }
    }
}

/// T3: a human that is not the holder changes nothing, and creates no actor for another holder; the holder does both.
#[tokio::test(flavor = "current_thread")]
async fn only_the_holder_changes_and_only_the_caller_is_the_holder_of_a_new_actor() {
    let repo = born_repo().await;
    let urn = instance_of_me(&repo).await;
    let (other, other_ref) = account_of(&repo, "other", ActorKind::Human).await;
    let me_urn = repo.me().await.unwrap().unwrap().urn();
    let id = urn.strip_prefix("urn:uuid:").unwrap().parse().unwrap();
    let before = repo.ai().unwrap().of(id).await.unwrap().unwrap();
    let held = urn.clone();
    call(&repo, Some(other_ref), |c| async move {
        changes(&c, &held, true).await;
        let a = create(&c, "stolen", "me").await;
        assert!(a.failed, "another human made an actor for me: {a:?}");
        let a = create(&c, "stolen", &me_urn).await;
        assert!(a.failed, "another human made an actor for me: {a:?}");
        // counter-proof: the same human is the holder of an actor of its own
        let own = create(&c, "mine", &other).await;
        assert!(!own.failed, "{own:?}");
    })
    .await;
    assert_eq!(repo.ai().unwrap().of(id).await.unwrap().unwrap(), before);
    assert_eq!(
        repo.page(0, 10).await.unwrap().len(),
        3,
        "me, advisor1, mine"
    );
    // counter-proof: the holder changes every value
    call(
        &repo,
        None,
        |c| async move { changes(&c, &urn, false).await },
    )
    .await;
}

/// T1: an AI account that is no instance of this module (its profile says `core.ai`, it has no settings) creates nothing and
/// changes nothing, not even an actor that names it as holder (written behind the door: the door itself never lets an AI be holder).
#[tokio::test(flavor = "current_thread")]
async fn a_foreign_ai_account_is_refused_on_create_and_on_every_change() {
    let repo = born_repo().await;
    let (foreign, foreign_ref) = account_of(&repo, "foreign", ActorKind::Ai).await;
    // an actor whose holder is the foreign AI: only the second lock (the account says core.ai) can still refuse its holder
    let me = repo.me().await.unwrap().unwrap();
    let by = By::new(me.urn(), me.person_ref());
    let card = repo
        .create_profile(&by, NewProfile::named("seated"))
        .await
        .unwrap();
    let settings = AiSettings {
        holder: HolderRef::parse(&foreign).unwrap(),
        ..shipped_settings()
    };
    repo.ai()
        .unwrap()
        .make(&by, card.id, settings)
        .await
        .unwrap();
    let urn = format!("urn:uuid:{}", card.id);
    let cards = repo.page(0, 20).await.unwrap().len();
    call(&repo, Some(foreign_ref), |c| async move {
        changes(&c, &urn, true).await;
        for holder in ["me", &foreign] {
            let a = create(&c, "made-by-ai", holder).await;
            assert!(a.failed, "a foreign AI made an actor ({holder}): {a:?}");
        }
    })
    .await;
    assert_eq!(
        repo.page(0, 20).await.unwrap().len(),
        cards,
        "a refused call wrote a card"
    );
}

fn shipped_settings() -> AiSettings {
    let c = AiCatalogs::shipped().unwrap();
    AiSettings {
        holder: HolderRef::parse("urn:uuid:01900000-0000-7000-8000-000000000001").unwrap(),
        transport: c.transports.parse("local").unwrap(),
        model: c.models.parse("anthropic/claude-opus-5").unwrap(),
        role: c.roles.parse("advisor").unwrap(),
    }
}

/// T2: the self check alone: the caller is the target and has NO AI settings (a plain human card), so the own-instance lookup finds
/// nothing and only `caller == target` can refuse, before the missing record would answer `unknown-record`.
#[tokio::test(flavor = "current_thread")]
async fn the_self_check_alone_refuses_a_caller_that_is_its_own_target() {
    let repo = born_repo().await;
    let me = repo.me().await.unwrap().unwrap();
    let me_urn = me.urn();
    assert!(repo.ai().unwrap().of(me.id).await.unwrap().is_none());
    call(&repo, None, |c| async move {
        for (command, arg, value) in CHANGES {
            let a = invoke(&c, command, &me_urn, &[(arg, value)]).await;
            assert!(a.failed, "{command}: {a:?}");
            assert!(
                a.detail.contains("never changes its own"),
                "{command}: {a:?}"
            );
        }
    })
    .await;
}
