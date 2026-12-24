//! Create a profile at the service: `person.profile.create` through a real socket in a temporary folder, every value a text. Each test names what a wrong implementation would get wrong.
//!
//! Pattern: Scenario test (given a store, when the owner calls, then the store shows exactly that).
#![cfg(unix)]

mod at_support;
mod common;
#[macro_use]
mod crud_common;

use common::{invoke, serve};
use crud_common::{create, id_of, refused, update};
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_objects::TursoStore;
use fs_person::{MeRepo, ProfileRepo};
use fs_person_service::COMMAND_CREATE;
use fs_person_service::COMMAND_PROFILE_CREATE;
use tokio::task::LocalSet;

/// The first profile after the birth ("me" is there with its first profile "Ana", made by the birth: the one count): made with name, e-mail and phone; the answer is its id; "me" stays
/// the one person; the card has what was given and `describes` nothing.
#[tokio::test(flavor = "current_thread")]
async fn the_first_profile_is_made_in_an_empty_database() {
    connected!(source, repo, {
        assert_eq!(
            repo.count().await.unwrap(),
            1,
            "the first profile of the birth"
        );
        let made = create(
            source,
            &[
                ("name", "Ada Lovelace"),
                ("email", "ada@example.org"),
                ("phone", "+44 20 7946 0000"),
            ],
        )
        .await;
        assert!(!made.failed, "{made:?}");
        assert_eq!(made.text, "profile-created");
        let id = id_of(&made.record);
        assert_eq!(
            uuid::Uuid::parse_str(made.record.strip_prefix("urn:uuid:").unwrap())
                .unwrap()
                .get_version_num(),
            7
        );
        assert_eq!(repo.count().await.unwrap(), 2);
        let p = repo.get(id).await.unwrap().expect("the profile is stored");
        assert_eq!(p.card.display_name(), "Ada Lovelace");
        assert_eq!(p.values("emails").unwrap(), ["ada@example.org"]);
        assert_eq!(p.values("phones").unwrap(), ["+44 20 7946 0000"]);
        assert_eq!(p.describes, None, "a contact describes nobody");
        assert_eq!(p.card.uid, made.record);
        // never a second person: "me" is still the one anchor and is not the new id
        let me = repo.me().await.unwrap().unwrap();
        assert_ne!(me.id, id);
    });
}

/// Only the name is needed; a missing, empty or blank name, an argument that is not named, a doubled one and a record are refused, and
/// nothing is written.
#[tokio::test(flavor = "current_thread")]
async fn create_refuses_what_is_not_a_clean_call_and_writes_nothing() {
    connected!(source, repo, {
        let only_name = create(source, &[("name", "Grace")]).await;
        assert!(!only_name.failed, "{only_name:?}");
        let before = repo.count().await.unwrap();
        for bad in [
            vec![],
            vec![("name", "")],
            vec![("name", "   ")],
            vec![("email", "x@example.org")],
            vec![("name", "A"), ("actor", "urn:x")],
            vec![("name", "A"), ("name", "B")],
            vec![
                ("name", "A"),
                ("describes", "urn:uuid:00000000-0000-7000-8000-000000000001"),
            ],
        ] {
            let a = create(source, &bad).await;
            refused(&a, "form-source-bad-arguments");
        }
        let with_record = invoke(
            source,
            COMMAND_PROFILE_CREATE,
            "urn:uuid:1",
            &[("name", "A")],
        )
        .await;
        refused(&with_record, "form-source-bad-arguments");
        assert_eq!(repo.count().await.unwrap(), before, "a refused call wrote");
    });
}

/// The record of the profile the birth made.
struct Mine {
    record: String,
}

