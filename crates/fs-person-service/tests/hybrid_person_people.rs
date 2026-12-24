//! S3 of CUT-person-hybrid (local part): the persons as the host's unit shows them to the owner. Pattern: Conformance kit (one row
//! per way a person comes to be, is named and is marked; the order of what is shown).
#![allow(clippy::result_large_err)]

mod at_support;
mod common;

use common::host_world::{CREATE, KIND, World, describing, rt, world};
use fs_kernel_interfaces::decision::Answer;
use fs_person_service::natives::{PersonView, known};

fn persons(w: &World) -> Vec<PersonView> {
    rt().block_on(known(&w.unit)).expect("the persons")
}

fn mark(w: &World, id: &str, to: &str) {
    let seen = w.revision(id);
    w.run_on_with(KIND, id, Some(&seen), &[("to", to), ("reason", "checked")])
        .expect("marked");
}

#[test]
fn the_anchor_alone_is_one_unnamed_person() {
    let w = world(true);
    let all = persons(&w);
    assert_eq!(all.len(), 1);
    assert_eq!(
        (all[0].account.as_str(), all[0].name.as_deref()),
        (w.anchor.as_str(), None)
    );
}

#[test]
fn without_the_anchor_there_is_no_person() {
    assert_eq!(persons(&world(false)).len(), 0);
}

#[test]
fn a_profile_that_describes_nobody_is_no_person() {
    let w = world(true);
    w.profile("Loose");
    assert_eq!(persons(&w).len(), 1, "only the anchor");
}

#[test]
fn me_born_by_me_create_is_named_by_its_first_profile_and_says_human() {
    let w = world(false);
    let me = w.run(CREATE, &[("name", "Ada")]).unwrap().record;
    let all = persons(&w);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].account, me);
    assert_eq!(all[0].name.as_deref(), Some("Ada"));
    assert_eq!(all[0].agent, Answer::No);
}

#[test]
fn an_account_the_profiles_describe_is_a_person_named_by_the_first_in_name_order() {
    let w = world(true);
    let account = "urn:uuid:00000000-0000-0000-0000-0000000000cc";
    describing(&w, "Zed", account);
    describing(&w, "Amy", account);
    let all = persons(&w);
    let found = all.iter().find(|p| p.account == account).expect("a person");
    assert_eq!(found.name.as_deref(), Some("Amy"));
    assert_eq!(all.len(), 2, "the anchor and the described account");
}

#[test]
fn the_persons_come_in_the_order_of_what_is_shown_named_first_by_name() {
    let w = world(true);
    describing(&w, "bea", "urn:uuid:00000000-0000-0000-0000-0000000000d2");
    describing(&w, "Ada", "urn:uuid:00000000-0000-0000-0000-0000000000d1");
    let names: Vec<Option<String>> = persons(&w).into_iter().map(|p| p.name).collect();
    assert_eq!(names, vec![None, Some("Ada".into()), Some("bea".into())]);
}

#[test]
fn a_trashed_profile_names_nobody_any_more() {
    let w = world(true);
    let account = "urn:uuid:00000000-0000-0000-0000-0000000000ee";
    let id = describing(&w, "Gone", account);
    let seen = w.revision(&id);
    w.run_on("person.delete", &id, Some(&seen))
        .expect("deleted");
    assert!(persons(&w).iter().all(|p| p.account != account));
}

#[test]
fn the_kind_of_an_account_is_the_kind_its_profiles_agree_on() {
    let w = world(true);
    let account = "urn:uuid:00000000-0000-0000-0000-0000000000ff";
    let (a, b) = (describing(&w, "A", account), describing(&w, "B", account));
    mark(&w, &a, "core.ai");
    let agent = |w: &World| {
        persons(w)
            .into_iter()
            .find(|p| p.account == account)
            .unwrap()
            .agent
    };
    assert_eq!(agent(&w), Answer::Open, "one says, one is silent");
    mark(&w, &b, "core.ai");
    assert_eq!(agent(&w), Answer::Yes);
}
