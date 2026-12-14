//! `catalog/commands.json` as the dialog reads it: title, access, the fields of each parameter, and that it says what the service does.
//!
//! Pattern: Contract test – the file is read as plain JSON and by `fs_kernel_module::read_commands` (the reader of the host; names and
//! types as in the contract of fs-interfaces `fs-module`), the argument lists of the service and the words of `texts/` are the truth it must agree with.

use std::collections::BTreeSet;

use fs_kernel_module::{Access, CommandKind, ParamKind, read_commands};
use fs_person_service::{CREATE_ARGS, DELETE_ARGS, FACTS_ARGS, UPDATE_ARGS};
use fs_types::CheckedName as _;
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
        .into_iter()
        .flatten()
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
        ("actor.kind.change", "write"),
        ("person.facts", "read"),
        ("people.names.get", "read"),
        ("people.names.find", "read"),
        ("people.get", "read"),
        ("people.list", "read"),
        ("people.search", "read"),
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
    assert_eq!(
        names(&command("actor.kind.change")),
        fs_person_service::KIND_CHANGE_ARGS
    );
    assert_eq!(names(&command("person.update")), UPDATE_ARGS);
    assert_eq!(names(&command("person.delete")), DELETE_ARGS);
    assert_eq!(names(&command("person.facts")), FACTS_ARGS);
    assert_eq!(
        names(&command("people.names.get")),
        fs_person_service::NAMES_GET_ARGS
    );
    assert_eq!(
        names(&command("people.names.find")),
        fs_person_service::NAMES_FIND_ARGS
    );
    // the read words of the door (fs-rpc): `get` is about the chosen record
    assert_eq!(names(&command("people.get")), Vec::<String>::new());
    assert_eq!(names(&command("people.list")), ["limit"]);
    assert_eq!(names(&command("people.search")), ["text", "limit"]);
}

