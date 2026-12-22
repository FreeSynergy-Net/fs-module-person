//! The revision the caller saw, from the `expect` slot of the invocation (`person.update`, `person.delete`), and the refusal of a record
//! that moved on.
//!
//! Pattern: Adapter (the text of the wire into a `Revision` once, at the edge; a stale write into the `conflict` refusal of the
//! contract). Deviation: the token is opaque to the host; this module alone reads it, and takes only the canonical decimal text of
//! `RevisionWire` (`+5` and `007` are refused), so a token that is no revision is as good as none (fail closed).

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_kernel_interfaces::module::{Invocation, Refusal};
use fs_kernel_service_kit::change::{Seen, clash};
use fs_kernel_types::Revision;
use fs_person::{RevisionWire as _, Stale};

use crate::commands::bad;

/// The revision the caller saw, from `Invocation::expected_revision` (the compare-and-set slot of the contract; the empty text is none):
/// parsed ONCE here, at the edge. Without one (or with one that is not the canonical text of a revision) the call is refused before
/// anything is read or written.
pub(crate) fn expected(c: &Invocation) -> Result<Revision, Refusal> {
    let token = c.expected_revision().ok_or_else(|| {
        bad(format!(
            "{} needs the expected revision: the revision of the record as the caller saw it",
            c.command
        ))
    })?;
    Revision::from_wire(token.wire()).ok_or_else(|| {
        bad("the expected revision is the revision of the record as seen (decimal digits only)")
    })
}

/// The refusal of a write on a record that moved on: 409 with the last change; the detail names the CURRENT revision, and the
/// record itself is read again by the dialog (`single-record`, scope = the record).
pub(crate) fn conflict(stale: &Stale) -> Refusal {
    let seen = Seen {
        object: format!("urn:uuid:{}", stale.current.id),
        undoes: None,
    };
    let clashed = clash(&stale.by, &seen, &stale.paths);
    let detail = format!(
        "the record was changed since it was read; it is now at rev {}: read it again",
        stale.current.rev.wire()
    );
    match clashed.clash() {
        Some(conflict) => Refusal::conflict(&detail, conflict.clone()),
        None => clashed,
    }
}
