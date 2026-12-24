//! S1 of CUT-person-hybrid: the host reads the sheet of this module (`catalog/commands.json`) and the kind `profile` has exactly the
//! generic words the sheet leaves it. Pattern: Conformance kit (read the sheet through the host's own reader, then the declared words).

use fs_object_host::{JsonSheet, SheetSource, facts_of};

const COMMANDS: &str = include_str!("../../../catalog/commands.json");
const FORMS: &str = include_str!("../../../catalog/forms.json");

fn kinds() -> Vec<fs_object_host::HostedKind> {
    JsonSheet::parse("person", COMMANDS, FORMS)
        .unwrap()
        .kinds()
        .expect("the host reads the sheet of the person module")
}

/// The command keys the host declares for the kinds of the sheet.
fn keys() -> Vec<String> {
    kinds()
        .iter()
        .flat_map(|k| facts_of(k).expect("facts"))
        .map(|f| f.key.to_string())
        .collect()
}

#[test]
fn the_host_reads_the_sheet_and_hosts_the_kind_profile() {
    let kinds = kinds();
    assert!(!kinds.is_empty(), "the sheet hosts a kind");
}

#[test]
fn the_profile_has_no_generic_delete_the_trash_is_entered_only_by_the_native_delete() {
    let keys = keys();
    assert!(
        !keys.iter().any(|k| k.ends_with(".delete")),
        "the generic delete is absent (the me profile is never trashed through it): {keys:?}"
    );
}

#[test]
fn the_profile_keeps_create_update_restore_and_purge() {
    let keys = keys();
    for word in ["create", "update", "restore", "purge"] {
        assert!(
            keys.iter().any(|k| k.ends_with(&format!(".{word}"))),
            "{word} stays generic: {keys:?}"
        );
    }
}
