//! The words of the module: `texts/en.mf2` and `texts/de.mf2` pair up, and cover exactly the labels of the type catalog and the words of `catalog/commands.json`.
//!
//! Pattern: Coverage test – the labels come from `ProfileType::describe()` (the one source), the words are the sources of
//! `pack-texts`; a missing word or a word without a label is red.

use std::collections::BTreeSet;

use fs_components_mf2::{Source, check_pairs};
use fs_kernel_types::DescribesType as _;
use fs_person::ProfileType;

const EN: &str = include_str!("../../../texts/en.mf2");
const DE: &str = include_str!("../../../texts/de.mf2");

fn ids(text: &str) -> BTreeSet<String> {
    text.lines()
        .filter(|l| !l.starts_with(['#', ' ', '\t']) && !l.trim().is_empty())
        .filter_map(|l| l.split_once(" = ").map(|(id, _)| id.to_owned()))
        .collect()
}

/// The words `catalog/commands.json` names: the title and the question of a command, the group, the hint and the label of a parameter.
fn command_words() -> BTreeSet<String> {
    let v: serde_json::Value =
        serde_json::from_str(include_str!("../../../catalog/commands.json")).unwrap();
    let mut out = BTreeSet::new();
    for c in v["commands"].as_array().unwrap() {
        out.extend(c["label"].as_str().map(str::to_owned));
        out.extend(c["question"].as_str().map(str::to_owned));
        for p in c["params"].as_array().into_iter().flatten() {
            for key in ["group", "hint", "label"] {
                out.extend(p[key].as_str().map(str::to_owned));
            }
        }
    }
    for k in v["kinds"].as_array().unwrap() {
        out.extend(k["label"].as_str().map(str::to_owned));
        for a in k["absent"].as_array().into_iter().flatten() {
            out.extend(a["reason"].as_str().map(str::to_owned));
        }
    }
    out
}

/// The words of the module form `ai-settings` (`person.ai.settings.<title or field>`): the title and one word per field of the form
/// in `catalog/forms.json`, so a field added to the form without a word is red.
fn form_words() -> BTreeSet<String> {
    let forms: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../../../catalog/forms.json")).unwrap();
    let form = forms.iter().find(|f| f["name"] == "ai-settings").unwrap();
    let mut out = BTreeSet::from(["person.ai.settings.title".to_owned()]);
    out.extend(
        form["fields"]
            .as_object()
            .unwrap()
            .keys()
            .map(|field| format!("person.ai.settings.{field}")),
    );
    out
}

fn labels() -> BTreeSet<String> {
    let d = ProfileType::describe();
    let mut out = BTreeSet::from([d.label.clone()]);
    out.extend(command_words());
    out.extend(form_words());
    for f in d.fields {
        out.extend(f.choices.iter().map(|c| format!("{}.{c}", f.label)));
        out.insert(f.label);
    }
    out
}

#[test]
fn the_two_languages_pair_up() {
    let sources = [
        Source {
            language: "en",
            text: EN,
        },
        Source {
            language: "de",
            text: DE,
        },
    ];
    assert_eq!(check_pairs(&sources), Vec::<String>::new());
}

#[test]
fn every_label_has_a_word_in_both_languages_and_no_word_is_left_over() {
    let labels = labels();
    for (language, text) in [("en", EN), ("de", DE)] {
        let words = ids(text);
        let missing: Vec<_> = labels.difference(&words).collect();
        // the help texts are named by `commands.toml` (not type labels): `person.help.*`, and the words of the answers of `me.create`: `person.answer.*`
        let left_over: Vec<_> = words
            .difference(&labels)
            .filter(|w| !w.starts_with("person.help.") && !w.starts_with("person.answer."))
            .collect();
        assert!(missing.is_empty(), "{language}: no word for {missing:?}");
        assert!(
            left_over.is_empty(),
            "{language}: word without a label {left_over:?}"
        );
    }
}
