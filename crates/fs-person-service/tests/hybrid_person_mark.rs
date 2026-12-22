//! The kind mark (`freesynergy.net:actorKind`) is written only by `actor.kind.change` (and `me.create` for "me"): a generic create or
//! update can neither set nor change it (advisor MUST of 22.12.). Pattern: Conformance kit (one row per generic way in).
#![allow(clippy::result_large_err)]

mod common;

use common::host_world::{KIND, World, rt, world};
use fs_person::{KIND_KEY, KIND_REASON_KEY};
use fs_record_words::RecordUnit as _;

fn marked(w: &World, id: &str) -> Option<String> {
    rt().block_on(w.unit.scoped(&w.kind.kind).get(id))
        .unwrap()
        .expect("the record")
        .fields
        .get(KIND_KEY)
        .and_then(|v| v.first().cloned())
}

#[test]
fn a_generic_create_cannot_set_the_mark() {
    let w = world(true);
    for key in [KIND_KEY, KIND_REASON_KEY] {
        assert!(
            w.run("profile.create", &[("name", "Ada"), (key, "core.human")])
                .is_err(),
            "{key}"
        );
    }
}

#[test]
fn a_generic_update_cannot_set_or_change_the_mark() {
    let w = world(true);
    let id = w.profile("Bot");
    let seen = w.revision(&id);
    w.run_on_with(
        KIND,
        &id,
        Some(&seen),
        &[("to", "core.ai"), ("reason", "checked")],
    )
    .expect("marked");
    for (key, text) in [(KIND_KEY, "core.human"), (KIND_REASON_KEY, "I say so")] {
        let seen = w.revision(&id);
        assert!(
            w.run_on_with("profile.update", &id, Some(&seen), &[(key, text)])
                .is_err(),
            "{key}"
        );
    }
    assert_eq!(marked(&w, &id).as_deref(), Some("core.ai"));
}

#[test]
fn ai_never_becomes_human_by_the_native() {
    let w = world(true);
    let id = w.profile("Bot");
    for to in ["core.ai", "core.human"] {
        let seen = w.revision(&id);
        let _ = w.run_on_with(KIND, &id, Some(&seen), &[("to", to), ("reason", "x")]);
    }
    assert_eq!(marked(&w, &id).as_deref(), Some("core.ai"));
}
