//! The profile fields of 0.7.3: `person.me.choose` (an existing profile is me), the deprecated `describes` alias of
//! `person.profile.create`, the `notes` field with its limit from data, and the offer of the choice while nobody is me.
//!
//! Pattern: Scenario test (given a store with "me", when the owner calls, then the store shows exactly that). The human-only lock of
//! `person.me.choose` for a bot is proven at the door in `rights_module.rs` (`a_bot_whose_run_permits_the_command_is_refused_by_the_module`).
#![cfg(unix)]

mod at_support;
mod common;
#[macro_use]
mod crud_common;

use common::{invoke, page};
use crud_common::{create, delete, id_of, refused, update};
use fs_person::{MeRepo, ProfileRepo};
use fs_person_service::{COMMAND_ME_CHOOSE, FORM_ROWS, NOTES_HARD_MAX_BYTES};

async fn choose(
    source: &fs_kernel_interfaces::formsource_capnp::form_source::Client,
    id: &str,
) -> common::Answer {
    invoke(source, COMMAND_ME_CHOOSE, "", &[("id", id)]).await
}

/// Whether the module offers the choice on `record` now: the one fact the forms read (`may` of the record).
async fn offered(
    source: &fs_kernel_interfaces::formsource_capnp::form_source::Client,
    record: &str,
) -> bool {
    let shown = page(source, FORM_ROWS).await.unwrap();
    let (_, may, _) = shown
        .rows
        .iter()
        .find(|(id, _, _)| id == record)
        .expect("the record is listed");
    may.iter().any(|m| m == COMMAND_ME_CHOOSE)
}

/// While Ana (made by the birth) describes me, a second profile cannot be me; after Ana is deleted, the choice works, writes the
/// link of the anchor and is idempotent; the offer follows.
#[tokio::test(flavor = "current_thread")]
async fn choosing_the_profile_of_me() {
    connected!(source, repo, {
        let ana = repo.page(0, 10).await.unwrap().remove(0);
        let ana_record = format!("urn:uuid:{}", ana.id);
        assert!(!offered(source, &ana_record).await);
        let bea = create(source, &[("name", "Bea")]).await;
        assert!(!bea.failed, "{bea:?}");
        // another profile already describes me: refused, nothing written
        let no = choose(source, &bea.record).await;
        refused(&no, "form-source-rejected");
        assert_eq!(
            repo.get(id_of(&bea.record))
                .await
                .unwrap()
                .unwrap()
                .describes,
            None
        );
        // the same one again is done and writes nothing
        let again = choose(source, &ana_record).await;
        assert!(!again.failed, "{again:?}");
        assert_eq!(repo.get(ana.id).await.unwrap().unwrap().rev, ana.rev);
        // an unknown profile and a call without or with a bad id
        refused(
            &choose(source, "urn:uuid:01900000-0000-7000-8000-0000000000ff").await,
            "form-source-unknown-record",
        );
        refused(&choose(source, "").await, "form-source-bad-arguments");
        refused(&choose(source, "x").await, "form-source-bad-arguments");
        // delete the profile of me: nobody describes me, the fact says no, the choice works
        let gone = delete(source, &repo, &ana_record, &[]).await;
        assert!(!gone.failed, "{gone:?}");
        assert!(
            offered(source, &bea.record).await,
            "offered once nobody is me"
        );
        let done = choose(source, &bea.record).await;
        assert!(!done.failed, "{done:?}");
        assert_eq!(done.text, "me-chosen");
        let me = repo.me().await.unwrap().unwrap();
        let bea_now = repo.get(id_of(&bea.record)).await.unwrap().unwrap();
        assert_eq!(bea_now.describes.as_deref(), Some(me.urn().as_str()));
        assert!(!offered(source, &bea.record).await);
        assert_eq!(me.profiles(&*repo).await.unwrap().len(), 1);
    });
}

/// The deprecated `describes` takes no value: "me" and any other text are refused (400, with a text that names `person.me.choose`),
/// also right after the profile of me was deleted (the case a bypass of the human-only `person.me.choose` would use); nothing is
/// written. An empty value is harmless.
#[tokio::test(flavor = "current_thread")]
async fn the_deprecated_describes_takes_no_value() {
    connected!(source, repo, {
        let ana = repo.page(0, 10).await.unwrap().remove(0);
        let gone = delete(source, &repo, &format!("urn:uuid:{}", ana.id), &[]).await;
        assert!(!gone.failed, "{gone:?}");
        let before = repo.count().await.unwrap();
        for value in ["foo", "me", "urn:uuid:01900000-0000-7000-8000-0000000000ff"] {
            let a = create(source, &[("name", "Foo"), ("describes", value)]).await;
            refused(&a, "form-source-bad-arguments");
            assert!(a.detail.contains("deprecated"), "{a:?}");
            assert!(a.detail.contains("person.me.choose"), "{a:?}");
        }
        assert_eq!(repo.count().await.unwrap(), before, "a refused call wrote");
        let me = repo.me().await.unwrap().unwrap();
        assert_eq!(me.profiles(&*repo).await.unwrap().len(), 0);
        let empty = create(source, &[("name", "Foo"), ("describes", "")]).await;
        assert!(!empty.failed, "{empty:?}");
    });
}

/// `notes` round-trips with its line breaks, is changed and removed by `person.update`, and is limited by the data of the module.
#[tokio::test(flavor = "current_thread")]
async fn notes_round_trip_and_limit() {
    connected!(source, repo, {
        let text = "first line\nsecond line\n\nfourth";
        let made = create(source, &[("name", "Cy"), ("notes", text)]).await;
        assert!(!made.failed, "{made:?}");
        let p = repo.get(id_of(&made.record)).await.unwrap().unwrap();
        assert_eq!(p.values("notes").unwrap(), [text]);
        assert_eq!(p.card.notes.len(), 1, "one note on the card");
        let changed = update(source, &repo, &made.record, &[("notes", "new\nnotes")]).await;
        assert!(!changed.failed, "{changed:?}");
        let p = repo.get(id_of(&made.record)).await.unwrap().unwrap();
        assert_eq!(p.values("notes").unwrap(), ["new\nnotes"]);
        assert_eq!(
            p.card.notes.len(),
            1,
            "the shown note is changed, none added"
        );
        let cleared = update(source, &repo, &made.record, &[("notes", "")]).await;
        assert!(!cleared.failed, "{cleared:?}");
        let p = repo.get(id_of(&made.record)).await.unwrap().unwrap();
        assert!(p.card.notes.is_empty());
        // the limit: the shipped value, and never more than the floor of the code
        let long = "x".repeat(NOTES_HARD_MAX_BYTES + 1);
        refused(
            &create(source, &[("name", "Dee"), ("notes", &long)]).await,
            "form-source-bad-arguments",
        );
        refused(
            &update(source, &repo, &made.record, &[("notes", &long)]).await,
            "form-source-bad-arguments",
        );
        let shipped = fs_person_service::Limits::shipped();
        let just_over = "y".repeat(shipped_limit(shipped) + 1);
        refused(
            &create(source, &[("name", "Eve"), ("notes", &just_over)]).await,
            "form-source-bad-arguments",
        );
    });
}

/// The most bytes the shipped limit lets through (found by asking the object).
fn shipped_limit(l: fs_person_service::Limits) -> usize {
    (1..=NOTES_HARD_MAX_BYTES)
        .rev()
        .find(|n| l.check_notes(&"z".repeat(*n)).is_ok())
        .unwrap()
}
