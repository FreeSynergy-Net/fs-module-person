//! The kit rows for the kind `people` (RN-6): what it declares, what it answers, and that nothing but a person comes out of it.
//!
//! Pattern: Contract test (the rows of `fs-module`) + Scenario test over the real core and the real door.
#![cfg(unix)]

mod common;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use common::{Row, Shown, field, page_with, seeded, serve_service};
use fs_interfaces::formsource_capnp::form_source;
use fs_interfaces::function_sets::FunctionSets;
use fs_interfaces::module::{Ask, Context, HiddenReason, ModuleRead as _, RightsRules, Verdict};
use fs_module::{CommandKind, check_kind_names, check_sets, read_commands, read_kinds};
use fs_objects::{By, TursoStore};
use fs_person::{
    Anchor, MeRepo as _, Naming, NewProfile, Person, PersonRepo, PersonStore, ProfilePatch,
    ProfileWrite as _, Row as ListRow, SampleRepo, sample_anchor, sample_profiles, type_registry,
};
use fs_person_service::{FORM_PEOPLE, FORM_PERSON, Owner, PersonCore, PersonRules, PersonService};
use fs_rpc::{OsUserIsPerson, Ports};
use tokio::task::LocalSet;

const COMMANDS: &str = include_str!("../../../catalog/commands.json");

#[test]
fn the_people_kind_keeps_the_kit_rows() {
    let kinds = read_kinds(COMMANDS).unwrap();
    let commands = read_commands(COMMANDS, |_| CommandKind::Record).unwrap();
    assert_eq!(kinds.len(), 1);
    let people = &kinds[0];
    assert_eq!(people.kind, "people");
    assert_eq!(people.object.as_deref(), Some("Person"));
    assert_eq!(people.names.as_deref(), Some("name"));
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

impl RightsRules for Veil {
    fn may(&self, ask: &Ask<'_>) -> Verdict {
        if ask.record == Some(self.unread.as_str()) {
            return Verdict::deny("veiled");
        }
        self.owner.may(ask)
    }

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
    let c = fs_rpc::connect::<form_source::Client>(&socket)
        .await
        .unwrap();
    let mut pages = Vec::new();
    for id in ids {
        pages.push(page_with(&c.client, FORM_PERSON, id, "", 0).await.unwrap());
    }
    let list = page_with(&c.client, FORM_PEOPLE, "all", "", 0)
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

/// The name of "me", as a person of the module says it.
async fn named(repo: &PersonStore<TursoStore>) -> Option<String> {
    let known = Person::known(repo).await.unwrap();
    assert_eq!(known.len(), 1);
    match known[0].naming(|_| true) {
        Naming::Named(name) => Some(name.as_str().to_owned()),
        Naming::Unnamed => None,
        Naming::Withheld => panic!("nothing is withheld here"),
    }
}

/// The name is read from the profile that describes "me" (no copy), and every write of it is told on the feed.
#[tokio::test(flavor = "current_thread")]
async fn the_name_follows_the_profile_and_the_feed_says_so() {
    LocalSet::new()
        .run_until(async {
            let store = TursoStore::open_in_memory().await.unwrap();
            let repo = Arc::new(PersonStore(store));
            let anchor = Anchor::new();
            repo.create_me_as(anchor.clone()).await.unwrap();
            assert_eq!(named(&repo).await, None);
            let core = PersonCore::new(repo.clone(), Owner::read(&*repo).await.unwrap());
            let heard = Rc::new(RefCell::new(Vec::new()));
            let sink = heard.clone();
            core.feed(Box::new(move |c| sink.borrow_mut().push(c.object.clone())));
            let by = By::new(anchor.urn(), anchor.person_ref());
            let mut new = NewProfile::named("Ada");
            new.describes = Some(anchor.urn());
            let made = repo.create_profile(&by, new).await.unwrap();
            assert_eq!(named(&repo).await.as_deref(), Some("Ada"));
            let patch = ProfilePatch {
                name: Some("Ada L.".into()),
                ..ProfilePatch::default()
            };
            repo.update_profile(&by, made.id, patch).await.unwrap();
            assert_eq!(named(&repo).await.as_deref(), Some("Ada L."));
            repo.delete_profile(&by, made.id).await.unwrap();
            assert_eq!(named(&repo).await, None);
            for _ in 0..20 {
                tokio::task::yield_now().await;
            }
            let about = urn(made.id);
            assert_eq!(*heard.borrow(), [about.clone(), about.clone(), about]);
        })
        .await;
}
