//! What the module says about a person to a neighbour that has to decide on it: is it an agent, is it supervised.
//!
//! Pattern: Null Object over a Value Object – the answer is the typed `fs_kernel_person_directory::PersonFactsAnswer` (two three-way
//! [`Answer`]s, the producer's contract, parsed and printed at the outer edge only). A person this module does not know, and
//! everything that nobody has said, is `Open`, NEVER `No` (fail closed: a neighbour that gates on "no" must not be let through by
//! a gap). Deviation: none. `supervised` is always `Open` until the seat rule is in force (the contract's HARD gate): the answer
//! is made only through `PersonFactsAnswer::until_seat_rule`, so this module has no way to carry a value for it.
//! [`facts_about`] is the ONE function that makes the answer; the command `person.facts` and the form `PersonFacts` both call it.

use fs_kernel_interfaces::decision::Answer;
use fs_kernel_person_directory::PersonFactsAnswer;
use fs_kernel_types::Reference;
use fs_objects::Result;

use crate::{AccountFacts, AiAnswer, Person, PersonRepo};

impl From<AiAnswer> for Answer {
    fn from(answer: AiAnswer) -> Self {
        match answer {
            AiAnswer::Ai => Self::Yes,
            AiAnswer::NotAi => Self::No,
            AiAnswer::Unknown => Self::Open,
        }
    }
}

/// What this module says about `account`: its person's answer, or nothing known (`Open`, `Open`) if it is none of its persons
/// (a profile id, an unknown id and a contact without an account are all the same).
///
/// # Errors
/// When the persons or the account cannot be read: no answer, never a guess.
pub async fn facts_about<R: PersonRepo + ?Sized>(
    repo: &R,
    account: &Reference,
) -> Result<PersonFactsAnswer> {
    let known = Person::known(repo).await?;
    match known.iter().find(|p| p.account() == account) {
        Some(person) => person.facts(repo).await,
        None => Ok(PersonFactsAnswer::unknown()),
    }
}

impl Person {
    /// What this person answers to "are you an agent, are you supervised": the first from what its account says about itself
    /// (`core.ai`, the same answer as its mark), the second never a value (`until_seat_rule`).
    ///
    /// # Errors
    /// When `accounts` cannot be read.
    pub async fn facts<A: AccountFacts + ?Sized>(&self, accounts: &A) -> Result<PersonFactsAnswer> {
        let agent = Answer::from(accounts.ai_answer(self.account()).await?);
        Ok(PersonFactsAnswer::until_seat_rule(agent))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An answer that nobody gave is never a `no`.
    #[test]
    fn a_gap_is_never_a_no() {
        assert_eq!(Answer::from(AiAnswer::Unknown), Answer::Open);
        assert_eq!(Answer::from(AiAnswer::Ai), Answer::Yes);
        assert_eq!(Answer::from(AiAnswer::NotAi), Answer::No);
    }
}
