//! The module out of its start value (`build`, `PersonMaker`): who "me" is comes from the store of the data folder, who is a
//! person comes from the root, and what is missing makes no module and no person.
//!
//! Pattern: Scenario test; counter-proofs: a root that names no person source gets bots only, a data folder that cannot be made
//! gets no module, the sample data and a service that was not built tell no "me".

#![cfg(unix)]

mod common;

use std::collections::BTreeSet;
use std::sync::Arc;

use fs_interfaces::formsource_capnp::form_source;
use fs_interfaces::object::Keyed;
use fs_person::{MeRepo, SampleRepo, sample_anchor};
use fs_person_service::{PROVIDER, PersonMaker, build_over};
use fs_rpc::{AllBots, Made, Maker, OsUserIsPerson, Start};
use fs_types::{BasicValue as _, PersonArt, PersonRef, Reference};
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

/// The maker tells the stored "me": born at the first make, the same at the second, whatever owner the root put in.
#[tokio::test(flavor = "current_thread")]
async fn the_maker_tells_the_person_of_its_own_store() {
    let dir = dir();
    let data = dir.path().join("person");
    LocalSet::new()
        .run_until(async {
            let first = PersonMaker
                .make(Start::new(&data, OsUserIsPerson))
                .await
                .unwrap()
                .me()
                .expect("born at the first start");
            let again = PersonMaker
                .make(Start::new(&data, OsUserIsPerson).with_owner(stranger()))
                .await
                .unwrap()
                .me()
                .expect("found at the second start");
            assert_eq!(again, first);
            assert_ne!(again, stranger(), "the module is the source of persons");
        })
        .await;
}

/// A data folder that cannot be made (a file is in the way) makes no module, so there is no "me" to hand out.
#[tokio::test(flavor = "current_thread")]
async fn no_data_folder_no_module() {
    let dir = dir();
    let file = dir.path().join("file");
    std::fs::write(&file, b"x").unwrap();
    for data in [file.clone(), file.join("below")] {
        let made = PersonMaker.make(Start::new(data, OsUserIsPerson)).await;
        assert!(made.is_err());
    }
}

/// With `AllBots` (the closed default of a composition) the door refuses a read: nobody became a person by being in-process.
#[tokio::test(flavor = "current_thread")]
async fn a_root_without_a_person_source_gets_bots_only() {
    let dir = dir();
    LocalSet::new()
        .run_until(async {
            let repo = Arc::new(fs_person::PersonStore(
                fs_objects::TursoStore::open_in_memory().await.unwrap(),
            ));
            let start = Start::new("unused", AllBots);
            let service = build_over(repo.clone(), &start).await.unwrap();
            assert!(repo.me().await.unwrap().is_some());
            let (socket, _stop) = common::serve_service(dir.path(), service).await;
            let connection = fs_rpc::connect::<form_source::Client>(&socket)
                .await
                .unwrap();
            common::refused_at_the_door(common::page(&connection.client, "me").await);
        })
        .await;
}

/// The sample data and a service put together by hand tell no composition root a "me".
#[tokio::test(flavor = "current_thread")]
async fn sample_data_and_an_unbuilt_service_tell_no_me() {
    let start = Start::new("unused", OsUserIsPerson);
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
    let compiled: BTreeSet<String> = PersonMaker
        .catalog()
        .iter()
        .map(|f| f.name.to_owned())
        .collect();
    assert_eq!(compiled, installed);
    for file in PersonMaker.catalog() {
        let on_disk = std::fs::read(folder.join(file.name)).unwrap();
        assert!(on_disk == file.bytes, "{} differs", file.name);
    }
}
