//! Which profiles describe "me": the lookup behind the check of `person.profile.create` (never a second profile of "me"). No write
//! picks its target with it.
//!
//! Pattern: Adapter – the query of the anchor (`fs_person::Anchor::profiles`) with the refusal of the contract. Deviation: none.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_kernel_interfaces::module::Refusal;
use fs_objects::ObjectId;
use fs_person::PersonRepo;

use crate::forms::broken;

/// The ids of all profiles that describe "me" (empty when "me" does not exist yet).
pub(crate) async fn describing_me<R: PersonRepo + ?Sized>(
    repo: &R,
) -> Result<Vec<ObjectId>, Refusal> {
    let Some(me) = repo.me().await.map_err(|e| broken(&e))? else {
        return Ok(Vec::new());
    };
    let found = me.profiles(repo).await.map_err(|e| broken(&e))?;
    Ok(found.into_iter().map(|p| p.id).collect())
}
