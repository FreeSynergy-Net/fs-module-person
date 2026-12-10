//! The revision the dialog read, as the argument `rev` of `person.update` and `person.delete`, and the refusal of a record that moved on.
//!
//! Pattern: Adapter (the text of the wire into a `Revision` once, at the edge; a stale write into the `conflict` refusal of the
//! contract). Deviation: none.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use std::collections::BTreeMap;

use fs_interfaces::module::Refusal;
use fs_kernel_service_kit::change::{Seen, clash};
use fs_person::{RevisionWire as _, Stale};
use fs_types::Revision;

use crate::commands::{REV_ARG, bad};

/// The revision the caller read, from the argument [`REV_ARG`]: parsed ONCE here, at the edge. Without one (or with one that is not
/// the text of a revision) the call is refused before anything is read or written.
pub(crate) fn expected(got: &mut BTreeMap<String, String>) -> Result<Revision, Refusal> {
    let text = got
        .remove(REV_ARG)
        .ok_or_else(|| bad("no `rev`: send the revision of the record as the dialog read it"))?;
    Revision::from_wire(&text)
        .ok_or_else(|| bad("`rev` is the revision of the record as read (decimal digits only)"))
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
