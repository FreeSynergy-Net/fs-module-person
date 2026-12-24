//! M3: `catalog/forms.json` says what `schema/forms.txt` of fs-kernel-interfaces says about the forms it names (a red test where they
//! drift apart), and what the service draws is what the catalog declares.
//!
//! Pattern: Contract test – the file is the declaration, `fs_kernel_interfaces::forms::catalog()` (the reader of forms.txt) is the
//! contract. Every channel the module maps exists, a required one is mapped, the count and the art of every field fit.

use std::collections::BTreeSet;

use fs_kernel_interfaces::forms::{Art, Channel, find_key};
use fs_kernel_types::{BasicType, DescribesType as _};
use fs_person::{DESCRIBES, ProfileType};
use fs_person_service::{FORM_RECORD, FORM_ROWS, FORM_TILES, record_fields};
use serde_json::Value;

fn catalog() -> Vec<Value> {
    serde_json::from_str::<Value>(include_str!("../../../catalog/forms.json"))
        .unwrap()
        .as_array()
        .unwrap()
        .clone()
}

fn entry(name: &str) -> Value {
    catalog()
        .into_iter()
        .find(|f| f["name"] == name && f["type"] == "Profile")
        .unwrap_or_else(|| panic!("no entry {name} of type Profile"))
}

/// The key `name@x.y.z` the entry declares.
fn key_of(f: &Value) -> String {
    format!(
        "{}@{}",
        f["name"].as_str().unwrap(),
        f["version"].as_str().unwrap()
    )
}

/// The word of `fields` a basic type of the module is written as (the vocabulary of the forms: `Name` ... are text).
fn word(b: BasicType) -> &'static str {
    match b {
        BasicType::Email => "email",
        BasicType::Phone => "phone",
        BasicType::Date => "date",
        BasicType::DateTime => "date-time",
        BasicType::Link => "link",
        BasicType::Image => "image",
        BasicType::Choice => "choice",
        BasicType::Keywords => "keywords",
        BasicType::Reference => "reference",
        BasicType::Integer | BasicType::Whole => "number",
        BasicType::Flag => "bool",
        _ => "text",
    }
}

/// The basic type a word of `fields` stands for (`Art::allowed_basics` takes the type, not a name).
fn basic_type(word: &str) -> BasicType {
    match word {
        "email" => BasicType::Email,
        "phone" => BasicType::Phone,
        "date" => BasicType::Date,
        "date-time" => BasicType::DateTime,
        "link" => BasicType::Link,
        "image" => BasicType::Image,
        "choice" => BasicType::Choice,
        "keywords" => BasicType::Keywords,
        "reference" => BasicType::Reference,
        "number" => BasicType::Integer,
        "bool" => BasicType::Flag,
        _ => BasicType::Text,
    }
}

fn mapped(f: &Value, channel: &str) -> Vec<String> {
    match &f["map"][channel] {
        Value::String(s) => vec![s.clone()],
        Value::Array(a) => a.iter().map(|s| s.as_str().unwrap().to_owned()).collect(),
        _ => vec![],
    }
}

fn check_entry(f: &Value) {
    let key = key_of(f);
    let form = find_key(&key).unwrap_or_else(|| panic!("{key} is no form of schema/forms.txt"));
    let map = f["map"].as_object().unwrap();
    for (name, _) in map {
        let channel: &Channel = form
            .channel(name)
            .unwrap_or_else(|| panic!("{key}: `{name}` is no channel of the form"));
        let fields = mapped(f, name);
        assert!(
            channel.count.allows(fields.len()),
            "{key}: `{name}` maps {} fields",
            fields.len()
        );
        if channel.accepts(Art::Command) {
            // forms.txt carries a command on this channel: the mapped value must be a command key of this module
            // (a form that writes nothing maps none, see `the_service_names_the_versions_the_catalog_declares`)
            assert!(
                fields.iter().all(|c| commands().contains(c)),
                "{key}: `{name}` maps {fields:?}, not a command of catalog/commands.json"
            );
            continue;
        }
        if channel.accepts(Art::Records) {
            continue;
        }
        for field in &fields {
            let kind = f["fields"][field]
                .as_str()
                .unwrap_or_else(|| panic!("{key}: field `{field}` has no type"));
            assert!(
                channel.accepts_basic(basic_type(kind)),
                "{key}: `{field}` ({kind}) does not fit `{name}`"
            );
        }
    }
    for c in form.required() {
        assert!(
            map.contains_key(&c.name),
            "{key}: required channel `{}` is not mapped",
            c.name
        );
    }
}

#[test]
fn the_catalog_agrees_with_forms_txt() {
    let forms = catalog();
    assert_eq!(
        forms.len(),
        8,
        "me, rows, tiles, single-record, the two of the persons, and the two of the AI section"
    );
    // `me` is in the catalog of fs-kernel-interfaces since 4d2e804f, so it is compared like the other three
    assert!(find_key("me@1.0.0").is_some());
    for f in &forms {
        check_entry(f);
    }
}

