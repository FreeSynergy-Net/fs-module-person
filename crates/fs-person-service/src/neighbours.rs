//! Who may read what the module publishes: the rules of the module, told apart for the read link of a neighbour.
//!
//! Pattern: Decorator over `RightsRules` (the rules of the module, `PersonRules`) with `PublishedRead` of fs-kernel-rights: a
//! context that is the seat of a read link between modules (the shipped profile `neighbour-read`, a bot) is asked by
//! `PublishedRead` (a record of a published kind is read, everything else is refused as the rules say); every other context is
//! asked by the rules alone, exactly as before. Deviation: none. The seat of a neighbour is made by the door of fs-rpc, never by a
//! caller; the door also holds it to the published kinds and to the list of readers (`readers.rs`).

use std::sync::Arc;

use fs_kernel_interfaces::decision::Decide;
use fs_kernel_interfaces::module::{
    Actor, Allowed, Ask, Context, Denied, HiddenReason, RightsRules, Verdict,
};
use fs_kernel_rights::PublishedRead;
use fs_rpc::NEIGHBOUR_READ;

use crate::published::PersonKinds;

/// The rules behind a shared pointer, so that two decorators ask the same rules.
#[derive(Clone)]
struct Shared(Arc<dyn RightsRules>);

impl<'a> Decide<Ask<'a>> for Shared {
    type Yes = Allowed;
    type No = Denied;

    fn decide(&self, ask: &Ask<'a>) -> Verdict {
        self.0.decide(ask)
    }
}

impl RightsRules for Shared {
    fn hidden(&self, who: &Context, record: &str, field: &str) -> Option<HiddenReason> {
        self.0.hidden(who, record, field)
    }
}

/// Whether `cx` is the seat of a read link between modules.
pub(crate) fn from_neighbour(cx: &Context) -> bool {
    cx.actor() == Actor::Bot && cx.run().is_some_and(|run| run.name() == NEIGHBOUR_READ)
}

/// Pattern: Decorator - the rules of the module, and for a neighbour's seat the published kinds besides.
pub(crate) struct ToNeighbours {
    own: Shared,
    open: PublishedRead<PersonKinds, Shared>,
}

impl ToNeighbours {
    /// `own` are the rules of the module, `kinds` what is published.
    pub(crate) fn new(own: Box<dyn RightsRules>, kinds: PersonKinds) -> Self {
        let own = Shared(Arc::from(own));
        let open = PublishedRead::new(kinds.published(), kinds, own.clone());
        Self { own, open }
    }

    fn rules_for(&self, cx: &Context) -> &dyn RightsRules {
        if from_neighbour(cx) {
            &self.open
        } else {
            &self.own
        }
    }
}

impl<'a> Decide<Ask<'a>> for ToNeighbours {
    type Yes = Allowed;
    type No = Denied;

    fn decide(&self, ask: &Ask<'a>) -> Verdict {
        self.rules_for(ask.who).decide(ask)
    }
}

impl RightsRules for ToNeighbours {
    /// The question of the whole context (no record) is the one the module asks before it reads at all: a neighbour's seat is
    /// let through it, and what it is shown is cut by the door and asked per record.
    fn hidden(&self, who: &Context, record: &str, field: &str) -> Option<HiddenReason> {
        if record.is_empty() && from_neighbour(who) {
            return None;
        }
        self.rules_for(who).hidden(who, record, field)
    }
}
