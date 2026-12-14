//! The steps of [`crate::AiRepo`] over an fs-objects store.
//!
//! Pattern: Adapter – free functions over `&S`, used by the adapter that owns the store (the person module's `PersonStore`).
//! Every write is logged by the store with who and when; a replace is a compare-and-set on the revision the caller read.

use fs_objects::{
    By, Envelope, Error, ObjectId, Outcome, Query, Result, Store, StoredObject, Write,
};

use crate::settings::TYPE;
use crate::{AiRecord, AiSettings, Replaced};

/// The media type of the content: `ActivityStreams` 2.
const CONTENT_TYPE: &str = "application/activity+json";

fn urn(id: ObjectId) -> String {
    format!("urn:uuid:{id}")
}

fn record_of(object: &StoredObject) -> Option<AiRecord> {
    let actor = object
        .envelope
        .describes
        .as_deref()?
        .strip_prefix("urn:uuid:")?
        .parse()
        .ok()?;
    Some(AiRecord {
        id: object.envelope.id,
        actor,
        settings: AiSettings::from_as2(&object.content)?,
        rev: object.rev,
    })
}

/// The settings of `actor`, or `None`.
///
/// # Errors
/// The store fails.
pub async fn of_in<S: Store + ?Sized>(store: &S, actor: ObjectId) -> Result<Option<AiRecord>> {
    let wanted = urn(actor);
    let found = store.query(&Query::new().of_type(TYPE)).await?;
    Ok(found
        .iter()
        .filter(|o| o.envelope.describes.as_deref() == Some(wanted.as_str()))
        .find_map(record_of))
}

/// Make the settings of `actor`.
///
/// # Errors
/// `Invalid` where the actor has settings already or the write does not complete; the store fails.
pub async fn make_in<S: Store + ?Sized>(
    store: &S,
    by: &By,
    actor: ObjectId,
    settings: AiSettings,
) -> Result<AiRecord> {
    if of_in(store, actor).await?.is_some() {
        return Err(Error::Invalid(
            "this actor has AI settings already: change them, never make a second set".into(),
        ));
    }
    let mut envelope = Envelope::new(TYPE, urn(actor));
    envelope.describes = Some(urn(actor));
    let content = settings.as2(&urn(envelope.id));
    let object = StoredObject::new(envelope, CONTENT_TYPE, content);
    let id = object.envelope.id;
    let write = Write::Put {
        object,
        expect: None,
    };
    match store.write_by(by, vec![write]).await? {
        Outcome::Done(recorded) => Ok(AiRecord {
            id,
            actor,
            settings,
            rev: recorded.head.revision,
        }),
        other => Err(Error::Invalid(format!(
            "the AI settings were not written: {other:?}"
        ))),
    }
}

/// Replace `held` by `settings`.
///
/// # Errors
/// `Invalid` where the write does not complete; the store fails.
pub async fn replace_in<S: Store + ?Sized>(
    store: &S,
    by: &By,
    held: &AiRecord,
    settings: AiSettings,
) -> Result<Replaced> {
    let Some(mut object) = store.get(held.id).await? else {
        return Ok(Replaced::Unknown);
    };
    if object.envelope.object_type != TYPE {
        return Ok(Replaced::Unknown);
    }
    object.content = settings.as2(&urn(held.id));
    let write = Write::Put {
        object,
        expect: Some(held.rev),
    };
    match store.write_by(by, vec![write]).await? {
        Outcome::Done(recorded) => Ok(Replaced::Done(AiRecord {
            rev: recorded.head.revision,
            settings,
            ..held.clone()
        })),
        Outcome::Conflict { .. } => Ok(Replaced::Stale),
        other => Err(Error::Invalid(format!(
            "the AI settings were not written: {other:?}"
        ))),
    }
}
