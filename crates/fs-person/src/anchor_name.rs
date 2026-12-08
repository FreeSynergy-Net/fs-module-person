//! What is written down about the anchor: the profiles that describe it, and so its name.
//!
//! Pattern: Query over the port [`ProfileRepo`], told to the anchor (no state, nothing stored). Deviation: none.

use fs_objects::Result;

use crate::{Anchor, NAME, Profile, ProfileRepo};

/// How many profiles one read of the store takes.
const BATCH: usize = 100;

impl Anchor {
    /// All profiles that describe this person (the module keeps it at most one).
    ///
    /// # Errors
    /// The store fails or a profile does not read as a card.
    pub async fn profiles<R: ProfileRepo + ?Sized>(&self, repo: &R) -> Result<Vec<Profile>> {
        let urn = self.urn();
        let (mut found, mut place) = (Vec::new(), 0);
        loop {
            let batch = repo.page(place, BATCH).await?;
            let read = batch.len();
            found.extend(
                batch
                    .into_iter()
                    .filter(|p| p.describes.as_deref() == Some(urn.as_str())),
            );
            if read < BATCH {
                return Ok(found);
            }
            place += read;
        }
    }

    /// The name of this person: the name of the profile that describes it, or `None` (the person is then unnamed). Where a store
    /// holds several (a command never makes a second one), the first in name order counts.
    ///
    /// # Errors
    /// As [`Anchor::profiles`].
    pub async fn name<R: ProfileRepo + ?Sized>(&self, repo: &R) -> Result<Option<String>> {
        Ok(self
            .profiles(repo)
            .await?
            .iter()
            .find_map(|p| p.values(NAME)?.into_iter().next()))
    }
}
