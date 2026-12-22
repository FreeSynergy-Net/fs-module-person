//! S2 of CUT-person-hybrid: `actor.kind.change` as a native of the host. Pattern: Conformance kit (one row per way the word answers;
//! the mark is read back from the record).
#![allow(clippy::result_large_err)]

mod common;

use common::host_world::{KIND, World, refused, rt, world};
use fs_person_service::natives::KIND_FIELD;
use fs_record_words::RecordUnit as _;

fn marked(w: &World, id: &str) -> Option<String> {
    rt().block_on(w.unit.scoped(&w.kind.kind).get(id))
        .unwrap()
        .expect("the record")
        .fields
        .get(KIND_FIELD)
        .and_then(|v| v.first().cloned())
}

fn mark(w: &World, id: &str, to: &str) -> Result<String, String> {
    let seen = w.revision(id);
    w.run_on_with(KIND, id, Some(&seen), &[("to", to), ("reason", "checked")])
        .map(|a| a.text)
        .map_err(|e| format!("{e:?}"))
}

#[test]
fn a_first_mark_is_written_with_its_reason() {
    let w = world(true);
    let id = w.profile("Ada");
    assert_eq!(mark(&w, &id, "core.human").as_deref(), Ok("kind-marked"));
    assert_eq!(marked(&w, &id).as_deref(), Some("core.human"));
}

#[test]
fn human_becomes_ai_but_ai_never_becomes_human() {
    let w = world(true);
    let id = w.profile("Bot");
    mark(&w, &id, "core.human").unwrap();
    assert_eq!(mark(&w, &id, "core.ai").as_deref(), Ok("kind-marked"));
    let said = mark(&w, &id, "core.human").expect_err("refused");
    assert!(said.contains("422") || said.contains("rejected"), "{said}");
    assert_eq!(marked(&w, &id).as_deref(), Some("core.ai"));
}

#[test]
fn the_own_record_a_missing_reason_a_bad_kind_and_a_stale_revision_are_refused() {
    let w = world(true);
    let id = w.profile("Ada");
    let said = refused(w.run_on_with(
        KIND,
        &w.anchor,
        Some("1"),
        &[("to", "core.ai"), ("reason", "x")],
    ));
    assert!(said.contains("422") || said.contains("rejected"), "{said}");
    let seen = w.revision(&id);
    assert!(
        w.run_on_with(KIND, &id, Some(&seen), &[("to", "core.ai")])
            .is_err()
    );
    assert!(
        w.run_on_with(KIND, &id, Some(&seen), &[("to", "robot"), ("reason", "x")])
            .is_err()
    );
    assert!(
        w.run_on_with(
            KIND,
            &id,
            Some("0-stale"),
            &[("to", "core.ai"), ("reason", "x")]
        )
        .is_err()
    );
    assert_eq!(marked(&w, &id), None);
}
