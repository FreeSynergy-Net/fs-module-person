//! `actor.kind.change`: say what another record is.
//!
//! Pattern: Command (one function over the port [`PersonRepo`]) – the rule of the change is `ActorKind::becomes` (a first mark, or
//! `core.human` -> `core.ai`, a deliberate deviation from the actor-kind cut section 5: the mark is a declaration and is corrected only
//! toward the safe side); the store step refuses what is no one's to mark (the own record, a kind it cannot read); this file only reads the arguments.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_kernel_interfaces::module::{Applied, Context, Invocation, Refusal};
use fs_person::{ActorKind, PersonRepo, Written};

use crate::commands::{
    KIND_CHANGE_ARGS, bad, by_of, chosen, made, no_profile, store_failed, text_args, writable,
};
use crate::expect_slot::{conflict, expected};
use crate::forms::refuse;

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
