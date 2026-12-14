//! The port of the whole module: "me" and the profiles together.
//!
//! Pattern: Repository – the service sees only this port (`MeRepo` + `ProfileRepo` + `ProfileWrite` + `AccountFacts`, and `KindWrite` where the store can mark); a real store (`PersonStore`) or the sample
//! data (`SampleRepo`) stands behind it.

use fs_objects::Activity;
use tokio::sync::broadcast::Receiver;

use crate::{AccountFacts, KindWrite, MeRepo, ProfileRepo, ProfileWrite};

/// Pattern: Repository – both ports of the module on one object, so the service holds ONE repository (an fs-objects store cannot
/// be cloned for two adapters).
pub trait PersonRepo: MeRepo + ProfileRepo + ProfileWrite + AccountFacts {
    /// Whether the records are sample data and not a real person's (the service then says so in `hello`, ADR `ProviderKind`).
    fn is_sample(&self) -> bool {
        false
    }

    /// Where the records can be marked with their kind: `None` = never (the sample data, and every repository written before the kind
    /// existed: a trait method with a default, so no implementor breaks). A real store answers itself.
    fn kinds(&self) -> Option<&dyn KindWrite> {
        None
    }

    /// Where the AI settings of the AI actors are kept: `None` = never (the sample data). A real store answers itself.
    fn ai(&self) -> Option<&dyn fs_person_ai::AiRepo> {
        None
    }

    /// Pattern: Observer – every change written from now on; `None` = nothing is ever written here (the sample data).
    fn written(&self) -> Option<Receiver<Activity>> {
        None
    }
}
