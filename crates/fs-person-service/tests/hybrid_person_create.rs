//! S2 of CUT-person-hybrid: `me.create` as a native of the host. Pattern: Conformance kit (one row per way the word answers; the
//! anchor and the first profile are read back through the host's own unit).
#![allow(clippy::result_large_err)]

mod at_support;
mod common;

use common::host_world::{CREATE, refused, rt, world};
use fs_kernel_interfaces::object::KindName;
use fs_kernel_types::CheckedName as _;
use fs_object_host::Trashed;

#[test]
fn the_first_call_births_me_and_its_first_profile() {
    let w = world(false);
    let done = w.run(CREATE, &[("name", "Ada")]).expect("born");
    assert_eq!(done.text, "me-created");
    let me = rt()
        .block_on(w.unit.anchor(&KindName::parse("Person").unwrap()))
        .unwrap()
        .expect("the anchor");
    assert_eq!(done.record, me.stored.id);
    let describing = rt()
        .block_on(w.unit.referencing(
            &KindName::parse("ContactProfile").unwrap(),
            "describes",
            &me.stored.id,
            Trashed::With,
        ))
        .unwrap();
    assert_eq!(describing.len(), 1, "one profile describes me");
}

#[test]
fn the_same_call_again_is_me_exists_and_writes_no_second_profile() {
    let w = world(false);
    let first = w.run(CREATE, &[("name", "Ada")]).unwrap();
    let again = w.run(CREATE, &[("name", "Ada")]).expect("idempotent");
    assert_eq!(
        (again.text.as_str(), &again.record),
        ("me-exists", &first.record)
    );
    let all = rt()
        .block_on(w.unit.referencing(
            &KindName::parse("ContactProfile").unwrap(),
            "describes",
            &first.record,
            Trashed::With,
        ))
        .unwrap();
    assert_eq!(all.len(), 1);
}

#[test]
fn a_bare_call_is_answered_only_where_me_exists() {
    let w = world(false);
    let said = refused(w.run(CREATE, &[]));
    assert!(said.contains("name-required"), "{said}");
    w.run(CREATE, &[("name", "Ada")]).unwrap();
    assert_eq!(w.run(CREATE, &[]).expect("a repeat").text, "me-exists");
}

#[test]
fn an_empty_name_and_a_record_are_refused() {
    let w = world(false);
    let said = refused(w.run(CREATE, &[("name", "  ")]));
    assert!(said.contains("bad-arguments"), "{said}");
}
