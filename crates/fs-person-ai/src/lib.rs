//! `fs-person-ai`: the AI section of a person-kind actor of the person module (cut "AI actors", package AI-3a, part a).
//!
//! Pattern: Repository + Registry – [`AiSettings`] are objects of their own (holder, transport, model, role) that DESCRIBE the
//! record of an AI actor and never touch the human fact model; [`AiRepo`] is the port the person module's store implements; the
//! transports, models and roles are DATA ([`AiCatalogs`], TOML files the package ships), checked into [`TransportName`],
//! [`ModelKey`] and [`RoleName`] once at the edge. The kind brings its own settings: nothing here asks "is it an AI", and the
//! commands that change the settings are the holder's alone (the door says `human_only`, the person module refuses an actor that
//! is the AI itself). Not here: forms, chat, sessions, accounts, keys or secrets, the instruction layers (cards).

#![deny(missing_docs)]
#![warn(clippy::pedantic)]

mod catalogs;
mod holder;
mod key;
mod kinds;
mod repo;
mod seed;
mod settings;
mod store;

pub use catalogs::AiCatalogs;
pub use holder::HolderRef;
pub use key::{Catalog, Key, KeyKind, NotAKey};
pub use kinds::{
    Model, ModelCatalog, ModelKey, Role, RoleCatalog, RoleName, Transport, TransportCatalog,
    TransportName,
};
pub use repo::{AiRecord, AiRepo, Replaced};
pub use seed::{SeedRow, seed_from_toml, shipped_seed};
pub use settings::{AiSettings, HOLDER_KEY, MODEL_KEY, ROLE_KEY, TRANSPORT_KEY, TYPE};
pub use store::{make_in, of_in, replace_in};
