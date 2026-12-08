//! The three profile commands as handler objects.
//!
//! Pattern: Command (handler, `handler.rs`) - each object names its key and runs the one function of `commands.rs`. Deviation: none.

use fs_interfaces::module::Applied;
use fs_interfaces::object::{Handler, Keyed, Reply, Stamped};
use fs_person::PersonRepo;

use crate::commands::{
    COMMAND_DELETE, COMMAND_PROFILE_CREATE, COMMAND_UPDATE, create, delete, update,
};
use crate::handler::Unit;

/// The handler of `person.profile.create`.
pub(crate) struct ProfileCreate;

impl Keyed for ProfileCreate {
    fn key(&self) -> &str {
        COMMAND_PROFILE_CREATE
    }
}

impl<R: PersonRepo + 'static> Handler<Unit<R>> for ProfileCreate {
    fn run<'a>(&'a self, unit: &'a Unit<R>, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(create(&*unit.repo, sent.who(), &sent.command().what))
    }
}

/// The handler of `person.update`.
pub(crate) struct Update;

impl Keyed for Update {
    fn key(&self) -> &str {
        COMMAND_UPDATE
    }
}

impl<R: PersonRepo + 'static> Handler<Unit<R>> for Update {
    fn run<'a>(&'a self, unit: &'a Unit<R>, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(update(&*unit.repo, sent.who(), &sent.command().what))
    }
}

/// The handler of `person.delete`.
pub(crate) struct Delete;

impl Keyed for Delete {
    fn key(&self) -> &str {
        COMMAND_DELETE
    }
}

impl<R: PersonRepo + 'static> Handler<Unit<R>> for Delete {
    fn run<'a>(&'a self, unit: &'a Unit<R>, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(delete(&*unit.repo, sent.who(), &sent.command().what))
    }
}
