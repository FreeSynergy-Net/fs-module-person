//! The whole module over ONE fs-objects store: "me" and the profiles.
//!
//! Pattern: Adapter – [`PersonStore`] is `MeRepo` and `ProfileRepo` on one store. `TursoStore` cannot be cloned, so two
//! adapters cannot each own it; this one owns it once and both ports read the same objects (the anchor and the profiles that
//! describe it). It is also exported as `StoreMe` ("me" in a store), so `MeRepo` over a store is written once. Deviation: none.

use async_trait::async_trait;
use fs_objects::{Result, Store};

use crate::profile_ports::profile_ports;
use crate::store::{create_in, me_in};
use crate::{AccountFacts, Anchor, Created, MeRepo, PersonRepo};

/// "Me" and the profiles in one store.
pub struct PersonStore<S>(pub S);

#[async_trait]
impl<S: Store> MeRepo for PersonStore<S> {
    async fn me(&self) -> Result<Option<Anchor>> {
        me_in(&self.0).await
    }

    async fn create_me_as(&self, anchor: Anchor) -> Result<Created> {
        create_in(&self.0, anchor).await
    }
}

profile_ports!(PersonStore);

/// A store holds cards, not accounts: it has no answer, so nothing is marked (the actor kind of an account is not built yet).
impl<S: Store> AccountFacts for PersonStore<S> {}

impl<S: Store> PersonRepo for PersonStore<S> {
    fn written(&self) -> Option<tokio::sync::broadcast::Receiver<fs_objects::Activity>> {
        Some(self.0.subscribe())
    }
}
