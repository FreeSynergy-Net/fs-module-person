//! 0.9.0 does not migrate a store of the 0.8.0 layout (user rule 07.12.): it sets the file aside whole and starts empty. Pattern:
//! Conformance kit over file stores (the old layout is written RAW here, so the row outlives the old layer).
#![allow(clippy::result_large_err)]

mod common;

use std::sync::Arc;

use common::host_world::{person_of, rt, world_over};
use fs_objects::{
    By, Envelope, ObjectId, OpenOptions, Store as _, StoredObject, TursoStore, Write,
};
use fs_person_service::layout::set_aside_if_old;
use fs_person_service::natives::known;

/// A store file with the objects of the 0.8.0 layout: the anchor as AS2 and a profile as a JSContact card, both
/// `application/activity+json`.
async fn old_store(file: &std::path::Path, me: ObjectId) {
    let owner = person_of(me);
    let store = TursoStore::open(file).await.unwrap();
    let by = By::new("old", owner);
    let mut anchor = StoredObject::new(
        Envelope::new("Person", format!("urn:uuid:{me}")),
        "application/activity+json",
        serde_json::json!({"type": "Person", "id": format!("urn:uuid:{me}")}),
    );
    anchor.envelope.id = me;
    store.birth(&by, anchor).await.unwrap();
    let profile = StoredObject::new(
        Envelope::new("Profile", "Ada"),
        "application/activity+json",
        serde_json::json!({"@type": "Card", "name": {"full": "Ada"}}),
    );
    store
        .write_by(
            &by,
            vec![Write::Put {
                object: profile,
                expect: None,
            }],
        )
        .await
        .unwrap();
}

#[test]
fn a_store_of_the_old_layout_is_set_aside_untouched_and_the_new_one_starts_empty() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("person.db");
    let me = ObjectId::new();
    let runtime = rt();
    runtime.block_on(old_store(&file, me));
    let before = std::fs::read(&file).unwrap();

    let aside = runtime
        .block_on(set_aside_if_old(&file, OpenOptions::default()))
        .unwrap()
        .expect("the old layout is found");
    assert!(!file.exists(), "nothing stays under the old name");
    assert_eq!(
        std::fs::read(&aside).unwrap(),
        before,
        "kept byte for byte, never read as data"
    );
    assert!(aside.to_string_lossy().contains("set-aside-0.8"));

    // the host starts a fresh store at the same place; nothing of the old file is served
    let owner = format!("urn:uuid:{}", ObjectId::new());
    let fresh = Arc::new(runtime.block_on(TursoStore::open(&file)).unwrap());
    let w = world_over(fresh, &owner);
    assert!(
        runtime.block_on(known(&w.unit)).unwrap().is_empty(),
        "empty: me is made again"
    );
}

#[test]
fn a_store_of_the_new_layout_a_missing_file_and_no_store_are_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = rt();
    let file = dir.path().join("person.db");
    assert!(
        runtime
            .block_on(set_aside_if_old(&file, OpenOptions::default()))
            .unwrap()
            .is_none()
    );
    std::fs::write(&file, b"not a store").unwrap();
    assert!(
        runtime
            .block_on(set_aside_if_old(&file, OpenOptions::default()))
            .unwrap()
            .is_none()
    );
    assert_eq!(std::fs::read(&file).unwrap(), b"not a store");
    let new = dir.path().join("new.db");
    drop(runtime.block_on(TursoStore::open(&new)).unwrap());
    assert!(
        runtime
            .block_on(set_aside_if_old(&new, OpenOptions::default()))
            .unwrap()
            .is_none()
    );
    assert!(new.exists());
}

#[test]
fn a_second_set_aside_never_overwrites_the_first() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("person.db");
    let runtime = rt();
    let mut kept = Vec::new();
    for _ in 0..2 {
        runtime.block_on(old_store(&file, ObjectId::new()));
        kept.push(
            runtime
                .block_on(set_aside_if_old(&file, OpenOptions::default()))
                .unwrap()
                .expect("aside"),
        );
    }
    assert_ne!(kept[0], kept[1]);
    assert!(kept[0].exists() && kept[1].exists());
}
