//! The kit rows for the kind `people` (RN-6): what it declares, what it answers, and that nothing but a person comes out of it.
//!
//! Pattern: Contract test (the rows of `fs-kernel-module`) + Scenario test over the real core and the real door.
#![cfg(unix)]

mod at_support;
mod common;

use std::sync::Arc;

use common::{Row, Shown, field, invoke, page_typed, seeded, serve_service};
use fs_kernel_interfaces::decision::{Decide, Ruling};
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::function_sets::FunctionSets;
use fs_kernel_interfaces::module::{
    Allowed, Ask, Context, Denied, HiddenReason, RightsRules, Verdict,
};
use fs_kernel_module::{CommandKind, ModuleCatalog, check_kind_names, check_sets};
use fs_person::{
    PersonRepo, Row as ListRow, SampleRepo, sample_anchor, sample_profiles, type_registry,
};
use fs_person_service::{FORM_RECORD, FORM_ROWS, Owner, PersonCore, PersonRules, PersonService};
use fs_rpc::{OsUserIsPerson, Ports};
use tokio::task::LocalSet;

const COMMANDS: &str = include_str!("../../../catalog/commands.json");

#[test]
fn the_people_kind_keeps_the_kit_rows() {
    let catalog = ModuleCatalog::parse(COMMANDS).unwrap();
    let all = catalog.declared_kinds();
    let commands = catalog.declared_commands(|_| CommandKind::Record);
    // The catalog holds the hand-written `people` kind and the hosted kind sheet `profile` (step 1f); the rows below are the
    // hand-written one's (the host proves the sheet's own words).
    let names: Vec<String> = all.iter().map(|k| k.kind.to_string()).collect();
    assert_eq!(names, ["people", "profile"]);
    let kinds: Vec<_> = all
        .into_iter()
        .filter(|k| k.kind.to_string() == "people")
        .collect();
    let people = &kinds[0];
    assert_eq!(people.kind.to_string(), "people");
    assert_eq!(
        people.object.as_ref().map(ToString::to_string).as_deref(),
        Some("Person")
    );
    // The hosted host refuses a kind that names a field it does not have; `people` (the anchor, read-only) names none.
    assert_eq!(people.names.as_deref(), None);
    assert_eq!(people.absent, [], "get, list and search, none absent");
    let types = type_registry();
    let field_of = |object: &str, field: &str| {
        let t = types.get(object)?;
        t.fields.iter().find(|f| f.name == field).cloned()
    };
    assert_eq!(check_kind_names(&kinds, field_of), []);
    assert_eq!(check_sets(&kinds, &commands, &FunctionSets::shipped()), []);
}

/// The rules of the owner, and one record she may not read or one field of a record that is hidden from her.
struct Veil {
    owner: PersonRules,
    unread: String,
    covered: (String, &'static str),
}

impl<'a> Decide<Ask<'a>> for Veil {
    type Yes = Allowed;
    type No = Denied;

