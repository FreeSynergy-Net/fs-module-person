//! The form `me` ("Set up this installation"): the first act of a person on a fresh install births "me", and only a person can do it.
//!
//! Pattern: Scenario test (against the real service) + Contract test (the catalog copies). The service never births "me" at its
//! start (`serve.rs`); the form bound to `me.create` is the way ("made by the person's first act").
//! Limit: the `in_person` stamp is the actor of the context (`OsUserIsPerson` today, card C-1): the rules refuse every actor that is
//! not `Person`, a context for another person, and (through the door) a bot, even one whose run permits the command.
#![cfg(unix)]

mod common;

use common::{invoke, page, serve};
use fs_kernel_interfaces::decision::{Decide as _, Ruling, Why as _};
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::{Actor, Ask, Caller, Connection, Context};
use fs_kernel_types::CheckedName as _;
use fs_kernel_types::Utc;
use fs_objects::{ActivityFilter, Store};
use fs_person::{ActorKind, Anchor, MeRepo};
use fs_person_service::{COMMAND_CREATE, FORM_ME, NOT_A_PERSON, NOT_THE_OWNER, Owner, PersonRules};
use serde_json::Value;
use tokio::task::LocalSet;

const FORMS: &str = include_str!("../../../catalog/forms.json");
const FORMS_CRATE: &str = include_str!("../data/forms.json");
const COMMANDS: &str = include_str!("../../../catalog/commands.json");
const COMMANDS_CRATE: &str = include_str!("../data/commands.json");
const EN: &str = include_str!("../../../texts/en.mf2");
const DE: &str = include_str!("../../../texts/de.mf2");

fn text_of(file: &str, id: &str) -> Option<String> {
    file.lines()
        .find_map(|l| l.strip_prefix(id)?.strip_prefix(" = "))
        .map(str::to_owned)
}

/// The form is declared, the same in both copies, bound to the command, and its words exist in both languages.
#[test]
fn the_me_form_is_declared_in_both_copies_with_both_languages() {
    assert_eq!(
        FORMS, FORMS_CRATE,
        "catalog/forms.json and data/forms.json differ"
    );
    assert_eq!(COMMANDS, COMMANDS_CRATE, "the two commands.json differ");
    let forms: Vec<Value> = serde_json::from_str(FORMS).unwrap();
    let me = forms
        .iter()
        .find(|f| f["name"] == "me" && f["type"] == "Person")
        .expect("the form `me` is not declared");
    assert_eq!(me["version"], "1.0.0");
    assert_eq!(me["map"]["create"], COMMAND_CREATE);
    let commands: Value = serde_json::from_str(COMMANDS).unwrap();
    let create = commands["commands"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["capability"] == COMMAND_CREATE)
        .unwrap();
    assert_eq!(create["human_only"], true, "me.create must stay human only");
    let params: Vec<&str> = create["params"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["path"].as_str().unwrap())
        .collect();
    assert_eq!(
        params,
        ["name"],
        "the name of the person, nobody names an actor"
    );
    assert_eq!(
        create["params"][0]["required"], true,
        "the form cannot be confirmed without a name"
    );
    let label = create["label"].as_str().unwrap();
    let (en, de) = (text_of(EN, label).unwrap(), text_of(DE, label).unwrap());
    assert_eq!(
        (en.as_str(), de.as_str()),
        ("Set up this installation", "Diese Installation einrichten")
    );
    // the help says "the first act of the person", in both languages, and never "at its first start"
    for lang in ["en", "de"] {
        let help = create["help"]["text"][lang].as_str().unwrap();
        assert!(!help.contains("first start"), "{lang}: {help}");
    }
    assert!(
        create["help"]["text"]["en"]
            .as_str()
            .unwrap()
            .contains("first act")
    );
    assert!(
        create["help"]["text"]["de"]
            .as_str()
            .unwrap()
            .contains("erster Akt")
    );
}

macro_rules! connected {
    ($source:ident, $repo:ident, $body:block) => {{
        let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
        LocalSet::new()
            .run_until(async {
                let (socket, $repo, _stop) = serve(dir.path()).await;
                let connection = fs_rpc::connect::<form_source::Client>(&socket)
                    .await
                    .unwrap();
                let $source = &connection.client;
                $body
            })
            .await;
    }};
}

/// The form offers "create" on a fresh store, the person's act births "me" as `core.human`, a second call writes nothing.
#[tokio::test(flavor = "current_thread")]
async fn the_first_act_of_a_person_births_me_as_human_and_only_once() {
    connected!(source, repo, {
        assert!(
            repo.me().await.unwrap().is_none(),
            "a fresh store has no me"
        );
        let shown = page(source, FORM_ME).await.unwrap();
        assert_eq!(shown.rows.len(), 0);
        assert_eq!(
            shown.may,
            vec![COMMAND_CREATE.to_owned()],
            "the form offers the act"
        );
        let first = invoke(source, COMMAND_CREATE, "", &[("name", "Ana")]).await;
        assert!(!first.failed, "{first:?}");
        assert_eq!(first.text, "me-created");
        assert_eq!(
            repo.me().await.unwrap().unwrap().kind,
            Some(ActorKind::Human)
        );
        let again = invoke(source, COMMAND_CREATE, "", &[("name", "Ana")]).await;
        assert!(!again.failed, "{again:?}");
        assert_eq!(
            (again.text.as_str(), again.record.as_str()),
            ("me-exists", first.record.as_str())
        );
        let log = repo.0.activities(&ActivityFilter::default()).await.unwrap();
        assert_eq!(log.len(), 2, "the person and its first profile: {log:?}");
        assert_eq!(page(source, FORM_ME).await.unwrap().may.len(), 0);
    });
}

/// `me.create` is refused by the rules for a bot (not a person) and for a context acting for another person.
#[tokio::test(flavor = "current_thread")]
async fn the_rules_refuse_the_act_for_a_bot_and_for_a_stranger() {
    let repo = common::seeded().await;
    let owner = Owner::read(&*repo).await.unwrap();
    let rules = PersonRules::new(owner.clone());
    let connection = Connection::new();
    let ask = |actor, person| {
        let who = Caller::Connection {
            system_id: "1000".into(),
            system_name: None,
        };
        let cx = Context::from_connection(who, actor, person).over(&connection);
        match rules.decide(&Ask::new(&cx, COMMAND_CREATE, None, Utc::from_millis(0))) {
            Ruling::Yes(_) => None,
            Ruling::No(denied) => Some(denied.code().as_str().to_owned()),
            _ => Some("unknown".into()),
        }
    };
    assert_eq!(ask(Actor::Person, owner.person()), None);
    assert_eq!(
        ask(Actor::Bot, owner.person()).as_deref(),
        Some(NOT_A_PERSON)
    );
    assert_eq!(
        ask(Actor::Person, Anchor::new().person_ref()).as_deref(),
        Some(NOT_THE_OWNER)
    );
}
