//! S2 of CUT-person-hybrid: `person.me.choose` as a native of the host, over a real in-memory store. Pattern: Conformance kit
//! (one row per way the word answers; the profiles are made through the shared create word, the anchor through `ensure_anchor`).
#![allow(clippy::result_large_err)]

mod at_support;
mod common;

use common::host_world::{CHOOSE, refused, rt, world};
use fs_record_words::RecordUnit as _;

#[test]
fn choosing_a_profile_makes_it_the_one_that_describes_me() {
    let w = world(true);
    let id = w.profile("Ada");
    assert_eq!(w.run(CHOOSE, &[("id", &id)]).expect("chosen").record, id);
    assert_eq!(w.describes(&id), vec![w.anchor.clone()]);
}

#[test]
fn choosing_the_same_profile_again_is_done_and_writes_nothing() {
    let w = world(true);
    let id = w.profile("Ada");
    w.run(CHOOSE, &[("id", &id)]).unwrap();
    assert_eq!(
        w.run(CHOOSE, &[("id", &id)]).expect("idempotent").record,
        id
    );
    assert_eq!(w.describes(&id), vec![w.anchor.clone()]);
}

#[test]
fn another_profile_that_already_describes_me_refuses_with_422() {
    let w = world(true);
    let (first, second) = (w.profile("Ada"), w.profile("Bea"));
    w.run(CHOOSE, &[("id", &first)]).unwrap();
    let said = refused(w.run(CHOOSE, &[("id", &second)]));
    assert!(said.contains("rejected") || said.contains("422"), "{said}");
    assert!(
        w.describes(&second).is_empty(),
        "nothing is written for the second"
    );
}

#[test]
fn an_unknown_profile_and_a_missing_id_are_refused() {
    let w = world(true);
    let said = refused(w.run(
        CHOOSE,
        &[("id", "urn:uuid:00000000-0000-0000-0000-000000000000")],
    ));
    assert!(
        said.contains("unknown-record") || said.contains("404"),
        "{said}"
    );
    let said = refused(w.run(CHOOSE, &[]));
    assert!(said.contains("bad") || said.contains("missing"), "{said}");
}

#[test]
fn without_the_anchor_me_is_not_created_404() {
    let w = world(false);
    let said = refused(w.run(
        CHOOSE,
        &[("id", "urn:uuid:00000000-0000-0000-0000-000000000001")],
    ));
    assert!(
        said.contains("not created") || said.contains("404"),
        "{said}"
    );
}

#[test]
fn a_trashed_profile_is_refused() {
    let w = world(true);
    let id = w.profile("Ada");
    let got = rt()
        .block_on(w.unit.scoped(&w.kind.kind).get(&id))
        .unwrap()
        .unwrap();
    rt().block_on(
        w.unit
            .scoped(&w.kind.kind)
            .write(vec![fs_record_words::Write::on(
                &id,
                &got.revision,
                fs_record_words::WriteKind::Trash(true),
            )]),
    )
    .expect("trashed");
    let said = refused(w.run(CHOOSE, &[("id", &id)]));
    assert!(said.contains("trash") || said.contains("422"), "{said}");
}
