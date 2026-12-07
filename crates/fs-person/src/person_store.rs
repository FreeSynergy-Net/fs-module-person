//! The whole module over ONE fs-objects store: "me" and the profiles.
//!
//! Pattern: Adapter – [`PersonStore`] is `MeRepo` and `ProfileRepo` on one store. `TursoStore` cannot be cloned, so the two
//! adapters `StoreMe` and `StoreProfiles` cannot each own it; this one owns it once and both ports read the same objects
//! (the anchor and the profiles that describe it). Deviation: none, it only joins the free steps the two adapters also use.

use async_trait::async_trait;
use fs_objects::{Result, Store};

use crate::profile_ports::profile_ports;
use crate::store::{create_in, me_in};
use crate::{Anchor, Created, MeRepo, PersonRepo};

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

impl<S: Store> PersonRepo for PersonStore<S> {}
