//! The revision of a stored record as text on the wire.
//!
//! Pattern: Adapter (value object at the edge) – `fs_kernel_types::Revision` is the typed object everything inside works with; this
//! trait is the ONE place where it becomes decimal text (an answer) and is parsed back (an argument), so nobody compares text.
//! Deviation: an extension trait, because `Revision` belongs to `fs-kernel-types` and has no wire form of its own.

use fs_kernel_types::Revision;

/// The wire form of a [`Revision`]: canonical decimal text.
pub trait RevisionWire: Sized {
    /// The text a record is told with (`rev`).
    fn wire(&self) -> String;

    /// Parse the text of a caller: digits only, no sign, no blanks, no leading zero (but `0`), and it fits. `None` = refuse it
    /// (parse, don't validate: nothing past this call holds a text where a revision is meant).
    fn from_wire(text: &str) -> Option<Self>;
}

impl RevisionWire for Revision {
    fn wire(&self) -> String {
        self.number().to_string()
    }

    fn from_wire(text: &str) -> Option<Self> {
        let canonical = !text.is_empty()
            && text.bytes().all(|b| b.is_ascii_digit())
            && (text == "0" || !text.starts_with('0'));
        if !canonical {
            return None;
        }
        text.parse().ok().map(Revision)
    }
}
