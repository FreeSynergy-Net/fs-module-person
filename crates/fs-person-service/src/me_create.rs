//! `me.create`, and the one birth it shares with the start of the service.
//!
//! Pattern: Command (handler, `handler.rs`) over the port [`PersonRepo`]. Deviation: none. It takes no argument: nobody names an
//! actor, the log names the anchor as the actor of its own birth.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_kernel_interfaces::module::{Applied, Refusal};
use fs_kernel_interfaces::object::{Handler, Keyed, Reply, Stamped};
use fs_person::{ActorKind, PersonRepo};

use crate::commands::no_expect;
use crate::forms::{COMMAND_CREATE, birth_broken, broken, no_args, refuse};
use crate::handler::Unit;

/// `me.create`: the one person of this installation.
pub(crate) struct MeCreate;

impl Keyed for MeCreate {
    fn key(&self) -> &str {
        COMMAND_CREATE
    }
}

impl<R: PersonRepo + 'static> Handler<Unit<R>> for MeCreate {
    fn run<'a>(&'a self, unit: &'a Unit<R>, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            let c = &sent.command().what;
            if c.record.as_deref().is_some_and(|r| !r.is_empty()) {
                return Err(refuse(
                    "bad-arguments",
                    400,
                    format!("{COMMAND_CREATE} is about the set, not about a record"),
                ));
            }
            no_expect(c)?;
            no_args(&c.args)?;
            let one = unit.clone();
            unit.to_end(async move { one.birth().await }).await
        })
    }
}

impl<R: PersonRepo + 'static> Unit<R> {
    /// The one birth, shared by `me.create` and the start of the service (`PersonCore::ensure_me`): the repository births the
    /// reserved anchor once (the anchor is the actor of its own birth), and says `me-exists` where "me" was there already.
    pub(crate) async fn birth(&self) -> Result<Applied, Refusal> {
        // Both callers (`me.create`, human only, and the start of a linked root, which the rules let through only for a person) run on
        // the authenticated session of that same account, so the anchor says `core.human`: the one place a kind is written by itself.
        let made = self
            .repo
            .create_me_as(self.owner.reserved().stating(ActorKind::Human))
            .await
            .map_err(|e| birth_broken(&e))?;
        // a legacy anchor without the property gets it the same way, once; one that states a kind is left as it is
        let anchor = if made.new || made.anchor.kind.is_some() {
            made.anchor
        } else {
            // the sample data has no store to mark: it keeps what it says
            let marked = match self.repo.kinds() {
                Some(kinds) => kinds
                    .mark_me(ActorKind::Human)
                    .await
                    .map_err(|e| broken(&e))?,
                None => None,
            };
            marked.unwrap_or(made.anchor)
        };
        // another handle may have been first: new connections act for the stored anchor
        self.owner.settle(&anchor);
        let mut done = Applied::default();
        done.record = anchor.urn();
        (if made.new { "me-created" } else { "me-exists" }).clone_into(&mut done.text);
        Ok(done)
    }
}
