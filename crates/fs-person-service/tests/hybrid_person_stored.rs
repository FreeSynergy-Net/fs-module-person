//! MUST D of the hybrid cut (data continuity): a store written by the OLD service layer (0.8.0: `PersonStore`, the real anchor, a profile of me,
//! a plain profile, a profile in the trash) is opened by the host's unit with nothing converted, and serves the same records: the anchor
//! intact, the profile of me named, the trashed profile still trashed, the stored kind mark read. Pattern: Conformance kit over a file store.
#![allow(clippy::result_large_err)]

mod common;

use std::sync::Arc;

use common::host_world::{rt, world_over};
use fs_objects::{By, TursoStore};
use fs_person::{ActorKind, KindWrite as _, NewProfile, PersonStore, ProfileWrite as _, Written};
use fs_person_service::natives::known;
use fs_record_words::RecordUnit as _;

fn new_profile(name: &str, describes: Option<String>) -> NewProfile {
    NewProfile {
        name: name.to_owned(),
        email: None,
        phone: None,
        organization: None,
        title: None,
        address: None,
        notes: None,
        describes,
    }
}

#[test]
#[ignore = "MUST D open: the 0.8.0 layout (object_type Person/Profile, content_type application/activity+json, JSContact card) is NOT the host layout (content_type = kind, flat fields); needs the migration through the fs-objects guard before 0.9.0"]
fn a_store_written_by_the_old_layer_is_served_by_the_host_unit_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("person.db");
    let rt = rt();
    // the OLD layer writes: me, the profile of me, a plain profile, a profile in the trash
    let (me, gone) = rt.block_on(async {
        let old = PersonStore(TursoStore::open(&file).await.unwrap());
        let made = fs_person::MeRepo::create_me(&old).await.unwrap();
        old.mark_me(ActorKind::Human).await.unwrap();
        let by = By::new("old", made.anchor.person_ref());
        old.create_profile(&by, new_profile("Ada", Some(made.anchor.urn())))
            .await
            .unwrap();
        old.create_profile(&by, new_profile("Plain", None))
            .await
            .unwrap();
        let gone = old
            .create_profile(&by, new_profile("Gone", None))
            .await
            .unwrap();
        let Written::Done(()) = old.delete_profile(&by, gone.id, gone.rev).await.unwrap() else {
            panic!("the old delete");
        };
        (made.anchor.urn(), format!("urn:uuid:{}", gone.id))
    });
    // the HOST opens the same file
    let store = Arc::new(rt.block_on(TursoStore::open(&file)).unwrap());
    let w = world_over(store, &me);
    let persons = rt.block_on(known(&w.unit)).unwrap();
    assert_eq!(persons.len(), 1, "one person: me");
    assert_eq!(persons[0].account, me);
    assert_eq!(
        persons[0].name.as_deref(),
        Some("Ada"),
        "named by its profile"
    );
    assert_eq!(
        persons[0].agent,
        fs_kernel_interfaces::decision::Answer::No,
        "the stored mark is read"
    );
    let trashed = rt
        .block_on(w.unit.scoped(&w.kind.kind).get(&gone))
        .unwrap()
        .expect("the trashed profile is still there");
    assert!(trashed.trashed, "still in the trash");
}
