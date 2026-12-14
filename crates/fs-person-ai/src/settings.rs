//! The AI settings of one AI actor: its holder, its transport, its model and its role.
//!
//! Pattern: Value Object + Published Language (AS2 vendor properties) – [`AiSettings`] is built only from checked objects
//! ([`HolderRef`], [`TransportName`], [`ModelKey`], [`RoleName`]), and written as properties of one AS2 object of the type
//! [`TYPE`] that `describes` the actor (the record of the person module): it extends that record, it is no copy of it and it
//! changes nothing of the human fact model. NO key and NO secret is a field of it (the account holds a vault reference later;
//! nothing here can carry one). Deviation: none.

use serde_json::{Value, json};

use crate::{HolderRef, ModelKey, RoleName, TransportName};

/// The AS2 type of a stored AI settings object.
pub const TYPE: &str = "AiSettings";
/// The vendor property that holds the holder (a reference).
pub const HOLDER_KEY: &str = "freesynergy.net:aiHolder";
/// The vendor property that holds the transport name.
pub const TRANSPORT_KEY: &str = "freesynergy.net:aiTransport";
/// The vendor property that holds the model key.
pub const MODEL_KEY: &str = "freesynergy.net:aiModel";
/// The vendor property that holds the role name.
pub const ROLE_KEY: &str = "freesynergy.net:aiRole";

/// The AI section of an AI actor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiSettings {
    /// The person who answers for the actor.
    pub holder: HolderRef,
    /// How the actor talks to its model.
    pub transport: TransportName,
    /// Which model it uses.
    pub model: ModelKey,
    /// What it is for.
    pub role: RoleName,
}

impl AiSettings {
    /// The same settings with another transport.
    #[must_use]
    pub fn with_transport(mut self, transport: TransportName) -> Self {
        self.transport = transport;
        self
    }

    /// The same settings with another model.
    #[must_use]
    pub fn with_model(mut self, model: ModelKey) -> Self {
        self.model = model;
        self
    }

    /// The same settings with another role.
    #[must_use]
    pub fn with_role(mut self, role: RoleName) -> Self {
        self.role = role;
        self
    }

    /// The AS2 form of an object `id` (urn) of the type [`TYPE`].
    #[must_use]
    pub fn as2(&self, id: &str) -> Value {
        json!({
            "type": TYPE,
            "id": id,
            HOLDER_KEY: self.holder.text(),
            TRANSPORT_KEY: self.transport.as_str(),
            MODEL_KEY: self.model.as_str(),
            ROLE_KEY: self.role.as_str(),
        })
    }

    /// The settings a stored AS2 form holds; `None` for a form that is none (a damaged record answers nothing, fail closed).
    #[must_use]
    pub fn from_as2(form: &Value) -> Option<Self> {
        let text = |key: &str| form.get(key)?.as_str();
        Some(Self {
            holder: HolderRef::parse(text(HOLDER_KEY)?).ok()?,
            transport: TransportName::stored(text(TRANSPORT_KEY)?).ok()?,
            model: ModelKey::stored(text(MODEL_KEY)?).ok()?,
            role: RoleName::stored(text(ROLE_KEY)?).ok()?,
        })
    }
}
