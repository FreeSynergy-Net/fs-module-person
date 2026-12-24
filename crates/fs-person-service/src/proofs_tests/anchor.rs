//! The anchor ("me") is proven like any person, and every root that is not the owner is refused over a store that HOLDS the
//! records it asks for.
//!
//! Pattern: Scenario test; each refusal stands next to the same ask of the owner that passes, so it cannot pass for want of data.

use std::sync::Arc;

use fs_kernel_interfaces::module::{Actor, Context, ModuleRead as _, PageQuery, TargetType};
use fs_kernel_interfaces::object::{Dispatch, Redeem};
use fs_kernel_types::PersonRef;
use fs_kernel_way::Caller;
use fs_objects::TursoStore;
use fs_person::PersonStore;
use fs_rpc::{AllBots, Start};
use tokio::task::LocalSet;

use super::{
    NEIGHBOUR, asker, built, built_with_store, me, owner_urn, prove, redeemer, refused, sight,
    started,
};
use crate::{FORM_RECORD, Owner, PersonCore, PersonService, build_over};

fn context(service: &PersonService<PersonStore<TursoStore>>) -> Context {
    let seat = service.guarded.ports().seat(&me(), None);
    seat.expect("a seat").context()
}

/// How many records the module itself (no door) draws for `who` as the single record of `id`.
async fn shown(core: &PersonCore<PersonStore<TursoStore>>, who: &Context, id: &str) -> usize {
    let mut query = PageQuery::default();
    FORM_RECORD.clone_into(&mut query.form);
    query.source_type = TargetType::parse("Person");
    id.clone_into(&mut query.scope);
    core.page(who, query).await.unwrap().records.len()
}

#[tokio::test(flavor = "current_thread")]
async fn the_owner_proves_her_anchor_and_it_is_redeemed_once() {
    LocalSet::new()
        .run_until(async {
            let (service, _, owner) = built().await;
            let anchor = owner_urn(&owner);
            let (link, over) = (redeemer(&service, NEIGHBOUR), asker(&service));
            let proof = prove(&over, "Person", &anchor).await.unwrap();
            let redeem = Redeem::new(proof, sight("Person", &anchor), Actor::Person, owner);
            let got = link.redeem(redeem.clone()).await.unwrap();
            assert_eq!(got, sight("Person", &anchor));
            refused(link.redeem(redeem).await, "not-shown", 403);
        })
        .await;
}

#[tokio::test(flavor = "current_thread")]
async fn a_bot_root_over_the_same_store_proves_nothing() {
    LocalSet::new()
        .run_until(async {
            let (service, ben, owner, repo) = built_with_store().await;
            let start = Start::new(crate::test_data::unused_data(), AllBots).with_self_caller(me());
            let bots = build_over(repo.clone(), &start).await.unwrap();
            let over = asker(&bots);
            // The door refuses a bot seat by its profile; the module behind it must show a bot nothing either.
            let core = PersonCore::new(repo.clone(), Owner::read(&*repo).await.unwrap());
            let (person, bot) = (context(&service), context(&bots));
            for record in [ben, owner_urn(&owner)] {
                assert!(prove(&asker(&service), "Person", &record).await.is_ok());
                refused(prove(&over, "Person", &record).await, "not-shown", 403);
                assert_eq!(shown(&core, &person, &record).await, 1);
                assert_eq!(shown(&core, &bot, &record).await, 0);
            }
        })
        .await;
}

#[tokio::test(flavor = "current_thread")]
async fn another_person_proves_nothing() {
    LocalSet::new()
        .run_until(async {
            let (_, ben, owner, repo) = built_with_store().await;
            let mut stranger = owner.clone();
            stranger.id =
                fs_kernel_types::BasicValue::parse("urn:uuid:01900000-0000-7000-8000-0000000000ff")
                    .unwrap();
            // the rules know the stored owner, the connections of this root act for somebody else
            let mine = Owner::read(&*repo).await.unwrap();
            let ports = started().ports_with(move |_: &Caller| Some(stranger.clone()));
            let core = PersonCore::new(repo, mine);
            let service = PersonService::guarding(core, ports, |_| {}).proving();
            let over = asker(&service);
            for record in [ben, owner_urn(&owner)] {
                refused(prove(&over, "Person", &record).await, "not-shown", 403);
            }
        })
        .await;
}

/// Before the birth the connections already act for the reserved anchor; it is not stored, so it is nobody's record.
#[tokio::test(flavor = "current_thread")]
async fn an_anchor_that_is_not_born_is_not_proven() {
    LocalSet::new()
        .run_until(async {
            let repo = Arc::new(PersonStore(TursoStore::open_in_memory().await.unwrap()));
            let no_birth = Start::new(crate::test_data::unused_data(), |_: &Caller| Actor::Person);
            let service = build_over(repo, &no_birth).await.unwrap();
            let reserved: PersonRef = context(&service).person().clone();
            let over = asker(&service);
            let answer = prove(&over, "Person", &owner_urn(&reserved)).await;
            refused(answer, "not-shown", 403);
        })
        .await;
}
