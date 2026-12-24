//! Delete a profile at the service: `person.delete` through a real socket in a temporary folder. Each test names what a wrong implementation would get wrong.
//!
//! Pattern: Scenario test (given a store, when the owner calls, then the store shows exactly that).
#![cfg(unix)]

mod at_support;
mod common;
#[macro_use]
mod crud_common;

use crud_common::{create, delete, id_of, refused};
use fs_person::{MeRepo, ProfileRepo};

/// The chosen profile is deleted and is gone; the others stay; a second delete of it finds nothing; no record and a bad one are refused.
#[tokio::test(flavor = "current_thread")]
async fn delete_removes_that_profile_only() {
    connected!(source, repo, {
        let a = create(source, &[("name", "Anna")]).await;
        let b = create(source, &[("name", "Berta")]).await;
        assert_eq!(
            repo.count().await.unwrap(),
            3,
            "Ana of the birth, Anna and Berta"
        );
        let gone = delete(source, &repo, &a.record, &[]).await;
        assert!(!gone.failed, "{gone:?}");
        assert_eq!(gone.text, "profile-deleted");
        assert!(repo.get(id_of(&a.record)).await.unwrap().is_none());
        assert!(repo.get(id_of(&b.record)).await.unwrap().is_some());
        assert_eq!(repo.count().await.unwrap(), 2);
        refused(
            &delete(source, &repo, &a.record, &[]).await,
            "form-source-unknown-record",
        );
        refused(
            &delete(source, &repo, "", &[]).await,
            "form-source-bad-arguments",
        );
        refused(
            &delete(source, &repo, "x", &[]).await,
            "form-source-bad-arguments",
        );
        // an `id` is no argument: the profile is the record alone, and nothing is deleted
        refused(
            &delete(source, &repo, &b.record, &[("id", &a.record)]).await,
            "form-source-bad-arguments",
        );
        assert_eq!(repo.count().await.unwrap(), 2);
    });
}

/// `Invocation.record` is the profile to delete (as for `task.delete`).
#[tokio::test(flavor = "current_thread")]
async fn delete_takes_the_profile_as_the_record() {
    connected!(source, repo, {
        let a = create(source, &[("name", "Anna")]).await;
        let b = create(source, &[("name", "Berta")]).await;
        let gone = delete(source, &repo, &a.record, &[]).await;
        assert!(!gone.failed, "{gone:?}");
        assert!(repo.get(id_of(&a.record)).await.unwrap().is_none());
        let same = delete(source, &repo, &b.record, &[]).await;
        assert!(!same.failed, "{same:?}");
        assert_eq!(repo.count().await.unwrap(), 1, "Ana of the birth stays");
        refused(
            &delete(source, &repo, &a.record, &[]).await,
            "form-source-unknown-record",
        );
    });
}

/// "Me" is never deleted, by its urn or its bare id; it stays the one person and the profiles stay.
#[tokio::test(flavor = "current_thread")]
async fn the_anchor_is_not_deletable() {
    connected!(source, repo, {
        let me = repo.me().await.unwrap().unwrap();
        // the profile of "me" is the one the birth made
        let p = me.profiles(&*repo).await.unwrap().remove(0).card.uid;
        for id in [me.urn(), me.id.to_string()] {
            let a = delete(source, &repo, &id, &[]).await;
            refused(&a, "form-source-rejected");
            assert_eq!(a.record.len(), 0, "no record in the answer");
        }
        assert_eq!(repo.me().await.unwrap(), Some(me));
        assert!(repo.get(id_of(&p)).await.unwrap().is_some());
    });
}
