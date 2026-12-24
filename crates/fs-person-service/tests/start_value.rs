//! The module out of its start value (`build`, `PersonMaker`): who "me" is comes from the store of the data folder, who is a
//! person comes from the root, and what is missing makes no module and no person.
//!
//! Pattern: Scenario test; counter-proofs: a root that names no person source gets bots only, a data folder that cannot be made
//! gets no module, the sample data and a service that was not built tell no "me".

#![cfg(unix)]

mod at_support;
mod common;

use std::collections::BTreeSet;
use std::sync::Arc;

use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::object::Keyed;
use fs_kernel_types::{BasicValue as _, PersonArt, PersonRef, Reference};
use fs_objects::Store as _;
use fs_person::{MeRepo, SampleRepo, sample_anchor};
use fs_person_service::{PROVIDER, PersonMaker, build_over};
use fs_rpc::{AllBots, Made, Maker, Start};
use tokio::task::LocalSet;

fn dir() -> tempfile::TempDir {
    tempfile::Builder::new().prefix("fs").tempdir().unwrap()
}

fn stranger() -> PersonRef {
    PersonRef {
        id: Reference::parse("urn:uuid:01900000-0000-7000-8000-0000000000ff").unwrap(),
        art: PersonArt::Person,
        abzug: None,
    }
}

/// The maker tells the stored "me" of its own store and never makes one: the first make leaves it missing (nothing born), a "me"
/// that the first act put into the store is told at the next make, whatever owner the root put in.
#[tokio::test(flavor = "local")]
async fn the_maker_tells_the_person_of_its_own_store() {
    let dir = dir();
    let data = dir.path().join("person");
    LocalSet::new()
        .run_until(async {
            let first = PersonMaker.make(common::started(&data)).await.unwrap();
            assert_eq!(first.me(), None, "a start makes no me");
            drop(first);
            let born = {
                let store = fs_objects::TursoStore::open(data.join("objects.db"))
                    .await
                    .unwrap();
                let repo = fs_person::PersonStore(store);
                repo.create_me().await.unwrap().anchor.person_ref()
            };
            let again = PersonMaker
                .make(common::started(&data).with_owner(stranger()))
                .await
                .unwrap()
                .me()
                .expect("found at the next start");
            assert_eq!(again, born);
            assert_ne!(again, stranger(), "the module is the source of persons");
        })
        .await;
}

/// A data folder that cannot be made (a file is in the way) makes no module, so there is no "me" to hand out.
#[tokio::test(flavor = "local")]
async fn no_data_folder_no_module() {
    let dir = dir();
    let file = dir.path().join("file");
    std::fs::write(&file, b"x").unwrap();
    // The start value takes only a checked folder (`PrivateDataDir`), so a folder that cannot be made is refused BEFORE any module
    // exists: there is no start value to make a module of.
    for data in [file.clone(), file.join("below")] {
        assert!(fs_rpc::PrivateDataDir::prepare(&data).is_err());
    }
}

/// With `AllBots` (the closed default of a composition) nothing is born and no "me" is told, and the door refuses a read. A
/// stored anchor is still told.
#[tokio::test(flavor = "local")]
async fn a_root_without_a_person_source_gets_bots_only() {
    let dir = dir();
    LocalSet::new()
        .run_until(async {
            let repo = Arc::new(fs_person::PersonStore(
                fs_objects::TursoStore::open_in_memory().await.unwrap(),
            ));
            let start = Start::new(common::unused_data(), AllBots).with_self_caller(common::me());
            let service = build_over(repo.clone(), &start).await.unwrap();
            assert_eq!(service.me(), None);
            assert!(repo.me().await.unwrap().is_none(), "no birth");
            let stored = common::seeded().await;
            let told = build_over(stored, &start).await.unwrap().me();
            assert_eq!(told, Some(sample_anchor().person_ref()));
            let (socket, _stop) = common::serve_service(dir.path(), service).await;
            let connection = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            common::refused_at_the_door(common::page(&connection.client, "me").await);
        })
        .await;
}

