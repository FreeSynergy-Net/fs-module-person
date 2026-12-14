//! What a neighbour module reads of the person module: the published kinds `Person` and `PersonFacts` for the modules the list
//! names, and nothing else.
//!
//! Pattern: Scenario test over the read link (`Readable::reader_for`); every refusal is a counter-proof against widening it.
//! Who gets a link at all (a listed holder against an unlisted one) is the root's, tested in `tests/neighbours_linked.rs`.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use std::sync::Arc;

use fs_interfaces::module::{Actor, Page, PageQuery, Refusal};
use fs_interfaces::object::{Dispatch, Link};
use fs_objects::{By, TursoStore};
use fs_person::{NewProfile, PersonStore, ProfileWrite as _, SampleRepo};
use fs_rpc::{Caller, KindSet, Made, ProviderName, Reader, ReaderList, Start};
use fs_types::{BasicValue as _, CheckedName as _, KindName, PersonRef};
use tokio::task::LocalSet;

use crate::{FORM_RECORD, FORM_ROWS, PersonService, build_over};

const GROUP: &str = "group";
const BEN: &str = "urn:uuid:01900000-0000-7000-8000-0000000000bb";

fn me() -> Caller {
    Caller::new("1000", None)
}

fn started() -> Start {
    Start::new("unused", |_: &Caller| Actor::Person).with_self_caller(me())
}

type Stored = PersonService<PersonStore<TursoStore>>;

/// A built module: the owner (born) and one other person, Ben, whose card names an account.
async fn built() -> (Stored, PersonRef) {
    let repo = Arc::new(PersonStore(TursoStore::open_in_memory().await.unwrap()));
    let service = build_over(repo.clone(), &started()).await.unwrap();
    let owner = service.me().expect("born");
    let by = By::new(owner.id.canonical(), owner.clone());
    let mut card = NewProfile::named("Ben");
    card.describes = Some(BEN.to_owned());
    repo.create_profile(&by, card).await.unwrap();
    (service, owner)
}

fn kinds(names: &[&str]) -> KindSet {
    KindSet::of(names.iter().map(|n| KindName::parse(n).unwrap()))
}

/// The link the root would hand `holder` (it asks the list itself; see `tests/neighbours_linked.rs`).
fn link(service: &Stored, holder: &str, reads: &[&str]) -> Reader {
    let held_by = ProviderName::parse(holder).unwrap();
    let door = service.readable().expect("readable");
    door.reader_for(&held_by, &kinds(reads), &me())
}

async fn read(link: &Reader, kind: &str, form: &str, scope: &str) -> Result<Page, Refusal> {
    let mut query = PageQuery::default();
    form.clone_into(&mut query.form);
    scope.clone_into(&mut query.scope);
    link.page(kind, query).await
}

fn facts_of(page: &Page) -> Vec<(String, String)> {
    let one = |r: &fs_interfaces::module::RecordView| {
        let value = r.values.iter().find(|v| v.path == "facts");
        (
            r.id.clone(),
            value.map(|v| v.text.clone()).unwrap_or_default(),
        )
    };
    page.records.iter().map(one).collect()
}

#[tokio::test(flavor = "current_thread")]
async fn the_shipped_list_names_the_group_module_and_nobody_else() {
    LocalSet::new()
        .run_until(async {
            let (service, _) = built().await;
            let readers = service.readers();
            assert!(readers.allows(&ProviderName::parse(GROUP).unwrap()));
            for other in ["intruder", "groups", "grou", "person"] {
                assert!(
                    !readers.allows(&ProviderName::parse(other).unwrap()),
                    "{other}"
                );
            }
            assert_eq!(*readers, ReaderList::parse([GROUP]).unwrap());
        })
        .await;
}

#[tokio::test(flavor = "current_thread")]
async fn the_sample_data_name_no_reader() {
    LocalSet::new()
        .run_until(async {
            let sample = build_over(Arc::new(SampleRepo::new()), &started()).await;
            assert!(sample.unwrap().readers().is_empty());
        })
        .await;
}

