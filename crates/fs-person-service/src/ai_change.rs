//! `person.ai.rename`, `person.ai.set-transport`, `person.ai.set-model`, `person.ai.set-role`: the holder changes one thing of an AI actor.
//!
//! Pattern: Command (one shared step, one small closure per command) – the chosen record is the AI actor; its settings are read,
//! ONE value is replaced by a checked object, and the write is a compare-and-set on the revision just read (a record that moved on
//! is a `conflict`). Nobody names the actor of the change: it is the connection. The caller is asked once (`holder_only`): an AI
//! seat and the actor itself are refused; then only the holder named in the settings may change them. A rename changes the card of the actor, the others the AI settings. Deviation: none.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_kernel_interfaces::module::{Applied, Context, Invocation, Refusal};
use fs_person::{PersonRepo, ProfilePatch, Written};
use fs_person_ai::{AiCatalogs, AiRecord, AiSettings, NotAKey, Replaced};

use crate::ai_guard::holder_only;
use crate::commands::{
    bad, by_of, chosen, made, no_expect, no_profile, store_failed, text_args, writable,
};
use crate::forms::{broken, refuse};

/// `person.ai.rename`: the name of the chosen AI actor.
pub const COMMAND_AI_RENAME: &str = "person.ai.rename";
/// `person.ai.set-transport`: the transport of the chosen AI actor.
pub const COMMAND_AI_SET_TRANSPORT: &str = "person.ai.set-transport";
/// `person.ai.set-model`: the model of the chosen AI actor.
pub const COMMAND_AI_SET_MODEL: &str = "person.ai.set-model";
/// `person.ai.set-role`: the role of the chosen AI actor.
pub const COMMAND_AI_SET_ROLE: &str = "person.ai.set-role";

/// The one argument of `person.ai.rename`.
pub const AI_RENAME_ARGS: [&str; 1] = ["name"];
/// The one argument of `person.ai.set-transport`.
pub const AI_SET_TRANSPORT_ARGS: [&str; 1] = ["transport"];
/// The one argument of `person.ai.set-model`.
pub const AI_SET_MODEL_ARGS: [&str; 1] = ["model"];
/// The one argument of `person.ai.set-role`.
pub const AI_SET_ROLE_ARGS: [&str; 1] = ["role"];

/// The checked value of the one argument.
fn one_value(c: &Invocation, arg: &'static str) -> Result<String, Refusal> {
    let mut got = text_args(&c.args, &[arg])?;
    got.remove(arg)
        .map(|t| t.trim().to_owned())
        .filter(|t| !t.is_empty())
        .ok_or_else(|| bad(format!("`{arg}` is missing or empty")))
}

/// The settings of the chosen actor, after the shared checks of every command of this file.
async fn held<R: PersonRepo + ?Sized>(
    repo: &R,
    cx: &Context,
    c: &Invocation,
) -> Result<(fs_objects::ObjectId, AiRecord), Refusal> {
    no_expect(c)?;
    let id = chosen(c)?;
    writable(repo)?;
    holder_only(repo, cx, Some(id)).await?;
    let ai = repo
        .ai()
        .ok_or_else(|| refuse("unsupported", 501, "this repository keeps no AI actors"))?;
    let record = ai.of(id).await.map_err(|e| broken(&e))?.ok_or_else(|| {
        refuse(
            "unknown-record",
            404,
            format!("urn:uuid:{id} is no AI actor of this module"),
        )
    })?;
    if cx.person().id != *record.settings.holder.account() {
        return Err(refuse(
            "forbidden",
            403,
            "only the holder of this AI actor may change it",
        ));
    }
    Ok((id, record))
}

/// Replace one value of the settings: `arg` names it, `with` makes the new settings from the old ones and the text.
async fn set<R: PersonRepo + ?Sized>(
    repo: &R,
    cx: &Context,
    c: &Invocation,
    arg: &'static str,
    done: &str,
    with: impl FnOnce(AiSettings, &str) -> Result<AiSettings, NotAKey>,
) -> Result<Applied, Refusal> {
    let text = one_value(c, arg)?;
    let (id, record) = held(repo, cx, c).await?;
    let settings = with(record.settings.clone(), &text).map_err(|e| bad(e.to_string()))?;
    let ai = repo
        .ai()
        .ok_or_else(|| refuse("unsupported", 501, "this repository keeps no AI actors"))?;
    match ai
        .replace(&by_of(cx), &record, settings)
        .await
        .map_err(|e| store_failed(&e))?
    {
        Replaced::Done(_) => {
            let mut applied = Applied::default();
            applied.record = format!("urn:uuid:{id}");
            done.clone_into(&mut applied.text);
            Ok(applied)
        }
        Replaced::Stale => Err(refuse(
            "conflict",
            409,
            "the AI settings moved on while they were changed: read them again",
        )),
        Replaced::Unknown => Err(no_profile(id)),
    }
}

/// `person.ai.set-transport`: a registered transport.
pub(crate) async fn set_transport<R: PersonRepo + ?Sized>(
    repo: &R,
    catalogs: &AiCatalogs,
    cx: &Context,
    c: &Invocation,
) -> Result<Applied, Refusal> {
    set(repo, cx, c, "transport", "ai-transport-set", |s, t| {
        Ok(s.with_transport(catalogs.transports.parse(t)?))
    })
    .await
}

/// `person.ai.set-model`: a model of the catalog.
pub(crate) async fn set_model<R: PersonRepo + ?Sized>(
    repo: &R,
    catalogs: &AiCatalogs,
    cx: &Context,
    c: &Invocation,
) -> Result<Applied, Refusal> {
    set(repo, cx, c, "model", "ai-model-set", |s, t| {
        Ok(s.with_model(catalogs.models.parse(t)?))
    })
    .await
}

/// `person.ai.set-role`: a role of the catalog.
pub(crate) async fn set_role<R: PersonRepo + ?Sized>(
    repo: &R,
    catalogs: &AiCatalogs,
    cx: &Context,
    c: &Invocation,
) -> Result<Applied, Refusal> {
    set(repo, cx, c, "role", "ai-role-set", |s, t| {
        Ok(s.with_role(catalogs.roles.parse(t)?))
    })
    .await
}

/// `person.ai.rename`: the name on the card of the actor (the AI section keeps no name of its own).
pub(crate) async fn rename<R: PersonRepo + ?Sized>(
    repo: &R,
    cx: &Context,
    c: &Invocation,
) -> Result<Applied, Refusal> {
    let name = one_value(c, "name")?;
    let (id, _) = held(repo, cx, c).await?;
    let card = repo
        .get(id)
        .await
        .map_err(|e| broken(&e))?
        .ok_or_else(|| no_profile(id))?;
    let patch = ProfilePatch {
        name: Some(name),
        ..ProfilePatch::default()
    };
    match repo
        .update_profile(&by_of(cx), id, card.rev, patch)
        .await
        .map_err(|e| store_failed(&e))?
    {
        Written::Done(profile) => Ok(made(&profile, "ai-renamed")),
        Written::Stale(_) => Err(refuse(
            "conflict",
            409,
            "the actor moved on while it was renamed: read it again",
        )),
        _ => Err(no_profile(id)),
    }
}
