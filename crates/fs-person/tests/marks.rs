//! An edit never removes a sensitive mark (ADR 0029), whether the mark sits on the card or on a part of it that the edit
//! removes or rewrites.

use fs_objects::{By, Envelope, ObjectId, Store, StoredObject, TursoStore, Write};
use fs_person::{
    Anchor, CONTENT_TYPE, MeRepo as _, PROFILE_TYPE, Profile, ProfilePatch, ProfileRepo as _,
    ProfileWrite as _, StoreMe, StoreProfiles,
};
use serde_json::{Value, json};

const MARK: &str = "freesynergy.net:sensitive";
const UNCLEAR: &str = "freesynergy.net:unclear";

fn by(anchor: &Anchor) -> By {
    By::new(anchor.urn(), anchor.person_ref())
}

/// A stored profile whose card is the base card plus `parts`, with `envelope` as the envelope's marking.
async fn stored(parts: Value, envelope: &[&str]) -> (StoreProfiles<TursoStore>, ObjectId, By) {
    let mut card = json!({
        "@type": "Card", "version": "1.0", "uid": "urn:uuid:01900000-0000-7000-8000-000000000001",
        "name": {"@type": "Name", "full": "Amara"}
    });
    for (key, value) in parts.as_object().unwrap() {
        card[key] = value.clone();
    }
    let me = StoreMe(TursoStore::open_in_memory().await.unwrap());
    let by = by(&me.create_me().await.unwrap().anchor);
    let store = me.0;
    let mut e = Envelope::new(PROFILE_TYPE, "Amara");
    e.sensitive = envelope.iter().map(ToString::to_string).collect();
    let id = e.id;
    let write = Write::Put {
        object: StoredObject::new(e, CONTENT_TYPE, card),
        expect: None,
    };
    store.write_by(&by, vec![write]).await.unwrap();
    (StoreProfiles(store), id, by)
}

/// Edits the profile and returns the stored object.
async fn edited(parts: Value, envelope: &[&str], patch: ProfilePatch) -> (Profile, StoredObject) {
    let (repo, id, by) = stored(parts, envelope).await;
    let rev = repo.get(id).await.unwrap().unwrap().rev;
    let profile = repo
        .update_profile(&by, id, rev, patch)
        .await
        .unwrap()
        .done()
        .unwrap();
    let object = repo.0.get(id).await.unwrap().unwrap();
    (profile, object)
}

fn marked_email(mark: &Value) -> Value {
    json!({"emails": {"e1": {"@type": "EmailAddress", "address": "a@x.org", MARK: mark}}})
}

#[tokio::test]
async fn removing_a_marked_entry_keeps_its_category_on_the_card() {
    let patch = ProfilePatch {
        email: Some(String::new()),
        ..ProfilePatch::default()
    };
    let (profile, object) = edited(
        marked_email(&json!(["pd:HealthRecord"])),
        &["pd:HealthRecord"],
        patch,
    )
    .await;
    assert_eq!(object.content[MARK], json!(["pd:HealthRecord"]));
    assert_eq!(object.envelope.sensitive, ["pd:HealthRecord"]);
    assert!(profile.sensitive);
}

#[tokio::test]
async fn a_rename_keeps_the_mark_of_a_name_component() {
    let parts = json!({"name": {"@type": "Name", "components": [
        {"@type": "NameComponent", "kind": "given", "value": "Amara", MARK: ["pd:Ethnicity"]}
    ]}});
    let patch = ProfilePatch {
        name: Some("A. K.".into()),
        ..ProfilePatch::default()
    };
    let (_, object) = edited(parts, &["pd:Ethnicity"], patch).await;
    assert_eq!(object.content[MARK], json!(["pd:Ethnicity"]));
}

#[tokio::test]
async fn a_new_address_keeps_the_mark_of_an_address_component() {
    let parts = json!({"addresses": {"a1": {"@type": "Address", "components": [
        {"@type": "AddressComponent", "kind": "locality", "value": "Gulu", MARK: ["pd:Location"]}
    ]}}});
    let patch = ProfilePatch {
        address: Some("Elsewhere 1".into()),
        ..ProfilePatch::default()
    };
    let (_, object) = edited(parts, &["pd:Location"], patch).await;
    assert_eq!(object.content[MARK], json!(["pd:Location"]));
}

#[tokio::test]
async fn an_unclear_mark_stays_what_it_was() {
    let patch = ProfilePatch {
        email: Some(String::new()),
        ..ProfilePatch::default()
    };
    let (_, object) = edited(marked_email(&json!(true)), &[UNCLEAR], patch).await;
    assert_eq!(object.content[MARK], json!(true));
    assert_eq!(object.envelope.sensitive, [UNCLEAR]);
}

#[tokio::test]
async fn a_named_category_elsewhere_does_not_swallow_an_unclear_mark() {
    let mut parts = marked_email(&json!(true));
    parts[MARK] = json!(["pd:Religion"]);
    let patch = ProfilePatch {
        email: Some(String::new()),
        ..ProfilePatch::default()
    };
    let (_, object) = edited(parts, &["pd:Religion"], patch).await;
    assert_eq!(object.content[MARK], json!(["pd:Religion", true]));
}

#[tokio::test]
async fn an_edit_marks_the_envelope_that_missed_a_mark_of_the_card() {
    for (mark, expected) in [
        (json!(["pd:HealthRecord"]), "pd:HealthRecord"),
        (json!(true), UNCLEAR),
    ] {
        let patch = ProfilePatch {
            name: Some("A. K.".into()),
            ..ProfilePatch::default()
        };
        let (profile, object) = edited(marked_email(&mark), &[], patch).await;
        assert_eq!(object.envelope.sensitive, [expected]);
        assert!(profile.sensitive);
    }
}

#[tokio::test]
async fn an_edit_never_takes_a_category_off_the_envelope() {
    let patch = ProfilePatch {
        name: Some("A. K.".into()),
        ..ProfilePatch::default()
    };
    let (profile, object) = edited(json!({}), &["pd:HealthRecord"], patch).await;
    assert_eq!(object.envelope.sensitive, ["pd:HealthRecord"]);
    assert!(profile.sensitive);
}

#[tokio::test]
async fn an_edit_of_an_unmarked_card_marks_nothing() {
    let patch = ProfilePatch {
        email: Some("b@x.org".into()),
        ..ProfilePatch::default()
    };
    let (profile, object) = edited(json!({}), &[], patch).await;
    assert_eq!(object.content.get(MARK), None);
    assert!(!profile.sensitive);
}
