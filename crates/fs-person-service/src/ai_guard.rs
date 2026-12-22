//! The two refusals every `person.ai.*` command shares: an AI seat never acts, an instance never changes itself.
//!
//! Pattern: Specification (one check, asked by every command of the AI section) – the door already says `human_only` (a bot or a
//! run is refused before anything runs); this is the second lock inside the module, so a rule that lets a caller through does not
//! open it: the caller account is asked what it is (`AccountFacts`), and a caller that IS the actor of the record is refused.
//! Deviation: none. Fail closed on what is known: only an account that says `core.ai` is refused here; the owner rules decide who
//! else may call.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_kernel_interfaces::module::{Context, Refusal};
use fs_kernel_types::BasicValue as _;
use fs_objects::ObjectId;
use fs_person::{AiAnswer, PersonRepo};

use crate::forms::{broken, refuse};

/// Whether the caller may touch the AI section at all: refuses an AI seat, and (`target` = the actor of the record) the actor itself.
///
/// # Errors
/// `forbidden` (403) for an AI caller or for the actor itself; `internal` where the store fails.
pub(crate) async fn holder_only<R: PersonRepo + ?Sized>(
    repo: &R,
    cx: &Context,
    target: Option<ObjectId>,
) -> Result<(), Refusal> {
    let caller = &cx.person().id;
    if target.is_some_and(|t| caller.canonical() == format!("urn:uuid:{t}")) {
        return Err(refuse(
            "forbidden",
            403,
            "an AI instance never changes its own settings: they are the holder's alone",
        ));
    }
    // an AI instance of this module is known by its settings (its card describes no account); any other AI by what its account says
    let own = match (caller.canonical().strip_prefix("urn:uuid:"), repo.ai()) {
        (Some(id), Some(ai)) => match id.parse() {
            Ok(id) => ai.of(id).await.map_err(|e| broken(&e))?.is_some(),
            Err(_) => false,
        },
        _ => false,
    };
    let says = repo.ai_answer(caller).await.map_err(|e| broken(&e))?;
    if own || says == AiAnswer::Ai {
        return Err(refuse(
            "forbidden",
            403,
            "an AI seat never creates or changes an AI instance: it is the holder's alone",
        ));
    }
    Ok(())
}
