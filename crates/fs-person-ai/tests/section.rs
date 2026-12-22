//! The AI section on its own: the shipped data reads, a key is checked at the edge, and the settings round-trip through a store.
//!
//! Pattern: Scenario test over a real (in-memory) store.

use fs_kernel_types::{BasicValue as _, PersonArt, PersonRef, Reference};
use fs_objects::{By, Envelope, ObjectId, Store as _, StoredObject, TursoStore};
use fs_person_ai::{
    AiCatalogs, AiSettings, HolderRef, ModelKey, Replaced, make_in, of_in, replace_in, shipped_seed,
};

fn settings(catalogs: &AiCatalogs) -> AiSettings {
    AiSettings {
        holder: HolderRef::parse("urn:uuid:01900000-0000-7000-8000-000000000001").unwrap(),
        transport: catalogs.transports.parse("claude-code").unwrap(),
        model: catalogs.models.parse("anthropic/claude-opus-5").unwrap(),
        role: catalogs.roles.parse("advisor").unwrap(),
    }
}

#[test]
fn the_shipped_data_reads_and_a_key_is_checked_at_the_edge() {
    let catalogs = AiCatalogs::shipped().unwrap();
    assert!(
        !catalogs.transports.is_empty()
            && !catalogs.models.is_empty()
            && !catalogs.roles.is_empty()
    );
    assert_eq!(shipped_seed().unwrap().len(), 8);
    for (text, ok) in [
        ("claude-code", true),
        ("carrier-pigeon", false),
        ("", false),
        ("Claude Code", false),
    ] {
        assert_eq!(catalogs.transports.parse(text).is_ok(), ok, "{text:?}");
    }
    assert!(
        catalogs.models.parse("claude-opus-5").is_err(),
        "a model key is provider/model"
    );
    assert!(
        ModelKey::stored("local/anything").is_ok(),
        "a stored key is only checked for its form"
    );
    assert!(AiCatalogs::from_toml("", "", "").is_err());
}

#[tokio::test]
async fn the_settings_round_trip_and_a_stale_replace_writes_nothing() {
    let store = TursoStore::open_in_memory().await.unwrap();
    let me = PersonRef {
        id: Reference::parse("urn:uuid:01900000-0000-7000-8000-000000000001").unwrap(),
        art: PersonArt::Person,
        abzug: None,
    };
    let by = By::new("urn:uuid:01900000-0000-7000-8000-000000000001", me);
    // a store has an owner from its birth: the person of this installation is born first, as the person module does
    let urn = "urn:uuid:01900000-0000-7000-8000-000000000001";
    let mut envelope = Envelope::new("Person", urn);
    envelope.id = urn.strip_prefix("urn:uuid:").unwrap().parse().unwrap();
    let form = serde_json::json!({ "type": "Person", "id": urn });
    let born = StoredObject::new(envelope, "application/activity+json", form);
    store.birth(&by, born).await.unwrap();
    let catalogs = AiCatalogs::shipped().unwrap();
    let actor = ObjectId::new();
    let made = make_in(&store, &by, actor, settings(&catalogs))
        .await
        .unwrap();
    assert_eq!(
        of_in(&store, actor).await.unwrap().unwrap().settings,
        made.settings
    );
    assert!(of_in(&store, ObjectId::new()).await.unwrap().is_none());
    assert!(
        make_in(&store, &by, actor, settings(&catalogs))
            .await
            .is_err(),
        "one set per actor"
    );
    let next = made
        .settings
        .clone()
        .with_role(catalogs.roles.parse("worker").unwrap());
    let Replaced::Done(done) = replace_in(&store, &by, &made, next.clone()).await.unwrap() else {
        panic!("not replaced");
    };
    assert_eq!(done.settings, next);
    assert_eq!(
        replace_in(&store, &by, &made, settings(&catalogs))
            .await
            .unwrap(),
        Replaced::Stale
    );
    assert_eq!(of_in(&store, actor).await.unwrap().unwrap().settings, next);
}
