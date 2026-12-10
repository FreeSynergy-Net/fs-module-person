//! The revision the caller saw, from the `expect` slot of the invocation (`person.update`, `person.delete`), and the refusal of a record
//! that moved on.
//!
//! Pattern: Adapter (the text of the wire into a `Revision` once, at the edge; a stale write into the `conflict` refusal of the
//! contract). Deviation: the kit parser `parse_expect` takes `+5`, `007` and the empty text as "any"; a write that needs the
//! revision takes only the canonical decimal text of `RevisionWire`, so the empty text is as good as none (fail closed).

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_interfaces::module::{Invocation, Refusal};
use fs_kernel_service_kit::change::{Seen, clash};
use fs_person::{RevisionWire as _, Stale};
use fs_types::Revision;

use crate::commands::bad;

/// The revision the caller saw, from `Invocation.expect` (the compare-and-set slot of the contract): parsed ONCE here, at the edge.
/// Without one (or with one that is not the canonical text of a revision) the call is refused before anything is read or written.
pub(crate) fn expected(c: &Invocation) -> Result<Revision, Refusal> {
    let text = c
        .expect
        .as_deref()
        .filter(|t| !t.is_empty())
        .ok_or_else(|| {
            bad(format!(
                "{} needs `expect`: the revision of the record as the caller saw it",
                c.command
            ))
        })?;
    Revision::from_wire(text)
        .ok_or_else(|| bad("`expect` is the revision of the record as seen (decimal digits only)"))
}

/// The refusal of a write on a record that moved on: 409 with the last change; the detail names the CURRENT revision, and the
/// record itself is read again by the dialog (`single-record`, scope = the record).
pub(crate) fn conflict(stale: &Stale) -> Refusal {
    let seen = Seen {
        object: format!("urn:uuid:{}", stale.current.id),
        undoes: None,
    };
    let mut refusal = clash(&stale.by, &seen, &stale.paths);
    refusal.detail = format!(
        "the record was changed since it was read; it is now at rev {}: read it again",
        stale.current.rev.wire()
    );
    refusal
}
