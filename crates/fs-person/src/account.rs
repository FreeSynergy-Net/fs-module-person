//! What the account behind a profile says about itself, and the mark a profile gets from it.
//!
//! Pattern: Adapter port + Value Object – [`AccountFacts`] is asked about an ACCOUNT, [`AiAnswer`] is what it says, and
//! [`Profile::mark`] is the ONE rule that turns it into the `mark` of the forms. The card is never asked: no name, no free text and
//! not the JSContact `kind` (`application` is software, not always an AI). No account, or no answer, is no mark.

use async_trait::async_trait;
use fs_kernel_interfaces::forms::MarkKey;
use fs_kernel_person_directory::PersonView;
use fs_kernel_types::{BasicValue as _, Reference};
use fs_objects::Result;

use crate::Profile;

/// The answer of an account to the question is-ai.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiAnswer {
    /// The account says it is an AI.
    Ai,
    /// The account says it is not.
    NotAi,
    /// Nobody who knows the account has answered.
    Unknown,
}

impl AiAnswer {
    /// What the directory says about the account it resolved (`PersonView::ai`, ADR 0054).
    #[must_use]
    pub fn of(view: &PersonView) -> Self {
        if view.ai { Self::Ai } else { Self::NotAi }
    }

    /// The mark of the forms: the core kind `core.ai` for an AI, nothing else.
    #[must_use]
    pub fn mark(self) -> Option<MarkKey> {
        (self == Self::Ai).then(MarkKey::ai)
    }
}

/// Pattern: Adapter port – who knows the accounts answers for them. A repository that knows none keeps the default.
#[async_trait]
pub trait AccountFacts: Send + Sync {
    /// Whether `account` is an AI.
    async fn ai_answer(&self, _account: &Reference) -> Result<AiAnswer> {
        Ok(AiAnswer::Unknown)
    }
}

impl Profile {
    /// The mark of this profile: `core.ai` when the card itself states that kind (an AI actor of this module), else from the account it
    /// describes (`describes`; a card that describes an account never takes its mark from its own kind).
    ///
    /// # Errors
    /// When `accounts` cannot be read.
    pub async fn mark<A>(&self, accounts: &A) -> Result<Option<MarkKey>>
    where
        A: AccountFacts + ?Sized,
    {
        // an AI actor of this module states its kind on its own card and describes no account: the card's kind carries the mark
        // (only then: a card that describes an account shows the account's answer, a human is never relabelled as an AI)
        if self.describes.is_none() && self.kind() == Some(crate::ActorKind::Ai) {
            return Ok(Some(MarkKey::ai()));
        }
        let account = self.describes.as_deref();
        match account.and_then(|a| Reference::parse(a).ok()) {
            Some(account) => Ok(accounts.ai_answer(&account).await?.mark()),
            None => Ok(None),
        }
    }
}
