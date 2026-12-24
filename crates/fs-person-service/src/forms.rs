//! What the module says about itself, and the refusals it speaks.
//!
//! Pattern: Adapter – the names of `catalog/forms.json` and `catalog/commands.json` as constants, and a failure of the store or
//! of a call as the `Refusal` of the module contract (`fs_kernel_interfaces::module`); the wrapper adds the prefix `form-source-`.

#![allow(clippy::field_reassign_with_default)] // `Refusal` is `#[non_exhaustive]`: built by Default plus assignment
#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_kernel_interfaces::module::{NamedKind, Refusal};

/// Who the service says it is in `hello`.
pub const PROVIDER: &str = "person";
/// The kind of record this module proves to a neighbour that an asker may see ([`PersonService`](crate::PersonService)); its
/// record form is [`FORM_RECORD`], asked with the type `Person`.
pub(crate) const KIND_PERSON: &str = "Person";
/// The kind of the record that says what the module knows about a person for a neighbour that decides on it (`agent`,
/// `supervised`: the answer of `person.facts`), published beside [`KIND_PERSON`]. A neighbour cannot send a command, so it reads
/// this record instead.
pub(crate) const KIND_PERSON_FACTS: &str = "PersonFacts";
/// What the id of a `PersonFacts` record starts with, followed by the account of the person: the ids of the kinds of one module
/// must differ (the door tells a record's kind by its id alone).
pub(crate) const FACTS_ID_PREFIX: &str = "facts:";
/// The value of a `PersonFacts` record that holds the answer, as the wire struct `PersonFactsAnswer` ([`fs_kernel_person_directory::facts_wire`]).
pub(crate) const FACTS_VALUE: &str = "facts";
/// The level of `FormSource` this module says in `hello`: 1 = page and invoke. Person also serves `invokeIf` for its commands that
/// declare `expect` (compare-and-set on the revision; a source below level 2 may), `introduce` and `watch` (the feed of the store),
/// but it keeps no change log: `changes` is an empty page and `revert` is refused 422 `not-revertible`. Level 2 only comes with the
/// change log (card in CHECKLIST.md). `catalog/commands.json` declares the same number as `form_source_level`
/// (`tests/form_source_level.rs` holds both).
pub const LEVEL: u32 = 1;
/// The form of the one person, as `name@x.y.z`; `catalog/forms.json` declares it as `1.0`.
pub const FORM_ME: &str = "me@1.0.0";
/// The list of the profiles (type `Profile`, scope `all`) and, under the type `Person`, of the persons (the kind `people`); `catalog/forms.json` declares it as `1.1.0` for both: the key is (type, form).
pub const FORM_ROWS: &str = "rows@1.1.0";
/// One profile as a whole (scope = the id of the profile; the fields repeat per item) and, under the type `Person`, one person (scope = the account id); `catalog/forms.json` declares it as `1.3.0` for both.
pub const FORM_RECORD: &str = "single-record@1.3.0";
/// The same profiles as tiles (type `Profile`, scope `all`); `catalog/forms.json` declares it as `1.1.0`. The records are those of `rows`; the
/// catalog maps the preferred value of four columns as facts (`nicknames` is not mapped, so the host never sees it here).
pub const FORM_TILES: &str = "tiles@1.1.0";
/// The settings of one AI actor (scope = the id of its record); `catalog/forms.json` declares it as `1.0.0`. Its four command channels
/// are the holder's commands `person.ai.*`. A form name is one word: the form of the host's `[form-by-kind]` row says `ai-settings@1.0`.
pub const FORM_AI_SETTINGS: &str = "ai-settings@1.0.0";
/// The names one catalog of the AI section allows (scope = `transport`, `model` or `role`), the options of a command field;
/// `catalog/forms.json` declares it as `1.0.0` for the type `AiChoice`.
pub const FORM_AI_CHOICES: &str = "ai-choices@1.0.0";
/// The kind of the rows of [`FORM_AI_CHOICES`].
pub(crate) const KIND_AI_CHOICE: &str = "AiChoice";
/// The scope of the list: every profile that is a person.
pub const SCOPE_ALL: &str = "all";
/// The one command, the capability key of `catalog/commands.json`.
pub const COMMAND_CREATE: &str = "me.create";
/// The most profiles of one page (and the page when the caller names no limit).
pub const PAGE_MAX: u32 = 500;

/// A refusal of `kind` (without the prefix of the wire), with its status and a reason for people.
pub(crate) fn refuse(kind: &str, status: u16, detail: impl Into<String>) -> Refusal {
    Refusal::from_wire(kind, status, &detail.into(), None)
}

/// A store that fails or holds something that is no anchor: the refusal is the `internal` of the contract, which carries no detail
/// whoever builds it (review C-6: a neighbour never reads the store's words); the real cause goes to the log of the module, where
/// its owner reads it.
pub(crate) fn broken(e: &impl std::fmt::Display) -> Refusal {
    eprintln!("fs-person-service: the store of the module failed: {e}");
    refuse("internal", 500, "")
}

/// The store of this module has an owner that is no person of this module: a named state, not an internal fault (409).
pub(crate) const ALREADY_OWNED: &NamedKind = &NamedKind::fixed("already-owned", 409);

/// `me.create` without a `name` where "me" does not exist yet: the declaration says the name is required (400).
pub(crate) const NAME_REQUIRED: &NamedKind = &NamedKind::fixed("name-required", 400);

/// What the birth of "me" says when the store refuses it: "the store is owned by somebody else" is the named kind
/// [`ALREADY_OWNED`] (the code is what a caller reads), every other failure of the store stays [`broken`].
pub(crate) fn birth_broken(e: &fs_objects::Error) -> Refusal {
    match e {
        fs_objects::Error::Invalid(m) if m.contains("already owned") => Refusal::saying(
            &ALREADY_OWNED,
            "the store of the module already has another owner",
        ),
        other => broken(other),
    }
}

#[cfg(test)]
mod tests {
    use fs_kernel_interfaces::object::Keyed as _;

    use super::*;

    /// The `internal` refusal of a failing store says nothing of the cause: a neighbour must not read the store's words (a path, a
    /// table, a SQL text) in `detail` (review C-6). The contract drops the detail of `internal`; this row catches a change of that.
    #[test]
    fn a_store_failure_is_told_without_the_words_of_the_store() {
        let refusal = broken(&"no such table: profiles in /home/owner/private/objects.db");
        assert_eq!(refusal.kind().key(), "internal");
        assert_eq!(refusal.detail(), "");
    }
}
