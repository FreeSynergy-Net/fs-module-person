//! A delete without a revert asks, with the name of the record, in both languages (`catalog/commands.json` and the words of `texts/`).
//!
//! Pattern: Contract test – the declaration is read by `fs_kernel_module::ModuleCatalog::parse`; the words of `texts/` are what it must agree with.

use fs_kernel_module::{Access, CommandKind, ModuleCatalog};

const EN: &str = include_str!("../../../texts/en.mf2");
const DE: &str = include_str!("../../../texts/de.mf2");

/// The text of a word id in a `.mf2` file.
fn word<'a>(text: &'a str, id: &str) -> Option<&'a str> {
    text.lines()
        .find_map(|l| l.strip_prefix(id)?.strip_prefix(" = "))
}

#[test]
fn a_delete_without_revert_asks_with_the_name_in_both_languages() {
    for c in ModuleCatalog::parse(include_str!("../../../catalog/commands.json"))
        .unwrap()
        .declared_commands(|_| CommandKind::Record)
    {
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
