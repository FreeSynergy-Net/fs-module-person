//! `people.names.get`: the display name and the agent mark of one person.
//!
//! Pattern: Command (handler, `handler.rs`) – the object names its key and asks the person; the answer is the value object
//! `PersonNamesAnswer` printed once. Deviation: none. The param `ref` is the account id of the person. A person this module does not
//! know, one without a name and a malformed `ref` are refused alike where they are about the person (`unknown-record`), a missing
//! or repeated `ref` is `bad-arguments`. Nothing is written, so nothing runs under `Unit::to_end`.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_kernel_interfaces::module::{Applied, Refusal};
use fs_kernel_interfaces::object::{Handler, Keyed, Reply, Stamped};
use fs_kernel_person_directory::PersonNamesAnswer;
use fs_kernel_types::{BasicValue as _, Reference};
use fs_person::{Person, PersonRepo};

use crate::commands::{bad, no_expect, text_args};
use crate::forms::broken;
use crate::handler::Unit;
use crate::names_read::{COMMAND_NAMES_GET, NAMES_GET_ARGS, agent_of, no_name, row_of};

/// The handler of `people.names.get`.
pub(crate) struct NamesGet;

impl Keyed for NamesGet {
    fn key(&self) -> &str {
        COMMAND_NAMES_GET
    }
}

impl<R: PersonRepo + 'static> Handler<Unit<R>> for NamesGet {
    fn run<'a>(&'a self, unit: &'a Unit<R>, sent: &'a Stamped) -> Reply<'a, Applied> {
        let repo = unit.repo.clone();
        let what = sent.command().what.clone();
        Box::pin(async move {
            let mut got = text_args(&what.args, &NAMES_GET_ARGS)?;
            no_expect(&what)?;
            let asked = got
                .remove("ref")
                .ok_or_else(|| bad("`ref` is missing: the account id of the person"))?;
            let account = Reference::parse(&asked).map_err(|_| no_name())?;
            let known = Person::known(&*repo).await.map_err(|e| broken(&e))?;
            let person = known
                .iter()
                .find(|p| *p.account() == account)
                .ok_or_else(no_name)?;
            let row = row_of(person).ok_or_else(no_name)?;
            let agent = agent_of(&*repo, person).await?;
            let answer = PersonNamesAnswer::new(account, row.name().clone(), agent);
            let mut done = Applied::default();
            done.text = answer.encode();
            Ok::<_, Refusal>(done)
        })
    }
}
