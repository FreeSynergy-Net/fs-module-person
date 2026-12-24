//! What a neighbour module reads of the person module: the published kinds `Person` and `PersonFacts` for the modules the list
//! names, and nothing else.
//!
//! Pattern: Scenario test over the read link (`Readable::reader_for`); every refusal is a counter-proof against widening it.
//! Who gets a link at all (a listed holder against an unlisted one) is the root's, tested in `tests/neighbours_linked.rs`.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use std::sync::Arc;

use fs_kernel_interfaces::decision::Answer;
use fs_kernel_interfaces::module::{Actor, Page, PageQuery, Refusal};
use fs_kernel_interfaces::object::Keyed as _;
use fs_kernel_interfaces::object::{Dispatch, Link};
use fs_kernel_person_directory::PersonFactsAnswer;
use fs_kernel_rights::{KeptRecord, check_record_kinds};
use fs_kernel_types::{BasicValue as _, CheckedName as _, CommandKey, KindName, PersonRef};
use fs_kernel_way::Caller;
use fs_objects::{By, TursoStore};
use fs_person::{
    MeRepo as _, NewProfile, PersonStore, ProfileRepo as _, ProfileWrite as _, SampleRepo,
};
use fs_rpc::{KindSet, Made, ProviderName, Reader, ReaderList, RecordKinds as _, Start};
use tokio::task::LocalSet;

use crate::published::{Accounts, PersonKinds};
use crate::{FORM_RECORD, FORM_ROWS, PersonService, build_over};
use fs_kernel_person_directory::facts_wire::to_text;

const GROUP: &str = "group";
const BEN: &str = "urn:uuid:01900000-0000-7000-8000-0000000000bb";

fn me() -> Caller {
    Caller::made_up("1000", None)
}

fn started() -> Start {
    Start::new(crate::test_data::unused_data(), |_: &Caller| Actor::Person).with_self_caller(me())
}

type Stored = PersonService<PersonStore<TursoStore>>;

/// A built module: the owner (born) and one other person, Ben, whose card names an account.
async fn built() -> (Stored, PersonRef) {
    let repo = Arc::new(PersonStore(TursoStore::open_in_memory().await.unwrap()));
    // A start never births "me": the person of the installation is there before the start (as after its first act, `me.create`).
    repo.create_me_as(fs_person::Anchor::new().stating(fs_person::ActorKind::Human))
        .await
        .unwrap();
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

/// The kinds as the door names them.
fn names(words: &[&str]) -> Vec<KindName> {
    words
        .iter()
        .map(|w| KindName::parse(w).expect("a kind"))
        .collect()
}

async fn read(link: &Reader, kind: &str, form: &str, scope: &str) -> Result<Page, Refusal> {
    let mut query = PageQuery::default();
    form.clone_into(&mut query.form);
    scope.clone_into(&mut query.scope);
    link.page(&KindName::parse(kind).expect("a kind"), query)
        .await
}

fn facts_of(page: &Page) -> Vec<(String, String)> {
    let one = |r: &fs_kernel_interfaces::module::RecordView| {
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
                    to_text(&PersonFactsAnswer::until_seat_rule(Answer::No))
                )]
            );
            let bens = read(&group, "PersonFacts", FORM_RECORD, &format!("facts:{BEN}")).await;
            assert_eq!(
                facts_of(&bens.unwrap()),
                [(
                    format!("facts:{BEN}"),
                    to_text(&PersonFactsAnswer::unknown())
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
            assert_eq!(group.kinds(), names(&["Person", "PersonFacts"]));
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
                assert_eq!(
                    (no.kind().key(), no.status().code()),
                    ("forbidden", 403),
                    "{kind}"
                );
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
            assert_eq!(people.kinds(), names(&["Person"]));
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
    use fs_kernel_interfaces::object::Command as Order;
    LocalSet::new()
        .run_until(async {
            let (service, _) = built().await;
            let group = link(&service, GROUP, &["Person", "PersonFacts"]);
            let sent = group
                .send(Order::new(
                    KindName::parse("Person").expect("a kind"),
                    "Create",
                    &CommandKey::parse("me.create").expect("a key"),
                ))
                .await;
            assert!(sent.is_err());
        })
        .await;
}

/// The conformance kit of `RecordKinds` over the records of a seeded store: every account is a `Person`, its `facts:` id is
/// `PersonFacts`, every profile id (a card of Ben, and a card that describes the id of another card) is `Profile`; the kit says
/// one id is never two kinds and `kind_of` never says another kind than the one kept.
#[tokio::test(flavor = "current_thread")]
async fn the_record_kinds_pass_the_conformance_kit() {
    use fs_kernel_types::BasicValue as _;
    LocalSet::new()
        .run_until(async {
            let repo = Arc::new(PersonStore(TursoStore::open_in_memory().await.unwrap()));
            // A start never births "me": the person of the installation is there before the start (as after its first act, `me.create`).
            repo.create_me_as(fs_person::Anchor::new().stating(fs_person::ActorKind::Human))
                .await
                .unwrap();
            let service = build_over(repo.clone(), &started()).await.unwrap();
            let owner = service.me().expect("born");
            let by = By::new(owner.id.canonical(), owner.clone());
            let mut ben = NewProfile::named("Ben");
            ben.describes = Some(BEN.to_owned());
            let ben = repo.create_profile(&by, ben).await.unwrap();
            // a card that describes the id of a profile: the one real way for an account to collide with a profile id
            let mut odd = NewProfile::named("Odd");
            odd.describes = Some(format!("urn:uuid:{}", ben.id));
            repo.create_profile(&by, odd).await.unwrap();
            let kinds = PersonKinds::new(Accounts::default());
            kinds.accounts().refresh(&*repo).await.unwrap();
            let kind = |k: &str| KindName::parse(k).unwrap();
            let mut kept = Vec::new();
            for profile in repo.page(0, 50).await.unwrap() {
                let id = format!("urn:uuid:{}", profile.id);
                kept.push(KeptRecord::new(&id, kind("Profile")));
            }
            let accounts = [owner.id.canonical(), BEN.to_owned()];
            for account in accounts {
                kept.push(KeptRecord::new(
                    &format!("facts:{account}"),
                    kind("PersonFacts"),
                ));
                kept.push(KeptRecord::new(&account, kind("Person")));
            }
            assert_eq!(check_record_kinds(&kinds, &kept), Ok(()));
            // the account spelled like a profile id is no person and has no facts
            let clash = format!("urn:uuid:{}", ben.id);
            assert_eq!(kinds.kind_of(&clash), None);
            assert_eq!(kinds.kind_of(&format!("facts:{clash}")), None);
        })
        .await;
}
