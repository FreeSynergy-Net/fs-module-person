//! `person.ai.create`: make an AI actor with its holder, transport, model and role.
//!
//! Pattern: Command (one function over the ports [`PersonRepo`] and `AiRepo`) – the actor is a record of the person module (a card
//! marked `core.ai`, as `actor.kind.change` marks), its AI section is the settings object of `fs-person-ai` that describes it. The
//! holder must be a person that says `core.human` (a missing holder, an unknown account and an AI are refused); transport, model and
//! role are checked against the catalogs (data), never free text. `holder = me` names the one person of this installation; the holder must be the caller (another holder is a card: holder-accept step). Not
//! atomic across the two objects (card, then settings): a failure after the card is made takes the card back. Deviation: none.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_kernel_interfaces::module::{Applied, Context, Invocation, Refusal};
use fs_person::{ActorKind, AiAnswer, NewProfile, PersonRepo, Written};
use fs_person_ai::{AiCatalogs, AiSettings, HolderRef};

use crate::ai_guard::holder_only;
use crate::commands::{
    DESCRIBES_ME, bad, by_of, made, no_expect, store_failed, text_args, writable,
};
use crate::forms::{broken, refuse};

/// `person.ai.create`: an AI actor.
pub const COMMAND_AI_CREATE: &str = "person.ai.create";
/// The arguments `person.ai.create` takes (the same list is in `catalog/commands.json`).
pub const AI_CREATE_ARGS: [&str; 5] = ["name", "holder", "transport", "model", "role"];

/// The reason written with the mark of a new AI actor.
const BORN_AS_AI: &str = "created as an AI actor by its holder";

/// The holder an argument names: `me` is the one person of this installation, else a reference. Must say `core.human`.
async fn holder_of<R: PersonRepo + ?Sized>(repo: &R, text: &str) -> Result<HolderRef, Refusal> {
    let holder = if text == DESCRIBES_ME {
        let me = repo
            .me()
            .await
            .map_err(|e| broken(&e))?
            .ok_or_else(|| refuse("unknown-record", 404, "\"me\" is not created yet"))?;
        HolderRef::of(me.person_ref())
    } else {
        HolderRef::parse(text).map_err(bad)?
    };
    match repo
        .ai_answer(holder.account())
        .await
        .map_err(|e| broken(&e))?
    {
        AiAnswer::NotAi => Ok(holder),
        AiAnswer::Ai => Err(refuse(
            "rejected",
            422,
            "the holder of an AI instance is a human, not an AI",
        )),
        AiAnswer::Unknown => Err(refuse(
            "rejected",
            422,
            "the holder is no known human: it must be a person that says core.human",
        )),
    }
}

/// `person.ai.create`: all five arguments are required; the answer is the id of the new actor (`urn:uuid:...`).
pub(crate) async fn create<R: PersonRepo + ?Sized>(
    repo: &R,
    catalogs: &AiCatalogs,
    cx: &Context,
    c: &Invocation,
) -> Result<Applied, Refusal> {
    let mut got = text_args(&c.args, &AI_CREATE_ARGS)?;
    if c.record.as_deref().is_some_and(|r| !r.is_empty()) {
        return Err(bad(format!(
            "{} is about the set: `record` must be empty",
            c.command
        )));
    }
    no_expect(c)?;
    let mut need = |key: &str| {
        got.remove(key)
            .filter(|t| !t.trim().is_empty())
            .ok_or_else(|| bad(format!("`{key}` is missing or empty")))
    };
    let (name, holder, transport, model, role) = (
        need("name")?,
        need("holder")?,
        need("transport")?,
        need("model")?,
        need("role")?,
    );
    writable(repo)?;
    holder_only(repo, cx, None).await?;
    let (Some(ai), Some(kinds)) = (repo.ai(), repo.kinds()) else {
        return Err(refuse(
            "unsupported",
            501,
            "this repository keeps no AI actors",
        ));
    };
    let holder = holder_of(repo, holder.trim()).await?;
    if cx.person().id != *holder.account() {
        return Err(refuse(
            "forbidden",
            403,
            "the holder of a new AI actor is the caller: another holder must accept first",
        ));
    }
    let settings = AiSettings {
        holder,
        transport: catalogs
            .transports
            .parse(transport.trim())
            .map_err(|e| bad(e.to_string()))?,
        model: catalogs
            .models
            .parse(model.trim())
            .map_err(|e| bad(e.to_string()))?,
        role: catalogs
            .roles
            .parse(role.trim())
            .map_err(|e| bad(e.to_string()))?,
    };
    let by = by_of(cx);
    let card = repo
        .create_profile(&by, NewProfile::named(name.trim()))
        .await
        .map_err(|e| store_failed(&e))?;
    let Written::Done(marked) = kinds
        .mark_profile(&by, card.id, card.rev, ActorKind::Ai, BORN_AS_AI)
        .await
        .map_err(|e| store_failed(&e))?
    else {
        return Err(refuse(
            "conflict",
            409,
            "the new actor moved on while it was made",
        ));
    };
    if let Err(e) = ai.make(&by, card.id, settings).await {
        // best effort: a card marked AI without settings would be an actor nobody can change
        let _ = repo.delete_profile(&by, card.id, marked.rev).await;
        return Err(store_failed(&e));
    }
    Ok(made(&marked, "ai-created"))
}
