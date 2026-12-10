//! The kind a record states that this version cannot read (a newer word, a damaged value), and a legacy `me` before its mark: both
//! answer `unknown` and nothing is marked over them. Each test names what a wrong implementation would get wrong.
//!
//! Pattern: Scenario test over the real store, core and door (the same fixtures as `actor_kind.rs`).
#![cfg(unix)]

mod common;
#[macro_use]
mod crud_common;

use std::sync::Arc;

use common::{Repo, invoke, invoke_expect, serve_service};
use crud_common::{refused, rev_of};
use fs_interfaces::formsource_capnp::form_source;
use fs_objects::{By, Store};
use fs_person::{KIND_KEY, MeRepo, NewProfile, PersonStore, ProfileWrite};
use fs_person_service::{COMMAND_FACTS, COMMAND_KIND_CHANGE, Owner, PersonCore};
use tokio::task::LocalSet;

/// An account that is not the owner.
const OTHER: &str = "urn:uuid:01900000-0000-7000-8000-0000000000aa";

async fn describing(repo: &Repo, account: &str, name: &str) -> String {
    let me = repo.me().await.unwrap().unwrap();
    let by = By::new(me.urn(), me.person_ref());
    let mut new = NewProfile::named(name);
    new.describes = Some(account.to_owned());
    let made = repo.create_profile(&by, new).await.unwrap();
    format!("urn:uuid:{}", made.id)
}

async fn facts(source: &form_source::Client, account: &str) -> String {
    let said = invoke(source, COMMAND_FACTS, account, &[]).await;
    assert!(!said.failed, "{said:?}");
    said.text
}

async fn mark(
    source: &form_source::Client,
    repo: &Repo,
    record: &str,
    to: &str,
    reason: &str,
) -> common::Answer {
    let rev = rev_of(repo, record).await;
    invoke_expect(
        source,
        COMMAND_KIND_CHANGE,
        record,
        &[("to", to), ("reason", reason)],
        &rev,
    )
    .await
}

/// Writes `value` as the stored kind of the record `record` behind the service (a newer version, a damaged value).
async fn stamp(repo: &Repo, record: &str, value: serde_json::Value) {
    let id: fs_objects::ObjectId = record.trim_start_matches("urn:uuid:").parse().unwrap();
    let mut object = repo.0.get(id).await.unwrap().unwrap();
    object.content[KIND_KEY] = value;
    let me = repo.me().await.unwrap().unwrap();
    let by = By::new(me.urn(), me.person_ref());
    let write = fs_objects::Write::Put {
        expect: Some(object.rev),
        object,
    };
    repo.0.write_by(&by, vec![write]).await.unwrap();
}

/// A stored kind this version cannot read (an unknown word, an object) answers `unknown`, never `no`, and no mark is made over it: it
/// is not "nothing yet". A wrong reading as human would make an unknown thing "not an agent"; a first mark over it would bypass
/// "an AI never becomes a human".
#[tokio::test(flavor = "current_thread")]
async fn an_unreadable_stored_kind_is_unknown_and_blocks_every_mark() {
    for value in [
        serde_json::json!("core.machine"),
        serde_json::json!({"a": 1}),
    ] {
        connected!(source, repo, {
            let profile = describing(&repo, OTHER, "Sol").await;
            stamp(&repo, &profile, value.clone()).await;
            assert_eq!(
                facts(source, OTHER).await,
                "agent=unknown supervised=unknown",
                "{value}"
            );
            for to in ["core.human", "core.ai"] {
                let a = mark(source, &repo, &profile, to, "first").await;
                refused(&a, "form-source-rejected");
            }
            assert_eq!(
                facts(source, OTHER).await,
                "agent=unknown supervised=unknown"
            );
        });
    }
}

/// A legacy `me` (born before the mark existed, not yet marked by a start) is never read as human: `person.facts` says `unknown` until
/// the start marks it. A fail-open default here would call an unmarked account "not an agent".
#[tokio::test(flavor = "current_thread")]
async fn a_legacy_me_before_its_mark_is_unknown() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let repo: Repo = Arc::new(PersonStore(
        fs_objects::TursoStore::open_in_memory().await.unwrap(),
    ));
    let born = repo.create_me().await.unwrap();
    assert_eq!(born.anchor.kind, None);
    LocalSet::new()
        .run_until(async {
            let service = common::open(repo.clone()).await;
            let (socket, _stop) = serve_service(dir.path(), service).await;
            let c = fs_rpc::connect::<form_source::Client>(&socket)
                .await
                .unwrap();
            assert_eq!(
                facts(&c.client, &born.anchor.urn()).await,
                "agent=unknown supervised=unknown"
            );
        })
        .await;
}

/// An unreadable kind on `me` is not overwritten by the start (it is not "absent"), and `me` stays unknown.
#[tokio::test(flavor = "current_thread")]
async fn the_start_leaves_an_unreadable_kind_of_me_alone() {
    let repo: Repo = Arc::new(PersonStore(
        fs_objects::TursoStore::open_in_memory().await.unwrap(),
    ));
    let born = repo.create_me().await.unwrap();
    stamp(&repo, &born.anchor.urn(), serde_json::json!("core.machine")).await;
    let owner = Owner::read(&*repo).await.unwrap();
    PersonCore::new(repo.clone(), owner)
        .ensure_me(
            &common::me(),
            fs_interfaces::module::Actor::Person,
            fs_types::Utc::from_millis(0),
        )
        .await
        .unwrap();
    let object = repo.0.get(born.anchor.id).await.unwrap().unwrap();
    assert_eq!(object.content[KIND_KEY], "core.machine");
    assert_eq!(repo.me().await.unwrap().unwrap().kind, None);
}
