//! Writing profiles: make one, change one, delete one.
//!
//! Pattern: Repository (the write side of the port [`ProfileRepo`](crate::ProfileRepo)) – [`ProfileWrite`] is the port, the
//! free steps `create_in`, `update_in` and `delete_in` over `&S` are shared by every adapter over an fs-objects store (as
//! `profile_store` does for reading). Deviation: none. Deleting is `Write::Delete` of the store, nothing of our own; a profile
//! is never a person, so none of these steps can touch "me" (a step on the id of the anchor finds no profile).

use async_trait::async_trait;
use fs_lib_jscontact::Card;
use fs_lib_jscontact::validate::validate;
use fs_objects::{
    Activity, By, Envelope, Error, ObjectId, Outcome, Result, Store, StoredObject, Timestamp, Write,
};
use fs_types::Revision;

use crate::marks::{keep_marks, mark_envelope};
use crate::profile::{CONTENT_TYPE, TYPE};
use crate::profile_patch::{apply, fill_new};
use crate::written::{Stale, Written};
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

fn utc(t: &Timestamp) -> String {
    t.format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

pub(crate) fn checked(card: &Card) -> Result<()> {
    validate(card).map_err(|e| Error::Invalid(format!("the card is not valid: {e}")))
}

/// What the store answered to a write of an existing record: the head activity it recorded, or the clash with a newer change.
enum Answer {
    Recorded(Box<Activity>),
    Clash(Box<Activity>, Vec<String>),
}

fn done(outcome: Outcome) -> Result<Activity> {
    match outcome {
        Outcome::Done(recorded) => Ok(recorded.head),
        other => Err(Error::Invalid(format!(
            "the write did not complete: {other:?}"
        ))),
    }
}

pub(crate) fn name_of(text: &str) -> Result<&str> {
    match text.trim() {
        "" => Err(Error::Invalid("the name of a profile is empty".into())),
        name => Ok(name),
    }
}

pub(crate) async fn create_in<S: Store + ?Sized>(
    store: &S,
    by: &By,
    new: NewProfile,
) -> Result<Profile> {
    let name = name_of(&new.name)?;
    let mut e = Envelope::new(TYPE, name);
    e.describes = new.describes.clone();
    let mut card = Card::individual(name, format!("urn:uuid:{}", e.id), &utc(&e.published));
    fill_new(&mut card, &new);
    checked(&card)?;
    let object = StoredObject::new(e, CONTENT_TYPE, card.to_value());
    let made = Profile::from_object(&object)?;
    let write = Write::Put {
        object,
        expect: None,
    };
    let head = done(store.write_by(by, vec![write]).await?)?;
    Ok(Profile {
        rev: Revision(head.revision),
        ..made
    })
}

/// The answer of the store to a write that carries `expect`: recorded, or a clash (the CAS failed, nothing was written).
fn answer(outcome: Outcome) -> Result<Answer> {
    match outcome {
        Outcome::Conflict { by, fields } => Ok(Answer::Clash(
            by,
            fields.into_iter().map(|f| f.path).collect(),
        )),
        other => done(other).map(|head| Answer::Recorded(Box::new(head))),
    }
}

/// The profile as it stands now, for the dialog of a stale caller; `None` if it is gone meanwhile.
async fn stale_of<S: Store + ?Sized>(
    store: &S,
    id: ObjectId,
    by: Box<Activity>,
    paths: Vec<String>,
) -> Result<Option<Stale>> {
    let Some(object) = store.get(id).await? else {
        return Ok(None);
    };
    if object.envelope.object_type != TYPE {
        return Ok(None);
    }
    Ok(Some(Stale {
        current: Profile::from_object(&object)?,
        by,
        paths,
    }))
}

pub(crate) async fn update_in<S: Store + ?Sized>(
    store: &S,
    by: &By,
    id: ObjectId,
    expected: Revision,
    patch: ProfilePatch,
) -> Result<Written<Profile>> {
    if patch.is_empty() {
        return Err(Error::Invalid("the change names no field".into()));
    }
    let Some(mut object) = store.get(id).await? else {
        return Ok(Written::Unknown);
    };
    if object.envelope.object_type != TYPE {
        return Ok(Written::Unknown);
    }
    let mut profile = Profile::from_object(&object)?;
    let now: Timestamp = std::time::SystemTime::now().into();
    let old = profile.card.clone();
    apply(&mut profile.card, &patch, &utc(&now))?;
    // ADR 0029: an edit never removes a mark, neither from the card nor from the envelope
    keep_marks(&mut profile.card, &old);
    mark_envelope(&mut object.envelope, &profile.card);
    object.envelope.name = profile.card.display_name();
    object.content = profile.card.to_value();
    let changed = Profile::from_object(&object)?;
    // written with the revision the CALLER read, not the one just read here: the compare is the atomic compare-and-set of the
    // store, so a change by someone else in between (or before the dialog was opened) is never overwritten (no lost update)
    let write = Write::Put {
        expect: Some(expected.0),
        object,
    };
    match answer(store.write_by(by, vec![write]).await?)? {
        Answer::Recorded(head) => Ok(Written::Done(Profile {
            rev: Revision(head.revision),
            ..changed
        })),
        Answer::Clash(by, paths) => Ok(stale_of(store, id, by, paths)
            .await?
            .map_or(Written::Unknown, |stale| Written::Stale(Box::new(stale)))),
    }
}

pub(crate) async fn delete_in<S: Store + ?Sized>(
    store: &S,
    by: &By,
    id: ObjectId,
    expected: Revision,
) -> Result<Written<()>> {
    match store.get(id).await? {
        Some(o) if o.envelope.object_type == TYPE => {
            let write = Write::Delete {
                id,
                expect: Some(expected.0),
            };
            match answer(store.write_by(by, vec![write]).await?)? {
                Answer::Recorded(_) => Ok(Written::Done(())),
                Answer::Clash(by, paths) => Ok(stale_of(store, id, by, paths)
                    .await?
                    .map_or(Written::Unknown, |stale| Written::Stale(Box::new(stale)))),
            }
        }
        _ => Ok(Written::Unknown),
    }
}

pub(crate) async fn describe_in<S: Store + ?Sized>(
    store: &S,
    by: &By,
    id: ObjectId,
    expected: Revision,
    whom: &Anchor,
) -> Result<Written<Profile>> {
    let Some(mut object) = store.get(id).await? else {
        return Ok(Written::Unknown);
    };
    if object.envelope.object_type != TYPE {
        return Ok(Written::Unknown);
    }
    object.envelope.describes = Some(whom.urn());
    let changed = Profile::from_object(&object)?;
    let write = Write::Put {
        expect: Some(expected.0),
        object,
    };
    match answer(store.write_by(by, vec![write]).await?)? {
        Answer::Recorded(head) => Ok(Written::Done(Profile {
            rev: Revision(head.revision),
            ..changed
        })),
        Answer::Clash(by, paths) => Ok(stale_of(store, id, by, paths)
            .await?
            .map_or(Written::Unknown, |stale| Written::Stale(Box::new(stale)))),
    }
}
