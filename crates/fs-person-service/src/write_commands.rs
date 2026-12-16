//! The write commands on profiles: `person.profile.create`, `person.update`, `person.delete`.
//!
//! Pattern: Command (one function per command over the port [`PersonRepo`]), the arguments checked by the helpers of `commands.rs`.
//! Deviation: none. `person.update` and `person.delete` work on the chosen record only; `person.profile.create` is about the set.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use std::collections::BTreeMap;

use fs_kernel_interfaces::module::{Applied, Context, Invocation, Refusal};
use fs_person::{NewProfile, PersonRepo, ProfilePatch, Written};

use crate::commands::{
    COMMAND_ME_CHOOSE, CREATE_ARGS, DELETE_ARGS, UPDATE_ARGS, bad, by_of, chosen, made, needs_me,
    no_profile, set_level, store_failed, text_args, writable,
};
use crate::expect_slot::{conflict, expected};
use crate::forms::{broken, refuse};
use crate::limits::Limits;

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
    // `describes` is deprecated and takes NO value any more, "me" included: `person.profile.create` is not human only, so it must not be a
    // way to become "me" (the person's own act is `me.create` and `person.me.choose`). An empty value is harmless.
    if let Some(value) = got.remove("describes").filter(|v| !v.is_empty()) {
        return Err(bad(format!(
            "`describes` is deprecated and takes no value ({value:?}); the first profile of \"me\" is made by me.create, an existing one is chosen with {COMMAND_ME_CHOOSE}"
        )));
    }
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
        describes: None,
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
