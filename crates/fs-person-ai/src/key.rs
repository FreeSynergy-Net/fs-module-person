//! A checked name out of a catalog: the one shape of transport names, model keys and role names.
//!
//! Pattern: Value Object + Registry (parse, don't validate) – [`Key<T>`] exists only through [`Catalog::parse`] (the text is in the
//! catalog the data names) or [`Key::stored`] (a text of the store: form checked, a catalog that changed since does not make a
//! stored record unreadable). The kind `T` ([`KeyKind`]) says what the key is and what its form is; a new sort of key is a new
//! kind, no new code of the checks. Deviation: none. The catalog is DATA (TOML, `[[entry]] key = "..."`), never an enum.

use std::collections::BTreeSet;
use std::fmt;
use std::marker::PhantomData;

/// The longest key; a floor against absurd values (the wire and the store), not a policy.
const KEY_MAX: usize = 96;

/// What a sort of key is: its name for messages and the form of its text.
pub trait KeyKind {
    /// What the key is called in a message ("transport", "model", "role").
    const WHAT: &'static str;

    /// Whether `text` has the form of this sort of key (the catalog decides what is allowed, this only the form).
    fn well_formed(text: &str) -> bool;
}

/// One checked key of the sort `T`.
pub struct Key<T>(String, PhantomData<fn() -> T>);

impl<T> Key<T> {
    /// The text, as stored and as sent.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<T: KeyKind> Key<T> {
    /// The key a store holds: the form is checked, the catalog is not asked (it may have changed since the key was written).
    ///
    /// # Errors
    /// The text has not the form of this sort of key.
    pub fn stored(text: &str) -> Result<Self, NotAKey> {
        if text.len() <= KEY_MAX && T::well_formed(text) {
            Ok(Self(text.to_owned(), PhantomData))
        } else {
            Err(NotAKey::malformed(T::WHAT, text))
        }
    }
}

impl<T> Clone for Key<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone(), PhantomData)
    }
}

impl<T> PartialEq for Key<T> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<T> Eq for Key<T> {}

impl<T> fmt::Debug for Key<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Key({:?})", self.0)
    }
}

impl<T> fmt::Display for Key<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A text that is no key of its sort, or not in the catalog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotAKey(String);

impl NotAKey {
    fn malformed(what: &str, text: &str) -> Self {
        Self(format!("{text:?} is no {what} name"))
    }

    pub(crate) fn seed(why: &str) -> Self {
        Self(format!("the seed is not read: {why}"))
    }

    fn unknown(what: &str, text: &str) -> Self {
        Self(format!("{text:?} is no {what} of the catalog"))
    }
}

impl fmt::Display for NotAKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for NotAKey {}

/// The keys a catalog file allows for the sort `T`.
pub struct Catalog<T> {
    keys: BTreeSet<String>,
    _kind: PhantomData<fn() -> T>,
}

impl<T: KeyKind> Catalog<T> {
    /// The catalog of a TOML text (`[[entry]]` tables with a `key`). One bad entry refuses the whole file, so a typo never makes
    /// a silently smaller or wider list.
    ///
    /// # Errors
    /// The text is no TOML, has no entry, or an entry has no key of the right form.
    pub fn from_toml(text: &str) -> Result<Self, NotAKey> {
        let bad =
            |why: &dyn fmt::Display| NotAKey(format!("the {} catalog is not read: {why}", T::WHAT));
        let table: toml::Table = text.parse().map_err(|e| bad(&e))?;
        let entries = table
            .get("entry")
            .and_then(toml::Value::as_array)
            .ok_or_else(|| bad(&"no `[[entry]]`"))?;
        let mut keys = BTreeSet::new();
        for entry in entries {
            let key = entry
                .get("key")
                .and_then(toml::Value::as_str)
                .ok_or_else(|| bad(&"an entry has no `key`"))?;
            Key::<T>::stored(key).map_err(|e| bad(&e))?;
            keys.insert(key.to_owned());
        }
        Ok(Self {
            keys,
            _kind: PhantomData,
        })
    }

    /// The key `text` names, if the catalog has it.
    ///
    /// # Errors
    /// The text is no key of the sort or the catalog does not list it.
    pub fn parse(&self, text: &str) -> Result<Key<T>, NotAKey> {
        let key = Key::<T>::stored(text)?;
        if self.keys.contains(text) {
            Ok(key)
        } else {
            Err(NotAKey::unknown(T::WHAT, text))
        }
    }

    /// The keys the catalog lists, in order: what a field offers as its options.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.keys.iter().map(String::as_str)
    }

    /// How many keys the catalog lists.
    #[must_use]
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    /// Whether the catalog lists nothing (then nothing can be named).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }
}

/// Plain names: lower case letters, digits, `.`, `-`, `_`.
pub(crate) fn plain(text: &str) -> bool {
    !text.is_empty()
        && text.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'_')
        })
}
