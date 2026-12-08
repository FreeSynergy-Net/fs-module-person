//! Which profiles describe "me": the lookup behind the check of `person.profile.create` (never a second profile of "me"). No write
//! picks its target with it.
//!
//! Pattern: Query (one read over the port [`PersonRepo`], no state). Deviation: none.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_interfaces::module::Refusal;
use fs_objects::ObjectId;
use fs_person::PersonRepo;

use crate::forms::{PAGE_MAX, broken};

/// The ids of all profiles that describe "me" (empty when "me" does not exist yet).
pub(crate) async fn describing_me<R: PersonRepo + ?Sized>(
    repo: &R,
) -> Result<Vec<ObjectId>, Refusal> {
    let Some(me) = repo.me().await.map_err(|e| broken(&e))? else {
        return Ok(Vec::new());
    };
    let urn = me.urn();
    let mut found = Vec::new();
    let mut from = 0;
    loop {
        let page = repo
            .page(from, PAGE_MAX as usize)
            .await
            .map_err(|e| broken(&e))?;
        let n = page.len();
        found.extend(
            page.iter()
                .filter(|p| p.describes.as_deref() == Some(urn.as_str()))
                .map(|p| p.id),
        );
        if n < PAGE_MAX as usize {
            break;
        }
        from += n;
    }
    Ok(found)
}
