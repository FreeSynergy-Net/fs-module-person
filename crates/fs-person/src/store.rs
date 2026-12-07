//! The steps of `MeRepo` over an fs-objects store.
//!
//! Pattern: Adapter – on top of `fs_objects::Store`; "me" is the single `Person` object, written by `birth`. The steps are free
//! functions over `&S` (`me_in`, `create_in`), used by the one adapter `PersonStore` (also exported as `StoreMe`).

use fs_objects::{By, Error, Outcome, Query, Result, Store};

use crate::{Anchor, Created};

/// The anchor in `store`, or `None`; an error if the store holds more than one person or something that is no anchor.
pub(crate) async fn me_in<S: Store + ?Sized>(store: &S) -> Result<Option<Anchor>> {
    let found = store
        .query(&Query::new().of_type(crate::anchor::TYPE))
        .await?;
    match found.as_slice() {
        [] => Ok(None),
        [one] => Anchor::from_object(one)
            .map(Some)
            .ok_or_else(|| Error::Invalid("the person in the store is not an anchor".into())),
        _ => Err(Error::Invalid(
            "the store holds more than one person".into(),
        )),
    }
}

/// Birth `anchor` once; if "me" exists (or another handle was first) that one comes back with `new = false`.
pub(crate) async fn create_in<S: Store + ?Sized>(store: &S, anchor: Anchor) -> Result<Created> {
    if let Some(found) = me_in(store).await? {
        return Ok(Created {
            anchor: found,
            new: false,
        });
    }
    let by = By::new(anchor.urn(), anchor.person_ref());
    match store.birth(&by, anchor.to_object()).await {
        Ok(Outcome::Done(_)) => Ok(Created { anchor, new: true }),
        Ok(other) => Err(Error::Invalid(format!("birth did not complete: {other:?}"))),
        // Another handle was first: its anchor is the one.
        Err(Error::Invalid(m)) if m.contains("already owned") => {
            let anchor = me_in(store).await?.ok_or(Error::Invalid(m))?;
            Ok(Created { anchor, new: false })
        }
        Err(e) => Err(e),
    }
}
