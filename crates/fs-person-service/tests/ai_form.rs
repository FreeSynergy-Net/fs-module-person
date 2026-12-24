//! The module form `ai-settings@1.0.0`: the settings of ONE AI actor, read by the people window and changed through the four
//! holder-only commands; and `ai-choices@1.0.0`, the options of the fields that name a transport, a model or a role.
//!
//! Pattern: Scenario test over the real store, the real core and the real door + Contract test (the catalog, the commands and the
//! words say the same). The form never opens a new write path: a reader that is no holder sees the values and no command.
#![cfg(unix)]

mod at_support;
mod common;
#[macro_use]
mod crud_common;

use std::sync::Arc;

use common::{Repo, invoke, page_typed, serve_service};
use fs_kernel_interfaces::decision::{Decide, Ruling};
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::{
    Allowed, Ask, Context, Denied, HiddenReason, RightsRules, Verdict,
};
use fs_kernel_types::BasicValue as _;
use fs_person::{ActorKind, KindWrite, MeRepo, PersonStore};
use fs_person_ai::AiCatalogs;
use fs_person_service::{
    COMMAND_AI_CREATE, COMMAND_AI_RENAME, COMMAND_AI_SET_MODEL, COMMAND_AI_SET_ROLE,
    COMMAND_AI_SET_TRANSPORT, COMMAND_PROFILE_CREATE, FORM_AI_CHOICES, FORM_AI_SETTINGS, Owner,
    PersonCore, PersonService,
};
use fs_rpc::{FixedPerson, OsUserIsPerson, Ports};
use tokio::task::LocalSet;

/// Pattern: Strategy (the wrong variant of `RightsRules`) - says yes to everything: only the form and the commands decide.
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

async fn make(source: &form_source::Client) -> String {
    let args = [
        ("name", "advisor1"),
        ("holder", "me"),
        ("transport", "claude-code"),
        ("model", "anthropic/claude-opus-5"),
        ("role", "advisor"),
    ];
    let made = invoke(source, COMMAND_AI_CREATE, "", &args).await;
    assert!(!made.failed, "{made:?}");
    made.record
}

async fn settings(source: &form_source::Client, scope: &str) -> common::Shown {
    let (form, source_type) = (FORM_AI_SETTINGS, TYPE);
    page_typed(source, source_type, form, scope, "", 10)
        .await
        .unwrap()
}

const TYPE: &str = "Profile";
const CHANGES: [&str; 4] = [
    COMMAND_AI_RENAME,
    COMMAND_AI_SET_TRANSPORT,
    COMMAND_AI_SET_MODEL,
    COMMAND_AI_SET_ROLE,
];

fn values(row: &common::Row) -> Vec<(&str, &str)> {
    row.2
        .iter()
        .map(|(p, t)| (p.as_str(), t.as_str()))
        .collect()
}

/// The holder opens the form of an AI actor: the five values of the actor and the four commands; a change through a command of the
/// form shows in the next page; a value that is not in the catalog is refused, never written.
#[tokio::test(flavor = "current_thread")]
async fn the_holder_sees_the_five_values_and_the_four_commands() {
    connected!(source, repo, {
        let ai = make(source).await;
        let shown = settings(source, &ai).await;
        assert_eq!((shown.rows.len(), shown.total), (1, Some(1)));
        let row = &shown.rows[0];
        assert_eq!(row.0, ai);
        let me = repo
            .me()
            .await
            .unwrap()
            .unwrap()
            .person_ref()
            .id
            .canonical();
        assert_eq!(
            values(row),
            [
                ("name", "advisor1"),
                ("holder", me.as_str()),
                ("transport", "claude-code"),
                ("model", "anthropic/claude-opus-5"),
                ("role", "advisor"),
            ]
        );
        assert_eq!(row.1, CHANGES);
        let a = invoke(source, COMMAND_AI_SET_ROLE, &ai, &[("role", "worker")]).await;
        assert!(!a.failed, "{a:?}");
        let refused = invoke(source, COMMAND_AI_SET_ROLE, &ai, &[("role", "emperor")]).await;
        assert!(refused.failed, "{refused:?}");
        let again = settings(source, &ai).await;
        assert_eq!(common::field(&again.rows[0], "role"), "worker");
    });
}

/// The options of the three fields are the catalogs (data), one row per name; any other scope is refused.
#[tokio::test(flavor = "current_thread")]
async fn the_choices_are_the_names_of_the_catalogs() {
    connected!(source, repo, {
        let _ = &repo;
        let catalogs = AiCatalogs::shipped().unwrap();
        for sort in ["transport", "model", "role"] {
            let shown = page_typed(source, "", FORM_AI_CHOICES, sort, "", 100)
                .await
                .unwrap();
            let ids: Vec<&str> = shown.rows.iter().map(|r| r.0.as_str()).collect();
            assert_eq!(ids, catalogs.names_of(sort).unwrap(), "{sort}");
            assert_ne!(ids.len(), 0, "{sort} lists nothing");
            assert_eq!(common::field(&shown.rows[0], "label"), ids[0]);
        }
        let other = page_typed(source, "", FORM_AI_CHOICES, "colour", "", 10).await;
        assert!(other.is_err(), "an unknown sort was served");
    });
}

