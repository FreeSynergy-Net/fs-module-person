//! The whole module over ONE fs-objects store: "me" and the profiles.
//!
//! Pattern: Adapter – [`PersonStore`] is `MeRepo` and `ProfileRepo` on one store. `TursoStore` cannot be cloned, so two
//! adapters cannot each own it; this one owns it once and both ports read the same objects (the anchor and the profiles that
//! describe it). It is also exported as `StoreMe` ("me" in a store), so `MeRepo` over a store is written once. Deviation: none.

use async_trait::async_trait;
use fs_kernel_types::{Reference, Revision};
use fs_objects::{By, ObjectId, Result, Store};

use crate::kind_write::{kind_of_account, mark_me_in, mark_profile_in};
use crate::profile_ports::profile_ports;
use crate::store::{create_in, me_in};
use crate::{
    AccountFacts, ActorKind, AiAnswer, Anchor, Created, KindWrite, MeRepo, PersonRepo, Profile,
    Written,
};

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

/// What the stored records say the account is (`core.human` -> no, `core.ai` -> yes); a record that states nothing, or two that
/// disagree, answer `Unknown` (fail closed). The kind in the records is the only source.
#[async_trait]
impl<S: Store> AccountFacts for PersonStore<S> {
    async fn ai_answer(&self, account: &Reference) -> Result<AiAnswer> {
        Ok(kind_of_account(&self.0, account).await?.into())
    }
}

#[async_trait]
impl<S: Store> KindWrite for PersonStore<S> {
    async fn mark_me(&self, kind: ActorKind) -> Result<Option<Anchor>> {
        mark_me_in(&self.0, kind).await
    }

    async fn mark_profile(
        &self,
        by: &By,
        id: ObjectId,
        expected: Revision,
        to: ActorKind,
        reason: &str,
    ) -> Result<Written<Profile>> {
        mark_profile_in(&self.0, by, id, expected, to, reason).await
    }
}

/// The AI settings of the AI actors live in the same store, as objects of their own (`fs-person-ai`).
#[async_trait]
impl<S: Store> fs_person_ai::AiRepo for PersonStore<S> {
    async fn make(
        &self,
        by: &By,
        actor: ObjectId,
        settings: fs_person_ai::AiSettings,
    ) -> Result<fs_person_ai::AiRecord> {
        fs_person_ai::make_in(&self.0, by, actor, settings).await
    }

    async fn of(&self, actor: ObjectId) -> Result<Option<fs_person_ai::AiRecord>> {
        fs_person_ai::of_in(&self.0, actor).await
    }

    async fn replace(
        &self,
        by: &By,
        held: &fs_person_ai::AiRecord,
        settings: fs_person_ai::AiSettings,
    ) -> Result<fs_person_ai::Replaced> {
        fs_person_ai::replace_in(&self.0, by, held, settings).await
    }
}

impl<S: Store> PersonRepo for PersonStore<S> {
    fn ai(&self) -> Option<&dyn fs_person_ai::AiRepo> {
        Some(self)
    }

    fn kinds(&self) -> Option<&dyn KindWrite> {
        Some(self)
    }

    fn written(&self) -> Option<tokio::sync::broadcast::Receiver<fs_objects::Activity>> {
        Some(self.0.subscribe())
    }
}
