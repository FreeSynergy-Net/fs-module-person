//! The names and arguments of the commands on profiles and the helpers they share (`person.profile.create`, `person.update`,
//! `person.me.choose`, `person.delete`, and the read `person.facts`); the commands themselves are in `write_commands.rs` and `me_choose.rs`.
//!
//! Pattern: Command (one function per command over the port [`PersonRepo`]) + Adapter (the text values of the wire as a checked map,
//! a failure of the store as a `Refusal`). Every value is text; an argument that is not named in `catalog/commands.json` or that comes
//! twice is refused with its reason, before anything is written. The wire name of a command is its capability key. The actor is the
//! connection (`Context::person()`), never an argument; whether the caller may is asked by `Guarded` (`PersonRules`) before `apply`.
//! Deviation: none. A profile is never a person: `person.delete` refuses the anchor ("me") with its reason. `person.update` and
//! `person.delete` work on the chosen record only (`Invocation.record`, as `task.edit`): no argument names it and nothing stands in
//! for a missing one, the call is `bad-arguments`. `person.profile.create` is about the set: no record.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use std::collections::BTreeMap;

use fs_kernel_interfaces::module::{Applied, Context, Invocation, Refusal, Value};
use fs_kernel_types::BasicValue as _;
use fs_objects::{By, ObjectId};
use fs_person::{PersonRepo, Profile};

use crate::forms::{broken, refuse};
use crate::pages::profile_id;

/// `person.profile.create`: a profile (a contact without an account); the answer is its id.
pub const COMMAND_PROFILE_CREATE: &str = "person.profile.create";
/// `person.update`: change the name, e-mail, phone, organization, title or address of the chosen profile.
pub const COMMAND_UPDATE: &str = "person.update";
/// `person.delete`: delete the chosen profile, never "me".
pub const COMMAND_DELETE: &str = "person.delete";

/// `person.me.choose`: an EXISTING profile is the one that describes "me" (the person of this installation). The person's own act.
pub const COMMAND_ME_CHOOSE: &str = "person.me.choose";

/// `actor.kind.change`: mark ANOTHER record (the chosen profile, the actor) as `core.human` or `core.ai`, for a reason; a first mark, or
/// `core.human` -> `core.ai` (the safe side); never on the own record, never `core.ai` -> `core.human`.
pub const COMMAND_KIND_CHANGE: &str = "actor.kind.change";

/// `person.facts`: what the module says about a person (the typed `PersonFactsAnswer`, `supervised` always open); a read for module seats only.
pub const COMMAND_FACTS: &str = "person.facts";

/// The arguments `person.profile.create` takes (the same list is in `catalog/commands.json`, a test holds them equal).
pub const CREATE_ARGS: [&str; 8] = [
    "name",
    "email",
    "phone",
    "organization",
    "title",
    "address",
    "notes",
    "describes",
];
/// The arguments `person.update` takes (the same list is in `catalog/commands.json`).
pub const UPDATE_ARGS: [&str; 7] = [
    "name",
    "email",
    "phone",
    "organization",
    "title",
    "address",
    "notes",
];
/// The arguments `person.me.choose` takes: the profile that is me (a profile id, `urn:uuid:...`).
pub const CHOOSE_ARGS: [&str; 1] = ["id"];
/// The arguments `person.delete` takes: none, the profile is the record. (The revision the caller saw is not an argument but the
/// expected revision of the invocation, see `expect_slot`.)
pub const DELETE_ARGS: [&str; 0] = [];

/// The arguments `actor.kind.change` takes besides the record (the actor): the kind it becomes and why.
pub const KIND_CHANGE_ARGS: [&str; 2] = ["to", "reason"];

/// The arguments `person.facts` takes: none, the person is the record.
pub const FACTS_ARGS: [&str; 0] = [];

/// The old value of `describes`. DEPRECATED, and no longer taken (every value is refused, "me" included, since `person.profile.create`
/// is not human only); the param stays so that an old caller gets the reason; the way to say "this existing profile is me" is
/// `person.me.choose`, and the first profile of "me" is made by `me.create`.
pub const DESCRIBES_ME: &str = "me";

