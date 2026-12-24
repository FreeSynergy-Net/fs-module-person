//! `fs-person-service`: the person module as a service (one process per person) over fs-rpc. It serves the form source of the
//! module `person` as `Guarded<Handled<PersonCore>>` (rights: `PersonRules`):
//! the command `me.create` and the form `me` (the one person of this installation, or nothing yet).
//!
//! Nobody names the actor: there is no `--actor` and no `actor` argument. The connection only decides who may call (fs-rpc admits
//! the same user, read from the system); the log names the anchor as the actor of its own birth, not the caller (the tie of a user
//! to the anchor comes with fs-identity).
//!
//! The library takes NOTHING from its process: the composition root (the binary of this crate, or a program that links the module
//! in through [`maker()`], feature `maker`) hands it one start value, and [`build`] makes the module of it. The feature `client` is not part of
//! the module: it is the way of OTHER composition roots to a running service.
//!
//! Pattern: Facade – this file only declares modules and re-exports.

#![deny(missing_docs)]
#![warn(clippy::pedantic)]
// The generated `Server` trait is async for every method, also those that never wait.
#![allow(clippy::unused_async_trait_impl)]

mod ai_change;
mod ai_create;
mod ai_form;
mod ai_guard;
mod ai_handlers;
mod build;
#[cfg(feature = "client")]
mod client;
mod commands;
mod core;
mod expect_slot;
mod facts_form;
mod facts_handler;
mod feed;
mod forms;
mod handler;
mod kind_change;
pub mod layout;
mod limits;
#[cfg(feature = "maker")]
mod maker;
mod me_choose;
mod me_create;
mod mine;
mod names;
mod names_find_handler;
mod names_get_handler;
mod names_read;
pub mod natives;
#[cfg(all(test, feature = "maker"))]
mod neighbour_tests;
mod neighbours;
mod owner;
mod pages;
mod people;
#[cfg(test)]
mod people_search_tests;
mod profile_handlers;
#[cfg(all(test, feature = "maker"))]
mod proofs_tests;
mod published;
mod readers;
mod rows;
mod rules;
mod search;
mod seats;
mod service;
#[cfg(test)]
mod test_data;
mod unmarked;
mod viewer;
mod write_commands;

pub use ai_change::{
    AI_RENAME_ARGS, AI_SET_MODEL_ARGS, AI_SET_ROLE_ARGS, AI_SET_TRANSPORT_ARGS, COMMAND_AI_RENAME,
    COMMAND_AI_SET_MODEL, COMMAND_AI_SET_ROLE, COMMAND_AI_SET_TRANSPORT,
};
pub use ai_create::{AI_CREATE_ARGS, COMMAND_AI_CREATE};
pub use build::{build, build_over};
#[cfg(feature = "client")]
pub use client::{
    InstalledOwner, PersonServiceOwner, RetryWindow, Waiting, installation_owner,
    installation_source, me_ids, no_me_message, service_program,
};
#[cfg(feature = "client")]
#[allow(deprecated, reason = "re-exported until 0.7.0")]
pub use client::{NOT_SET_UP_CODE, NotSetUp, Pending, installation_owner_late};
pub use commands::{
    CHOOSE_ARGS, COMMAND_DELETE, COMMAND_FACTS, COMMAND_KIND_CHANGE, COMMAND_ME_CHOOSE,
    COMMAND_PROFILE_CREATE, COMMAND_UPDATE, CREATE_ARGS, DELETE_ARGS, DESCRIBES_ME, FACTS_ARGS,
    KIND_CHANGE_ARGS, UPDATE_ARGS,
};
pub use core::PersonCore;
pub use forms::{
    COMMAND_CREATE, FORM_AI_CHOICES, FORM_AI_SETTINGS, FORM_ME, FORM_RECORD, FORM_ROWS, FORM_TILES,
    LEVEL, PAGE_MAX, PROVIDER, SCOPE_ALL,
};
pub use handler::Unit;
pub use limits::{Limits, LimitsProblem, NOTES_HARD_MAX_BYTES};
#[cfg(feature = "maker")]
pub use maker::{PersonMaker, maker};
pub use names::{PROGRAM, SAMPLE_PROGRAM, socket_program};
pub use names_read::{
    COMMAND_NAMES_FIND, COMMAND_NAMES_GET, NAMES_FIND_ARGS, NAMES_GET_ARGS, is_names_read,
};
pub use owner::Owner;
pub use readers::{ReadersProblem, readers_from_toml, shipped_readers};
pub use rows::{MEDIA, me_record, profile_record, profile_records, record_fields, state_word};
pub use rules::{NO_CONNECTION, NOT_A_PERSON, NOT_THE_OWNER, PersonRules};
pub use seats::shipped_seats;
pub use service::PersonService;
