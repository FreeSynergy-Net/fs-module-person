//! The limits of the module, from its own data.
//!
//! Pattern: Allow List read once at the edge (parse, don't validate), as `readers.rs` – `data/limits.toml` is the shipped default,
//! parsed into the checked [`Limits`]; the object answers "may this text be stored" (Tell, don't ask). Deviation: none. A value in
//! the data above the floor of the code ([`NOTES_HARD_MAX_BYTES`]) refuses the whole file: data may lower the limit, never raise it
//! above what the code holds as safe.

use std::fmt;

/// The shipped default limits.
const SHIPPED: &str = include_str!("../data/limits.toml");

/// What no data can raise the notes limit above: a note is a short text, not a file (the store keeps the card as one object).
pub const NOTES_HARD_MAX_BYTES: usize = 100_000;

/// Why a limits file is not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LimitsProblem(String);

impl fmt::Display for LimitsProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the limits are not read: {}", self.0)
    }
}

impl std::error::Error for LimitsProblem {}

/// The limits of the module.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    notes_bytes: usize,
}

impl Limits {
    /// The limits a TOML text names (`notes-bytes = N`).
    ///
    /// # Errors
    /// The text is no TOML, `notes-bytes` is missing, no whole number, zero, or above [`NOTES_HARD_MAX_BYTES`].
    pub fn from_toml(text: &str) -> Result<Self, LimitsProblem> {
        let bad = |why: &dyn fmt::Display| LimitsProblem(why.to_string());
        let table: toml::Table = text.parse().map_err(|e| bad(&e))?;
        let n = table
            .get("notes-bytes")
            .and_then(toml::Value::as_integer)
            .ok_or_else(|| bad(&"`notes-bytes` is missing or no whole number"))?;
        let n = usize::try_from(n).map_err(|_| bad(&"`notes-bytes` is negative"))?;
        if n == 0 || n > NOTES_HARD_MAX_BYTES {
            return Err(bad(&format!(
                "`notes-bytes` is {n}, it must be 1 to {NOTES_HARD_MAX_BYTES}"
            )));
        }
        Ok(Self { notes_bytes: n })
    }

    /// The limits the module ships.
    ///
    /// # Panics
    /// The shipped file does not read (a test holds that it does).
    #[must_use]
    pub fn shipped() -> Self {
        Self::from_toml(SHIPPED).expect("data/limits.toml reads")
    }

    /// Whether `text` may be the notes of a profile; the refusal says the limit.
    ///
    /// # Errors
    /// The text is longer than the limit (in bytes).
    pub fn check_notes(&self, text: &str) -> Result<(), String> {
        if text.len() > self.notes_bytes {
            return Err(format!(
                "`notes` is {} bytes, the most is {}",
                text.len(),
                self.notes_bytes
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_file_reads_and_is_below_the_floor() {
        let l = Limits::from_toml(SHIPPED).unwrap();
        assert!(l.notes_bytes <= NOTES_HARD_MAX_BYTES);
    }

    #[test]
    fn data_cannot_raise_the_limit_above_the_floor() {
        let over = format!("notes-bytes = {}", NOTES_HARD_MAX_BYTES + 1);
        for text in [
            "",
            "notes-bytes = \"x\"",
            "notes-bytes = 0",
            "notes-bytes = -1",
            over.as_str(),
            "notes-bytes = [",
        ] {
            assert!(Limits::from_toml(text).is_err(), "{text:?}");
        }
        let at = format!("notes-bytes = {NOTES_HARD_MAX_BYTES}");
        assert!(Limits::from_toml(&at).is_ok());
    }

    #[test]
    fn a_text_over_the_limit_is_refused_with_the_limit() {
        let l = Limits::from_toml("notes-bytes = 5").unwrap();
        assert!(l.check_notes("12345").is_ok());
        assert!(
            l.check_notes("123456")
                .unwrap_err()
                .contains("the most is 5")
        );
    }
}
