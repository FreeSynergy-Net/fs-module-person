//! The SECOND LOCK: `PersonRules` refuse a bot and a stranger on their own. The first lock (fs-rpc
//! refuses a bot without a run) would hide a missing second one, so it is not in the way here.
//!
//! The direct tests ask the `PersonCore` that `Guarded` wraps with a hand-made `Context` (`Guarded` itself takes no context from
//! outside): the verdict `Guarded` asks before every write, and the page the core answers. The core does not ask its rules in
//! `apply` (that is the step of `Guarded`), so "nothing is written" for a bot is shown by the one test through the door: a bot
//! that HAS a run seat whose profile permits the command.
//!
//! MISSING: `no-connection`. `Caller` has only the variant `Connection` and is `non_exhaustive`, so no context without a connection
//! can be made outside fs-kernel-interfaces; that branch of `PersonRules` has no test.
//!
//! Pattern: Scenario test + counter-proof (`PersonCore::with_rules`) + Test double (Fake of the port `Permits`).
#![cfg(unix)]
#![allow(clippy::field_reassign_with_default)] // `PageQuery` is `#[non_exhaustive]`: built by Default plus assignment

mod at_support;
mod common;
mod crud_common;

use common::{Repo, invoke, page, page_with, seeded, serve_service};
use crud_common::create;
use fs_kernel_interfaces::decision::{Decide, Ruling, Why as _};
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::{
    Actor, Allowed, Ask, Caller, Connection, Context, Denied, HiddenReason, ModuleRead, PageQuery,
    RightsRules, Verdict,
};
use fs_kernel_interfaces::object::{
    Budget, Frame, Permit, Permits, ProfileRef, Reply, SECONDS, STEPS,
};
use fs_kernel_types::CheckedName as _;
use fs_kernel_types::{CommandKey, PersonRef, Utc};
use fs_person::{Anchor, ProfileRepo};
use fs_person_service::{
    COMMAND_CREATE, COMMAND_DELETE, COMMAND_ME_CHOOSE, COMMAND_PROFILE_CREATE, COMMAND_UPDATE,
    FORM_ME, FORM_RECORD, FORM_ROWS, FORM_TILES, NOT_A_PERSON, NOT_THE_OWNER, Owner, PersonCore,
};
use fs_rpc::handled::Handled;
use fs_rpc::{AllBots, FixedPerson, Guarded, OsUserIsPerson, Ports, READ_COMMAND};
use tokio::sync::oneshot;
use tokio::task::LocalSet;

const KEYS: [&str; 6] = [
    READ_COMMAND,
    COMMAND_CREATE,
    COMMAND_PROFILE_CREATE,
    COMMAND_UPDATE,
    COMMAND_DELETE,
    COMMAND_ME_CHOOSE,
];

/// Pattern: Strategy (the wrong variant of `RightsRules`) - says yes to everything.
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

/// A context on a living connection (the returned `Connection` keeps it alive).
fn context(actor: Actor, person: PersonRef) -> (Context, Connection) {
    let connection = Connection::new();
    let who = Caller::Connection(fs_kernel_way::Caller::made_up("1000", None));
    let cx = Context::from_connection(who, actor, person).over(&connection);
    (cx, connection)
}

/// The reason `core` refuses `command` for `cx`, or `None` when it allows it.
fn reason(
    core: &PersonCore<impl fs_person::PersonRepo + 'static>,
    cx: &Context,
    command: &str,
) -> Option<String> {
    match core
        .rules()
        .decide(&Ask::new(cx, command, None, Utc::from_millis(0)))
    {
        Ruling::Yes(_) => None,
        Ruling::No(denied) => Some(denied.code().as_str().to_owned()),
        _ => Some("unknown verdict".into()),
    }
}

async fn rows(core: &PersonCore<impl fs_person::PersonRepo + 'static>, cx: &Context) -> usize {
    let mut query = PageQuery::default();
    query.form = FORM_ROWS.into();
    query.scope = "all".into();
    query.limit = 100;
    core.page(cx, query).await.unwrap().records.len()
}

#[tokio::test(flavor = "current_thread")]
async fn the_module_itself_refuses_a_bot_and_a_stranger() {
    let repo = seeded().await;
    let owner = Owner::read(&*repo).await.unwrap();
    let core = PersonCore::new(repo.clone(), owner.clone());
    let (me, _a) = context(Actor::Person, owner.person());
    let (bot, _b) = context(Actor::Bot, owner.person());
    let (stranger, _c) = context(Actor::Person, Anchor::new().person_ref());
    for command in KEYS {
        assert_eq!(reason(&core, &me, command), None, "{command}");
        assert_eq!(reason(&core, &bot, command).as_deref(), Some(NOT_A_PERSON));
        assert_eq!(
            reason(&core, &stranger, command).as_deref(),
            Some(NOT_THE_OWNER)
        );
    }
    assert_eq!(rows(&core, &me).await, 7);
    assert_eq!(rows(&core, &bot).await, 0, "a bot read the list");
    assert_eq!(rows(&core, &stranger).await, 0, "a stranger read the list");
}

/// Counter-proof: with rules that allow everything the same bot and stranger are allowed and read.
#[tokio::test(flavor = "current_thread")]
async fn counter_proof_lax_rules_let_the_same_contexts_in() {
    let repo = seeded().await;
    let owner = Owner::read(&*repo).await.unwrap();
    let core = PersonCore::with_rules(repo.clone(), owner.clone(), Box::new(AllowAll));
    let (bot, _b) = context(Actor::Bot, owner.person());
    let (stranger, _c) = context(Actor::Person, Anchor::new().person_ref());
    for cx in [&bot, &stranger] {
        for command in KEYS {
            assert_eq!(reason(&core, cx, command), None, "{command}");
        }
        assert_eq!(rows(&core, cx).await, 7);
    }
}

