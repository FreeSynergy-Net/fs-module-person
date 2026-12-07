//! An edit never takes a sensitive marking away (ADR 0029).
//!
//! Pattern: Memento – what the card was marked with before an edit is compared with what it holds after it; what the edit
//! removed is put back at card level. `markings` is a Visitor (recursive walk), because a marking is allowed on any object of
//! the card. Taken from `fs-people-core` `card/{marks,vendor}.rs`. Deviation from there: an unclear marking that is lost is
//! always put back, because no write of this module can name categories and so nothing here can clarify one.

use fs_lib_jscontact::Card;
use fs_lib_jscontact::card::{SENSITIVE_KEY, UNCLEAR_SENSITIVE};
use fs_objects::Envelope;
use serde_json::Value;

/// Puts back on `card` whatever `old` was marked with and `card` no longer is.
pub(crate) fn keep_marks(card: &mut Card, old: &Card) {
    let (now, before) = (markings(card), markings(old));
    let named = categories(&now);
    let gone: Vec<Value> = categories(&before)
        .into_iter()
        .filter(|c| !named.contains(c))
        .map(Value::String)
        .collect();
    let mut left: Vec<&Value> = now.iter().filter(|m| !is_clear(m)).collect();
    let mut gone_unclear = Vec::new();
    for marking in before.iter().filter(|m| !is_clear(m)) {
        match left.iter().position(|other| *other == marking) {
            Some(found) => {
                left.remove(found);
            }
            None => gone_unclear.push(marking.clone()),
        }
    }
    let level = card.extra.get(SENSITIVE_KEY).cloned();
    let value = match (level, gone.is_empty(), gone_unclear.as_slice()) {
        (_, true, []) => return,
        // Alone, it stays exactly what it was.
        (None, true, [one]) => one.clone(),
        (level, ..) => {
            let mut items = match level {
                Some(Value::Array(items)) => items,
                Some(other) => vec![other],
                None => Vec::new(),
            };
            items.extend(gone);
            // Not a list of names any more, so it still reads as unclear.
            items.extend(gone_unclear);
            Value::Array(items)
        }
    };
    card.extra.insert(SENSITIVE_KEY.to_owned(), value);
}

/// Adds to the envelope what the card is marked with; it only ever adds. A card marked without a category that can be read
/// still marks the envelope, so the store and every reader treat it as sensitive.
pub(crate) fn mark_envelope(envelope: &mut Envelope, card: &Card) {
    let found = markings(card);
    for category in categories(&found) {
        if !envelope.sensitive.contains(&category) {
            envelope.sensitive.push(category);
        }
    }
    if envelope.sensitive.is_empty() && !found.is_empty() {
        envelope.sensitive.push(UNCLEAR_SENSITIVE.to_owned());
    }
}

/// The value of every marking anywhere on the card.
fn markings(card: &Card) -> Vec<Value> {
    let mut out = Vec::new();
    visit(&card.to_value(), &mut out);
    out
}

fn visit(value: &Value, out: &mut Vec<Value>) {
    match value {
        Value::Object(members) => {
            for (key, member) in members {
                if key == SENSITIVE_KEY {
                    out.push(member.clone());
                } else {
                    visit(member, out);
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|item| visit(item, out)),
        _ => {}
    }
}

/// The category names of the markings, sorted, unique.
fn categories(markings: &[Value]) -> Vec<String> {
    let mut out: Vec<String> = markings
        .iter()
        .flat_map(|m| match m {
            Value::Array(list) => list.as_slice(),
            one => std::slice::from_ref(one),
        })
        .filter_map(Value::as_str)
        .filter(|text| !text.trim().is_empty())
        .map(str::to_owned)
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Whether a marking is a category name or a non-empty list of them.
fn is_clear(marking: &Value) -> bool {
    let named = |v: &Value| v.as_str().is_some_and(|t| !t.trim().is_empty());
    match marking {
        Value::Array(list) => !list.is_empty() && list.iter().all(named),
        other => named(other),
    }
}
