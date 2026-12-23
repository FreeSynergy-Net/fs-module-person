//! The words this module answers itself on the host (CUT-person-hybrid): each is a `Handler<HostUnit>` that reads and writes through the
//! unit of the host, never through a store handle of its own.
//!
//! Pattern: Command over the host's unit (Ports and Adapters): the host owns the one write path, a native only asks it.

mod agent;
mod audience;
mod choose;
mod create;
mod delete;
mod facts;
mod kind;
mod names;
mod people_pages;
mod persons;

pub use choose::MeChoose;
pub use create::MeCreate;
pub use delete::Delete;
pub use facts::Facts;
pub use kind::KindChange;
pub use names::{NamesFind, NamesGet};
pub use people_pages::{FORM_PERSON, FORM_PERSONS, OnePerson, PeopleList};
pub use persons::{PersonView, known};

/// The object type of the anchor record (the person "me").
pub const ANCHOR_OBJECT: &str = "Person";
/// The object type of a profile of the sheet.
pub const PROFILE_OBJECT: &str = "ContactProfile";
/// The field of a profile that says whom it describes (written only by the natives).
pub const DESCRIBES: &str = "describes";

/// The field of a record that says what the record is (`core.human` or `core.ai`): a field of the sheet, `read_only`, written only by the
/// natives (`me.create` for "me", `actor.kind.change`). A valid field name, so the host can declare and project it.
pub const KIND_FIELD: &str = "actorKind";
/// The field with the reason of the last mark (a profile only).
pub const KIND_REASON_FIELD: &str = "actorKindReason";

/// The one refusal of a caller that may not ask: the same for every such caller, so nothing says which door was shut.
pub(crate) fn refuse_forbidden() -> fs_kernel_interfaces::module::Refusal {
    crate::forms::refuse("forbidden", 403, "this word is the owner's")
}
