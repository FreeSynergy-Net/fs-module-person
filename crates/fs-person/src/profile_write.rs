//! The port for writing profiles: make one, change one, delete one, say whom it describes.
//!
//! Pattern: Repository (the write side of the port [`ProfileRepo`](crate::ProfileRepo)) – [`ProfileWrite`] is the port; the free
//! steps over `&S` that every adapter over an fs-objects store shares are in `profile_steps.rs`. Deviation: none.

use async_trait::async_trait;
use fs_kernel_types::Revision;
use fs_objects::{By, Error, ObjectId, Result};

use crate::written::Written;
use crate::{Anchor, Profile};

/// What a new profile (a contact without an account) is made of.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NewProfile {
    /// The display name (`name.full`); not empty after trimming.
    pub name: String,
    /// One e-mail address, if given.
    pub email: Option<String>,
    /// One phone number, if given.
    pub phone: Option<String>,
    /// One organization (RFC 9553 `organizations`, its name), if given.
    pub organization: Option<String>,
    /// One job title (RFC 9553 `titles`), if given.
    pub title: Option<String>,
    /// One postal address as one text (RFC 9553 `addresses`, `full`), if given.
    pub address: Option<String>,
    /// The notes of the card (RFC 9553 `notes`), one free multi-line text, if given.
    pub notes: Option<String>,
    /// Whom the profile describes (an IRI such as `urn:uuid:...`), or `None` for a written-down contact.
    pub describes: Option<String>,
}

impl NewProfile {
    /// A new contact with `name` and nothing else.
    #[must_use]
    pub fn named(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }
}

/// A change of a card: the fields that are `Some` are set, the others stay. For every field but `name` an empty text removes the
/// field. Only the FIRST e-mail, phone, organization, title and address (the first id of the card) are the field here; further ones stay as they are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProfilePatch {
    /// The new display name; not empty after trimming.
    pub name: Option<String>,
    /// The new first e-mail address; empty = remove it.
    pub email: Option<String>,
    /// The new first phone number; empty = remove it.
    pub phone: Option<String>,
    /// The new first organization name; empty = remove it.
    pub organization: Option<String>,
    /// The new first job title; empty = remove it.
    pub title: Option<String>,
    /// The new first postal address (one text); empty = remove it.
    pub address: Option<String>,
    /// The new first note (RFC 9553 `notes`, one multi-line text); empty = remove it.
    pub notes: Option<String>,
}

impl ProfilePatch {
    /// Whether the patch changes nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.name.is_none()
            && self.email.is_none()
            && self.phone.is_none()
            && self.organization.is_none()
            && self.title.is_none()
            && self.address.is_none()
            && self.notes.is_none()
    }
}

/// Pattern: Repository (write side) – makes, changes and deletes profiles; the store is an adapter behind it. `by` names the actor
/// and the owner of what is written.
#[async_trait]
pub trait ProfileWrite: Send + Sync {
    /// Make a profile with a fresh id.
    ///
    /// # Errors
    /// `Invalid` for an empty name or a card that does not validate; the store fails.
    async fn create_profile(&self, by: &By, new: NewProfile) -> Result<Profile>;

    /// Change the profile `id`, which the caller read at revision `expected`: [`Written::Unknown`] if there is no profile with that
    /// id, [`Written::Stale`] if it moved on since (nothing is written in either case).
    ///
    /// # Errors
    /// `Invalid` for an empty patch, an empty name or a card that does not validate; the store fails.
    async fn update_profile(
        &self,
        by: &By,
        id: ObjectId,
        expected: Revision,
        patch: ProfilePatch,
    ) -> Result<Written<Profile>>;

    /// Delete the profile `id`, which the caller read at revision `expected`: [`Written::Unknown`] if there is no profile with that
    /// id (nothing is deleted, whatever else has that id), [`Written::Stale`] if it moved on since (it stays).
    ///
    /// # Errors
    /// The store fails.
    async fn delete_profile(
        &self,
        by: &By,
        id: ObjectId,
        expected: Revision,
    ) -> Result<Written<()>>;

    /// Make the existing profile `id`, which the caller read at revision `expected`, the one that describes the person `whom` (the anchor; its IRI is
    /// `Profile.describes` of the envelope; the card is not touched). It does not check that no other profile
    /// describes that person: that is the rule of the caller. New in 0.7.3, with a default that refuses, so an adapter written
    /// before it stays valid.
    ///
    /// # Errors
    /// `Invalid` where the repository cannot do it (the default); the store fails.
    async fn describe_profile(
        &self,
        by: &By,
        id: ObjectId,
        expected: Revision,
        whom: &Anchor,
    ) -> Result<Written<Profile>> {
        let _ = (by, id, expected, whom);
        Err(Error::Invalid(
            "this repository cannot say whom a profile describes".into(),
        ))
    }
}

#[async_trait]
impl<R: ProfileWrite + ?Sized> ProfileWrite for &R {
    async fn create_profile(&self, by: &By, new: NewProfile) -> Result<Profile> {
        (**self).create_profile(by, new).await
    }
    async fn update_profile(
        &self,
        by: &By,
        id: ObjectId,
        expected: Revision,
        patch: ProfilePatch,
    ) -> Result<Written<Profile>> {
        (**self).update_profile(by, id, expected, patch).await
    }
    async fn delete_profile(
        &self,
        by: &By,
        id: ObjectId,
        expected: Revision,
    ) -> Result<Written<()>> {
        (**self).delete_profile(by, id, expected).await
    }
    async fn describe_profile(
        &self,
        by: &By,
        id: ObjectId,
        expected: Revision,
        whom: &Anchor,
    ) -> Result<Written<Profile>> {
        (**self).describe_profile(by, id, expected, whom).await
    }
}
