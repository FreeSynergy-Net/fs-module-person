//! `catalog/commands.json` as the dialog reads it: title, access, the fields of each parameter, and that it says what the service does.
//!
//! Pattern: Contract test – the file is read as plain JSON (names and types as in the contract of fs-interfaces `fs-module`), the
//! argument lists of the service and the words of `texts/` are the truth it must agree with.

use std::collections::BTreeSet;

use fs_person_service::{CREATE_ARGS, DELETE_ARGS, UPDATE_ARGS};
use serde_json::Value;

const EN: &str = include_str!("../../../texts/en.mf2");
const DE: &str = include_str!("../../../texts/de.mf2");

fn commands() -> Vec<Value> {
    let v: Value = serde_json::from_str(include_str!("../../../catalog/commands.json")).unwrap();
    v["commands"].as_array().unwrap().clone()
}

fn command(key: &str) -> Value {
    commands()
        .into_iter()
        .find(|c| c["capability"] == key)
        .unwrap_or_else(|| panic!("no command {key}"))
}

fn ids(text: &str) -> BTreeSet<&str> {
    text.lines()
        .filter(|l| !l.starts_with(['#', ' ', '\t']))
        .filter_map(|l| l.split_once(" = ").map(|(id, _)| id))
        .collect()
}

fn names(c: &Value) -> Vec<String> {
    c["params"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["path"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn every_command_has_a_title_and_an_access() {
    let want = [
        ("me.create", "write"),
        ("person.profile.create", "write"),
        ("person.update", "write"),
        ("person.delete", "delete"),
    ];
    assert_eq!(commands().len(), want.len());
    for (key, access) in want {
        let c = command(key);
        assert_eq!(c["access"], access, "{key}");
        assert!(
            c["label"].as_str().unwrap().starts_with("person.cmd."),
            "{key}"
        );
    }
}

#[test]
fn the_parameters_are_exactly_the_arguments_the_service_takes() {
    assert_eq!(names(&command("me.create")), Vec::<String>::new());
    assert_eq!(names(&command("person.profile.create")), CREATE_ARGS);
    assert_eq!(names(&command("person.update")), UPDATE_ARGS);
    assert_eq!(names(&command("person.delete")), DELETE_ARGS);
}

#[test]
fn only_what_the_service_does_is_declared() {
    for c in commands() {
        // no undo (nothing restores a deleted profile) and no alternatives (`person.update` without `id` is the profile of me)
        assert!(
            c.get("revert").is_none(),
            "{}: a revert the module does not have",
            c["capability"]
        );
        assert!(
            c.get("one_of").is_none(),
            "{}: a one_of the service does not know",
            c["capability"]
        );
        for p in c["params"].as_array().unwrap() {
            // one value per name: the service refuses a name twice, so nothing repeats; every value is text
            assert!(p.get("repeats").is_none(), "{p}");
            assert_eq!(p["type"], "text", "{p}");
        }
    }
    let create = command("person.profile.create");
    let required: Vec<_> = create["params"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["required"] == true)
        .map(|p| p["path"].as_str().unwrap())
        .collect();
    assert_eq!(required, ["name"]);
    assert_eq!(command("person.delete")["params"][0]["required"], true);
    // update: nothing is required (no id = the profile of me; the field check is the service's)
    assert!(
        command("person.update")["params"]
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p.get("required").is_none())
    );
}

#[test]
fn order_is_strictly_rising_and_every_word_exists_in_both_languages() {
    let (en, de) = (ids(EN), ids(DE));
    for c in commands() {
        for w in [c["label"].as_str()] {
            let w = w.unwrap();
            assert!(en.contains(w) && de.contains(w), "{w}");
        }
        let mut last = 0.0;
        for p in c["params"].as_array().unwrap() {
            let order = p["order"]
                .as_f64()
                .unwrap_or_else(|| panic!("{p}: no order"));
            assert!(order > last, "{p}: order does not rise");
            last = order;
            for key in ["group", "hint"] {
                if let Some(w) = p[key].as_str() {
                    assert!(
                        en.contains(w) && de.contains(w),
                        "{}: no word {w}",
                        c["capability"]
                    );
                }
            }
            assert!(p["hint"].is_string(), "{p}: no hint");
        }
    }
}

#[test]
fn a_group_is_one_run_of_the_order() {
    // parameters of one group sit next to each other, as the dialog draws them in the order of `params`
    for c in commands() {
        let groups: Vec<Option<&str>> = c["params"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["group"].as_str())
            .collect();
        let mut seen = BTreeSet::new();
        let mut previous = None;
        for g in groups.iter().flatten() {
            if previous != Some(*g) {
                assert!(seen.insert(*g), "{}: group {g} is split", c["capability"]);
            }
            previous = Some(*g);
        }
    }
}
