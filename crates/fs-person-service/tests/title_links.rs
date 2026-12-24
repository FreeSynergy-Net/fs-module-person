//! A title and its organization: a link that is already dangling in foreign data is not made worse (the refusal of a change that
//! WOULD leave one is the unit row of `profile_patch.rs`; clearing the organization unlinks first, see `shown_entry.rs`).
//!
//! Pattern: Scenario test (against the real service).
#![cfg(unix)]

mod at_support;
mod common;
#[macro_use]
mod crud_common;

use crud_common::{create, id_of, rewrite, update};
use fs_person::ProfileRepo;
use serde_json::json;

/// The card as JSON with the members of `entries` put over it.
fn put(card: &mut fs_lib_jscontact::Card, entries: &serde_json::Value) {
    let mut v = card.to_value();
    for (k, e) in entries.as_object().unwrap() {
        v[k] = e.clone();
    }
    *card = serde_json::from_value(v).unwrap();
}

/// A link that is already dangling in foreign data (a title whose organization is not on the card) is not made worse and does not
/// lock the card: another field changes, the link stays as it was. (A change that WOULD leave a title pointing at a missing
/// organization is refused: the unit row of `profile_patch.rs`; the clearing above unlinks first, so it never gets there.)
#[tokio::test(flavor = "current_thread")]
async fn a_foreign_dangling_title_link_is_not_made_worse() {
    connected!(source, repo, {
        let made = create(source, &[("name", "Dangling")]).await;
        let id = id_of(&made.record);
        rewrite(&repo, id, |c| {
            put(
                c,
                &json!({"titles": {"t1": {"name": "Chair", "organizationId": "o9"}}}),
            );
        })
        .await;
        let done = update(source, &repo, &made.record, &[("phone", "1")]).await;
        assert!(!done.failed, "{done:?}");
        let card = repo.get(id).await.unwrap().unwrap().card.to_value();
        assert_eq!(card["titles"]["t1"]["organizationId"], "o9");
    });
}