/// Pattern: Test double (Fake) - every profile lists the keys of this module, with a large budget.
struct AllKeys;

impl Permits for AllKeys {
    fn permit<'a>(&'a self, _: &'a ProfileRef) -> Reply<'a, Permit> {
        let budget = Budget::of([(STEPS, 1000), (SECONDS, 3600)]);
        let permit = Permit::of(
            KEYS.map(|k| CommandKey::parse(k).expect("a key")),
            Vec::new(),
            budget,
        )
        .expect("permit");
        Box::pin(std::future::ready(Ok(permit)))
    }
}

/// `core` behind the door of ONE run the owner started: every connection on `person.sock` in `dir` is a bot of that run.
async fn serve_run(dir: &std::path::Path, repo: Repo) -> (std::path::PathBuf, oneshot::Sender<()>) {
    let owner = Owner::read(&*repo).await.unwrap();
    let starter = Ports::new(OsUserIsPerson, FixedPerson(owner.person()));
    let by = starter.seat(&common::me(), None).expect("a person");
    let run = starter
        .start_run(
            &by,
            ProfileRef::named("test").expect("a name"),
            Frame::new("test", "test"),
            Utc::from_millis(0),
        )
        .await
        .expect("started");
    let core = PersonCore::new(repo, owner.clone());
    let ports = Ports::new(AllBots, owner).with_permits(AllKeys);
    let core = Handled::new(core).expect("declared = handled");
    let door = Guarded::new(core, ports).door(run);
    let socket = dir.join("person.sock");
    let bound = at_support::at(&socket).listen().await.unwrap();
    let (stop, stopped) = oneshot::channel::<()>();
    tokio::task::spawn_local(async move {
        let _ = fs_rpc::serve_callers(bound, door, async {
            let _ = stopped.await;
        })
        .await;
    });
    (socket, stop)
}

/// Both locks in a row: the profile of the run lets the bot through the first, the module refuses it (`not-a-person`).
/// What is declared `human_only` (the birth, the delete) is refused by the declaration before either is asked.
#[tokio::test(flavor = "current_thread")]
async fn a_bot_whose_run_permits_the_command_is_refused_by_the_module() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let repo = seeded().await;
            let kept = repo.page(0, 1).await.unwrap().remove(0);
            let id = format!("urn:uuid:{}", kept.id);
            let before = repo.count().await.unwrap();
            let (socket, _stop) = serve_run(dir.path(), repo.clone()).await;
            let c = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let s = &c.client;
            for (answer, why) in [
                (invoke(s, COMMAND_CREATE, "", &[]).await, "human-only"),
                (create(s, &[("name", "Intruder")]).await, NOT_A_PERSON),
                // `describes=me` is no way for a bot to become "me": refused, nothing written
                (
                    create(s, &[("name", "Intruder"), ("describes", "me")]).await,
                    NOT_A_PERSON,
                ),
                (
                    invoke(s, COMMAND_UPDATE, &id, &[("name", "Hacked")]).await,
                    NOT_A_PERSON,
                ),
                (invoke(s, COMMAND_DELETE, &id, &[]).await, "human-only"),
                // the choice of "who I am" is the person's own act: a bot whose run permits it is refused by the declaration
                (
                    invoke(s, COMMAND_ME_CHOOSE, "", &[("id", &id)]).await,
                    "human-only",
                ),
            ] {
                assert!(answer.failed, "{answer:?}");
                assert_eq!(answer.kind, "form-source-forbidden");
                assert_eq!(answer.detail, why, "{answer:?}");
            }
            assert_eq!(repo.count().await.unwrap(), before);
            assert_eq!(repo.get(kept.id).await.unwrap().unwrap(), kept);
            // the read passes the door too; the module answers it with nothing
            let shown = page(s, FORM_ME).await.unwrap();
            assert!(shown.rows.is_empty() && shown.may.is_empty());
            // no list, no total, and a known id answers like an unknown one
            for (form, scope) in [
                (FORM_ROWS, "all"),
                (FORM_TILES, "all"),
                (FORM_RECORD, id.as_str()),
                (FORM_RECORD, "urn:uuid:01900000-0000-7000-8000-0000000000ff"),
            ] {
                let shown = page_with(s, form, scope, "", 0).await.unwrap();
                assert!(
                    shown.rows.is_empty() && shown.may.is_empty(),
                    "{form} {scope}"
                );
                assert_eq!(
                    (shown.total, shown.next.as_str()),
                    (None, ""),
                    "{form} {scope}"
                );
            }
        })
        .await;
}

/// Serving the same store without a run is the first lock (kept next to the second for the contrast).
#[tokio::test(flavor = "current_thread")]
async fn the_same_bot_without_a_run_does_not_reach_the_module() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let repo = seeded().await;
            let owner = Owner::read(&*repo).await.unwrap();
            let core = PersonCore::new(repo, owner.clone());
            let ports = Ports::new(AllBots, owner);
            let service = fs_person_service::PersonService::guarding(core, ports, |_| {});
            let (socket, _stop) = serve_service(dir.path(), service).await;
            let c = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            // not a `human_only` command: that one would be refused before the profile is asked
            let made = create(&c.client, &[("name", "Intruder")]).await;
            assert_eq!(made.detail, "outside profile: no profile", "{made:?}");
        })
        .await;
}
