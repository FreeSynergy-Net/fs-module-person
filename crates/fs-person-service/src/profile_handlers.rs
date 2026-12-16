//! The three profile commands as handler objects.
//!
//! Pattern: Command (handler, `handler.rs`) - each object names its key and runs the one function of `commands.rs`. Deviation: none.

use fs_kernel_interfaces::module::Applied;
use fs_kernel_interfaces::object::{Handler, Keyed, Reply, Stamped};
use fs_person::PersonRepo;

use crate::commands::{
    COMMAND_DELETE, COMMAND_KIND_CHANGE, COMMAND_ME_CHOOSE, COMMAND_PROFILE_CREATE, COMMAND_UPDATE,
};
use crate::handler::Unit;
use crate::kind_change::kind_change;
use crate::me_choose::choose;
use crate::write_commands::{create, delete, update};

/// The handler of `person.profile.create`.
pub(crate) struct ProfileCreate;

impl Keyed for ProfileCreate {
    fn key(&self) -> &str {
        COMMAND_PROFILE_CREATE
    }
}

impl<R: PersonRepo + 'static> Handler<Unit<R>> for ProfileCreate {
    fn run<'a>(&'a self, unit: &'a Unit<R>, sent: &'a Stamped) -> Reply<'a, Applied> {
        let (repo, who) = (unit.repo.clone(), sent.who().clone());
        let what = sent.command().what.clone();
        Box::pin(unit.to_end(async move { create(&*repo, &who, &what).await }))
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
        let (repo, who) = (unit.repo.clone(), sent.who().clone());
        let what = sent.command().what.clone();
        Box::pin(unit.to_end(async move { update(&*repo, &who, &what).await }))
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
        let (repo, who) = (unit.repo.clone(), sent.who().clone());
        let what = sent.command().what.clone();
        Box::pin(unit.to_end(async move { delete(&*repo, &who, &what).await }))
    }
}

/// The handler of `actor.kind.change`.
pub(crate) struct KindChange;

impl Keyed for KindChange {
    fn key(&self) -> &str {
        COMMAND_KIND_CHANGE
    }
}

impl<R: PersonRepo + 'static> Handler<Unit<R>> for KindChange {
    fn run<'a>(&'a self, unit: &'a Unit<R>, sent: &'a Stamped) -> Reply<'a, Applied> {
        let (repo, who) = (unit.repo.clone(), sent.who().clone());
        let what = sent.command().what.clone();
        Box::pin(unit.to_end(async move { kind_change(&*repo, &who, &what).await }))
    }
}

/// The handler of `person.me.choose`.
pub(crate) struct MeChoose;

impl Keyed for MeChoose {
    fn key(&self) -> &str {
        COMMAND_ME_CHOOSE
    }
}

impl<R: PersonRepo + 'static> Handler<Unit<R>> for MeChoose {
    fn run<'a>(&'a self, unit: &'a Unit<R>, sent: &'a Stamped) -> Reply<'a, Applied> {
        let (repo, who) = (unit.repo.clone(), sent.who().clone());
        let what = sent.command().what.clone();
        Box::pin(unit.to_end(async move { choose(&*repo, &who, &what).await }))
    }
}
