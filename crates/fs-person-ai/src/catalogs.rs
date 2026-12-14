//! The three catalogs of an AI actor together, and the data the package ships.
//!
//! Pattern: Registry (read once at the edge) – the shipped files (`data/transports.toml`, `models.toml`, `roles.toml`) are the
//! default; nothing in code names a transport, a model or a role. Deviation: none.

use crate::key::NotAKey;
use crate::{ModelCatalog, RoleCatalog, TransportCatalog};

const TRANSPORTS: &str = include_str!("../data/transports.toml");
const MODELS: &str = include_str!("../data/models.toml");
const ROLES: &str = include_str!("../data/roles.toml");

/// What an AI actor may be given: the registered transports, the models and the roles.
pub struct AiCatalogs {
    /// The transports.
    pub transports: TransportCatalog,
    /// The models.
    pub models: ModelCatalog,
    /// The roles.
    pub roles: RoleCatalog,
}

impl AiCatalogs {
    /// The catalogs the package ships.
    ///
    /// # Errors
    /// A shipped file does not read (a test holds that none fails).
    pub fn shipped() -> Result<Self, NotAKey> {
        Self::from_toml(TRANSPORTS, MODELS, ROLES)
    }

    /// The catalogs of three TOML texts (an installation that lists others).
    ///
    /// # Errors
    /// A text does not read.
    pub fn from_toml(transports: &str, models: &str, roles: &str) -> Result<Self, NotAKey> {
        Ok(Self {
            transports: TransportCatalog::from_toml(transports)?,
            models: ModelCatalog::from_toml(models)?,
            roles: RoleCatalog::from_toml(roles)?,
        })
    }
}
