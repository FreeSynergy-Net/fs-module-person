//! The sample provider: the module over fixed test data, for the development of frontends and for tests.
//!
//! Pattern: Repository (a second adapter behind the same port, as `fs-tasks-sample` is for planning) – [`SampleRepo`] is
//! `MeRepo` + `ProfileRepo` over [`sample_profiles`], in memory, nothing written, nothing read from a disk, no clock, no
//! randomness. It says it is sample data ([`PersonRepo::is_sample`]), so a host never shows it as real. Deviation: none. It is
//! only the DATA that differs: the rights are not here, the service puts the same `PersonRules` before it as before a store.

use async_trait::async_trait;
use fs_objects::{ObjectId, Result};
use fs_person_directory::{FakeDirectory, PersonDirectory as _, Resolved};
use fs_types::{PersonArt, PersonRef, Reference};

use crate::sample_data::{sample_anchor, sample_profiles};
use crate::{AccountFacts, AiAnswer, Anchor, Created, MeRepo, PersonRepo, Profile, ProfileRepo};

/// The sample data as a repository: "me" is Amara Zolenko, the profiles are the eleven of [`sample_profiles`].
pub struct SampleRepo {
    anchor: Anchor,
    /// In the order of the stores: by name (case-insensitive), ties by id.
    profiles: Vec<Profile>,
    /// The accounts of the sample: the directory the cards are built from.
    accounts: FakeDirectory,
}

impl SampleRepo {
    /// The sample repository (always the same).
    #[must_use]
    pub fn new() -> Self {
        let mut profiles = sample_profiles();
        profiles.sort_by_cached_key(|p| (p.card.display_name().to_lowercase(), p.id));
        Self {
            anchor: sample_anchor(),
            profiles,
            accounts: fs_person_directory::sample(),
        }
    }
}

impl Default for SampleRepo {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl MeRepo for SampleRepo {
    async fn me(&self) -> Result<Option<Anchor>> {
        Ok(Some(self.anchor.clone()))
    }

    /// "Me" is there already: the sample anchor comes back, nothing is made and nothing is written.
    async fn create_me_as(&self, _anchor: Anchor) -> Result<Created> {
        Ok(Created {
            anchor: self.anchor.clone(),
            new: false,
        })
    }
}

#[async_trait]
impl ProfileRepo for SampleRepo {
    async fn page(&self, offset: usize, limit: usize) -> Result<Vec<Profile>> {
        Ok(self
            .profiles
            .iter()
            .skip(offset)
            .take(limit)
            .cloned()
            .collect())
    }

    async fn get(&self, id: ObjectId) -> Result<Option<Profile>> {
        Ok(self.profiles.iter().find(|p| p.id == id).cloned())
    }

    async fn count(&self) -> Result<usize> {
        Ok(self.profiles.len())
    }
}

/// The directory says who is an AI; an account it does not find stays unanswered.
#[async_trait]
impl AccountFacts for SampleRepo {
    async fn ai_answer(&self, account: &Reference) -> Result<AiAnswer> {
        let person = PersonRef {
            id: account.clone(),
            art: PersonArt::Person,
            abzug: None,
        };
        Ok(match self.accounts.resolve(&person).await {
            Ok(Resolved::Found(view)) => AiAnswer::of(&view),
            _ => AiAnswer::Unknown,
        })
    }
}

/// The sample data states what it states and is never marked.
#[async_trait]
impl crate::KindWrite for SampleRepo {
    async fn mark_me(&self, _: crate::ActorKind) -> Result<Option<Anchor>> {
        Ok(Some(self.anchor.clone()))
    }

    async fn mark_profile(
        &self,
        _: &fs_objects::By,
        _: ObjectId,
        _: fs_types::Revision,
        _: crate::ActorKind,
        _: &str,
    ) -> Result<crate::Written<Profile>> {
        Err(read_only())
    }
}

impl PersonRepo for SampleRepo {
    fn is_sample(&self) -> bool {
        true
    }
}

/// The sample data is fixed: nothing is made, changed or deleted (the service refuses before it asks, this is the second lock).
#[async_trait]
impl crate::ProfileWrite for SampleRepo {
    async fn create_profile(&self, _: &fs_objects::By, _: crate::NewProfile) -> Result<Profile> {
        Err(read_only())
    }

    async fn update_profile(
        &self,
        _: &fs_objects::By,
        _: ObjectId,
        _: fs_types::Revision,
        _: crate::ProfilePatch,
    ) -> Result<crate::Written<Profile>> {
        Err(read_only())
    }

    async fn delete_profile(
        &self,
        _: &fs_objects::By,
        _: ObjectId,
        _: fs_types::Revision,
    ) -> Result<crate::Written<()>> {
        Err(read_only())
    }
}

fn read_only() -> fs_objects::Error {
    fs_objects::Error::Invalid("the sample data is read only".into())
}
