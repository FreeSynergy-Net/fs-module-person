//! How a [`ProfilePatch`](crate::ProfilePatch) and the fields of a new profile are put on a card.
//!
//! Pattern: Strategy (one small rule per field of the card, `set_first`) – a field that repeats on the card (`emails`, `phones`,
//! `organizations`, `titles`, `addresses`) is the FIRST entry of its map here; further entries stay as they are. Deviation: none.

use fs_lib_jscontact::Card;
use fs_lib_jscontact::card::{Address, EmailAddress, Map, Organization, Phone, Title};
use fs_objects::Result;

use crate::ProfilePatch;
use crate::profile_write::{checked, name_of};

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
    card.titles.insert(
        id,
        Title {
            type_: Some("Title".into()),
            name: name.to_owned(),
            ..Title::default()
        },
    );
}

/// Adds a postal address, written as one text (`full`), under the next free id.
fn add_address(card: &mut Card, text: &str) {
    let id = next_id(&card.addresses, "a");
    card.addresses.insert(
        id,
        Address {
            type_: Some("Address".into()),
            full: Some(text.to_owned()),
            ..Address::default()
        },
    );
}

/// Sets the first entry of a map to `text`, makes it if there is none, removes it if `text` is empty.
fn set_first<T>(
    card: &mut Card,
    map: fn(&mut Card) -> &mut Map<T>,
    text: &str,
    set: fn(&mut T, &str),
    add: fn(&mut Card, &str),
) {
    let entries = map(card);
    match (entries.keys().next().cloned(), text.trim()) {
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

/// The text without blanks, or nothing for an empty one.
fn given(t: Option<&str>) -> Option<&str> {
    t.map(str::trim).filter(|t| !t.is_empty())
}

/// The new profile's optional fields, put on a fresh card (an empty text is no field).
pub(crate) fn fill_new(
    card: &mut Card,
    email: Option<&str>,
    phone: Option<&str>,
    extra: [Option<&str>; 3],
) {
    if let Some(t) = given(email) {
        card.add_email(t);
    }
    if let Some(t) = given(phone) {
        card.add_phone(t);
    }
    let [organization, title, address] = extra;
    if let Some(t) = given(organization) {
        card.add_organization(t);
    }
    if let Some(t) = given(title) {
        add_title(card, t);
    }
    if let Some(t) = given(address) {
        add_address(card, t);
    }
}

/// Puts the patch on the card: the fields that are `Some` are set, the others stay.
pub(crate) fn apply(card: &mut Card, patch: &ProfilePatch, now: &str) -> Result<()> {
    if let Some(name) = &patch.name {
        let name = name_of(name)?;
        let n = card.name.get_or_insert_with(Default::default);
        n.full = Some(name.to_owned());
        n.components.clear();
    }
    if let Some(t) = &patch.email {
        set_first(
            card,
            |c| &mut c.emails,
            t,
            |e: &mut EmailAddress, t| t.clone_into(&mut e.address),
            |c, t| {
                c.add_email(t);
            },
        );
    }
    if let Some(t) = &patch.phone {
        set_first(
            card,
            |c| &mut c.phones,
            t,
            |p: &mut Phone, t| t.clone_into(&mut p.number),
            |c, t| {
                c.add_phone(t);
            },
        );
    }
    if let Some(t) = &patch.organization {
        set_first(
            card,
            |c| &mut c.organizations,
            t,
            |o: &mut Organization, t| o.name = Some(t.to_owned()),
            |c, t| {
                c.add_organization(t);
            },
        );
    }
    if let Some(t) = &patch.title {
        set_first(
            card,
            |c| &mut c.titles,
            t,
            |o: &mut Title, t| t.clone_into(&mut o.name),
            add_title,
        );
    }
    if let Some(t) = &patch.address {
        set_first(
            card,
            |c| &mut c.addresses,
            t,
            |a: &mut Address, t| {
                a.full = Some(t.to_owned());
                a.components.clear();
            },
            add_address,
        );
    }
    card.updated = Some(now.to_owned());
    checked(card)
}
