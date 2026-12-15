//! The module forms `ai-settings@1.0.0` and `ai-choices@1.0.0` are DECLARED the same in both copies and bound to the four holder-only
//! commands, and their words exist in both languages (split from `ai_form.rs`, which holds the scenarios over the real service).
//!
//! Pattern: Contract test (the catalog, the commands and the words say the same).

use fs_person_service::{
    COMMAND_AI_CREATE, COMMAND_AI_RENAME, COMMAND_AI_SET_MODEL, COMMAND_AI_SET_ROLE,
    COMMAND_AI_SET_TRANSPORT, FORM_AI_CHOICES, FORM_AI_SETTINGS,
};
use serde_json::Value;

const FORMS: &str = include_str!("../../../catalog/forms.json");
const FORMS_CRATE: &str = include_str!("../data/forms.json");
const COMMANDS: &str = include_str!("../../../catalog/commands.json");
const EN: &str = include_str!("../../../texts/en.mf2");
const DE: &str = include_str!("../../../texts/de.mf2");
const TYPE: &str = "Profile";
const CHANGES: [&str; 4] = [
    COMMAND_AI_RENAME,
    COMMAND_AI_SET_TRANSPORT,
    COMMAND_AI_SET_MODEL,
    COMMAND_AI_SET_ROLE,
];

fn entry(name: &str) -> Value {
    let forms: Vec<Value> = serde_json::from_str(FORMS).unwrap();
    forms.into_iter().find(|f| f["name"] == name).unwrap()
}

fn text_of(file: &str, id: &str) -> Option<String> {
    file.lines()
        .find_map(|l| l.strip_prefix(id)?.strip_prefix(" = "))
        .map(str::to_owned)
}

/// The two forms are declared the same in both copies; the settings form binds exactly the four commands (human only), the three
/// command fields take their options from the choices form, and the words of the form exist in both languages.
#[test]
fn the_forms_are_declared_and_bound_to_the_four_holder_commands() {
    assert_eq!(FORMS, FORMS_CRATE, "the two forms.json differ");
    let form = entry("ai-settings");
    assert_eq!(
        format!("ai-settings@{}", form["version"].as_str().unwrap()),
        FORM_AI_SETTINGS
    );
    assert_eq!(form["type"], TYPE);
    let bound: Vec<&str> = ["rename", "set-transport", "set-model", "set-role"]
        .iter()
        .map(|c| form["map"][c].as_str().unwrap())
        .collect();
    assert_eq!(bound, CHANGES);
    let commands: Value = serde_json::from_str(COMMANDS).unwrap();
    let commands = commands["commands"].as_array().unwrap();
    for key in CHANGES {
        let c = commands.iter().find(|c| c["capability"] == key).unwrap();
        assert_eq!(c["human_only"], true, "{key} must stay human only");
    }
    let choices = entry("ai-choices");
    assert_eq!(
        format!("ai-choices@{}", choices["version"].as_str().unwrap()),
        FORM_AI_CHOICES
    );
    for (key, param) in [
        (COMMAND_AI_SET_TRANSPORT, "transport"),
        (COMMAND_AI_SET_MODEL, "model"),
        (COMMAND_AI_SET_ROLE, "role"),
        (COMMAND_AI_CREATE, "transport"),
        (COMMAND_AI_CREATE, "model"),
        (COMMAND_AI_CREATE, "role"),
    ] {
        let c = commands.iter().find(|c| c["capability"] == key).unwrap();
        let p = c["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["path"] == param)
            .unwrap();
        assert_eq!(p["source"]["form"], FORM_AI_CHOICES, "{key} {param}");
        assert_eq!(p["source"]["scope"], param, "{key} {param}");
    }
    for word in ["title", "name", "holder", "transport", "model", "role"] {
        let id = format!("person.ai.settings.{word}");
        assert!(text_of(EN, &id).is_some(), "en lacks {id}");
        assert!(text_of(DE, &id).is_some(), "de lacks {id}");
    }
}
