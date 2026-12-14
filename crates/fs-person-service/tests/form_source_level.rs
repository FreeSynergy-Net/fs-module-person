//! The form source level `catalog/commands.json` declares is the level the service says in `hello`.
//!
//! Pattern: Contract test - the file is the declaration (it becomes `Requires: freesynergy-form-source >= N` of the package),
//! `fs_person_service::LEVEL` is what `hello` says. The packager cannot compare them, so this test does: a package must never ask
//! for more than the service says (the old file said 2 while `hello` said 1). The declared level may not exceed the contract's.

use serde_json::Value;

fn declared_level() -> u64 {
    let file: Value = serde_json::from_str(include_str!("../../../catalog/commands.json"))
        .expect("catalog/commands.json is not valid JSON");
    file["form_source_level"]
        .as_u64()
        .expect("catalog/commands.json: `form_source_level` is not a whole number")
}

#[test]
fn declared_form_source_level_is_the_level_hello_says() {
    let declared = declared_level();
    assert!(declared >= 1, "the level must be >= 1");
    assert_eq!(declared, u64::from(fs_person_service::LEVEL));
    assert!(declared <= u64::from(fs_kernel_interfaces::forms::FORM_SOURCE_LEVEL));
}

/// The embedded copy and `commands.toml` say the same (a drift would ship another level than the package asks).
#[test]
fn the_copies_of_the_declaration_say_the_same_level() {
    let copy: Value = serde_json::from_str(include_str!("../data/commands.json")).unwrap();
    assert_eq!(copy["form_source_level"].as_u64(), Some(declared_level()));
    let toml = include_str!("../../../commands.toml");
    assert!(
        toml.lines()
            .any(|l| l.trim() == format!("form_source_level = {}", declared_level())),
        "commands.toml says another level"
    );
}
