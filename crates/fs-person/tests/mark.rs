//! The mark of a profile comes from the answer of its account alone.
//!
//! Pattern: Scenario test over the sample data and over a real store.

use fs_kernel_interfaces::forms::MarkKey;
use fs_objects::TursoStore;
use fs_person::{PersonStore, Profile, SampleRepo, sample_profiles};

fn card(kind: &str) -> Profile {
    sample_profiles()
        .into_iter()
        .find(|p| p.card.kind.as_deref() == Some(kind) && p.card.display_name() == "Assistent Sol")
        .expect("the AI account of the sample")
}

#[tokio::test]
async fn the_ai_account_of_the_sample_is_marked_and_nobody_else() {
    let accounts = SampleRepo::new();
    for profile in sample_profiles() {
        let name = profile.card.display_name();
        let want = (name == "Assistent Sol").then(MarkKey::ai);
        assert_eq!(profile.mark(&accounts).await.unwrap(), want, "{name}");
    }
}

#[tokio::test]
async fn a_contact_of_the_kind_application_is_not_marked() {
    let mut contact = card("application");
    contact.describes = None;
    assert_eq!(contact.mark(&SampleRepo::new()).await.unwrap(), None);
}

#[tokio::test]
async fn an_unknown_account_is_not_marked() {
    let mut other = card("application");
    other.describes = Some("urn:uuid:00000000-0000-7000-8000-0000000000ff".into());
    assert_eq!(other.mark(&SampleRepo::new()).await.unwrap(), None);
    // a store knows no accounts: the same card that the sample marks has no answer there
    let store = PersonStore(TursoStore::open_in_memory().await.unwrap());
    assert_eq!(card("application").mark(&store).await.unwrap(), None);
}
