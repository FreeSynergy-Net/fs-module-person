//! What a neighbour module can learn of a person: only what the owner was shown, once, and only over a redeem-only link.
//!
//! Pattern: Scenario test over the Capability `Proof`; every refusal is a counter-proof against widening the door.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use std::rc::Rc;
use std::sync::Arc;

use fs_kernel_interfaces::module::{Actor, PageQuery, Refusal, TargetType};
use fs_kernel_interfaces::object::Keyed as _;
use fs_kernel_interfaces::object::{Dispatch, Link, ObjectRef, Proof, ProofAsk, Redeem, Sight};
use fs_kernel_types::{CheckedName as _, KindName, PersonRef};
use fs_kernel_way::Caller;
use fs_objects::{By, TursoStore};
use fs_person::{
    MeRepo as _, NewProfile, PersonRepo, PersonStore, ProfileRepo as _, ProfileWrite, SampleRepo,
    sample_profiles,
};
use fs_rpc::handled::Handled;
use fs_rpc::{Linked, Made, Redeemer, Start};
use tokio::task::LocalSet;

use crate::{FORM_RECORD, PersonCore, PersonService, build_over};

mod anchor;

const NEIGHBOUR: &str = "group";
/// The account the card of Ben describes: the id of the person.
const BEN: &str = "urn:uuid:01900000-0000-7000-8000-0000000000bb";

type Asker<R> = Linked<Handled<PersonCore<R>>>;

fn me() -> Caller {
    Caller::made_up("1000", None)
}

fn started() -> Start {
    Start::new(crate::test_data::unused_data(), |_: &Caller| Actor::Person).with_self_caller(me())
}

type Stored = Arc<PersonStore<TursoStore>>;

/// A built module with one other person (a card that describes an account); that person's id and the owner.
async fn built() -> (PersonService<PersonStore<TursoStore>>, String, PersonRef) {
    let (service, ben, owner, _) = built_with_store().await;
    (service, ben, owner)
}

/// As [`built`], with the store, so that another root can be built over the SAME records.
async fn built_with_store() -> (
    PersonService<PersonStore<TursoStore>>,
    String,
    PersonRef,
    Stored,
) {
    let repo = Arc::new(PersonStore(TursoStore::open_in_memory().await.unwrap()));
    // A start never births "me": the person of the installation is there before the start (as after its first act, `me.create`).
    repo.create_me_as(fs_person::Anchor::new().stating(fs_person::ActorKind::Human))
        .await
        .unwrap();
    let service = build_over(repo.clone(), &started()).await.unwrap();
    let owner = service.me().expect("born");
    let by = By::new(owner_urn(&owner), owner.clone());
    let mut card = NewProfile::named("Ben");
    card.describes = Some(BEN.to_owned());
    repo.create_profile(&by, card).await.unwrap();
    let ben = BEN.to_owned();
    (service, ben, owner, repo)
}

fn owner_urn(owner: &PersonRef) -> String {
    use fs_kernel_types::BasicValue as _;
    owner.id.canonical()
}

fn sight(kind: &str, record: &str) -> Sight {
    Sight::new(
        &ObjectRef::new(KindName::parse(kind).unwrap(), record),
        "get",
    )
    .unwrap()
}

/// The program's own link to the module, as the person (or as whatever the root says the caller is). A proof lives only as
/// long as the link it was asked over.
fn asker<R: PersonRepo + 'static>(service: &PersonService<R>) -> Asker<R> {
    let seat = service.guarded.ports().seat(&me(), None).map(Rc::new);
    service.guarded.linked(seat)
}

async fn prove<R: PersonRepo + 'static>(
    over: &Asker<R>,
    kind: &str,
    record: &str,
) -> Result<Proof, Refusal> {
    over.prove(ProofAsk::new(sight(kind, record), NEIGHBOUR))
        .await
}

fn redeemer<R: PersonRepo + 'static>(service: &PersonService<R>, held_by: &str) -> Redeemer {
    let door = service.redeemable().expect("redeemable");
    door.redeemer_for(held_by, &me())
}

fn refused<T: std::fmt::Debug>(answer: Result<T, Refusal>, kind: &str, status: u16) {
    let no = answer.expect_err("refused");
    assert_eq!((no.kind().key(), no.status().code()), (kind, status));
}

