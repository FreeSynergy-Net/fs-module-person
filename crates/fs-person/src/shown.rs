//! Which entry of a field is the shown one: THE rule of the module.
//!
//! Pattern: Strategy ([`Ranked`], one per kind of entry) – the entries of a field are read in ONE order: the lowest `pref`
//! first (RFC 9553 `pref`: 1 is the most preferred), entries without one after them, equals by id; an entry without any
//! text is not read at all. The first of that order is the shown entry: the list column, the first value the record serves (what
//! an edit dialog puts into its one input) and the entry a change writes or removes. Deviation: none.

use fs_lib_jscontact::card::{
    Address, Anniversary, Calendar, CryptoKey, Directory, EmailAddress, LanguagePref, Link, Map,
    Media, Nickname, Note, OnlineService, Organization, PersonalInfo, Phone, Pronouns,
    SchedulingAddress, Title,
};

use crate::fields::Read;

/// Strategy: how preferred an entry of a card is. The default is a kind that has no `pref`.
pub(crate) trait Ranked {
    /// The `pref` of the entry.
    fn pref(&self) -> Option<u32> {
        None
    }
}

macro_rules! with_pref {
    ($($kind:ty),+) => {$(
        impl Ranked for $kind {
            fn pref(&self) -> Option<u32> {
                self.pref
            }
        }
    )+};
}

with_pref!(
    Address,
    Calendar,
    CryptoKey,
    Directory,
    EmailAddress,
    LanguagePref,
    Link,
    Media,
    Nickname,
    OnlineService,
    Phone,
    Pronouns,
    SchedulingAddress
);

impl Ranked for Anniversary {}
impl Ranked for Note {}
impl Ranked for Organization {}
impl Ranked for PersonalInfo {}
impl Ranked for Title {}

/// The (id, text) of every entry that has a text (`pick`), the shown one first.
pub(crate) fn in_order<T: Ranked>(
    items: &Map<T>,
    pick: impl Fn(&T) -> Option<String>,
) -> Vec<Read> {
    let mut read: Vec<(u32, Read)> = items
        .iter()
        .filter_map(|(id, o)| {
            let text = pick(o).filter(|t| !t.trim().is_empty())?;
            Some((o.pref().unwrap_or(u32::MAX), (id.clone(), text)))
        })
        .collect();
    // stable: equals stay in the order of the ids
    read.sort_by_key(|(pref, _)| *pref);
    read.into_iter().map(|(_, r)| r).collect()
}
