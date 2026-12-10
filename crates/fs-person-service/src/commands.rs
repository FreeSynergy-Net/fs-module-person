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

use fs_interfaces::module::{Applied, Context, Invocation, Refusal, Value};
use fs_kernel_service_kit::change::{Seen, clash};
use fs_objects::{By, ObjectId};
use fs_person::{NewProfile, PersonRepo, Profile, ProfilePatch, RevisionWire as _, Stale, Written};
use fs_types::BasicValue as _;
use fs_types::Revision;

use crate::forms::{broken, refuse};
use crate::mine::describing_me;
use crate::pages::profile_id;

/// `person.profile.create`: a profile (a contact without an account); the answer is its id.
pub const COMMAND_PROFILE_CREATE: &str = "person.profile.create";
/// `person.update`: change the name, e-mail, phone, organization, title or address of the chosen profile.
pub const COMMAND_UPDATE: &str = "person.update";
/// `person.delete`: delete the chosen profile, never "me".
pub const COMMAND_DELETE: &str = "person.delete";

/// `person.facts`: what the module says about a person (`agent=<yes|no|unknown> supervised=<yes|no|unknown>`); a read.
pub const COMMAND_FACTS: &str = "person.facts";

/// The arguments `person.profile.create` takes (the same list is in `catalog/commands.json`, a test holds them equal).
pub const CREATE_ARGS: [&str; 7] = [
    "name",
    "email",
    "phone",
    "organization",
    "title",
    "address",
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
    REV_ARG,
];
/// The arguments `person.delete` takes: only the revision the dialog read; the profile is the record.
pub const DELETE_ARGS: [&str; 1] = [REV_ARG];

/// The argument that names the revision of the record the caller READ (`rev` of the answers of `single-record` and `rows`): the
/// text of an existing revision, taken once into a `Revision`. `person.update` and `person.delete` need it; a missing or
/// malformed one is `bad-arguments`, and a record that moved on since answers `conflict` (409) and is not written.
pub const REV_ARG: &str = crate::rows::REV;

/// The arguments `person.facts` takes: none, the person is the record.
pub const FACTS_ARGS: [&str; 0] = [];

/// The only value of `describes` that is taken: the profile then describes the one person of this installation.
pub const DESCRIBES_ME: &str = "me";

fn bad(why: impl Into<String>) -> Refusal {
    refuse("bad-arguments", 400, why)
}

/// The text values by path; a path that is not in `allowed` or that comes twice is refused with the reason, never dropped.
fn text_args(args: &[Value], allowed: &[&str]) -> Result<BTreeMap<String, String>, Refusal> {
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

/// None of the commands knows a compare-and-set yet: an `expect` is refused, never silently dropped.
pub(crate) fn no_expect(c: &Invocation) -> Result<(), Refusal> {
    if c.expect.is_some() {
        return Err(refuse(
            "unsupported",
            501,
            format!(
                "{} has no compare-and-set yet: `expect` is not taken",
                c.command
            ),
        ));
    }
    Ok(())
}

/// The revision the caller read, from the argument [`REV_ARG`]: parsed ONCE here, at the edge. Without one (or with one that is not
/// the text of a revision) the call is refused before anything is read or written.
fn expected(got: &mut BTreeMap<String, String>) -> Result<Revision, Refusal> {
    let text = got
        .remove(REV_ARG)
        .ok_or_else(|| bad("no `rev`: send the revision of the record as the dialog read it"))?;
    Revision::from_wire(&text)
        .ok_or_else(|| bad("`rev` is the revision of the record as read (decimal digits only)"))
}

/// The refusal of a write on a record that moved on: 409 with the last change; the detail names the CURRENT revision, and the
/// record itself is read again by the dialog (`single-record`, scope = the record).
fn conflict(stale: &Stale) -> Refusal {
    let seen = Seen {
        object: format!("urn:uuid:{}", stale.current.id),
        undoes: None,
    };
    let mut refusal = clash(&stale.by, &seen, &stale.paths);
    refusal.detail = format!(
        "the record was changed since it was read; it is now at rev {}: read it again",
        stale.current.rev.wire()
    );
    refusal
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
fn chosen(c: &Invocation) -> Result<ObjectId, Refusal> {
    no_expect(c)?;
    let record = c.record.as_deref().filter(|r| !r.is_empty());
    let record = record.ok_or_else(|| bad("no record: choose the profile first"))?;
    profile_id(record).ok_or_else(|| bad("the record is the id of a profile (urn:uuid:...)"))
}

/// A write needs the store to have its owner: the anchor is born first (`me.create`, or the start of the service).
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

fn writable<R: PersonRepo + ?Sized>(repo: &R) -> Result<(), Refusal> {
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
fn store_failed(e: &fs_objects::Error) -> Refusal {
    match e {
        fs_objects::Error::Invalid(m) => refuse("rejected", 422, m.clone()),
        other => broken(other),
    }
}

fn by_of(cx: &Context) -> By {
    By::new(cx.person().id.canonical(), cx.person().clone())
}

fn no_profile(id: ObjectId) -> Refusal {
    refuse("unknown-record", 404, format!("no profile urn:uuid:{id}"))
}

fn made(profile: &Profile, text: &str) -> Applied {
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
                "`describes` takes only {DESCRIBES_ME:?}, not {other:?}"
            )));
        }
    };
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
        describes,
    };
    let profile = repo
        .create_profile(&by_of(cx), new)
        .await
        .map_err(|e| store_failed(&e))?;
    Ok(made(&profile, "profile-created"))
}

/// `person.update`: the chosen record and at least one of `name`, `email`, `phone`, `organization`, `title`, `address`; an empty one but `name` removes it.
pub(crate) async fn update<R: PersonRepo + ?Sized>(
    repo: &R,
    cx: &Context,
    c: &Invocation,
) -> Result<Applied, Refusal> {
    let mut got = text_args(&c.args, &UPDATE_ARGS)?;
    let id = chosen(c)?;
    // the sample data is read only whatever else is wrong with the call
    writable(repo)?;
    let expected = expected(&mut got)?;
    let patch = ProfilePatch {
        name: got.remove("name"),
        email: got.remove("email"),
        phone: got.remove("phone"),
        organization: got.remove("organization"),
        title: got.remove("title"),
        address: got.remove("address"),
    };
    if patch.is_empty() {
        return Err(bad(
            "the change names no field (name, email, phone, organization, title, address)",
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

/// `person.delete`: the chosen record. "Me" is never deleted.
pub(crate) async fn delete<R: PersonRepo + ?Sized>(
    repo: &R,
    cx: &Context,
    c: &Invocation,
) -> Result<Applied, Refusal> {
    let mut got = text_args(&c.args, &DELETE_ARGS)?;
    let id = chosen(c)?;
    writable(repo)?;
    let expected = expected(&mut got)?;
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
