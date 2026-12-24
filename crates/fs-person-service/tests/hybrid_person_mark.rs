//! The kind mark (the field `actorKind`) is written only by `actor.kind.change` (and `me.create` for "me"): a generic create or
//! update can neither set nor change it (advisor MUST of 22.12.). Pattern: Conformance kit (one row per generic way in).
#![allow(clippy::result_large_err)]

mod at_support;
mod common;

use common::host_world::{KIND, World, rt, world};
use fs_person_service::natives::{KIND_FIELD, KIND_REASON_FIELD};
use fs_record_words::RecordUnit as _;

fn marked(w: &World, id: &str) -> Option<String> {
    rt().block_on(w.unit.scoped(&w.kind.kind).get(id))
        .unwrap()
        .expect("the record")
        .fields
        .get(KIND_FIELD)
        .and_then(|v| v.first().cloned())
}

#[test]
fn a_generic_create_cannot_set_the_mark() {
    let w = world(true);
    for key in [KIND_FIELD, KIND_REASON_FIELD] {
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
    for (key, text) in [(KIND_FIELD, "core.human"), (KIND_REASON_FIELD, "I say so")] {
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

/// The host compares the names of the params EXACTLY (no case folding, no trimming, no nesting): a different case, a padded name, a
/// nested path and a url-encoded name are each an unknown param, so none of them reaches the record.
#[test]
fn a_changed_spelling_of_the_key_is_refused_like_the_key() {
    let w = world(true);
    let id = w.profile("Bot");
    let seen = w.revision(&id);
    let variants = [
        "ACTORKIND",
        "actorkind",
        " actorKind",
        "actorKind ",
        "actor_kind",
        "actor%4Bind",
        "actorKind.0",
        "x/actorKind",
    ];
    for key in variants {
        assert!(
            w.run_on_with("profile.update", &id, Some(&seen), &[(key, "core.human")])
                .is_err(),
            "{key:?} in an update"
        );
        assert!(
            w.run("profile.create", &[("name", "Ada"), (key, "core.human")])
                .is_err(),
            "{key:?} in a create"
        );
    }
    assert_eq!(marked(&w, &id), None);
}
