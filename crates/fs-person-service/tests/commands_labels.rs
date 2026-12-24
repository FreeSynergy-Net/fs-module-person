//! Every parameter of `catalog/commands.json` has a label word in both languages.
//!
//! Pattern: Contract test - the declaration read by `fs_kernel_module::ModuleCatalog::parse`, the words of `texts/`.

use fs_kernel_module::{CommandKind, ModuleCatalog};

const EN: &str = include_str!("../../../texts/en.mf2");
const DE: &str = include_str!("../../../texts/de.mf2");

/// The text of a word id in a `.mf2` file.
fn word<'a>(text: &'a str, id: &str) -> Option<&'a str> {
    text.lines()
        .find_map(|l| l.strip_prefix(id)?.strip_prefix(" = "))
}

#[test]
fn every_parameter_has_a_label_word_in_both_languages() {
    let commands = ModuleCatalog::parse(include_str!("../../../catalog/commands.json"))
        .unwrap()
        .declared_commands(|_| CommandKind::Record);
    for c in commands {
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
