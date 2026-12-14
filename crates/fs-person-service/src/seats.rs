//! Who may call a seat-only command of this module: the standing profiles `seat.<provider>`, from its own data.
//!
//! Pattern: Allow List read once at the edge (parse, don't validate) – `data/seats.toml` is the shipped table, parsed into the
//! `SeatProfiles` of fs-rpc and handed to the ports of the door; nothing else in the module names a calling module. It is door
//! data, never a stored profile. Deviation: none. One bad entry refuses the whole file.

use fs_rpc::{BadSeatProfiles, SeatProfiles};

/// The shipped table.
const SHIPPED: &str = include_str!("../data/seats.toml");

/// The seat profiles the module ships.
///
/// # Errors
/// The shipped file does not read (a test holds that it does).
pub fn shipped_seats() -> Result<SeatProfiles, BadSeatProfiles> {
    SeatProfiles::from_toml(SHIPPED)
}

#[cfg(test)]
mod tests {
    use fs_kernel_interfaces::object::ProfileRef;

    use super::*;

    #[test]
    fn the_group_module_may_ask_for_the_facts_and_nobody_else_for_anything() {
        let seats = shipped_seats().unwrap();
        let group = ProfileRef::named("seat.group").unwrap();
        let other = ProfileRef::named("seat.other").unwrap();
        assert!(seats.lists(&group, "person.facts"));
        assert!(seats.lists(&group, "people.names.get"));
        assert!(seats.lists(&group, "people.names.find"));
        assert!(!seats.lists(&other, "people.names.get"));
        assert!(!seats.lists(&group, "people.list"));
        assert!(!seats.lists(&other, "person.facts"));
    }
}