/// A store that already has an owner that is no person: the start makes a module all the same (it births nothing, so it cannot
/// fail there) and tells no "me"; the one birth, `me.create`, is refused with the named state (`already-owned`, 409) and writes nothing.
#[tokio::test(flavor = "local")]
async fn a_failed_birth_is_refused_at_me_create_not_at_the_start() {
    let dir = dir();
    let store = fs_objects::TursoStore::open_in_memory().await.unwrap();
    let other = fs_person::Anchor::new();
    let mut note = other.to_object();
    note.envelope.object_type = "Note".into();
    let by = fs_objects::By::new(other.urn(), other.person_ref());
    store.birth(&by, note).await.unwrap();
    let repo = Arc::new(fs_person::PersonStore(store));
    assert!(repo.me().await.unwrap().is_none());
    LocalSet::new()
        .run_until(async {
            let service = build_over(repo.clone(), &common::unused_start())
                .await
                .unwrap();
            assert_eq!(service.me(), None);
            let (socket, _stop) = common::serve_service(dir.path(), service).await;
            let connection = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let refused = common::invoke(
                &connection.client,
                fs_person_service::COMMAND_CREATE,
                "",
                &[("name", "Ana")],
            )
            .await;
            assert!(refused.failed, "{refused:?}");
            assert_eq!(refused.kind, "form-source-already-owned", "{refused:?}");
            assert!(repo.me().await.unwrap().is_none());
        })
        .await;
}

/// The data folder is checked, not only made: behind a symbolic link there is no module and nothing is written.
#[tokio::test(flavor = "local")]
async fn a_linked_data_folder_makes_no_module() {
    let dir = dir();
    let (real, link) = (dir.path().join("real"), dir.path().join("link"));
    std::fs::create_dir(&real).unwrap();
    std::os::unix::fs::symlink(&real, &link).unwrap();
    // refused by the type that the start value takes: no module, and nothing is written behind the link
    assert!(fs_rpc::PrivateDataDir::prepare(&link).is_err());
    assert_eq!(std::fs::read_dir(&real).unwrap().count(), 0);
}

/// The sample data and a service put together by hand tell no composition root a "me".
#[tokio::test(flavor = "local")]
async fn sample_data_and_an_unbuilt_service_tell_no_me() {
    let start = common::unused_start();
    let sample = build_over(Arc::new(SampleRepo::new()), &start)
        .await
        .unwrap();
    assert_eq!(sample.me(), None);
    let repo = common::seeded().await;
    assert_eq!(common::open(repo.clone()).await.me(), None);
    let built = build_over(repo, &start).await.unwrap();
    assert_eq!(built.me(), Some(sample_anchor().person_ref()));
}

/// The maker: the provider id, no needs, and a catalog that is the installed folder byte for byte.
#[test]
fn the_catalog_of_the_maker_is_the_installed_one() {
    assert_eq!(PersonMaker.key(), PROVIDER);
    assert_eq!(PersonMaker.needs(), [] as [&str; 0]);
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog");
    let installed: BTreeSet<String> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    // The words are packed at packaging time into `catalog/texts/`; `tests/packed_texts.rs` holds the compiled ones.
    let own = |name: &str| {
        let end = std::path::Path::new(name).extension();
        !end.is_some_and(|e| e == "mf2m" || e == "mf2b")
    };
    let compiled: BTreeSet<String> = PersonMaker
        .catalog()
        .iter()
        .filter(|f| own(f.name))
        .map(|f| f.name.to_owned())
        .collect();
    assert_eq!(compiled, installed);
    for file in PersonMaker.catalog().iter().filter(|f| own(f.name)) {
        let on_disk = std::fs::read(folder.join(file.name)).unwrap();
        assert!(on_disk == file.bytes, "{} differs", file.name);
    }
}
