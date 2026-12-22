//! The holder of an AI actor: the person who answers for it.
//!
//! Pattern: Value Object (parse, don't validate) – [`HolderRef`] wraps the `PersonRef` of a person, made once at the edge from the
//! reference text. Whether that person IS a human is a fact of the person module (its kind) and is asked by the command that
//! creates the actor, not here: this object only says "this is a reference to a person". Deviation: none.

use fs_kernel_types::{BasicValue as _, PersonArt, PersonRef, Reference};

/// The reference to the person that holds an AI actor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HolderRef(PersonRef);

impl HolderRef {
    /// The holder a reference text (`urn:uuid:...`) names.
    ///
    /// # Errors
    /// The text is no reference.
    pub fn parse(text: &str) -> Result<Self, String> {
        let id =
            Reference::parse(text).map_err(|_| format!("{text:?} is no reference to a person"))?;
        Ok(Self(PersonRef {
            id,
            art: PersonArt::Person,
            abzug: None,
        }))
    }

    /// The holder that is `person`.
    #[must_use]
    pub fn of(person: PersonRef) -> Self {
        Self(person)
    }

    /// The account the holder is (what the person module is asked about).
    #[must_use]
    pub fn account(&self) -> &Reference {
        &self.0.id
    }

    /// The person reference.
    #[must_use]
    pub fn person(&self) -> &PersonRef {
        &self.0
    }

    /// The reference text, as stored.
    #[must_use]
    pub fn text(&self) -> String {
        self.0.id.canonical()
    }
}
