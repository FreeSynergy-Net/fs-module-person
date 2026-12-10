//! What the module says about a person to a neighbour that has to decide on it: is it an agent, is it supervised.
//!
//! Pattern: Value Object + Null Object – [`Fact`] is the closed answer (yes, no, unknown) and [`PersonFacts`] is the pair of
//! answers; both are parsed from the wire once ([`std::str::FromStr`]) and printed once ([`std::fmt::Display`]), nobody reads
//! the text again. The person answers for itself ([`Person::facts`]); a person this module does not know, and everything that
//! nobody has said, is `unknown`, NEVER `no` (fail closed: a neighbour that gates on "no" must not be let through by a gap).
//! Deviation: none. `supervised` is always `unknown` for now: nothing in this module says who watches whom (card AK-7, ADR 0095
//! point 14); the day it does, only [`Person::facts`] changes.

use std::fmt;
use std::str::FromStr;

use fs_objects::Result;
use fs_types::Reference;

use crate::{AccountFacts, AiAnswer, Person, PersonRepo};

/// One answer of the module about a person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fact {
    /// Yes.
    Yes,
    /// No, and somebody who knows said so.
    No,
    /// Nobody who knows has said, or the person is not known.
    Unknown,
}

impl Fact {
    /// The words of the wire, in one place.
    const fn word(self) -> &'static str {
        match self {
            Self::Yes => "yes",
            Self::No => "no",
            Self::Unknown => "unknown",
        }
    }
}

impl From<AiAnswer> for Fact {
    fn from(answer: AiAnswer) -> Self {
        match answer {
            AiAnswer::Ai => Self::Yes,
            AiAnswer::NotAi => Self::No,
            AiAnswer::Unknown => Self::Unknown,
        }
    }
}

impl fmt::Display for Fact {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.word())
    }
}

/// A text that is none of the words of the wire.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotAFact(String);

impl fmt::Display for NotAFact {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "not an answer of person.facts: {:?}", self.0)
    }
}

impl std::error::Error for NotAFact {}

impl FromStr for Fact {
    type Err = NotAFact;

    fn from_str(text: &str) -> std::result::Result<Self, NotAFact> {
        [Self::Yes, Self::No, Self::Unknown]
            .into_iter()
            .find(|f| f.word() == text)
            .ok_or_else(|| NotAFact(text.to_owned()))
    }
}

/// The answer of `person.facts`: `agent=<fact> supervised=<fact>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PersonFacts {
    agent: Fact,
    supervised: Fact,
}

impl PersonFacts {
    /// Nothing is known: the answer for a person this module does not know.
    pub const UNKNOWN: Self = Self {
        agent: Fact::Unknown,
        supervised: Fact::Unknown,
    };

    /// Whether the person is an agent (an AI).
    #[must_use]
    pub const fn agent(self) -> Fact {
        self.agent
    }

    /// Whether the person is supervised. Always `unknown` for now (AK-7).
    #[must_use]
    pub const fn supervised(self) -> Fact {
        self.supervised
    }

    /// What this module says about `account`: its person's answer, or [`PersonFacts::UNKNOWN`] if it is none of its persons
    /// (a profile id, an unknown id and a contact without an account are all the same).
    ///
    /// # Errors
    /// When the persons or the account cannot be read: no answer, never a guess.
    pub async fn about<R: PersonRepo + ?Sized>(repo: &R, account: &Reference) -> Result<Self> {
        let known = Person::known(repo).await?;
        match known.iter().find(|p| p.account() == account) {
            Some(person) => person.facts(repo).await,
            None => Ok(Self::UNKNOWN),
        }
    }
}

impl Person {
    /// What this person answers to "are you an agent, are you supervised": the first from what its account says about itself
    /// (`core.ai`, the same answer as its mark), the second unknown.
    ///
    /// # Errors
    /// When `accounts` cannot be read.
    pub async fn facts<A: AccountFacts + ?Sized>(&self, accounts: &A) -> Result<PersonFacts> {
        let agent = Fact::from(accounts.ai_answer(self.account()).await?);
        Ok(PersonFacts {
            agent,
            supervised: Fact::Unknown,
        })
    }
}

impl fmt::Display for PersonFacts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "agent={} supervised={}", self.agent, self.supervised)
    }
}

impl FromStr for PersonFacts {
    type Err = NotAFact;

    fn from_str(text: &str) -> std::result::Result<Self, NotAFact> {
        let bad = || NotAFact(text.to_owned());
        let mut parts = text.split(' ');
        let agent = parts
            .next()
            .and_then(|p| p.strip_prefix("agent="))
            .ok_or_else(bad)?;
        let supervised = parts
            .next()
            .and_then(|p| p.strip_prefix("supervised="))
            .ok_or_else(bad)?;
        if parts.next().is_some() {
            return Err(bad());
        }
        Ok(Self {
            agent: agent.parse()?,
            supervised: supervised.parse()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_round_trip_and_nothing_else_parses() {
        for f in [Fact::Yes, Fact::No, Fact::Unknown] {
            assert_eq!(f.to_string().parse::<Fact>(), Ok(f));
        }
        for bad in ["", "Yes", "true", "yes ", "nein"] {
            assert!(bad.parse::<Fact>().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_answer_has_the_wire_shape_and_parses_back() {
        for agent in [Fact::Yes, Fact::No, Fact::Unknown] {
            let one = PersonFacts {
                agent,
                supervised: Fact::Unknown,
            };
            assert_eq!(one.to_string(), format!("agent={agent} supervised=unknown"));
            assert_eq!(one.to_string().parse::<PersonFacts>(), Ok(one));
        }
        assert_eq!(
            PersonFacts::UNKNOWN.to_string(),
            "agent=unknown supervised=unknown"
        );
        for bad in [
            "agent=yes",
            "supervised=no agent=yes",
            "agent=yes supervised=no x",
            "agent=maybe supervised=no",
        ] {
            assert!(bad.parse::<PersonFacts>().is_err(), "{bad:?}");
        }
    }

    /// An answer that nobody gave is never a `no`.
    #[test]
    fn a_gap_is_never_a_no() {
        assert_eq!(Fact::from(AiAnswer::Unknown), Fact::Unknown);
        assert_eq!(Fact::from(AiAnswer::Ai), Fact::Yes);
        assert_eq!(Fact::from(AiAnswer::NotAi), Fact::No);
    }
}
