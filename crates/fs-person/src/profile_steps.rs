//! The steps that write a profile into a store: make, change, delete, say whom it describes.
//!
//! Pattern: Repository (write side), the free steps over `&S` that the adapters of [`ProfileWrite`](crate::ProfileWrite) share
//! (`profile_ports`). Deviation: none. Deleting is `Write::Delete` of the store, nothing of our own; a profile is never a person, so
//! none of these steps can touch "me" (a step on the id of the anchor finds no profile).

use fs_kernel_types::Revision;
use fs_lib_jscontact::Card;
use fs_lib_jscontact::validate::validate;
use fs_objects::{
    Activity, By, Envelope, Error, ObjectId, Outcome, Result, Store, StoredObject, Timestamp, Write,
};

use crate::marks::{keep_marks, mark_envelope};
use crate::profile::{CONTENT_TYPE, TYPE};
use crate::profile_patch::{apply, fill_new};
use crate::written::{Stale, Written};
use crate::{Anchor, NewProfile, Profile, ProfilePatch};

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
        expect: Some(expected.number()),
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
                expect: Some(expected.number()),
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
        expect: Some(expected.number()),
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
