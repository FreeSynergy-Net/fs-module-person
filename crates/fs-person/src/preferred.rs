//! The ONE value a list column shows: the shown one of a field (`shown.rs`).
//!
//! Pattern: Facade – the five columns of the list over `values_of`, which reads every field with the shown entry first. Nothing
//! is joined: a column shows one value, the whole set is the single record's.

use fs_lib_jscontact::card::Card;

use crate::values_of;

/// The columns of the list, in the order the form `rows` names them.
pub const COLUMNS: [&str; 5] = ["organizations", "titles", "emails", "phones", "nicknames"];

/// The one value of `field` a column shows, or `None` if the card has none (or `field` is no column).
#[must_use]
pub fn preferred(card: &Card, field: &str) -> Option<String> {
    if !COLUMNS.contains(&field) {
        return None;
    }
    values_of(card, field)?.into_iter().next()
}
