//! Who may read what the module publishes: the list of the module, from its own data.
//!
//! Pattern: Allow List read once at the edge (parse, don't validate) – `data/readers.toml` is the shipped default, parsed into
//! the checked [`ReaderList`] of fs-rpc; nothing else in the module names a reader. Deviation: none. One bad name refuses the
//! whole file, so a typo never becomes a wider or a silently smaller list.

use std::fmt;

use fs_rpc::ReaderList;

/// The shipped default list.
const SHIPPED: &str = include_str!("../data/readers.toml");

/// Why a list of readers is not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadersProblem(String);

impl fmt::Display for ReadersProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the list of readers is not read: {}", self.0)
    }
}

impl std::error::Error for ReadersProblem {}

/// The list a TOML text names (`readers = ["name", ...]`).
///
/// # Errors
/// The text is no TOML, `readers` is missing or no list of texts, or one name is no provider name.
pub fn readers_from_toml(text: &str) -> Result<ReaderList, ReadersProblem> {
    let bad = |why: &dyn fmt::Display| ReadersProblem(why.to_string());
    let table: toml::Table = text.parse().map_err(|e| bad(&e))?;
    let names = table
        .get("readers")
        .and_then(toml::Value::as_array)
        .ok_or_else(|| bad(&"`readers` is missing or no list"))?;
    let names: Vec<&str> = names
        .iter()
        .map(|n| n.as_str().ok_or_else(|| bad(&"a reader is no text")))
        .collect::<Result<_, _>>()?;
    ReaderList::parse(names).map_err(|e| bad(&format!("{e:?}")))
}

/// The list the module ships: who reads the module at the start, unless a program says otherwise.
///
/// # Errors
/// The shipped file does not read (a test holds that it does).
pub fn shipped_readers() -> Result<ReaderList, ReadersProblem> {
    readers_from_toml(SHIPPED)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_list_names_the_group_module_and_nobody_else() {
        let list = shipped_readers().unwrap();
        assert_eq!(list, ReaderList::parse(["group"]).unwrap());
    }

    #[test]
    fn a_bad_file_is_refused_whole() {
        for text in [
            "",
            "readers = \"group\"",
            "readers = [1]",
            "readers = [\"group\", \"not a name!\"]",
            "readers = [",
        ] {
            assert!(readers_from_toml(text).is_err(), "{text:?}");
        }
        assert!(readers_from_toml("readers = []").unwrap().is_empty());
    }
}
