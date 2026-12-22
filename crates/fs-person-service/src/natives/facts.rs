//! `person.facts` on the host: the one READ command of the module that is a command and not a form.
//!
//! Pattern: Command over the host's unit. Deviation: none. The rules are the ones of `facts_handler.rs` (the old service); here the
//! persons are read through the unit: the anchor is a person, and so is every account a profile (not in the trash) describes. The
//! kind an account says is the kind of the anchor where the account is "me", else the kind every profile that describes it agrees
//! on; a record that states nothing, a disagreement and an unknown account answer open (fail closed). Nothing is written. The door
//! asks the rights of the module BEFORE this runs; a record that is none of the persons, an empty one and a malformed one are all
//! `unknown`, never `no` and never a refusal that tells apart which it was.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::decision::Answer;
use fs_kernel_interfaces::module::Applied;
use fs_kernel_interfaces::object::{Handler, Keyed, KindName, Reply, Stamped};
use fs_kernel_person_directory::PersonFactsAnswer;
use fs_kernel_person_directory::facts_wire::to_text;
use fs_object_host::{HostUnit, Trashed};
use fs_person::{ActorKind, AiAnswer, KIND_KEY};
use fs_types::{BasicValue as _, CheckedName as _, Reference};

use super::{ANCHOR_OBJECT, DESCRIBES, PROFILE_OBJECT};
use crate::commands::{COMMAND_FACTS, FACTS_ARGS, no_args};
use crate::forms::broken;

/// `person.facts`: what the person with the account `record` answers to "are you an agent, are you supervised".
pub struct Facts;

impl Keyed for Facts {
    fn key(&self) -> &str {
        COMMAND_FACTS
    }
}

fn kind_of(object: &str) -> Result<KindName, fs_kernel_interfaces::module::Refusal> {
    KindName::parse(object).map_err(|_| broken(&format!("{object} is no kind name")))
}

fn stated(fields: &fs_record_words::Fields) -> Option<ActorKind> {
    fields
        .get(KIND_KEY)
        .and_then(|v| v.first())
        .and_then(|k| k.parse().ok())
}

impl Handler<HostUnit> for Facts {
    fn run<'a>(&'a self, unit: &'a HostUnit, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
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
    let me = unit.anchor(&kind_of(ANCHOR_OBJECT)?).await?;
    if let Some(me) = me.filter(|m| m.stored.id == account) {
        return Ok(answer(stated(&me.stored.fields)));
    }
    let describing = unit
        .referencing(
            &kind_of(PROFILE_OBJECT)?,
            DESCRIBES,
            account,
            Trashed::Without,
        )
        .await?;
    let Some((first, rest)) = describing.split_first() else {
        return Ok(PersonFactsAnswer::unknown());
    };
    let first = stated(&first.stored.fields);
    let agree = rest.iter().all(|p| stated(&p.stored.fields) == first);
    Ok(answer(if agree { first } else { None }))
}

fn answer(kind: Option<ActorKind>) -> PersonFactsAnswer {
    PersonFactsAnswer::until_seat_rule(Answer::from(AiAnswer::from(kind)))
}