#[test]
fn the_service_names_the_versions_the_catalog_declares() {
    assert_eq!(key_of(&entry("rows")), FORM_ROWS);
    assert_eq!(key_of(&entry("tiles")), FORM_TILES);
    assert_eq!(key_of(&entry("single-record")), FORM_RECORD);
    // nothing writes a profile: no command channel of the two list forms is mapped, `open` and `actions` neither
    for name in ["rows", "tiles", "single-record"] {
        let f = entry(name);
        for channel in ["open", "actions", "edit", "create", "remove"] {
            assert!(
                f["map"].get(channel).is_none(),
                "{name}: `{channel}` writes"
            );
        }
    }
}

#[test]
fn the_tiles_show_the_four_facts_of_the_decision_and_nothing_writes() {
    let tiles = entry("tiles");
    assert_eq!(
        mapped(&tiles, "facts"),
        ["organizations", "titles", "emails", "phones"]
    );
    assert_eq!(mapped(&tiles, "items"), ["Profile"]);
    assert_eq!(mapped(&tiles, "label"), ["label"]);
    assert_eq!(mapped(&tiles, "state"), ["state"]);
    assert_eq!(mapped(&tiles, "preview"), ["media"]);
    // no command channel: `open` and `actions` are not mapped (`check_entry` maps a command channel only where forms.txt carries one)
    assert!(tiles["map"].get("open").is_none() && tiles["map"].get("actions").is_none());
    // the facts are the columns of the list that the form can carry (`nicknames` is a column, not a fact)
    let rows = entry("rows");
    for fact in mapped(&tiles, "facts") {
        assert!(
            mapped(&rows, "columns").contains(&fact),
            "{fact} is no column of rows"
        );
    }
}

#[test]
fn the_list_has_the_columns_and_the_record_has_the_fields_of_the_decision() {
    let rows = entry("rows");
    assert_eq!(
        mapped(&rows, "columns"),
        ["organizations", "titles", "emails", "phones", "nicknames"]
    );
    assert_eq!(mapped(&rows, "items"), ["Profile"]);
    assert_eq!(mapped(&rows, "state"), ["state"]);
    assert_eq!(mapped(&rows, "preview"), ["media"]);
    assert_eq!(mapped(&rows, "mark"), ["mark"]);
    let record = entry("single-record");
    assert_eq!(mapped(&record, "mark"), ["mark"]);
    assert!(
        entry("tiles")["map"].get("mark").is_none(),
        "tiles has no mark"
    );
    for form in [&rows, &entry("tiles"), &record] {
        assert_eq!(form["fields"]["phones"], "phone");
    }
    // the table of the type without uid and prodId (and without the picture, which is the preview), plus describes
    assert_eq!(mapped(&record, "fields"), record_fields());
    let table: BTreeSet<String> = ProfileType::describe()
        .fields
        .into_iter()
        .map(|f| f.name)
        .collect();
    let sent: BTreeSet<String> = record_fields().into_iter().collect();
    assert!(sent.contains(DESCRIBES));
    let left_out: Vec<_> = table.difference(&sent).cloned().collect();
    // the mark of the actor kind is a field of the hosted sheet (written by the natives), not of the old forms
    assert_eq!(
        left_out,
        ["actorKind", "actorKindReason", "media", "prodId", "uid"]
    );
    // the declared type of every field is the type the module describes it with
    for f in ProfileType::describe().fields {
        if let Some(declared) = record["fields"][&f.name].as_str() {
            assert_eq!(declared, word(f.basic), "{}", f.name);
        }
    }
}

/// The command keys (`capability`) of `catalog/commands.json`.
fn commands() -> Vec<String> {
    let v: Value = serde_json::from_str(include_str!("../../../catalog/commands.json")).unwrap();
    v["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["capability"].as_str().unwrap().to_owned())
        .collect()
}

/// The persons are drawn by the SAME form keys as the profiles, under the type `Person`, and carry the real channel `mark`
/// (never as a fact or a field: that would draw the raw key).
#[test]
fn the_person_forms_are_the_current_minors_with_the_real_mark_channel() {
    for (name, key) in [("rows", FORM_ROWS), ("single-record", FORM_RECORD)] {
        let person = catalog()
            .into_iter()
            .find(|f| f["name"] == name && f["type"] == "Person")
            .unwrap_or_else(|| panic!("no entry {name} of type Person"));
        assert_eq!(key_of(&person), key);
        assert_eq!(mapped(&person, "mark"), ["mark"], "{name}");
        check_entry(&person);
    }
    for squatted in ["tiles@1.0.0", "single-record@1.1.0"] {
        assert!(
            catalog()
                .iter()
                .all(|f| !(f["type"] == "Person" && key_of(f) == squatted)),
            "{squatted}"
        );
    }
}
