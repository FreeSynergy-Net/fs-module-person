//! The port of the AI section: make, find and replace the settings of one AI actor.
//!
//! Pattern: Repository – the person module hands its store through [`AiRepo`]; the steps over an fs-objects store are in
//! `store.rs`. A change names the record it read ([`AiRecord::rev`]) and a record that moved on is [`Replaced::Stale`], never
//! overwritten. Deviation: none.

use async_trait::async_trait;
use fs_objects::{By, ObjectId, Result};

use crate::AiSettings;

/// The settings of one AI actor as stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiRecord {
    /// The id of the settings object.
    pub id: ObjectId,
    /// The AI actor (the record of the person module) the settings describe.
    pub actor: ObjectId,
    /// The settings.
    pub settings: AiSettings,
    /// The revision of the stored object; a change names the one it read.
    pub rev: u64,
}

/// What a replace did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Replaced {
    /// Written; the new state.
    Done(AiRecord),
    /// The record moved on since it was read; nothing was written.
    Stale,
    /// There is no such record (any more).
    Unknown,
}

/// Pattern: Repository – the AI settings of the actors of one person module.
#[async_trait]
pub trait AiRepo: Send + Sync {
    /// Make the settings of `actor`; one actor has one set.
    ///
    /// # Errors
    /// `Invalid` where the actor has settings already; the store fails.
    async fn make(&self, by: &By, actor: ObjectId, settings: AiSettings) -> Result<AiRecord>;

    /// The settings of `actor`, or `None` where it has none (it is no AI actor of this module).
    ///
    /// # Errors
    /// The store fails.
    async fn of(&self, actor: ObjectId) -> Result<Option<AiRecord>>;

    /// Replace the settings `held` (as read) by `settings`.
    ///
    /// # Errors
    /// The store fails.
    async fn replace(&self, by: &By, held: &AiRecord, settings: AiSettings) -> Result<Replaced>;
}