#[tokio::test(flavor = "current_thread")]
async fn the_neighbour_redeems_a_shown_person_once() {
    LocalSet::new()
        .run_until(async {
            let (service, ben, owner) = built().await;
            let (link, over) = (redeemer(&service, NEIGHBOUR), asker(&service));
            assert_eq!(link.kinds(), [KindName::parse("Person").unwrap()]);
            let proof = prove(&over, "Person", &ben).await.unwrap();
            let redeem = Redeem::new(proof, sight("Person", &ben), Actor::Person, owner);
            let got = link.redeem(redeem.clone()).await.unwrap();
            assert_eq!(got, sight("Person", &ben));
            refused(link.redeem(redeem).await, "not-shown", 403);
        })
        .await;
}

#[tokio::test(flavor = "current_thread")]
async fn a_proof_is_good_for_nobody_else() {
    LocalSet::new()
        .run_until(async {
            let (service, ben, owner) = built().await;
            let mut stranger = owner.clone();
            stranger.id =
                fs_kernel_types::BasicValue::parse("urn:uuid:01900000-0000-7000-8000-0000000000ff")
                    .unwrap();
            let other = "urn:uuid:01900000-0000-7000-8000-000000000001";
            let wrong = [
                ("planning", sight("Person", &ben), Actor::Person, &owner),
                (NEIGHBOUR, sight("Person", other), Actor::Person, &owner),
                (NEIGHBOUR, sight("Profile", &ben), Actor::Person, &owner),
                (NEIGHBOUR, sight("Person", &ben), Actor::Bot, &owner),
                (NEIGHBOUR, sight("Person", &ben), Actor::Person, &stranger),
            ];
            let over = asker(&service);
            for (held_by, expected, actor, person) in wrong {
                let proof = prove(&over, "Person", &ben).await.unwrap();
                let redeem = Redeem::new(proof, expected, actor, person.clone());
                let link = redeemer(&service, held_by);
                refused(link.redeem(redeem).await, "not-shown", 403);
            }
        })
        .await;
}

#[tokio::test(flavor = "current_thread")]
async fn only_a_record_the_door_shows_is_proven() {
    LocalSet::new()
        .run_until(async {
            let (service, ben, owner, repo) = built_with_store().await;
            let unknown = "urn:uuid:01900000-0000-7000-8000-000000000001";
            let bare = ben.trim_start_matches("urn:uuid:");
            let over = asker(&service);
            let urn = owner_urn(&owner);
            let bare_anchor = urn.trim_start_matches("urn:uuid:");
            // a profile is never a person: neither the card of Ben nor a written-down contact is proven
            let card = repo.page(0, 10).await.unwrap()[0].id;
            let card = format!("urn:uuid:{card}");
            let by = By::new(urn.clone(), owner.clone());
            let contact = repo.create_profile(&by, NewProfile::named("Cleo")).await;
            let contact = format!("urn:uuid:{}", contact.unwrap().id);
            let mail = "mailto:ben@example.org";
            for record in [unknown, bare, "all", bare_anchor, &card, &contact, mail] {
                refused(prove(&over, "Person", record).await, "not-shown", 403);
            }
            refused(prove(&over, "Profile", &ben).await, "unsupported", 501);
        })
        .await;
}

#[tokio::test(flavor = "current_thread")]
async fn the_sample_data_prove_nothing() {
    LocalSet::new()
        .run_until(async {
            let sample = build_over(Arc::new(SampleRepo::new()), &started()).await;
            let sample = sample.unwrap();
            let shown = format!("urn:uuid:{}", sample_profiles()[0].id);
            let answer = prove(&asker(&sample), "Person", &shown).await;
            refused(answer, "unsupported", 501);
            assert_eq!(redeemer(&sample, NEIGHBOUR).kinds(), [] as [KindName; 0]);
        })
        .await;
}

#[tokio::test(flavor = "current_thread")]
async fn the_link_of_a_neighbour_only_redeems() {
    LocalSet::new()
        .run_until(async {
            let (service, ben, _) = built().await;
            let link = redeemer(&service, NEIGHBOUR);
            let mut query = PageQuery::default();
            FORM_RECORD.clone_into(&mut query.form);
            query.source_type = TargetType::parse("Person");
            query.scope = ben;
            refused(
                link.page(&KindName::parse("Person").unwrap(), query).await,
                "forbidden",
                403,
            );
        })
        .await;
}
