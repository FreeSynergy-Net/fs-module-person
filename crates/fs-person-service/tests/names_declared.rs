//! The declaration of the two names reads (`catalog/commands.json`): access `read` and the arguments the service takes.
//!
//! Pattern: none (test); a command whose declaration drifts from the arguments of its handler is red.

use fs_person_service::{NAMES_FIND_ARGS, NAMES_GET_ARGS};

#[test]
fn the_names_commands_are_declared_as_reads_with_the_arguments_the_service_takes() {
    let v: serde_json::Value =
        serde_json::from_str(include_str!("../../../catalog/commands.json")).unwrap();
    let all = v["commands"].as_array().unwrap();
    for (key, args) in [
        ("people.names.get", &NAMES_GET_ARGS[..]),
        ("people.names.find", &NAMES_FIND_ARGS[..]),
    ] {
        let c = all.iter().find(|c| c["capability"] == key).unwrap();
        let params: Vec<&str> = c["params"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["path"].as_str().unwrap())
            .collect();
        assert_eq!(c["access"], "read", "{key}");
        assert_eq!(params, args, "{key}");
    }
}
