//! The first start reads the form of a single profile on a store that has no "me" yet: the answer is the EMPTY page (the form `me`
//! opens and the person types the name), never a refusal. Once "me" exists, a scope that is no id is unknown again.
//!
//! Pattern: Scenario test over the real store, the real core and the real door.
#![cfg(unix)]

mod at_support;
mod common;

use common::{invoke, page_typed, serve};
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_person_service::{COMMAND_CREATE, FORM_AI_CHOICES, FORM_AI_SETTINGS, FORM_RECORD};
use tokio::task::LocalSet;

/// An empty store: no scope breaks the first read (empty, "me", something that is no id): an empty page with total 0. Nothing is
/// written by the read.
#[tokio::test(flavor = "local")]
async fn without_me_the_single_profile_read_answers_the_empty_page() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let (socket, repo, _stop) = serve(dir.path()).await;
            let c = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            for scope in ["", "me", "not an id"] {
                let shown = page_typed(&c.client, "Profile", FORM_RECORD, scope, "", 10)
                    .await
                    .unwrap_or_else(|e| panic!("{scope:?} was refused: {e}"));
                assert_eq!((shown.rows.len(), shown.total), (0, Some(0)), "{scope:?}");
                // the form of the AI settings is read the same way by the first start
                let ai = page_typed(&c.client, "Profile", FORM_AI_SETTINGS, scope, "", 10)
                    .await
                    .unwrap_or_else(|e| panic!("ai-settings {scope:?} was refused: {e}"));
                assert_eq!((ai.rows.len(), ai.total), (0, Some(0)), "ai {scope:?}");
                let choices = page_typed(&c.client, "AiChoice", FORM_AI_CHOICES, scope, "", 10)
                    .await
                    .unwrap_or_else(|e| panic!("ai-choices {scope:?} was refused: {e}"));
                assert_eq!(choices.rows.len(), 0, "choices {scope:?}");
            }
            assert!(fs_person::MeRepo::me(&*repo).await.unwrap().is_none());
        })
        .await;
}

/// With "me" the scope that is no id is still refused as unknown (the empty answer is only for the first read).
#[tokio::test(flavor = "local")]
async fn with_me_a_scope_that_is_no_id_stays_unknown() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let (socket, _repo, _stop) = serve(dir.path()).await;
            let c = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let made = invoke(&c.client, COMMAND_CREATE, "", &[("name", "Ana")]).await;
            assert!(!made.failed, "{made:?}");
            let refused = page_typed(&c.client, "Profile", FORM_RECORD, "not an id", "", 10).await;
            assert!(refused.is_err(), "a scope that is no id was served");
            let ai = page_typed(&c.client, "Profile", FORM_AI_SETTINGS, "not an id", "", 10).await;
            assert!(ai.is_err(), "an AI scope that is no id was served");
            let choices =
                page_typed(&c.client, "AiChoice", FORM_AI_CHOICES, "colour", "", 10).await;
            assert!(choices.is_err(), "an unknown sort was served");
        })
        .await;
}
