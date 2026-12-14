//! The seed of our own AI instances: rows of the import file, each sent through the command `person.ai.create`.
//!
//! Pattern: Published Language (import format TOML, read once at the edge) – the rows stay the texts of the file (they are the
//! arguments of the command, which parses and checks them; there is no back door). Deviation: none.

use crate::key::NotAKey;

const SHIPPED: &str = include_str!("../data/seed.toml");

/// One row of the seed: the arguments of `person.ai.create`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeedRow {
    /// The name of the actor.
    pub name: String,
    /// The holder: `me` or a reference.
    pub holder: String,
    /// The transport name.
    pub transport: String,
    /// The model key.
    pub model: String,
    /// The role name.
    pub role: String,
}

/// The rows of a seed text.
///
/// # Errors
/// The text is no TOML, has no `[[ai]]` row, or a row lacks one of its five texts.
pub fn seed_from_toml(text: &str) -> Result<Vec<SeedRow>, NotAKey> {
    let bad = |why: &str| NotAKey::seed(why);
    let table: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| bad(&e.to_string()))?;
    let rows = table
        .get("ai")
        .and_then(toml::Value::as_array)
        .ok_or_else(|| bad("no `[[ai]]` row"))?;
    rows.iter()
        .map(|row| {
            let field = |key: &str| {
                row.get(key)
                    .and_then(toml::Value::as_str)
                    .map(str::to_owned)
                    .ok_or_else(|| bad(&format!("a row has no `{key}`")))
            };
            Ok(SeedRow {
                name: field("name")?,
                holder: field("holder")?,
                transport: field("transport")?,
                model: field("model")?,
                role: field("role")?,
            })
        })
        .collect()
}

/// The seed the package ships: our own instances.
///
/// # Errors
/// The shipped file does not read (a test holds that it does).
pub fn shipped_seed() -> Result<Vec<SeedRow>, NotAKey> {
    seed_from_toml(SHIPPED)
}