pub(crate) fn bad(why: impl Into<String>) -> Refusal {
    refuse("bad-arguments", 400, why)
}

/// The text values by path; a path that is not in `allowed` or that comes twice is refused with the reason, never dropped.
pub(crate) fn text_args(
    args: &[Value],
    allowed: &[&str],
) -> Result<BTreeMap<String, String>, Refusal> {
    let mut got = BTreeMap::new();
    for a in args {
        if !allowed.contains(&a.path.as_str()) {
            return Err(bad(format!(
                "unknown argument {:?} (allowed: {})",
                a.path,
                allowed.join(", ")
            )));
        }
        if got.insert(a.path.clone(), a.text.clone()).is_some() {
            return Err(bad(format!("argument {:?} given twice", a.path)));
        }
    }
    Ok(got)
}

/// A command that takes no argument and no compare-and-set: anything of the kind is refused, never dropped.
pub(crate) fn no_args(c: &Invocation, allowed: &[&str]) -> Result<(), Refusal> {
    text_args(&c.args, allowed)?;
    no_expect(c)
}

/// Only `person.update` and `person.delete` know a compare-and-set: for every other command an `expect` is refused, never
/// silently dropped.
pub(crate) fn no_expect(c: &Invocation) -> Result<(), Refusal> {
    if c.expected_revision().is_some() {
        return Err(refuse(
            "unsupported",
            501,
            format!(
                "{} takes no `expect` (only person.update and person.delete do)",
                c.command
            ),
        ));
    }
    Ok(())
}

/// `person.profile.create` is about the set: the new profile has no record yet.
pub(crate) fn set_level(c: &Invocation) -> Result<(), Refusal> {
    if c.record.as_deref().is_some_and(|r| !r.is_empty()) {
        return Err(bad(format!(
            "{} is about the set: `record` must be empty",
            c.command
        )));
    }
    no_expect(c)
}

/// The profile `update` and `delete` work on: the record of the context (`Invocation.record`, as `task.edit` takes its card), urn or
/// bare id. Without one the call is refused: a write never picks its own target, least of all "me".
pub(crate) fn chosen(c: &Invocation) -> Result<ObjectId, Refusal> {
    let record = c.record.as_deref().filter(|r| !r.is_empty());
    let record = record.ok_or_else(|| bad("no record: choose the profile first"))?;
    profile_id(record).ok_or_else(|| bad("the record is the id of a profile (urn:uuid:...)"))
}

/// A write needs the store to have its owner: the anchor is born first (`me.create`, never a start).
pub(crate) async fn needs_me<R: PersonRepo + ?Sized>(repo: &R) -> Result<(), Refusal> {
    match repo.me().await.map_err(|e| broken(&e))? {
        Some(_) => Ok(()),
        None => Err(refuse(
            "rejected",
            422,
            "\"me\" is not created yet: create it first (me.create), then profiles",
        )),
    }
}

pub(crate) fn writable<R: PersonRepo + ?Sized>(repo: &R) -> Result<(), Refusal> {
    if repo.is_sample() {
        return Err(refuse(
            "forbidden",
            403,
            "the sample data is read only, nothing is written",
        ));
    }
    Ok(())
}

/// A store that fails is `internal`; a value the card does not take is `rejected` (422), as in planning.
pub(crate) fn store_failed(e: &fs_objects::Error) -> Refusal {
    match e {
        fs_objects::Error::Invalid(m) => refuse("rejected", 422, m.clone()),
        other => broken(other),
    }
}

pub(crate) fn by_of(cx: &Context) -> By {
    By::new(cx.person().id.canonical(), cx.person().clone())
}

pub(crate) fn no_profile(id: ObjectId) -> Refusal {
    refuse("unknown-record", 404, format!("no profile urn:uuid:{id}"))
}

pub(crate) fn made(profile: &Profile, text: &str) -> Applied {
    let mut done = Applied::default();
    done.record = format!("urn:uuid:{}", profile.id);
    text.clone_into(&mut done.text);
    done
}
