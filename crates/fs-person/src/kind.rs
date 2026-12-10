//! The kind of an actor as the module stores it: `core.human` or `core.ai` (the keys of the actor-kind cut), a typed value.
//!
//! Pattern: Value Object + Specification – [`ActorKind`] is parsed ONCE at the edge (a text of the wire or of the store), and the
//! rule of a change ([`ActorKind::becomes`]) is its own, so no caller decides it. Deviation from the actor-kind cut section 5 ("a fixed
//! ability never changes"): the kind is a declaration and may only be corrected toward the safe side, so `human` -> `ai` is allowed
//! (it fixes a wrong "human" mark on an AI) and `ai` -> `human` is refused (an AI never becomes a human by a command).
//! The kind sits in the record as the AS2 property [`KIND_KEY`]; only this module writes it, and a record that does not state it
//! answers nothing (fail closed). Not here yet: the kind from the account directory (Kanidm) wins once it is asked (card).

use std::fmt;
use std::str::FromStr;

use crate::AiAnswer;

/// The vendor property of a record that states its kind (the anchor object and the card of a profile).
pub const KIND_KEY: &str = "freesynergy.net:actorKind";
/// The vendor property of a card with the reason of the last mark (a profile only).
pub const KIND_REASON_KEY: &str = "freesynergy.net:actorKindReason";

/// What a record says it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActorKind {
    /// `core.human`: a human being.
    Human,
    /// `core.ai`: an AI.
    Ai,
}

/// A text that is no kind this module stores.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotAKind(pub String);

impl fmt::Display for NotAKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} is no kind (core.human or core.ai)", self.0)
    }
}

impl std::error::Error for NotAKind {}

impl ActorKind {
    /// The key, as stored and as sent.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Human => "core.human",
            Self::Ai => "core.ai",
        }
    }

    /// Whether a record that says `from` (`None` = says nothing) may be marked `self`: a first mark is allowed, the same kind is
    /// not a change, `human` -> `ai` corrects toward the safe side, `ai` -> `human` is refused. The reason is for people.
    ///
    /// # Errors
    /// The reason the change is refused.
    pub fn becomes(from: Option<Self>, to: Self) -> Result<(), &'static str> {
        match (from, to) {
            (None, _) | (Some(Self::Human), Self::Ai) => Ok(()),
            (Some(a), b) if a == b => Err("the record says this already"),
            _ => Err("an AI never becomes a human by a command"),
        }
    }
}

impl FromStr for ActorKind {
    type Err = NotAKind;

    fn from_str(text: &str) -> Result<Self, NotAKind> {
        [Self::Human, Self::Ai]
            .into_iter()
            .find(|k| k.key() == text)
            .ok_or_else(|| NotAKind(text.to_owned()))
    }
}

impl fmt::Display for ActorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.key())
    }
}

impl From<Option<ActorKind>> for AiAnswer {
    /// What the stored kind answers to "is it an AI": human -> no, ai -> yes, nothing stored -> unknown.
    fn from(kind: Option<ActorKind>) -> Self {
        match kind {
            Some(ActorKind::Human) => Self::NotAi,
            Some(ActorKind::Ai) => Self::Ai,
            None => Self::Unknown,
        }
    }
}

/// What a record says about its kind: nothing, a kind this version knows, or something it cannot read (a newer word, a damaged value).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stated {
    /// The property is not there.
    Absent,
    /// A kind of this version.
    Kind(ActorKind),
    /// The property is there and is no kind of this version: it answers nothing and nothing may be marked over it.
    Unreadable,
}

/// The kind a stored value states; a word this version does not know states nothing (fail closed).
pub(crate) fn read(value: Option<&serde_json::Value>) -> Option<ActorKind> {
    value?.as_str()?.parse().ok()
}

/// What the stored property says: absent is not unreadable (a first mark is allowed over the first, never over the second).
pub(crate) fn state(value: Option<&serde_json::Value>) -> Stated {
    match (value, read(value)) {
        (None, _) => Stated::Absent,
        (Some(_), Some(kind)) => Stated::Kind(kind),
        (Some(_), None) => Stated::Unreadable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_round_trip_and_nothing_else_parses() {
        for k in [ActorKind::Human, ActorKind::Ai] {
            assert_eq!(k.key().parse(), Ok(k));
        }
        assert!("human".parse::<ActorKind>().is_err());
        assert!("core.machine".parse::<ActorKind>().is_err());
    }

    #[test]
    fn only_the_safe_direction_changes() {
        use ActorKind::{Ai, Human};
        assert!(Human.eq(&Human) && ActorKind::becomes(None, Human).is_ok());
        assert!(ActorKind::becomes(None, Ai).is_ok());
        assert!(ActorKind::becomes(Some(Human), Ai).is_ok());
        assert!(ActorKind::becomes(Some(Ai), Human).is_err());
        assert!(ActorKind::becomes(Some(Ai), Ai).is_err());
        assert!(ActorKind::becomes(Some(Human), Human).is_err());
    }
}
