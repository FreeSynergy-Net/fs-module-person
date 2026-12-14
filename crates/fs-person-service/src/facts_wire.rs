//! The wire form of the answer of `person.facts`: the schema struct `PersonFactsAnswer` (`people.capnp`), as one capnp message.
//!
//! Pattern: Adapter (the typed `fs_person_directory::PersonFactsAnswer` <-> the generated schema struct), at the outer edge only.
//! Deviation: the answer of a command carries text (`WriteResult.text`) and the contract has no typed answer slot yet, so the
//! message travels as lowercase hex of its bytes. This is a stand-in for that slot (card in CHECKLIST.md); it is NOT the old
//! `agent=.. supervised=..` text, and `decode` refuses a word the contract does not know (fails closed).

use std::fmt::Write as _;

use fs_interfaces::people_capnp::{FactState, person_facts_answer};
use fs_person_directory::PersonFactsAnswer;

/// The answer as the text a command answer or a record value carries.
#[must_use]
pub fn encode(answer: &PersonFactsAnswer) -> String {
    let (agent, supervised) = answer.to_wire();
    let mut message = capnp::message::Builder::new_default();
    let mut root = message.init_root::<person_facts_answer::Builder<'_>>();
    // the ordinals of `FactState` are the words `to_wire` gives; a word out of range cannot come from the typed value
    root.set_agent(FactState::try_from(agent).unwrap_or(FactState::Open));
    root.set_supervised(FactState::try_from(supervised).unwrap_or(FactState::Open));
    let bytes = capnp::serialize::write_message_to_words(&message);
    bytes.iter().fold(String::new(), |mut hex, b| {
        // writing into a String cannot fail
        let _ = write!(hex, "{b:02x}");
        hex
    })
}

/// The answer of a text made by [`encode`]; `None` for anything else (never an answer by guess).
#[must_use]
pub fn decode(text: &str) -> Option<PersonFactsAnswer> {
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return None;
    }
    let bytes: Option<Vec<u8>> = (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
        .collect();
    let bytes = bytes?;
    let message = capnp::serialize::read_message_from_flat_slice(
        &mut bytes.as_slice(),
        capnp::message::ReaderOptions::new(),
    )
    .ok()?;
    let root = message.get_root::<person_facts_answer::Reader<'_>>().ok()?;
    let agent = u16::from(root.get_agent().ok()?);
    let supervised = u16::from(root.get_supervised().ok()?);
    PersonFactsAnswer::from_wire(agent, supervised).ok()
}

#[cfg(test)]
mod tests {
    use fs_interfaces::decision::Answer;

    use super::*;

    #[test]
    fn the_answer_round_trips_and_garbage_is_refused() {
        for agent in [Answer::Yes, Answer::No, Answer::Open] {
            let one = PersonFactsAnswer::until_seat_rule(agent);
            assert_eq!(decode(&encode(&one)), Some(one));
        }
        for bad in ["", "zz", "abc", "agent=no supervised=unknown"] {
            assert_eq!(decode(bad), None, "{bad:?}");
        }
    }
}
