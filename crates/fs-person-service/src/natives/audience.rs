//! WHO may ask the three words that read the projection (`people.names.get`, `people.names.find`, `person.facts`): the projection reads with the
//! host's own authority, so this check inside the word is the ONLY guard of the private profile names (advisors 23.12., M1).
//!
//! Pattern: Guard clause (one rule, one refusal for every caller that is not let in). Deviation: none. Let in: the OWNER, in person: the
//! connection of the person that is the anchor, started by that person, not a run. Refused alike: another person, a bot, an AI seat, a run (a
//! person's or an AI's) and a neighbour seat. NOT wired yet (door data, S4): the module seat `seat.group` and a run whose permit profile
//! lists the key; until they are wired the texts of the words say only what this enforces.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{Actor, Initiator, Refusal};
use fs_kernel_interfaces::object::{KindName, Stamped};
use fs_kernel_types::{BasicValue as _, CheckedName as _};
use fs_object_host::HostUnit;

use super::{ANCHOR_OBJECT, refuse_forbidden};

/// Lets the owner in; refuses everyone else with the same answer.
///
/// # Errors
/// `forbidden` 403 for any caller that is not the owner in person; the unit refuses.
pub(crate) async fn owner_only(unit: &HostUnit, sent: &Stamped) -> Result<(), Refusal> {
    let who = sent.who();
    let in_person = who.actor() == Actor::Person
        && who.initiator() == Initiator::Person
        && who.in_person()
        && !who.in_a_run();
    if !in_person {
        return Err(refuse_forbidden());
    }
    let anchor = KindName::parse(ANCHOR_OBJECT).map_err(|_| refuse_forbidden())?;
    match unit.anchor(&anchor).await? {
        Some(me) if me.stored.id == who.person().id.canonical() => Ok(()),
        _ => Err(refuse_forbidden()),
    }
}