#[test]
fn only_what_the_service_does_is_declared() {
    for c in commands() {
        // no undo (nothing restores a deleted profile) and no alternatives (the profile of a write is the chosen record)
        assert!(
            c.get("revert").is_none(),
            "{}: a revert the module does not have",
            c["capability"]
        );
        assert_eq!(
            c.get("one_of"),
            None,
            "{}: a one_of the service does not know",
            c["capability"]
        );
        for p in c["params"].as_array().into_iter().flatten() {
            // one value per name: the service refuses a name twice, so nothing repeats; every value is text but a `limit`
            assert!(p.get("repeats").is_none(), "{p}");
            let want = if p["path"] == "limit" {
                "number"
            } else {
                "text"
            };
            assert_eq!(p["type"], want, "{p}");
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
    for key in ["person.update", "person.delete"] {
        assert!(!names(&command(key)).iter().any(|n| n == "id"), "{key}");
    }
    // the revision the caller saw is the expected revision of the invocation, never a parameter
    for key in ["person.update", "person.delete"] {
        assert!(!names(&command(key)).iter().any(|n| n == "rev"), "{key}");
    }
}

#[test]
fn order_is_strictly_rising_and_every_word_exists_in_both_languages() {
    let (en, de) = (ids(EN), ids(DE));
    for c in commands() {
        let w = c["label"].as_str().unwrap();
        assert!(en.contains(w) && de.contains(w), "{w}");
        let mut last = 0.0;
        for p in c["params"].as_array().into_iter().flatten() {
            let order = p["order"]
                .as_f64()
                .unwrap_or_else(|| panic!("{p}: no order"));
            assert!(order > last, "{p}: order does not rise");
            last = order;
            for key in ["group", "hint", "label"] {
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
            .into_iter()
            .flatten()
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

/// On what a command works, as the service treats it: `me.create` and `person.profile.create` are about the set, `person.update`
/// and `person.delete` about one profile (`commands.rs`: the chosen record, nothing else).
fn kind_of(key: &str) -> CommandKind {
    if key.ends_with(".create") {
        CommandKind::Set
    } else {
        CommandKind::Record
    }
}

#[test]
fn the_reader_of_the_host_reads_the_same_declaration() {
    // `fs_kernel_module::read_commands` is what the host calls; what it makes of the file must be what the module declares
    let read = read_commands(include_str!("../../../catalog/commands.json"), kind_of).unwrap();
    let keys: Vec<_> = read.iter().map(|c| c.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "me.create",
            "person.profile.create",
            "person.update",
            "person.delete",
            "actor.kind.change",
            "person.facts",
            "people.names.get",
            "people.names.find",
            "people.get",
            "people.list",
            "people.search"
        ]
    );
    for c in &read {
        assert!(c.label.as_deref().unwrap().starts_with("person.cmd."));
        assert_eq!(c.revert, None, "{}", c.key);
        assert_eq!(c.kind, kind_of(c.key.as_str()), "{}", c.key);
        let key = c.key.as_str();
        let want = match key {
            _ if key.starts_with("people.") || key == "person.facts" => Access::Read,
            "person.delete" => Access::Delete,
            _ => Access::Write,
        };
        assert_eq!(c.access, Some(want), "{}", c.key);
        let (mut last, mut group) = (0.0, None::<&str>);
        let mut seen = BTreeSet::new();
        for p in &c.params {
            let word = if p.name == "limit" { "number" } else { "text" };
            assert_eq!(p.kind, Some(ParamKind::from_word(word)), "{}", p.name);
            assert!(!p.repeats && p.choices.is_empty() && p.default.is_empty());
            assert!(
                p.hint
                    .as_deref()
                    .is_some_and(|h| h.starts_with("person.hint."))
            );
            let order = p.order.unwrap();
            assert!(order > last, "{}: order does not rise", p.name);
            last = order;
            if p.group.as_deref() != group {
                if let Some(g) = p.group.as_deref() {
                    assert!(seen.insert(g), "{}: group {g} is split", c.key);
                    assert!(g.starts_with("person.group."), "{g}");
                }
                group = p.group.as_deref();
            }
        }
    }
    let delete = read
        .iter()
        .find(|c| c.key.as_str() == "person.delete")
        .unwrap();
    let taken: Vec<_> = delete.params.iter().map(|p| p.name.as_str()).collect();
    assert!(taken.is_empty(), "delete takes no argument: {taken:?}");
    let create = read
        .iter()
        .find(|c| c.key.as_str() == "person.profile.create")
        .unwrap();
    let required: Vec<_> = create
        .params
        .iter()
        .filter(|p| p.required)
        .map(|p| p.name.as_str())
        .collect();
    assert_eq!(required, ["name"]);
    assert!(read.iter().all(|c| c.one_of.is_empty()));
}

/// The text of a word id in a `.mf2` file.
fn word<'a>(text: &'a str, id: &str) -> Option<&'a str> {
    text.lines()
        .find_map(|l| l.strip_prefix(id)?.strip_prefix(" = "))
}

#[test]
fn every_parameter_has_a_label_word_in_both_languages() {
    for c in read_commands(include_str!("../../../catalog/commands.json"), kind_of).unwrap() {
        for p in &c.params {
            let w = p
                .label
                .as_deref()
                .unwrap_or_else(|| panic!("{}: {}: no label", c.key, p.name));
            for text in [EN, DE] {
                let said = word(text, w).unwrap_or_else(|| panic!("{}: no word {w}", p.name));
                assert!(!said.trim().is_empty(), "{w}: empty");
            }
        }
    }
}

#[test]
fn a_delete_without_revert_asks_with_the_name_in_both_languages() {
    for c in read_commands(include_str!("../../../catalog/commands.json"), kind_of).unwrap() {
        let asks = c.access == Some(Access::Delete) && c.revert.is_none();
        assert_eq!(
            c.question.is_some(),
            asks,
            "{}: question only where it asks",
            c.key
        );
        if let Some(w) = c.question.as_deref() {
            for text in [EN, DE] {
                let said = word(text, w).unwrap_or_else(|| panic!("{}: no word {w}", c.key));
                assert!(said.contains("{$name}"), "{w}: no {{$name}} in {said}");
            }
        }
    }
}