/// A write never picks its own target: another person is chosen, the call arrives without a record, and the profile of "me" must
/// stay as it was (the service once fell back to it and overwrote it).
#[tokio::test(flavor = "current_thread")]
async fn update_without_a_record_is_refused_and_my_profile_stays() {
    connected!(source, repo, {
        // the profile of "me" is the first one, made by the birth (name "Ana")
        let me = repo.me().await.unwrap().unwrap();
        let ana = me.profiles(&*repo).await.unwrap().remove(0);
        let mine = Mine {
            record: ana.card.uid.clone(),
        };
        let other = create(source, &[("name", "Somebody Else")]).await;
        assert!(!other.failed, "{other:?}");
        let anchor = repo.me().await.unwrap().unwrap();
        let p = repo.get(id_of(&mine.record)).await.unwrap().unwrap();
        assert_eq!(p.describes.as_deref(), Some(anchor.urn().as_str()));
        let lost = update(source, &repo, "", &[("name", "Meant For Else")]).await;
        refused(&lost, "form-source-bad-arguments");
        for (record, name) in [(&mine.record, "Ana"), (&other.record, "Somebody Else")] {
            let p = repo.get(id_of(record)).await.unwrap().unwrap();
            assert_eq!(p.card.display_name(), name);
        }
    });
}

/// `describes=me` is refused (deprecated, takes no value), also where a profile of me exists, and nothing is written.
#[tokio::test(flavor = "current_thread")]
async fn a_second_profile_of_me_is_refused() {
    connected!(source, repo, {
        // the first profile of "me" is the one the birth made ("Ana")
        assert_eq!(repo.count().await.unwrap(), 1);
        let second = create(source, &[("name", "Me Again"), ("describes", "me")]).await;
        refused(&second, "form-source-bad-arguments");
        assert_eq!(repo.count().await.unwrap(), 1, "the refused call wrote");
        // a contact without `describes` is still fine
        assert!(!create(source, &[("name", "Contact")]).await.failed);
    });
}

/// A store over a database made by the service itself (the same module, other adapter) behaves the same: `StoreProfiles` is the
/// second adapter of the port.
#[tokio::test(flavor = "current_thread")]
async fn a_second_adapter_of_the_port_does_the_same() {
    use fs_objects::By;
    use fs_person::{NewProfile, ProfilePatch, ProfileWrite, StoreMe, StoreProfiles};
    let me = StoreMe(TursoStore::open_in_memory().await.unwrap());
    let anchor = me.create_me().await.unwrap().anchor;
    let repo = StoreProfiles(me.0);
    let by = By::new(anchor.urn(), anchor.person_ref());
    let made = repo
        .create_profile(&by, NewProfile::named("Via Adapter"))
        .await
        .unwrap();
    let patch = ProfilePatch {
        phone: Some("555".into()),
        ..ProfilePatch::default()
    };
    let changed = repo
        .update_profile(&by, made.id, made.rev, patch)
        .await
        .unwrap()
        .done()
        .unwrap();
    assert_eq!(changed.values("phones").unwrap(), ["555"]);
    assert!(changed.rev > made.rev, "the revision did not move");
    assert_eq!(
        repo.get(made.id).await.unwrap().unwrap().rev,
        changed.rev,
        "the answer names the stored revision"
    );
    assert!(
        repo.update_profile(&by, made.id, changed.rev, ProfilePatch::default())
            .await
            .is_err(),
        "an empty patch is no change"
    );
    assert!(
        repo.delete_profile(&by, made.id, changed.rev)
            .await
            .unwrap()
            .done()
            .is_some()
    );
    assert!(
        repo.delete_profile(&by, made.id, changed.rev)
            .await
            .unwrap()
            .done()
            .is_none(),
        "the second delete found something"
    );
    assert!(
        repo.delete_profile(&by, anchor.id, made.rev)
            .await
            .unwrap()
            .done()
            .is_none(),
        "the anchor is no profile and is not deleted"
    );
}

/// Before "me" is born the store has no owner: a profile is refused with that reason (not a store error), and nothing is written.
#[tokio::test(flavor = "current_thread")]
async fn without_me_a_profile_is_refused_with_the_reason() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let (socket, repo, _stop) = serve(dir.path()).await;
            let c = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let s = &c.client;
            assert!(repo.me().await.unwrap().is_none());
            refused(
                &create(s, &[("name", "Early")]).await,
                "form-source-rejected",
            );
            assert_eq!(repo.count().await.unwrap(), 0);
            // then "me", and the first profile of the empty database is made
            assert!(
                !invoke(s, COMMAND_CREATE, "", &[("name", "Ana")])
                    .await
                    .failed
            );
            assert!(!create(s, &[("name", "Early")]).await.failed);
            // the first profile of the birth ("Ana") and the contact
            assert_eq!(repo.count().await.unwrap(), 2);
        })
        .await;
}
