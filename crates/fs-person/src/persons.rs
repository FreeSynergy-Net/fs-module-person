//! The persons this module knows: the anchor and every account a profile describes.
//!
//! Pattern: Value Object ([`Person`]) + Query over the port [`PersonRepo`]; nothing is stored. A person is the ACCOUNT: its id is
//! the IRI the profiles describe, never the id of a profile. A written-down contact (no `describes`) is a profile, not a person;
//! a card of the kind group, org, location or device names nobody. The name of a person is the display name of a describing
//! profile (ADR 0032, [`Row::label`]), and only of a profile the asker may take a name from. Deviation: none.

use std::collections::BTreeMap;

use fs_kernel_interfaces::forms::MarkKey;
use fs_kernel_types::{BasicValue as _, Reference};
use fs_objects::Result;

use crate::anchor_profiles::every_profile;
use crate::{AccountFacts, PersonRepo, Profile, Row};

/// The name a person is shown by; never empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayName(String);

impl DisplayName {
    /// The text, for the wire.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What a person answers to "your name, for this asker".
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Naming {
    /// Nothing is written down about the person: it is shown without a name.
    Unnamed,
    /// The name, from a profile the asker may take it from.
    Named(DisplayName),
    /// Something is written down, but nothing of it is for this asker: the person is not answered at all.
    Withheld,
}

/// One person: the account and the profiles that may name it.
#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    account: Reference,
    cards: Vec<Profile>,
}

impl Person {
    /// Every person: the stored anchor and every account a listed profile describes.
    ///
    /// # Errors
    /// The store fails or a profile does not read as a card.
    pub async fn known<R: PersonRepo + ?Sized>(repo: &R) -> Result<Vec<Self>> {
        let mut found: BTreeMap<String, Self> = BTreeMap::new();
        if let Some(me) = repo.me().await? {
            let account = me.person_ref().id;
            let cards = Vec::new();
            found.insert(account.canonical(), Self { account, cards });
        }
        for profile in every_profile(repo).await? {
            let described = profile.describes.as_deref().filter(|_| profile.listed());
            let Some(account) = described.and_then(|a| Reference::parse(a).ok()) else {
                continue;
            };
            let person = found.entry(account.canonical()).or_insert_with(|| Self {
                account,
                cards: Vec::new(),
            });
            person.cards.push(profile);
        }
        Ok(found.into_values().collect())
    }

    /// The id of the person: the account.
    #[must_use]
    pub fn account(&self) -> &Reference {
        &self.account
    }

    /// The name for an asker who may take a name from the profiles `may_name` says yes to; the first such profile in name order
    /// counts.
    #[must_use]
    pub fn naming(&self, may_name: impl Fn(&Profile) -> bool) -> Naming {
        match self.cards.iter().find(|p| may_name(p)) {
            Some(card) => Naming::Named(DisplayName(Row::project(card, None).label)),
            None if self.cards.is_empty() => Naming::Unnamed,
            None => Naming::Withheld,
        }
    }

    /// The mark of the person, from what its account says about itself.
    ///
    /// # Errors
    /// When `accounts` cannot be read.
    pub async fn mark<A: AccountFacts + ?Sized>(&self, accounts: &A) -> Result<Option<MarkKey>> {
        Ok(accounts.ai_answer(&self.account).await?.mark())
    }
}
