//! Every command key of `catalog/commands.json` is on the capability list of fs-kernel-interfaces.
//!
//! Pattern: Contract test – the file is the declaration, `fs_kernel_interfaces::capabilities` (the list the host reads) is the
//! contract. A key the list does not know makes the host refuse the module, so it turns red here, not at install time.

use fs_kernel_interfaces::capabilities::{is_known, is_well_formed};
use serde_json::Value;

fn keys() -> Vec<String> {
    let file: Value = serde_json::from_str(include_str!("../../../catalog/commands.json"))
        .expect("catalog/commands.json is not valid JSON");
    file["commands"]
        .as_array()
        .expect("catalog/commands.json: `commands` is not an array")
        .iter()
        .map(|c| {
            c["capability"]
                .as_str()
                .expect("catalog/commands.json: a command has no string `capability`")
                .to_owned()
        })
        .collect()
}

/// Keys the module declares that the capability list of the pinned fs-kernel-interfaces (0.7.0, a foreign crate that is not
/// changed here) does not name yet: a card in CHECKLIST.md asks for them. The list may only get shorter; the next test turns red
/// the day the list names one, so the entry is removed then.
const AWAITING_THE_LIST: [&str; 1] = ["person.me.choose"];

#[test]
fn the_keys_that_await_the_list_are_still_unknown_to_it() {
    for key in AWAITING_THE_LIST {
        assert!(
            !is_known(key),
            "`{key}` is on the list now: take it out of AWAITING_THE_LIST"
        );
    }
}

#[test]
fn every_command_key_is_on_the_capability_list() {
    let keys = keys();
    assert!(!keys.is_empty(), "the catalog names no command");
    for key in &keys {
        assert!(
            is_well_formed(key),
            "`{key}` is not a well-formed capability name"
        );
        assert!(
            is_known(key) || AWAITING_THE_LIST.contains(&key.as_str()),
            "`{key}` is not on the capability list of fs-kernel-interfaces"
        );
    }
}

/// The kind change is on the list of the pinned fs-kernel-interfaces (0.6.14): a host that reads the list knows the key.
#[test]
fn the_kind_change_is_known() {
    assert!(is_known("actor.kind.change"));
}
