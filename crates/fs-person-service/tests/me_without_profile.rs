//! The state "me exists WITHOUT any profile": a store born before the first profile was made by the birth
//! (an older start of the service did leave it). Every other test births "me" WITH a name, so this file builds the state directly in the store.
//!
//! Pattern: Scenario test over the real store, the real core and the real door; the state is made behind the service (as an older
//! start made it) and every test names what a wrong implementation would get wrong.
#![cfg(unix)]

mod at_support;
mod common;
#[macro_use]
mod crud_common;

use std::sync::Arc;

use common::{Repo, invoke, page_with, serve_service};
use crud_common::{create, id_of, refused};
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_person::{ActorKind, KindWrite, MeRepo, PersonStore, ProfileRepo};
use fs_person_service::{COMMAND_CREATE, COMMAND_PROFILE_CREATE, FORM_ROWS};
use tokio::task::LocalSet;

/// "me" born behind the service, no profile; the service is served over it and `body` runs with the connected source.
macro_rules! profileless {
    ($source:ident, $repo:ident, $body:block) => {{
        let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
        let $repo: Repo = Arc::new(PersonStore(
            fs_objects::TursoStore::open_in_memory().await.unwrap(),
        ));
        $repo.create_me().await.unwrap();
        $repo.mark_me(ActorKind::Human).await.unwrap();
        LocalSet::new()
            .run_until(async {
                let service = common::open($repo.clone()).await;
                let (socket, _stop) = serve_service(dir.path(), service).await;
                let connection = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                    .await
                    .unwrap();
                let $source = &connection.client;
                assert_eq!($repo.count().await.unwrap(), 0, "the state: no profile");
                $body
            })
            .await;
    }};
}

/// The list of a "me" without a profile is empty and still offers "New": a wrong list would hide the way out of this state.
#[tokio::test(flavor = "current_thread")]
async fn the_list_is_empty_and_offers_new() {
    profileless!(source, repo, {
        let empty = page_with(source, FORM_ROWS, "", "", 10).await.unwrap();
        assert_eq!(empty.rows.len(), 0, "no profile, no rows");
        assert_eq!(empty.may, [COMMAND_PROFILE_CREATE]);
    });
}

/// `describes=me` is refused (the param is deprecated and takes no value: `person.profile.create` is not human only, so it must not be a way to become
/// "me"), nothing is written; the way out of this state is `me.create` (the repair below) or `person.me.choose`.
#[tokio::test(flavor = "current_thread")]
async fn describes_me_is_refused_even_where_nobody_is_me() {
    profileless!(source, repo, {
        let made = create(source, &[("name", "Me Myself"), ("describes", "me")]).await;
        refused(&made, "form-source-bad-arguments");
        assert!(made.detail.contains("person.me.choose"), "{made:?}");
        assert_eq!(repo.count().await.unwrap(), 0, "the refused call wrote");
        // an empty value is harmless
        let ok = create(source, &[("name", "Contact"), ("describes", "")]).await;
        assert!(!ok.failed, "{ok:?}");
        let p = repo.get(id_of(&ok.record)).await.unwrap().unwrap();
        assert_eq!(p.describes, None);
        // the person's own act makes it me
        let chosen = invoke(
            source,
            fs_person_service::COMMAND_ME_CHOOSE,
            "",
            &[("id", &ok.record)],
        )
        .await;
        assert!(!chosen.failed, "{chosen:?}");
    });
}

/// The repair is idempotent: `me.create` WITH a name on that "me" says `me-exists` AND makes the first profile; nothing twice.
#[tokio::test(flavor = "current_thread")]
async fn me_create_with_a_name_repairs_the_missing_first_profile() {
    profileless!(source, repo, {
        let made = invoke(source, COMMAND_CREATE, "", &[("name", "Ana")]).await;
        assert!(!made.failed, "{made:?}");
        assert_eq!(made.text, "me-exists");
        assert_eq!(repo.count().await.unwrap(), 1, "the first profile");
        let me = repo.me().await.unwrap().unwrap();
        let found = me.profiles(&*repo).await.unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].card.display_name(), "Ana");
        // again: nothing is written twice
        let twice = invoke(source, COMMAND_CREATE, "", &[("name", "Other")]).await;
        assert_eq!(twice.text, "me-exists");
        assert_eq!(repo.count().await.unwrap(), 1);
    });
}