    fn decide(&self, ask: &Ask<'a>) -> Verdict {
        if ask.record == Some(self.unread.as_str()) {
            return Ruling::No(Denied::fixed("veiled"));
        }
        self.owner.decide(ask)
    }
}

impl RightsRules for Veil {
    fn hidden(&self, who: &Context, record: &str, field: &str) -> Option<HiddenReason> {
        if (record, field) == (self.covered.0.as_str(), self.covered.1) {
            return Some(HiddenReason::NoRight);
        }
        self.owner.hidden(who, record, field)
    }
}

fn urn(id: impl std::fmt::Display) -> String {
    format!("urn:uuid:{id}")
}

/// The account the sample card named `label` describes.
fn account_of(label: &str) -> (String, String) {
    let card = sample_profiles()
        .into_iter()
        .find(|p| p.card.display_name() == label && p.describes.is_some())
        .expect("a card of the sample");
    (card.describes.clone().unwrap(), urn(card.id))
}

/// What the door of a service with `veil` answers: for each id the page of the person, and then the list.
async fn through_the_door<R: PersonRepo + 'static>(
    repo: Arc<R>,
    unread: String,
    covered: (String, &'static str),
    ids: &[String],
) -> (Vec<Shown>, Shown) {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let owner = Owner::read(&*repo).await.unwrap();
    let veil = Veil {
        owner: PersonRules::new(owner.clone()),
        unread,
        covered,
    };
    let ports = Ports::new(OsUserIsPerson, owner.clone());
    let core = PersonCore::with_rules(repo, owner, Box::new(veil));
    let service = PersonService::guarding(core, ports, |_| {});
    let (socket, _stop) = serve_service(dir.path(), service).await;
    let c = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
        .await
        .unwrap();
    let mut pages = Vec::new();
    for id in ids {
        pages.push(
            page_typed(&c.client, "Person", FORM_RECORD, id, "", 0)
                .await
                .unwrap(),
        );
    }
    let list = page_typed(&c.client, "Person", FORM_ROWS, "all", "", 0)
        .await
        .unwrap();
    (pages, list)
}

fn names(rows: &[Row]) -> Vec<&str> {
    rows.iter().map(|r| field(r, "name")).collect()
}

fn nothing(page: &Shown) -> bool {
    page.rows.is_empty() && page.may.is_empty() && page.total.is_none() && page.next.is_empty()
}

/// P2: whatever is no person for this asker - a profile, an unknown or malformed id, a hidden one - gets one and the same answer.
#[tokio::test(flavor = "current_thread")]
async fn every_id_that_is_not_a_person_for_the_asker_gets_the_same_answer() {
    LocalSet::new()
        .run_until(async {
            let (hidden, _) = account_of("Tariq Lindqvist");
            let (soo_jin, card) = account_of("Soo-jin Marchetti");
            let profiles: Vec<String> = sample_profiles().iter().map(|p| urn(p.id)).collect();
            let mut ids = profiles.clone();
            ids.extend(
                [
                    "urn:uuid:01900000-0000-7000-8000-0000000000ee",
                    "mailto:soo-jin@example.org",
                    "https://example.org/soo-jin",
                    "not an id",
                    "all",
                    "",
                ]
                .map(str::to_owned),
            );
            ids.push(hidden.trim_start_matches("urn:uuid:").to_owned());
            ids.push(hidden.clone());
            let (pages, list) =
                through_the_door(seeded().await, hidden.clone(), (card, "none"), &ids).await;
            for (id, page) in ids.iter().zip(&pages) {
                assert!(nothing(page), "{id}: {:?}", page.rows);
            }
            // no profile ever comes out of a read of the persons, and the hidden one is not in the list
            assert!(list.rows.iter().any(|r| r.0 == soo_jin));
            for row in &list.rows {
                assert!(!profiles.contains(&row.0) && row.0 != hidden, "{}", row.0);
                assert_eq!(field(row, "type"), "Person");
                assert!(row.1.is_empty(), "nothing to run on a person");
            }
            assert_eq!(list.rows.len(), 3);
            assert_eq!(list.total, None, "a struck record takes the count");
            assert_eq!(
                list.answered, "Person",
                "the echo of the entry that answered"
            );
        })
        .await;
}

/// P3: the name is the display name of the describing profile (the same as in the list of profiles); a card of a device names
/// nobody, a contact is no person.
#[tokio::test(flavor = "current_thread")]
async fn the_name_of_a_person_is_the_label_of_its_profile() {
    LocalSet::new()
        .run_until(async {
            let me = sample_anchor().urn();
            let (pages, list) = through_the_door(
                Arc::new(SampleRepo::new()),
                String::new(),
                (String::new(), "none"),
                std::slice::from_ref(&me),
            )
            .await;
            let labels: Vec<String> = sample_profiles()
                .iter()
                .filter(|p| p.listed() && p.describes.as_deref() == Some(me.as_str()))
                .map(|p| ListRow::project(p, None).label)
                .collect();
            assert!(labels.contains(&field(&pages[0].rows[0], "name").to_owned()));
            assert_eq!(
                names(&list.rows),
                [
                    "Amara Z.",
                    "Assistent Sol",
                    "Soo-jin Marchetti",
                    "Tariq Lindqvist"
                ]
            );
            assert_eq!(list.total, Some(4));
            let marked: Vec<&str> = list
                .rows
                .iter()
                .filter(|r| field(r, "mark") == "core.ai")
                .map(|r| field(r, "name"))
                .collect();
            assert_eq!(marked, ["Assistent Sol"]);
        })
        .await;
}

/// P4: the name comes from another record, so that record's visibility counts: hidden profile (its `label`, its `name`, or the
/// whole record) = the person is answered like an unknown one.
#[tokio::test(flavor = "current_thread")]
async fn a_hidden_profile_hides_the_name_like_an_unknown_id() {
    LocalSet::new()
        .run_until(async {
            let (account, card) = account_of("Soo-jin Marchetti");
            let unknown = "urn:uuid:01900000-0000-7000-8000-0000000000ee".to_owned();
            let ids = [account.clone(), unknown];
            let cases = [
                (String::new(), (card.clone(), "label")),
                (String::new(), (card.clone(), "name")),
                (card.clone(), (String::new(), "none")),
            ];
            for (unread, covered) in cases {
                let (pages, list) = through_the_door(seeded().await, unread, covered, &ids).await;
                assert!(nothing(&pages[0]) && nothing(&pages[1]));
                assert!(!names(&list.rows).contains(&"Soo-jin Marchetti"));
                assert!(!list.rows.iter().any(|r| r.0 == account));
            }
            // counter-proof: nothing hidden, the same ask shows the name
            let (pages, _) =
                through_the_door(seeded().await, String::new(), (card, "none"), &ids).await;
            assert_eq!(names(&pages[0].rows), ["Soo-jin Marchetti"]);
        })
        .await;
}

/// The read words of the kind, as a command: `get` finds persons only, and `list` and `search` count what the asker is shown.
#[tokio::test(flavor = "current_thread")]
async fn the_read_words_answer_for_persons_only() {
    LocalSet::new()
        .run_until(async {
            let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
            let repo = seeded().await;
            let owner = Owner::read(&*repo).await.unwrap();
            let (hidden, _) = account_of("Tariq Lindqvist");
            let (soo_jin, card) = account_of("Soo-jin Marchetti");
            let veil = Veil {
                owner: PersonRules::new(owner.clone()),
                unread: hidden.clone(),
                covered: (String::new(), "none"),
            };
            let ports = Ports::new(OsUserIsPerson, owner.clone());
            let core = PersonCore::with_rules(repo, owner, Box::new(veil));
            let service = PersonService::guarding(core, ports, |_| {});
            let (socket, _stop) = serve_service(dir.path(), service).await;
            let c = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let found = invoke(&c.client, "people.get", &soo_jin, &[]).await;
            assert!(!found.failed && found.record == soo_jin, "{found:?}");
            // a profile, an unknown text and a person this asker may not see: one answer
            let unknown = "urn:uuid:01900000-0000-7000-8000-0000000000ee";
            for id in [card.as_str(), unknown, "mailto:a@example.org", &hidden] {
                let a = invoke(&c.client, "people.get", id, &[]).await;
                assert!(a.failed && a.record.is_empty(), "{id}: {a:?}");
                assert!(a.kind.ends_with("unknown-record"), "{id}: {a:?}");
            }
            let listed = invoke(&c.client, "people.list", "", &[]).await;
            assert_eq!(listed.text, "people-list:3", "{listed:?}");
            let one = invoke(&c.client, "people.list", "", &[("limit", "1")]).await;
            assert_eq!(one.text, "people-list:1:more", "{one:?}");
            let soo = invoke(&c.client, "people.search", "", &[("text", "soo-jin")]).await;
            assert_eq!(soo.text, "people-search:1", "{soo:?}");
            for text in ["Tariq", "John"] {
                let none = invoke(&c.client, "people.search", "", &[("text", text)]).await;
                assert_eq!(none.text, "people-search:0", "{text}: {none:?}");
            }
        })
        .await;
}
