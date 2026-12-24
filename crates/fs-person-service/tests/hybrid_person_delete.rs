//! S2 of CUT-person-hybrid: `person.delete` as a native of the host. Pattern: Conformance kit (one row per way the word answers;
//! the trash is read back through the host's own unit).
#![allow(clippy::result_large_err)]

mod at_support;
mod common;

use common::host_world::{CHOOSE, DELETE, World, refused, rt, world};
use fs_record_words::RecordUnit as _;

fn trashed(w: &World, id: &str) -> bool {
    rt().block_on(w.unit.scoped(&w.kind.kind).get(id))
        .unwrap()
        .expect("the record")
        .trashed
}

#[test]
fn a_profile_goes_to_the_trash_under_the_revision_the_caller_saw() {
    let w = world(true);
    let id = w.profile("Ada");
    let seen = w.revision(&id);
    let done = w.run_on(DELETE, &id, Some(&seen)).expect("deleted");
    assert_eq!(done.text, "profile-deleted");
    assert!(trashed(&w, &id));
}

#[test]
fn a_call_without_the_revision_or_with_a_stale_one_changes_nothing() {
    let w = world(true);
    let id = w.profile("Ada");
    let said = refused(w.run_on(DELETE, &id, None));
    assert!(said.contains("expect") || said.contains("bad"), "{said}");
    assert!(!trashed(&w, &id));
    let said = refused(w.run_on(DELETE, &id, Some("0-stale")));
    assert!(said.contains("onflict") || said.contains("409"), "{said}");
    assert!(!trashed(&w, &id));
}

#[test]
fn the_profile_of_me_and_me_itself_are_never_deleted() {
    let w = world(true);
    let id = w.profile("Ada");
    w.run(CHOOSE, &[("id", &id)]).unwrap();
    let seen = w.revision(&id);
    let said = refused(w.run_on(DELETE, &id, Some(&seen)));
    assert!(said.contains("422") || said.contains("rejected"), "{said}");
    assert!(!trashed(&w, &id));
    let said = refused(w.run_on(DELETE, &w.anchor, Some("1")));
    assert!(said.contains("422") || said.contains("rejected"), "{said}");
}

#[test]
fn an_unknown_profile_and_a_call_without_a_record_are_refused() {
    let w = world(true);
    let said = refused(w.run_on(
        DELETE,
        "urn:uuid:00000000-0000-0000-0000-000000000000",
        Some("1"),
    ));
    assert!(said.contains("404") || said.contains("unknown"), "{said}");
    let said = refused(w.run_on(DELETE, "", Some("1")));
    assert!(said.contains("bad") || said.contains("record"), "{said}");
}
