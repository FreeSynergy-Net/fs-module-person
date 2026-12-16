//! `person.me.choose`: an existing profile is the one that describes "me".
//!
//! Pattern: Command over the port [`PersonRepo`]; the arguments are checked by the helpers of `commands.rs`. Deviation: none.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_kernel_interfaces::module::{Applied, Context, Invocation, Refusal};
use fs_person::{PersonRepo, Written};

use crate::commands::{
    CHOOSE_ARGS, bad, by_of, made, needs_me, no_profile, set_level, store_failed, text_args,
    writable,
};
use crate::expect_slot::conflict;
use crate::forms::{broken, refuse};
use crate::mine::describing_me;
use crate::pages::profile_id;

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
        .describe_profile(&by_of(cx), id, profile.rev, &me)
        .await
        .map_err(|e| store_failed(&e))?
    {
        Written::Done(done) => Ok(made(&done, "me-chosen")),
        Written::Stale(stale) => Err(conflict(&stale)),
        _ => Err(no_profile(id)),
    }
}
