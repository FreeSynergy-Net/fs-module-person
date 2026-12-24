//! Shared by the crud tests: a service with "me" born, the id of a record, the refusal check, the create call, and a card changed
//! behind the service.
#![allow(dead_code, unused_macros)]

use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_lib_jscontact::Card;
use fs_objects::{By, ObjectId, Store, Write};
use fs_person::{MeRepo, Profile, ProfileRepo, RevisionWire as _};
use fs_person_service::COMMAND_PROFILE_CREATE;

use crate::common::{Answer, invoke, invoke_expect};

macro_rules! connected {
    ($source:ident, $repo:ident, $body:block) => {{
        let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
        tokio::task::LocalSet::new()
            .run_until(async {
                let (socket, $repo, _stop) = crate::common::serve(dir.path()).await;
                let connection = fs_rpc::connect::<
                    fs_kernel_interfaces::formsource_capnp::form_source::Client,
                >(&at_support::at(&socket))
                .await
                .unwrap();
                let $source = &connection.client;
                let born = crate::common::invoke(
                    $source,
                    fs_person_service::COMMAND_CREATE,
                    "",
                    &[("name", "Ana")],
                )
                .await;
                assert!(!born.failed, "{born:?}");
                $body
            })
            .await;
    }};
}

pub fn id_of(record: &str) -> ObjectId {
    record
        .strip_prefix("urn:uuid:")
        .expect("urn:uuid")
        .parse()
        .unwrap()
}

/// Changes the card of a stored profile behind the service, as an import would have; answers the profile as it is then.
pub async fn rewrite(
    repo: &crate::common::Repo,
    id: ObjectId,
    change: impl FnOnce(&mut Card),
) -> Profile {
    let mut o = repo.0.get(id).await.unwrap().unwrap();
    let mut card = repo.get(id).await.unwrap().unwrap().card;
    change(&mut card);
    o.content = card.to_value();
    let a = repo.me().await.unwrap().unwrap();
    let by = By::new(a.urn(), a.person_ref());
    let write = Write::Put {
        object: o,
        expect: None,
    };
    repo.0.write_by(&by, vec![write]).await.unwrap();
    repo.get(id).await.unwrap().unwrap()
}

pub fn refused(a: &Answer, kind: &str) {
    assert!(a.failed, "the call went through: {a:?}");
    assert_eq!(a.kind, kind, "{a:?}");
}

pub async fn create(source: &form_source::Client, pairs: &[(&str, &str)]) -> Answer {
    invoke(source, COMMAND_PROFILE_CREATE, "", pairs).await
}

/// The revision the dialog would have read of `record` (`urn:uuid:...`): what is stored now; `0` where there is no such profile.
pub async fn rev_of(repo: &crate::common::Repo, record: &str) -> String {
    let id = record
        .strip_prefix("urn:uuid:")
        .unwrap_or(record)
        .parse()
        .ok();
    match id {
        Some(id) => repo
            .get(id)
            .await
            .unwrap()
            .map_or_else(|| "0".to_owned(), |p| p.rev.wire()),
        None => "0".to_owned(),
    }
}

/// `person.update` of `record` with the `expect` stored now, as a caller that has just read it.
pub async fn update(
    source: &form_source::Client,
    repo: &crate::common::Repo,
    record: &str,
    pairs: &[(&str, &str)],
) -> Answer {
    let rev = rev_of(repo, record).await;
    invoke_expect(
        source,
        fs_person_service::COMMAND_UPDATE,
        record,
        pairs,
        &rev,
    )
    .await
}

/// `person.delete` of `record` with the `expect` stored now, as a caller that has just read it.
pub async fn delete(
    source: &form_source::Client,
    repo: &crate::common::Repo,
    record: &str,
    pairs: &[(&str, &str)],
) -> Answer {
    let rev = rev_of(repo, record).await;
    invoke_expect(
        source,
        fs_person_service::COMMAND_DELETE,
        record,
        pairs,
        &rev,
    )
    .await
}
