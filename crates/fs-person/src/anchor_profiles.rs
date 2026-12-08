//! What is written down about the anchor: the profiles that describe it.
//!
//! Pattern: Query over the port [`ProfileRepo`], told to the anchor (no state, nothing stored). Deviation: none.

use fs_objects::Result;

use crate::{Anchor, Profile, ProfileRepo};

/// How many profiles one read of the store takes.
const BATCH: usize = 100;

/// Every profile of the store, in name order.
pub(crate) async fn every_profile<R: ProfileRepo + ?Sized>(repo: &R) -> Result<Vec<Profile>> {
    let mut all = Vec::new();
    loop {
        let batch = repo.page(all.len(), BATCH).await?;
        let read = batch.len();
        all.extend(batch);
        if read < BATCH {
            return Ok(all);
        }
    }
}

impl Anchor {
    /// All profiles that describe this person (the module keeps it at most one).
    ///
    /// # Errors
    /// The store fails or a profile does not read as a card.
    pub async fn profiles<R: ProfileRepo + ?Sized>(&self, repo: &R) -> Result<Vec<Profile>> {
        let urn = self.urn();
        let mut found = every_profile(repo).await?;
        found.retain(|p| p.describes.as_deref() == Some(urn.as_str()));
        Ok(found)
    }
}
