//! The outcome of a change or a deletion of an existing profile.
//!
//! Pattern: Result Object – a fact of the data (the profile is not there, or it moved on after the caller read it), not an `Error`.
//! The caller gets what it needs to carry on: the profile as it stands now. Deviation: none.

use fs_objects::Activity;

use crate::Profile;

/// A write that did not happen because the record moved on after the caller read it: the record as it is now, and the change that
/// came in between (what the dialog reloads from).
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Stale {
    /// The profile as it stands now (its `rev` is the one to read again).
    pub current: Profile,
    /// The last change of the record (the head activity of the store).
    pub by: Box<Activity>,
    /// The paths whose value changed since the revision the caller read (empty if the store no longer has the old image).
    pub paths: Vec<String>,
}

/// Pattern: Result Object – the outcome of a change or a deletion of an existing profile; a fact of the data, not an `Error`.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum Written<T> {
    /// Written (changed: the profile as it is now, with its new `rev`).
    Done(T),
    /// There is no profile with that id; nothing was written.
    Unknown,
    /// The profile changed after the caller read it; nothing was written.
    Stale(Box<Stale>),
}

impl<T> Written<T> {
    /// What was written, or `None` if nothing was (no such profile, or a stale revision).
    #[must_use]
    pub fn done(self) -> Option<T> {
        match self {
            Self::Done(written) => Some(written),
            _ => None,
        }
    }
}
