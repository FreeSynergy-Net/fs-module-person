//! Marking a record with its kind, and what the stored kinds answer about an account.
//!
//! Pattern: Repository (write side, [`KindWrite`]) + Query (`kind_of_account`) – the free steps over `&S` are shared by every adapter over
//! an fs-objects store, as `profile_write` is. Only this module writes the kind; a first mark is `Put` with the revision the caller
//! read (`expect`), so a record that moved on is never marked over; every write is logged by the store with who and when.
//! The rule of a change is [`ActorKind::becomes`]; this file only asks it.

use async_trait::async_trait;
use fs_kernel_types::{BasicValue as _, Reference, Revision};
use fs_lib_jscontact::Card;
use fs_objects::{By, Error, ObjectId, Outcome, Result, Store, Write};
use serde_json::json;

use crate::profile::TYPE;
use crate::written::{Stale, Written};
use crate::{ActorKind, Anchor, KIND_KEY, KIND_REASON_KEY, Profile};

/// Pattern: Repository (write side) – marks the anchor and the profiles with their kind.
#[async_trait]
pub trait KindWrite: Send + Sync {
    /// The anchor says `kind` if it says nothing yet (the birth of "me", and a legacy anchor once); one that states a kind is left
    /// as it is and nothing is written. `None` where "me" is not there.
    ///
    /// # Errors
    /// The store fails.
    async fn mark_me(&self, kind: ActorKind) -> Result<Option<Anchor>>;

    /// Mark the profile `id`, which the caller read at revision `expected`, as `to` for `reason`: [`Written::Unknown`] where there is
    /// no profile with that id, [`Written::Stale`] where it moved on.
    ///
    /// # Errors
    /// `Invalid` where the change is refused (`ActorKind::becomes`) or the reason is empty; the store fails.
    async fn mark_profile(
        &self,
        by: &By,
        id: ObjectId,
        expected: Revision,
        to: ActorKind,
        reason: &str,
    ) -> Result<Written<Profile>>;
}

pub(crate) async fn mark_me_in<S: Store + ?Sized>(
    store: &S,
    kind: ActorKind,
) -> Result<Option<Anchor>> {
    let Some(me) = crate::store::me_in(store).await? else {
        return Ok(None);
    };
    if me.kind.is_some() {
        return Ok(Some(me));
    }
    let Some(mut object) = store.get(me.id).await? else {
        return Ok(None);
    };
    // a kind that is there but unreadable is not "nothing yet": it is left as it is
    if crate::kind::state(object.content.get(KIND_KEY)) != crate::kind::Stated::Absent {
        return Ok(Some(me));
    }
    object.content[KIND_KEY] = json!(kind.key());
    let by = By::new(me.urn(), me.person_ref());
    let write = Write::Put {
        expect: Some(object.rev),
        object,
    };
    match store.write_by(&by, vec![write]).await? {
        Outcome::Done(_) => Ok(Some(me.stating(kind))),
        // another handle was first: what it wrote is the answer
        Outcome::Conflict { .. } => crate::store::me_in(store).await,
        other => Err(Error::Invalid(format!(
            "the mark of the anchor did not complete: {other:?}"
        ))),
    }
}

pub(crate) async fn mark_profile_in<S: Store + ?Sized>(
    store: &S,
    by: &By,
    id: ObjectId,
    expected: Revision,
    to: ActorKind,
    reason: &str,
) -> Result<Written<Profile>> {
    if reason.trim().is_empty() {
        return Err(Error::Invalid("the reason of a mark is empty".into()));
    }
    // nothing marks itself: the anchor and a profile that describes it are never marked here (one check, canonical compare)
    let me = crate::store::me_in(store).await?;
    let own = || {
        Error::Invalid(
            "the own record of the owner is never marked by a command: \"me\" says core.human from its birth".into(),
        )
    };
    if me.as_ref().is_some_and(|m| m.id == id) {
        return Err(own());
    }
    let Some(mut object) = store.get(id).await? else {
        return Ok(Written::Unknown);
    };
    if object.envelope.object_type != TYPE {
        return Ok(Written::Unknown);
    }
    let current = Profile::from_object(&object)?;
    let mine = me.as_ref().map(|m| m.person_ref().id.canonical());
    let describes_me = current
        .describes
        .as_deref()
        .and_then(|d| Reference::parse(d).ok())
        .is_some_and(|d| Some(d.canonical()) == mine);
    if describes_me {
        return Err(own());
    }
    if current.stated() == crate::kind::Stated::Unreadable {
        return Err(Error::Invalid(
            "the record states a kind this version does not know: nothing is marked over it".into(),
        ));
    }
    ActorKind::becomes(current.kind(), to).map_err(|why| Error::Invalid(why.to_owned()))?;
    let mut card: Card = current.card;
    card.extra.insert(KIND_KEY.to_owned(), json!(to.key()));
    card.extra
        .insert(KIND_REASON_KEY.to_owned(), json!(reason.trim()));
    object.content = card.to_value();
    let changed = Profile::from_object(&object)?;
    let write = Write::Put {
        expect: Some(expected.number()),
        object,
    };
    match store.write_by(by, vec![write]).await? {
        Outcome::Conflict { by: head, fields } => {
            let current = match store.get(id).await? {
                Some(o) if o.envelope.object_type == TYPE => Profile::from_object(&o)?,
                _ => return Ok(Written::Unknown),
            };
            Ok(Written::Stale(Box::new(Stale {
                current,
                by: head,
                paths: fields.into_iter().map(|f| f.path).collect(),
            })))
        }
        Outcome::Done(recorded) => Ok(Written::Done(Profile {
            rev: Revision(recorded.head.revision),
            ..changed
        })),
        other => Err(Error::Invalid(format!(
            "the mark did not complete: {other:?}"
        ))),
    }
}

/// What the stored records say the account is: the kind of the anchor where the account is "me"; else the kind every listed profile
/// that describes the account agrees on. A record that states nothing, a disagreement and an unknown account state nothing.
pub(crate) async fn kind_of_account<S: Store + ?Sized>(
    store: &S,
    account: &Reference,
) -> Result<Option<ActorKind>> {
    if let Some(me) = crate::store::me_in(store).await?
        && me.person_ref().id.canonical() == account.canonical()
    {
        return Ok(me.kind);
    }
    let mut stated: Vec<Option<ActorKind>> = Vec::new();
    let mut at = 0;
    loop {
        let batch = crate::profile_store::page_in(store, at, 100).await?;
        at += batch.len();
        stated.extend(
            batch
                .iter()
                .filter(|p| p.listed())
                .filter(|p| {
                    p.describes
                        .as_deref()
                        .and_then(|d| Reference::parse(d).ok())
                        .is_some_and(|d| d.canonical() == account.canonical())
                })
                .map(Profile::kind),
        );
        if batch.len() < 100 {
            break;
        }
    }
    Ok(match stated.as_slice() {
        [first, rest @ ..] if rest.iter().all(|k| k == first) => *first,
        _ => None,
    })
}
