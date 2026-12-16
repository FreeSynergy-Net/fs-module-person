//! The three write commands on profiles (and the name and arguments of the read `person.facts`): `person.profile.create`, `person.update`, `person.delete`.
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
use fs_objects::{By, ObjectId};
use fs_person::{NewProfile, PersonRepo, Profile, ProfilePatch, Written};
use fs_types::BasicValue as _;

use crate::expect_slot::{conflict, expected};
use crate::forms::{broken, refuse};
use crate::limits::Limits;
use crate::mine::describing_me;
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

/// The only value of `describes` that is taken: the profile then describes the one person of this installation. DEPRECATED
/// (0.7.3): the param `describes` of `person.profile.create` stays as an alias; the way to say "this existing profile is me" is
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
fn set_level(c: &Invocation) -> Result<(), Refusal> {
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
async fn needs_me<R: PersonRepo + ?Sized>(repo: &R) -> Result<(), Refusal> {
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

/// `person.profile.create`: `name` (required) and optional `email`, `phone`, `organization`, `title`, `address`, `describes` (only `me`).
pub(crate) async fn create<R: PersonRepo + ?Sized>(
    repo: &R,
    cx: &Context,
    c: &Invocation,
) -> Result<Applied, Refusal> {
    let mut got = text_args(&c.args, &CREATE_ARGS)?;
    set_level(c)?;
    let name = got.remove("name").unwrap_or_default();
    if name.trim().is_empty() {
        return Err(bad("`name` is missing or empty"));
    }
    let describes = match got.remove("describes").as_deref() {
        None | Some("") => None,
        Some(DESCRIBES_ME) => {
            let me = repo
                .me()
                .await
                .map_err(|e| broken(&e))?
                .ok_or_else(|| refuse("unknown-record", 404, "\"me\" is not created yet"))?;
            if !describing_me(repo).await?.is_empty() {
                return Err(refuse(
                    "rejected",
                    422,
                    "a profile already describes \"me\": change it (person.update) instead of making a second one",
                ));
            }
            Some(me.urn())
        }
        Some(other) => {
            return Err(bad(format!(
                "`describes` is deprecated and takes only {DESCRIBES_ME:?}, not {other:?}; to say that an existing profile is me, use {COMMAND_ME_CHOOSE}"
            )));
        }
    };
    let notes = notes_of(&mut got)?;
    writable(repo)?;
    needs_me(repo).await?;
    let mut given = |field: &str| got.remove(field).filter(|t| !t.is_empty());
    let new = NewProfile {
        name,
        email: given("email"),
        phone: given("phone"),
        organization: given("organization"),
        title: given("title"),
        address: given("address"),
        notes,
        describes,
    };
    let profile = repo
        .create_profile(&by_of(cx), new)
        .await
        .map_err(|e| store_failed(&e))?;
    Ok(made(&profile, "profile-created"))
}

/// The `notes` argument (if any), within the limit of the module's data (`data/limits.toml`, never above the floor of the code).
fn notes_of(got: &mut BTreeMap<String, String>) -> Result<Option<String>, Refusal> {
    let Some(text) = got.remove("notes") else {
        return Ok(None);
    };
    Limits::shipped().check_notes(&text).map_err(bad)?;
    Ok(Some(text))
}

/// `person.update`: the chosen record and at least one of `name`, `email`, `phone`, `organization`, `title`, `address`, `notes`; an empty one but `name` removes it.
pub(crate) async fn update<R: PersonRepo + ?Sized>(
    repo: &R,
    cx: &Context,
    c: &Invocation,
) -> Result<Applied, Refusal> {
    let mut got = text_args(&c.args, &UPDATE_ARGS)?;
    let id = chosen(c)?;
    writable(repo)?;
    let expected = expected(c)?;
    let patch = ProfilePatch {
        name: got.remove("name"),
        email: got.remove("email"),
        phone: got.remove("phone"),
        organization: got.remove("organization"),
        title: got.remove("title"),
        address: got.remove("address"),
        notes: notes_of(&mut got)?,
    };
    if patch.is_empty() {
        return Err(bad(
            "the change names no field (name, email, phone, organization, title, address, notes)",
        ));
    }
    if patch.name.as_deref().is_some_and(|n| n.trim().is_empty()) {
        return Err(bad("`name` is empty: a profile needs a name"));
    }
    match repo
        .update_profile(&by_of(cx), id, expected, patch)
        .await
        .map_err(|e| store_failed(&e))?
    {
        Written::Done(profile) => Ok(made(&profile, "profile-updated")),
        Written::Stale(stale) => Err(conflict(&stale)),
        _ => Err(no_profile(id)),
    }
}

/// `person.me.choose`: the existing profile `id` is the one that describes "me". The person's own act (`human_only` in the
/// declaration, the door refuses a bot, an AI seat and a run before this runs). Refused 422 `rejected` where ANOTHER profile already
/// describes "me" (a move from one to the other is not offered: card in CHECKLIST.md); the same profile again answers as done and
/// writes nothing. It takes no `expect`: the revision it writes against is the one it reads just now.
pub(crate) async fn choose<R: PersonRepo + ?Sized>(
    repo: &R,
    cx: &Context,
    c: &Invocation,
) -> Result<Applied, Refusal> {
    let mut got = text_args(&c.args, &CHOOSE_ARGS)?;
    set_level(c)?;
    let wanted = got.remove("id").unwrap_or_default();
    if wanted.trim().is_empty() {
        return Err(bad("`id` is missing: the profile that is me"));
    }
    let id = profile_id(wanted.trim())
        .ok_or_else(|| bad("`id` is the id of a profile (urn:uuid:...)"))?;
    writable(repo)?;
    needs_me(repo).await?;
    let me = repo
        .me()
        .await
        .map_err(|e| broken(&e))?
        .ok_or_else(|| refuse("unknown-record", 404, "\"me\" is not created yet"))?;
    let profile = repo
        .get(id)
        .await
        .map_err(|e| broken(&e))?
        .ok_or_else(|| no_profile(id))?;
    let describing = describing_me(repo).await?;
    if describing.contains(&id) {
        return Ok(made(&profile, "me-chosen"));
    }
    if !describing.is_empty() {
        return Err(refuse(
            "rejected",
            422,
            "a profile already describes \"me\": there is one profile of me; moving it to another is not offered yet",
        ));
    }
    match repo
        .describe_profile(&by_of(cx), id, profile.rev, me.urn())
        .await
        .map_err(|e| store_failed(&e))?
    {
        Written::Done(done) => Ok(made(&done, "me-chosen")),
        Written::Stale(stale) => Err(conflict(&stale)),
        _ => Err(no_profile(id)),
    }
}

/// `person.delete`: the chosen record. "Me" is never deleted.
pub(crate) async fn delete<R: PersonRepo + ?Sized>(
    repo: &R,
    cx: &Context,
    c: &Invocation,
) -> Result<Applied, Refusal> {
    text_args(&c.args, &DELETE_ARGS)?;
    let id = chosen(c)?;
    writable(repo)?;
    let expected = expected(c)?;
    if let Some(me) = repo.me().await.map_err(|e| broken(&e))?
        && me.id == id
    {
        return Err(refuse(
            "rejected",
            422,
            "the one person of this installation (me) is never deleted",
        ));
    }
    match repo
        .delete_profile(&by_of(cx), id, expected)
        .await
        .map_err(|e| store_failed(&e))?
    {
        Written::Done(()) => {}
        Written::Stale(stale) => return Err(conflict(&stale)),
        _ => return Err(no_profile(id)),
    }
    let mut done = Applied::default();
    "profile-deleted".clone_into(&mut done.text);
    Ok(done)
}
