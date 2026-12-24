//! The steps of `PersonCore` called directly (no wrapper): what it answers where it is narrower than the contract, and the
//! projection of profiles to rows that M3 will serve. Real in-memory store, fixed data.
//!
//! Pattern: Scenario test (given the core, when a step is called, then its answer); the rights are not asked here (`foreign.rs`).

use std::sync::Arc;

use fs_kernel_interfaces::module::{
    Actor, Applied, Caller, ChangesQuery, Context, ModuleCore, ModuleRead, PageQuery, TargetType,
    admit_revert,
};
use fs_kernel_interfaces::object::{Command, Keyed as _, Stamped};
use fs_kernel_types::{BasicValue as _, CheckedName as _, CommandKey, KindName, Utc};
use fs_objects::{Envelope, StoredObject, TursoStore};
use fs_person::{Anchor, CONTENT_TYPE, MeRepo, PROFILE_TYPE, PersonStore, Profile};
use fs_person_service::{Owner, PersonCore, profile_records, state_word};
use fs_rpc::Underway;
use fs_rpc::handled::Handled;
use serde_json::json;
use tokio::task::LocalSet;

async fn core() -> (
    Handled<PersonCore<PersonStore<TursoStore>>>,
    Context,
    Arc<PersonStore<TursoStore>>,
) {
    let repo = Arc::new(PersonStore(TursoStore::open_in_memory().await.unwrap()));
    let owner = Owner::read(&*repo).await.unwrap();
    let who = Caller::Connection(fs_kernel_way::Caller::made_up("1000", None));
    let cx = Context::from_connection(who, Actor::Person, owner.person());
    let core = Handled::new(PersonCore::new(repo.clone(), owner)).expect("declared = handled");
    (core, cx, repo)
}

/// What the wrapper would hand the core: the command, stamped with the context of the connection.
fn call(cx: &Context, command: &str, record: Option<&str>) -> Stamped {
    called(cx, command, record, &[])
}

fn called(cx: &Context, command: &str, record: Option<&str>, args: &[(&str, &str)]) -> Stamped {
    let mut sent = Command::new(
        KindName::parse("Person").expect("a kind"),
        "Create",
        &CommandKey::parse(command).expect("a key"),
    );
    sent.what.record = record.map(str::to_owned);
    sent.what.args = args
        .iter()
        .map(|(k, v)| fs_kernel_interfaces::module::Value::new(k, v))
        .collect();
    sent.stamped_by_connection(cx.clone(), Utc::from_millis(0))
}

/// The call of `me.create` that births "me": the declaration says the name is required.
fn birth(cx: &Context) -> Stamped {
    called(cx, "me.create", None, &[("name", "Ana")])
}

fn query(form: &str) -> PageQuery {
    let mut q = PageQuery::default();
    form.clone_into(&mut q.form);
    q
}

/// `apply` knows `me.create` and nothing else; there is no change to take back (`unknown-change`, 404), `changes` is empty, `blob` is `unsupported`.
#[tokio::test(flavor = "current_thread")]
async fn the_core_is_narrower_than_the_contract_and_says_so() {
    LocalSet::new().run_until(narrower()).await;
}

async fn narrower() {
    let (core, cx, repo) = core().await;
    let made: Applied = core.apply(&birth(&cx)).await.unwrap();
    assert_eq!(made.text, "me-created");
    assert_eq!(made.record, repo.me().await.unwrap().unwrap().urn());
    assert!(made.change.is_none());
    let again = core.apply(&call(&cx, "me.create", None)).await.unwrap();
    assert_eq!(
        (again.text.as_str(), again.record),
        ("me-exists", made.record)
    );
    let unknown = core.apply(&call(&cx, "me.delete", None)).await.unwrap_err();
    assert_eq!(
        (unknown.kind().key(), unknown.status().code()),
        ("unknown-command", 404)
    );
    let on_record = core
        .apply(&call(&cx, "me.create", Some("urn:uuid:x")))
        .await
        .unwrap_err();
    assert_eq!(on_record.kind().key(), "bad-arguments");
    assert_eq!(core.command_of(&cx, "any").await.unwrap(), None);
    let Err(taken) = admit_revert(&core, &cx, "any").await else {
        panic!("nothing of this module can be taken back");
    };
    assert_eq!(
        (taken.kind().key(), taken.status().code()),
        ("unknown-change", 404)
    );
    let none = core.changes(&cx, ChangesQuery::default()).await.unwrap();
    assert_eq!(none.changes.len(), 0);
    let blob = core.blob(&cx, "r", "f").await.unwrap_err();
    assert_eq!(blob.kind().key(), "unsupported");
    let form = core.page(&cx, query("tiles@1.2.0")).await.unwrap_err();
    assert_eq!(
        form.kind().key(),
        "unknown-form",
        "tiles is no form of this module"
    );
}