/// A listed holder reads the persons, with their names, and the facts of each.
#[tokio::test(flavor = "current_thread")]
async fn a_listed_holder_reads_the_persons_and_their_facts() {
    LocalSet::new()
        .run_until(async {
            let (service, owner) = built().await;
            let group = link(&service, GROUP, &["Person", "PersonFacts"]);
            let people = read(&group, "Person", FORM_ROWS, "all").await.unwrap();
            let named: Vec<_> = people.records.iter().map(|r| r.id.clone()).collect();
            assert_eq!(people.records.len(), 2, "{named:?}");
            let ben = people.records.iter().find(|r| r.id == BEN).expect("Ben");
            assert!(
                ben.values.iter().any(|v| v.text == "Ben"),
                "the name of a person is published with it: {ben:?}"
            );
            let me = owner.id.canonical();
            let mine = read(&group, "PersonFacts", FORM_RECORD, &format!("facts:{me}")).await;
            assert_eq!(
                facts_of(&mine.unwrap()),
                [(
                    format!("facts:{me}"),
                    "agent=no supervised=unknown".to_owned()
                )]
            );
            let bens = read(&group, "PersonFacts", FORM_RECORD, &format!("facts:{BEN}")).await;
            assert_eq!(
                facts_of(&bens.unwrap()),
                [(
                    format!("facts:{BEN}"),
                    "agent=unknown supervised=unknown".to_owned()
                )]
            );
        })
        .await;
}

/// Nothing is invented and nothing but the two kinds goes out: a stranger, a profile, the other kinds, the wrong scopes.
#[tokio::test(flavor = "current_thread")]
async fn nothing_but_persons_and_their_facts_goes_out() {
    LocalSet::new()
        .run_until(async {
            let (service, owner) = built().await;
            let group = link(&service, GROUP, &["Person", "PersonFacts", "Profile"]);
            assert_eq!(group.kinds(), ["Person", "PersonFacts"]);
            let me = owner.id.canonical();
            let stranger = "urn:uuid:01900000-0000-7000-8000-0000000000ff";
            for scope in [
                format!("facts:{stranger}"),
                format!("facts:{me}x"),
                "facts:".to_owned(),
                me.clone(), // a person's id is no facts record
                String::new(),
            ] {
                let page = read(&group, "PersonFacts", FORM_RECORD, &scope)
                    .await
                    .unwrap();
                assert!(page.records.is_empty(), "{scope:?}: {page:?}");
            }
            // a profile is never a person
            let rows = read(&group, "Person", FORM_ROWS, "all").await.unwrap();
            assert!(
                rows.records.iter().all(|r| r.id == me || r.id == BEN),
                "{rows:?}"
            );
            let facts_id = format!("facts:{me}");
            let none = read(&group, "Person", FORM_RECORD, &facts_id)
                .await
                .unwrap();
            assert!(none.records.is_empty(), "a facts id is no person: {none:?}");
            // what the holder did not read, or the module does not publish, is refused at the link
            for kind in ["Profile", "Other"] {
                let no = read(&group, kind, FORM_ROWS, "all")
                    .await
                    .expect_err("not read");
                assert_eq!((no.kind.as_str(), no.status), ("forbidden", 403), "{kind}");
            }
        })
        .await;
}

/// A holder that reads only the persons gets no facts, and the other way round.
#[tokio::test(flavor = "current_thread")]
async fn a_holder_gets_the_kinds_it_reads_only() {
    LocalSet::new()
        .run_until(async {
            let (service, owner) = built().await;
            let me = owner.id.canonical();
            let people = link(&service, GROUP, &["Person"]);
            assert_eq!(people.kinds(), ["Person"]);
            let scope = format!("facts:{me}");
            assert!(
                read(&people, "PersonFacts", FORM_RECORD, &scope)
                    .await
                    .is_err()
            );
            let facts = link(&service, GROUP, &["PersonFacts"]);
            assert!(read(&facts, "Person", FORM_ROWS, "all").await.is_err());
        })
        .await;
}

/// A link of a module that is read only: it sends nothing.
#[tokio::test(flavor = "current_thread")]
async fn the_link_of_a_neighbour_changes_nothing() {
    use fs_interfaces::object::Command as Order;
    LocalSet::new()
        .run_until(async {
            let (service, _) = built().await;
            let group = link(&service, GROUP, &["Person", "PersonFacts"]);
            let sent = group
                .send(Order::new("Person", "Create", "me.create"))
                .await;
            assert!(sent.is_err());
        })
        .await;
}
