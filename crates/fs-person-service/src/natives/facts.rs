//! `person.facts` on the host: the one READ command of the module that is a command and not a form.
//!
//! Pattern: Command over the host's unit. Deviation: none. The rules are the ones of `facts_handler.rs` (the old service); here the
//! persons are read through the unit: the anchor is a person, and so is every account a profile (not in the trash) describes. The
//! kind an account says is the kind of the anchor where the account is "me", else the kind every profile that describes it agrees
//! on; a record that states nothing, a disagreement and an unknown account answer open (fail closed). Nothing is written. The door
//! asks the rights of the module BEFORE this runs; a record that is none of the persons, an empty one and a malformed one are all
//! `unknown`, never `no` and never a refusal that tells apart which it was.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::Applied;
use fs_kernel_interfaces::object::{Handler, Keyed, Reply, Stamped};
use fs_kernel_person_directory::PersonFactsAnswer;
use fs_kernel_person_directory::facts_wire::to_text;
use fs_kernel_types::{BasicValue as _, Reference};
use fs_object_host::HostUnit;

use super::agent::agent_of_account;
use super::audience::owner_only;
use super::persons::known;
use crate::commands::{COMMAND_FACTS, FACTS_ARGS, no_args};

/// `person.facts`: what the person with the account `record` answers to "are you an agent, are you supervised".
pub struct Facts;

impl Keyed for Facts {
    fn key(&self) -> &str {
        COMMAND_FACTS
    }
}

impl Handler<HostUnit> for Facts {
    fn run<'a>(&'a self, unit: &'a HostUnit, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            owner_only(unit, sent).await?;
            let what = &sent.command().what;
            no_args(what, &FACTS_ARGS)?;
            let account = what
                .record
                .as_deref()
                .and_then(|r| Reference::parse(r).ok())
                .map(|a| a.canonical());
            let facts = match account {
                Some(account) => about(unit, &account).await?,
                None => PersonFactsAnswer::unknown(),
            };
            let mut done = Applied::default();
            done.text = to_text(&facts);
            Ok(done)
        })
    }
}

async fn about(
    unit: &HostUnit,
    account: &str,
) -> Result<PersonFactsAnswer, fs_kernel_interfaces::module::Refusal> {
    // Whether the account is a person for THIS reader comes from the cards the reader sees; what the account says it is comes from ALL cards
    // (the projection), so the answer cannot depend on who asks.
    let persons = known(unit).await?;
    if !persons.iter().any(|p| p.account == account) {
        return Ok(PersonFactsAnswer::unknown());
    }
    let agent = agent_of_account(unit, account).await?;
    Ok(PersonFactsAnswer::until_seat_rule(agent))
}
