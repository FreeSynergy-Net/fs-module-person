//! The description of a person: what a reference with the target `Person` is told about its records.
//!
//! Pattern: Registry entry (`DescribesType`), like [`crate::ProfileType`]. Deviation: its one field is not stored on the
//! person (the account is only an id): the name is read from a profile that describes it ([`crate::Person::naming`]), so there is
//! never a second copy.

use fs_kernel_types::{BasicType, DescribesType, FieldDescription, TypeDescription};

use crate::describe::PROGRAM;

/// The field that names a person (`kinds[].names` of `commands.toml`).
pub const NAME: &str = "name";

/// The person as a data type: a read-only name.
pub struct PersonType;

impl DescribesType for PersonType {
    fn describe() -> TypeDescription {
        TypeDescription::new("Person", PROGRAM, "ActivityStreams 2 Person", "person").field(
            FieldDescription::new(NAME, BasicType::Name)
                .label("person.name")
                .read_only(),
        )
    }
}
