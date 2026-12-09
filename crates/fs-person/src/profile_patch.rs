//! How a [`ProfilePatch`](crate::ProfilePatch) and the fields of a new profile are put on a card.
//!
//! Pattern: Strategy (one small rule per field of the card, `set_shown`) – a field that repeats on the card (`emails`, `phones`,
//! `organizations`, `titles`, `addresses`) is its SHOWN entry here (`shown.rs`, the same one the forms put first); further
//! entries, and entries without a text, stay as they are. Deviation: none.

use fs_lib_jscontact::Card;
use fs_lib_jscontact::card::{Address, EmailAddress, Map, Organization, Phone, Title};
use fs_objects::Result;

use crate::fields::{address_text, name_text, shown_id};
use crate::profile_write::{checked, name_of};
use crate::shown_text::ShownText;
use crate::{NewProfile, ProfilePatch};

/// The next free id `<prefix><n>` of a map (`t1`, `a1` ...), as the card's own builders choose them.
fn next_id<T>(map: &Map<T>, prefix: &str) -> String {
    (1..=u32::MAX)
        .map(|i| format!("{prefix}{i}"))
        .find(|k| !map.contains_key(k))
        .unwrap_or_else(|| format!("{prefix}0"))
}

/// Adds a job title under the next free id.
fn add_title(card: &mut Card, name: &str) {
    let id = next_id(&card.titles, "t");
    let mut title = Title::default();
    title.type_ = Some("Title".into());
    name.clone_into(&mut title.name);
    card.titles.insert(id, title);
}

/// Adds a postal address, written as one text (`full`), under the next free id.
fn add_address(card: &mut Card, text: &str) {
    let id = next_id(&card.addresses, "a");
    let mut address = Address::default();
    address.type_ = Some("Address".into());
    address.full = Some(text.to_owned());
    card.addresses.insert(id, address);
}

/// Sets the shown entry of `field` to `text`, makes one if none is shown, removes it if `text` is empty.
fn set_shown<T>(
    card: &mut Card,
    field: &str,
    map: fn(&mut Card) -> &mut Map<T>,
    text: &str,
    set: fn(&mut T, &str),
    add: fn(&mut Card, &str),
) {
    let shown = shown_id(card, field);
    let entries = map(card);
    match (shown, text.trim()) {
        (Some(k), "") => {
            entries.remove(&k);
        }
        (Some(k), text) => {
            if let Some(entry) = entries.get_mut(&k) {
                set(entry, text);
            }
        }
        (None, "") => {}
        (None, text) => add(card, text),
    }
}

fn put_email(card: &mut Card, text: &str) {
    set_shown(
        card,
        "emails",
        |c| &mut c.emails,
        text,
        |e: &mut EmailAddress, t| t.clone_into(&mut e.address),
        |c, t| {
            c.add_email(t);
        },
    );
}

fn put_phone(card: &mut Card, text: &str) {
    set_shown(
        card,
        "phones",
        |c| &mut c.phones,
        text,
        |p: &mut Phone, t| t.clone_into(&mut p.number),
        |c, t| {
            c.add_phone(t);
        },
    );
}

/// A title keeps no `organizationId` of an organization that is gone (RFC 9553 `titles`): the title stays, and a later
/// organization under the same id does not inherit it.
fn unlink_titles(card: &mut Card, gone: &str) {
    for title in card.titles.values_mut() {
        if title.organization_id.as_deref() == Some(gone) {
            title.organization_id = None;
        }
    }
}

fn put_organization(card: &mut Card, text: &str) {
    let shown = shown_id(card, "organizations");
    set_shown(
        card,
        "organizations",
        |c| &mut c.organizations,
        text,
        |o: &mut Organization, t| o.name = Some(t.to_owned()),
        |c, t| {
            c.add_organization(t);
        },
    );
    if let Some(gone) = shown.filter(|k| !card.organizations.contains_key(k)) {
        unlink_titles(card, &gone);
    }
}

fn put_title(card: &mut Card, text: &str) {
    set_shown(
        card,
        "titles",
        |c| &mut c.titles,
        text,
        |o: &mut Title, t| t.clone_into(&mut o.name),
        add_title,
    );
}

fn put_address(card: &mut Card, text: &str) {
    // The text that is already shown changes nothing: a dialog may send it back unasked (it holds one of several addresses), and
    // that must not cost the parts of the address.
    let set = |a: &mut Address, t: &str| {
        if !address_text(a).is_some_and(|shown| ShownText::new(&shown).is_sent_back(t)) {
            a.full = Some(t.to_owned());
            a.components.clear();
        }
    };
    set_shown(
        card,
        "addresses",
        |c| &mut c.addresses,
        text,
        set,
        add_address,
    );
}

/// Sets the name as one text. The name the forms show (`name_text`), sent back, changes nothing: it keeps its parts.
fn put_name(card: &mut Card, text: &str) {
    if name_text(card).is_some_and(|shown| ShownText::new(&shown).is_sent_back(text)) {
        return;
    }
    let name = card.name.get_or_insert_with(Default::default);
    name.full = Some(text.to_owned());
    name.components.clear();
}

/// Puts every given text with the rule of its field; the ONE list of the fields that are the shown entry of a map.
fn put_firsts(card: &mut Card, fields: [&Option<String>; 5]) {
    let puts = [
        put_email,
        put_phone,
        put_organization,
        put_title,
        put_address,
    ];
    for (text, put) in fields.into_iter().zip(puts) {
        if let Some(text) = text {
            put(card, text);
        }
    }
}

/// The new profile's optional fields, put on a fresh card (an empty text is no field: there is no entry to remove).
pub(crate) fn fill_new(card: &mut Card, new: &NewProfile) {
    put_firsts(
        card,
        [
            &new.email,
            &new.phone,
            &new.organization,
            &new.title,
            &new.address,
        ],
    );
}

/// Puts the patch on the card: the fields that are `Some` are set, the others stay.
pub(crate) fn apply(card: &mut Card, patch: &ProfilePatch, now: &str) -> Result<()> {
    if let Some(name) = &patch.name {
        put_name(card, name_of(name)?);
    }
    put_firsts(
        card,
        [
            &patch.email,
            &patch.phone,
            &patch.organization,
            &patch.title,
            &patch.address,
        ],
    );
    card.updated = Some(now.to_owned());
    checked(card)
}
