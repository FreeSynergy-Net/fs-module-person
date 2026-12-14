//! The three sorts of key of an AI actor: transport name, model key, role name.
//!
//! Pattern: Value Object (type parameters of `Key`) – each sort is a [`KeyKind`] and an alias; the form of a model key is
//! `provider/model`, the others are plain names. Deviation: none.

use crate::key::{Catalog, Key, KeyKind, plain};

/// The sort "transport": the way an AI actor talks to its model (`anthropic-api`, `claude-code`, ...).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Transport;

/// The sort "model": `provider/model`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Model;

/// The sort "role": what an AI actor is for (`advisor`, `controller`, ...).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Role;

impl KeyKind for Transport {
    const WHAT: &'static str = "transport";

    fn well_formed(text: &str) -> bool {
        plain(text)
    }
}

impl KeyKind for Model {
    const WHAT: &'static str = "model";

    fn well_formed(text: &str) -> bool {
        text.split_once('/')
            .is_some_and(|(provider, model)| plain(provider) && plain(model))
    }
}

impl KeyKind for Role {
    const WHAT: &'static str = "role";

    fn well_formed(text: &str) -> bool {
        plain(text)
    }
}

/// A registered transport, checked.
pub type TransportName = Key<Transport>;
/// A model of the provider/model catalog, checked.
pub type ModelKey = Key<Model>;
/// A role the catalog names, checked.
pub type RoleName = Key<Role>;

/// The transports a holder may choose.
pub type TransportCatalog = Catalog<Transport>;
/// The models a holder may choose.
pub type ModelCatalog = Catalog<Model>;
/// The roles a holder may give.
pub type RoleCatalog = Catalog<Role>;
