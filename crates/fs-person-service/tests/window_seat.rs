//! The WINDOW of a program over the linked person: the door of the module makes the connection for the attested program
//! (`Made::window`); the default of the trait refuses, and a linked window found no person (starter test
//! `the_carried_revision_is_saved_...`). The test names what a missing override gets wrong.
//!
//! Pattern: Scenario test over the real store and the real service as a `Made`.
#![cfg(unix)]

mod at_support;
mod common;

use std::sync::Arc;

use fs_kernel_interfaces::module::ProgramName;
use fs_objects::TursoStore;
use fs_person::PersonStore;
use fs_rpc::{Attested, Made};
use tokio::task::LocalSet;

/// An attested program gets a connection to the person door; the default of `Made::window` would answer `None`.
#[tokio::test(flavor = "local")]
async fn the_window_of_an_attested_program_gets_a_connection() {
    LocalSet::new()
        .run_until(async {
            let repo = Arc::new(PersonStore(TursoStore::open_in_memory().await.unwrap()));
            let mut service = common::open(repo).await;
            let window = service.window(
                &common::me(),
                Attested::Program(ProgramName::of_installed("people").expect("a program name")),
            );
            assert!(
                window.is_some(),
                "no window connection: the default refused"
            );
        })
        .await;
}