/// The facts form asked straight at the core by the owner: a scope that names no person of this module (an unknown account, a
/// profile id, a malformed id, no scope) gives the EMPTY page, so nobody learns which it was (review C-7; the door is covered in `hybrid_person_facts.rs`).
#[tokio::test(flavor = "current_thread")]
async fn the_facts_form_gives_a_stranger_scope_an_empty_page() {
    LocalSet::new().run_until(strangers()).await;
}

async fn strangers() {
    let (core, cx, repo) = core().await;
    core.apply(&birth(&cx)).await.unwrap();
    for scope in [
        "facts:urn:uuid:00000000-0000-0000-0000-0000000000aa",
        "urn:uuid:00000000-0000-0000-0000-0000000000aa",
        "facts:not-an-id",
        "facts:",
        "",
    ] {
        let mut q = query("single-record@1.3.0");
        scope.clone_into(&mut q.scope);
        q.source_type = Some(TargetType::parse("PersonFacts").expect("a type"));
        let page = core.page(&cx, q).await.unwrap();
        assert!(page.records.is_empty(), "no record for {scope:?}");
        assert_eq!(page.total, None, "{scope:?}");
    }
    // the positive control: the owner's own account gives its one record and says it answered `PersonFacts`, so the empty pages above
    // are the scope's doing and not a form that answers nothing at all (a mutant that drops the known-person check fails in the loop above; this control proves the form can answer)
    let me = repo.me().await.unwrap().expect("the birth made me");
    let mut q = query("single-record@1.3.0");
    q.scope = format!("facts:{}", me.person_ref().id.canonical());
    q.source_type = Some(TargetType::parse("PersonFacts").expect("a type"));
    let page = core.page(&cx, q).await.unwrap();
    assert_eq!(page.records.len(), 1, "the own account gives its record");
    assert_eq!(page.answered.as_str(), "PersonFacts");
}

fn profile(n: u8, name: &str, describes: Option<&str>) -> Profile {
    let card = json!({
        "@type": "Card", "version": "1.0", "uid": format!("uid-{n}"),
        "name": {"@type": "Name", "full": name}
    });
    let mut e = Envelope::new(PROFILE_TYPE, name);
    e.id = format!("01900000-0000-7000-8000-0000000000{n:02x}")
        .parse()
        .unwrap();
    e.describes = describes.map(str::to_owned);
    Profile::from_object(&StoredObject::new(e, CONTENT_TYPE, card)).unwrap()
}

/// The rows of profiles: id, label and state from `describes`; with no anchor nothing is `me`; never a second person.
#[test]
fn profiles_become_rows_by_their_state() {
    let me = Anchor::new();
    let profiles = [
        profile(1, "Anna", Some(&me.urn())),
        profile(
            2,
            "Carl",
            Some("urn:uuid:01900000-0000-7000-8000-0000000000aa"),
        ),
        profile(3, "Zoe", None),
    ];
    let rows = profile_records(&profiles, Some(&me));
    let states: Vec<_> = rows
        .iter()
        .map(|r| {
            r.values
                .iter()
                .find(|v| v.path == "state")
                .unwrap()
                .text
                .as_str()
        })
        .collect();
    assert_eq!(states, ["me", "account", "contact"]);
    assert_eq!(rows[0].id, "urn:uuid:01900000-0000-7000-8000-000000000001");
    assert_eq!(rows[2].values[0].text, "Zoe");
    assert!(
        rows.iter().all(|r| r.id != me.urn()),
        "a row is a profile, not the person"
    );
    let without = profile_records(&profiles, None);
    assert!(
        without
            .iter()
            .all(|r| r.values.iter().any(|v| v.path == "state" && v.text != "me"))
    );
    assert_eq!(state_word(fs_person::State::Me), "me");
}

/// A write is in the work under way the module was given: a caller that goes away after the first poll does not stop it, and
/// whoever ends the module waits for it there.
#[tokio::test(flavor = "current_thread")]
async fn a_write_runs_to_its_end_in_the_given_work_under_way() {
    LocalSet::new()
        .run_until(async {
            let (_, cx, repo) = core().await;
            let owner = Owner::read(&*repo).await.unwrap();
            let underway = Underway::new();
            let core = PersonCore::new(repo.clone(), owner).finishing(underway.clone());
            let core = Handled::new(core).expect("declared = handled");
            let sent = birth(&cx);
            {
                let mut answer = Box::pin(core.apply(&sent));
                tokio::select! {
                    biased;
                    _ = &mut answer => panic!("the write answered before it ran"),
                    () = std::future::ready(()) => {}
                }
            }
            underway.finish(fs_rpc::FINISH_TIMEOUT).await.unwrap();
            assert!(repo.me().await.unwrap().is_some());
        })
        .await;
}
