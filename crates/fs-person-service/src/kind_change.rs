//! `actor.kind.change`: say what another record is.
//!
//! Pattern: Command (one function over the port [`PersonRepo`]) – the rule of the change is `ActorKind::becomes` (a first mark, or
//! `core.human` -> `core.ai`, a deliberate deviation from the actor-kind cut section 5: the mark is a declaration and is corrected only
//! toward the safe side); this file asks it through the store and adds the one refusal that is the service's: nothing marks itself.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_interfaces::module::{Applied, Context, Invocation, Refusal};
use fs_person::{ActorKind, PersonRepo, Written};

use crate::commands::{
    KIND_CHANGE_ARGS, bad, by_of, chosen, made, no_profile, store_failed, text_args, writable,
};
use crate::expect_slot::{conflict, expected};
use crate::forms::{broken, refuse};

/// `actor.kind.change`: the chosen record (the actor) says `to` (`core.human` or `core.ai`) for `reason`. The rule of the change is
/// `ActorKind::becomes` (a first mark, or `human` -> `ai`); the own record of the owner is refused here, because nothing marks itself:
/// "me" says `core.human` from its birth only.
pub(crate) async fn kind_change<R: PersonRepo + ?Sized>(
    repo: &R,
    cx: &Context,
    c: &Invocation,
) -> Result<Applied, Refusal> {
    let mut got = text_args(&c.args, &KIND_CHANGE_ARGS)?;
    let id = chosen(c)?;
    writable(repo)?;
    let to: ActorKind = got
        .remove("to")
        .unwrap_or_default()
        .parse()
        .map_err(|e: fs_person::NotAKind| bad(e.to_string()))?;
    let reason = got.remove("reason").unwrap_or_default();
    if reason.trim().is_empty() {
        return Err(bad("`reason` is missing or empty: a mark says why"));
    }
    let expected = expected(c)?;
    let me = repo
        .me()
        .await
        .map_err(|e| broken(&e))?
        .ok_or_else(|| refuse("unknown-record", 404, "\"me\" is not created yet"))?;
    let own = me.id == id
        || repo
            .get(id)
            .await
            .map_err(|e| broken(&e))?
            .is_some_and(|p| p.describes.as_deref() == Some(me.urn().as_str()));
    if own {
        return Err(refuse(
            "forbidden",
            403,
            "the own record of the owner is never marked by a command: \"me\" says core.human from its birth",
        ));
    }
    let Some(kinds) = repo.kinds() else {
        return Err(refuse(
            "unsupported",
            501,
            "this repository cannot mark a record with its kind",
        ));
    };
    match kinds
        .mark_profile(&by_of(cx), id, expected, to, &reason)
        .await
        .map_err(|e| store_failed(&e))?
    {
        Written::Done(profile) => Ok(made(&profile, "kind-marked")),
        Written::Stale(stale) => Err(conflict(&stale)),
        _ => Err(no_profile(id)),
    }
}
