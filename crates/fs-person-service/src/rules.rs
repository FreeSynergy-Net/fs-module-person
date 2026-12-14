//! The rights of the person module, for `fs_rpc::Guarded`.
//!
//! Pattern: Strategy – the `RightsRules` of the data kind Person, asked by the wrapper before every change and per record before
//! every read. Honest: the transport admits only the OS user of the service (the owner), so these rules are the second lock, not the
//! first: only a PERSON, on a living connection, acting for THE person of this installation, may do anything. `me.create` and
//! reading `me` are the same right (the owner's); a command that is not a command of this module is NOT refused here, no right is
//! asked for what does not exist: the core answers `unknown-command` 404 (as in planning). That also lets `change.revert` and
//! `change.watch` through to the core, which answers them (`unknown-change`, an empty feed).
//! The seat of a module is let through for `person.facts` only (the one command offered to seats); no seat reads a record.
//! The one exception is per key: the two names reads (`people.names.get`, `people.names.find`, see `names_read.rs`) are the owner's, the
//! seat of a module that the shipped door data `seat.<module>` lists for them (the group module) and a run whose permit profile lists
//! them. The door has already asked those lists (step 2b: seat profiles for a seat, the permit of the profile for a run; a seat or run
//! that does not list the key never reaches the rules, a bot without a run neither), so the rules only tell a seat or a run from a
//! stranger; no list is copied here (data, not code). Every other key stays the owner's.
//! Limit: under `OsUserIsPerson` a bot that runs as the same OS user counts as a person; the rules can only tell a bot when the
//! port says so (`AllBots`, or a better port later).

use fs_kernel_interfaces::decision::{Decide, Ruling};
use fs_kernel_interfaces::module::{
    Actor, Allowed, Ask, Caller, Context, Denied, HiddenReason, RightsRules, Verdict,
};

use crate::commands::COMMAND_FACTS;
use crate::names_read::is_names_read;
use crate::owner::Owner;

/// The reason when the caller is not proven a person (fail closed: every actor that is not `Person`).
pub const NOT_A_PERSON: &str = "not-a-person";
/// The reason when there is no living connection behind the context.
pub const NO_CONNECTION: &str = "no-connection";
/// The reason when the context acts for another person than the owner of this installation.
pub const NOT_THE_OWNER: &str = "not-the-owner";

/// The rules of the person module: the owner, and only the owner.
#[derive(Clone, Debug)]
pub struct PersonRules {
    owner: Owner,
}

impl PersonRules {
    /// The rules for the installation whose person is `owner`.
    #[must_use]
    pub fn new(owner: Owner) -> Self {
        Self { owner }
    }

    /// Whether `who` is the seat of a module on a living connection (never a person, never in a run: the door made it so).
    fn is_a_connection_seat(who: &Context) -> bool {
        who.module_seat().is_some()
            && !who.in_a_run()
            && matches!(who.caller(), Caller::Connection { .. })
    }

    /// Why `who` may not, or `None` if `who` is the owner. `!=`, never `== Bot`: an actor added later is refused too.
    fn refusal(&self, who: &Context) -> Option<&'static str> {
        if who.actor() != Actor::Person {
            return Some(NOT_A_PERSON);
        }
        if !matches!(who.caller(), Caller::Connection { .. }) {
            return Some(NO_CONNECTION);
        }
        (*who.person() != self.owner.person()).then_some(NOT_THE_OWNER)
    }
}

impl<'a> Decide<Ask<'a>> for PersonRules {
    type Yes = Allowed;
    type No = Denied;

    fn decide(&self, ask: &Ask<'a>) -> Verdict {
        // The ONE per-key exception: the two names reads, for the seat of a module or a run the door cleared against the data it
        // holds (seat profile, permit profile). Any other caller, a person that is not the owner included, falls to the owner rule.
        // Everything else of the module, `person.facts` and `people.get` included, stays the owner's.
        if is_names_read(ask.command) && (Self::is_a_connection_seat(ask.who) || ask.who.in_a_run())
        {
            return Ruling::Yes(Allowed::new());
        }
        // The seat of a module (made by the door, held by it to `seat.<module>`) is asked about the one command this module
        // answers to seats; the door already refused every other sender of that command (`seat-only`), so this is the second lock.
        if ask.command == COMMAND_FACTS && Self::is_a_connection_seat(ask.who) {
            return Ruling::Yes(Allowed::new());
        }
        self.refusal(ask.who)
            .map_or(Ruling::Yes(Allowed::new()), |why| {
                Ruling::No(Denied::fixed(why))
            })
    }
}

impl RightsRules for PersonRules {
    fn hidden(&self, who: &Context, _record: &str, _field: &str) -> Option<HiddenReason> {
        self.refusal(who).map(|_| HiddenReason::NoRight)
    }
}