/// An unknown id, a record that is no AI actor (the owner's own card, a contact) and a scope that is no id: no AI form.
#[tokio::test(flavor = "current_thread")]
async fn an_unknown_record_and_a_non_ai_record_get_no_ai_form() {
    connected!(source, repo, {
        let _ = &repo;
        let contact = invoke(source, COMMAND_PROFILE_CREATE, "", &[("name", "Ada")]).await;
        assert!(!contact.failed, "{contact:?}");
        let _ai = make(source).await;
        for scope in [
            contact.record.as_str(),
            "urn:uuid:01900000-0000-7000-8000-0000000000ff",
        ] {
            let shown = settings(source, scope).await;
            assert_eq!((shown.rows.len(), shown.total), (0, Some(0)), "{scope}");
        }
        for scope in ["", "not an id"] {
            let refused = page_typed(source, TYPE, FORM_AI_SETTINGS, scope, "", 10).await;
            assert!(refused.is_err(), "{scope:?} was served");
        }
    });
}

/// Pattern: Strategy (a wrong variant of `RightsRules`) - lets the read through and hides the one field `field` of every record, or
/// (`field` empty) refuses every ask: what the form must treat as "you may not take the name".
struct Closed(&'static str);

impl<'a> Decide<Ask<'a>> for Closed {
    type Yes = Allowed;
    type No = Denied;

    fn decide(&self, _: &Ask<'a>) -> Verdict {
        if self.0.is_empty() {
            Ruling::No(Denied::fixed("no-way"))
        } else {
            Ruling::Yes(Allowed::new())
        }
    }
}

impl RightsRules for Closed {
    fn hidden(&self, _: &Context, _: &str, field: &str) -> Option<HiddenReason> {
        (field == self.0).then_some(HiddenReason::NoRight)
    }
}

/// An AI actor made by the owner, then the form opened (and the change of its role tried) by a STRANGER over `rules`.
async fn as_stranger(rules: Box<dyn RightsRules>) -> (Result<common::Shown, ()>, bool) {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let repo: Repo = Arc::new(PersonStore(
        fs_objects::TursoStore::open_in_memory().await.unwrap(),
    ));
    repo.create_me().await.unwrap();
    repo.mark_me(ActorKind::Human).await.unwrap();
    let ai = LocalSet::new()
        .run_until(async {
            let (socket, _stop) = serve_service(dir.path(), common::open(repo.clone()).await).await;
            let c = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            make(&c.client).await
        })
        .await;
    let stranger = fs_person_ai::HolderRef::parse("urn:uuid:01900000-0000-7000-8000-0000000000aa")
        .unwrap()
        .person()
        .clone();
    let dir2 = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let owner = Owner::read(&*repo).await.unwrap();
            let core = PersonCore::with_rules(repo.clone(), owner, rules);
            let service = PersonService::guarding(
                core,
                Ports::new(OsUserIsPerson, FixedPerson(stranger)),
                |_| {},
            );
            let (socket, _stop) = serve_service(dir2.path(), service).await;
            let c = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let shown = page_typed(&c.client, TYPE, FORM_AI_SETTINGS, &ai, "", 10)
                .await
                .map_err(|_| ());
            let change = invoke(&c.client, COMMAND_AI_SET_ROLE, &ai, &[("role", "worker")]).await;
            (shown, change.failed)
        })
        .await
}

/// A reader that is no holder (rules that let every reader through) sees the values and NO command; the commands refuse that
/// caller anyway and the form adds no rights path.
#[tokio::test(flavor = "current_thread")]
async fn a_reader_who_is_no_holder_sees_the_values_and_no_command() {
    let (shown, change_failed) = as_stranger(Box::new(AllowAll)).await;
    let shown = shown.expect("served");
    assert_eq!(shown.rows.len(), 1);
    assert_eq!(
        common::field(&shown.rows[0], "model"),
        "anthropic/claude-opus-5"
    );
    assert!(shown.rows[0].1.is_empty(), "offered {:?}", shown.rows[0].1);
    assert!(change_failed, "a stranger changed the settings");
}

/// A reader who may not take the name of the record (the read is refused, or its `label` or its `name` is hidden) gets the SAME
/// empty page as for an unknown id: no record, no refusal and no values (no existence leak).
#[tokio::test(flavor = "current_thread")]
async fn a_reader_who_may_not_take_the_name_gets_the_empty_page() {
    for rules in [Closed(""), Closed("label"), Closed("name")] {
        let which = rules.0;
        let (shown, _) = as_stranger(Box::new(rules)).await;
        let shown = shown.unwrap_or_else(|()| panic!("{which:?}: the page was refused, not empty"));
        assert_eq!(shown.rows.len(), 0, "{which:?}");
        // a refused read is answered by the door (no total); a hidden field is answered by the form itself, as for an unknown id
        if !which.is_empty() {
            assert_eq!(shown.total, Some(0), "{which:?}");
        }
    }
}
