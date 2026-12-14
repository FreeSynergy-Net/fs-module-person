//! The text of the answer of `person.facts`: the shared `facts_wire::to_text` / `from_text` (hosted beside the type) round-trip
//! for every answer, and a text that is no answer is refused (fails closed).
//!
//! Pattern: Contract test (round trip of the shared carrier, as this module uses it for the command answer).

use fs_kernel_interfaces::decision::Answer;
use fs_kernel_person_directory::PersonFactsAnswer;
use fs_kernel_person_directory::facts_wire::{FactsTextError, from_text, to_text};

#[test]
fn every_answer_round_trips_through_the_text() {
    for agent in [Answer::Yes, Answer::No, Answer::Open] {
        let one = PersonFactsAnswer::until_seat_rule(agent);
        assert_eq!(from_text(&to_text(&one)), Ok(one), "{agent:?}");
    }
}

#[test]
fn a_text_that_is_no_answer_is_refused() {
    for bad in ["", "zz", "abc", "agent=no supervised=unknown"] {
        assert!(from_text(bad).is_err(), "{bad:?}");
    }
    assert_eq!(from_text("zz"), Err(FactsTextError::NotHex));
}
