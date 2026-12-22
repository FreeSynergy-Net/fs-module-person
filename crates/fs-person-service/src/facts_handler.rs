//! `person.facts`: the one READ command of the module that is a command and not a form.
//!
//! Pattern: Command (handler, `handler.rs`) – the object names its key and asks the person; the answer is the typed
//! `PersonFactsAnswer` (`supervised` always `Open`), encoded once. Deviation: none. The door asks the rights of the module BEFORE this runs (`PersonRules`: the
//! owner, a person, a living connection), so a caller without the right never gets an answer. The record is the id of a person
//! (its account, as in `people.get`); a record that is none of its persons, an empty one and a malformed one are `unknown`,
//! never `no` and never a refusal that tells apart which it was. Nothing is written, so nothing runs under `Unit::to_end`.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_kernel_interfaces::module::{Applied, Refusal};
use fs_kernel_interfaces::object::{Handler, Keyed, Reply, Stamped};
use fs_kernel_person_directory::PersonFactsAnswer;
use fs_kernel_types::{BasicValue as _, Reference};
use fs_person::{PersonRepo, facts_about};

use crate::commands::{COMMAND_FACTS, FACTS_ARGS, no_args};
use crate::forms::broken;
use crate::handler::Unit;
use fs_kernel_person_directory::facts_wire::to_text;

/// The handler of `person.facts`.
pub(crate) struct Facts;

impl Keyed for Facts {
    fn key(&self) -> &str {
        COMMAND_FACTS
    }
}

impl<R: PersonRepo + 'static> Handler<Unit<R>> for Facts {
    fn run<'a>(&'a self, unit: &'a Unit<R>, sent: &'a Stamped) -> Reply<'a, Applied> {
        let repo = unit.repo.clone();
        let what = sent.command().what.clone();
        Box::pin(async move {
            no_args(&what, &FACTS_ARGS)?;
            let facts = match what
                .record
                .as_deref()
                .and_then(|r| Reference::parse(r).ok())
            {
                Some(account) => facts_about(&*repo, &account)
                    .await
                    .map_err(|e| broken(&e))?,
                None => PersonFactsAnswer::unknown(),
            };
            let mut done = Applied::default();
            done.text = to_text(&facts);
            Ok::<_, Refusal>(done)
        })
    }
}
