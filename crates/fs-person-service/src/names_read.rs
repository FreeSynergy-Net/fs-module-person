//! The narrow names read of the module: what `people.names.get` and `people.names.find` take, and the one place that turns a person
//! into a name row.
//!
//! Pattern: Command (the keys and arguments) + Adapter (a person of the module -> the value objects of `fs-kernel-person-directory`). The
//! rule that these two keys are not the owner's alone (a seat or a run the door cleared) is HERE ([`is_names_read`]) and `PersonRules` asks it; nothing
//! else of the module is open. Read only: a name and, for `get`, the mark; never facts beyond the mark, contacts, notes or counts.
//! Deviation: none.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_kernel_interfaces::module::Refusal;
use fs_kernel_interfaces::object::Answer;
use fs_kernel_person_directory::{DisplayName, PersonName};
use fs_person::{AiAnswer, Naming, Person, PersonRepo};

use crate::forms::{broken, refuse};

/// `people.names.get`: the display name and the agent mark of one person (param `ref`).
pub const COMMAND_NAMES_GET: &str = fs_kernel_person_directory::COMMAND_NAMES_GET;
/// `people.names.find`: a page of display names (params `text`, `limit`, `cursor`).
pub const COMMAND_NAMES_FIND: &str = fs_kernel_person_directory::COMMAND_NAMES_FIND;

/// The arguments `people.names.get` takes.
pub const NAMES_GET_ARGS: [&str; 1] = ["ref"];
/// The arguments `people.names.find` takes.
pub const NAMES_FIND_ARGS: [&str; 3] = ["text", "limit", "cursor"];

/// Whether `command` is one of the two names reads: the only commands, besides `person.facts`, that a module seat or a run may reach
/// (the door data and the permit profile say which).
#[must_use]
pub fn is_names_read(command: &str) -> bool {
    command == COMMAND_NAMES_GET || command == COMMAND_NAMES_FIND
}

/// The agent mark of an account as the three-way answer: `Yes` an AI, `No` a human, `Open` when nobody who knows has said (never
/// a human by a gap).
pub(crate) async fn agent_of<R: PersonRepo + ?Sized>(
    repo: &R,
    person: &Person,
) -> Result<Answer, Refusal> {
    let said = repo
        .ai_answer(person.account())
        .await
        .map_err(|e| broken(&e))?;
    Ok(match said {
        AiAnswer::Ai => Answer::Yes,
        AiAnswer::NotAi => Answer::No,
        AiAnswer::Unknown => Answer::Open,
    })
}

/// The row of a person: its account and the name of a describing profile, as one line. `None` for a person nothing is written down
/// about (no name, so no row).
pub(crate) fn row_of(person: &Person) -> Option<PersonName> {
    match person.naming(|_| true) {
        Naming::Named(name) => DisplayName::new(name.as_str())
            .map(|name| PersonName::new(person.account().clone(), name)),
        _ => None,
    }
}

/// A person without a name has no answer: the same refusal as a person this module does not know, so nobody learns which it was.
pub(crate) fn no_name() -> Refusal {
    refuse("unknown-record", 404, "no such person with a name")
}
