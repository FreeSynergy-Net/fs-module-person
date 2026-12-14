//! `me.create`, and the one birth it shares with the start of the service.
//!
//! Pattern: Command (handler, `handler.rs`) over the port [`PersonRepo`]. Deviation: none. Its `name` is required where "me" does not exist yet (optional on a repeat call); it is the `name` of the
//! person (the first profile of "me"); nobody names an actor, the log names the anchor as the actor of its own birth.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_kernel_interfaces::module::{Applied, Refusal};
use fs_kernel_interfaces::object::{Handler, Keyed, Reply, Stamped};
use fs_objects::By;
use fs_person::{ActorKind, NewProfile, PersonRepo};

use crate::commands::{no_expect, store_failed, text_args};
use crate::forms::{COMMAND_CREATE, NAME_REQUIRED, birth_broken, broken, refuse};
use crate::handler::Unit;
use crate::mine::describing_me;

/// The arguments `me.create` takes: the optional `name` of the person.
pub const ME_CREATE_ARGS: [&str; 1] = ["name"];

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
            let name = text_args(&c.args, &ME_CREATE_ARGS)?
                .remove("name")
                .map(|n| n.trim().to_owned());
            if name.as_deref() == Some("") {
                return Err(refuse(
                    "bad-arguments",
                    400,
                    "`name` is empty: your name is needed (your name is enough)",
                ));
            }
            let one = unit.clone();
            unit.to_end(async move {
                // the declaration says `name` is required: a bare call is answered only where "me" is there already (idempotent)
                if name.is_none() && one.repo.me().await.map_err(|e| broken(&e))?.is_none() {
                    return Err(Refusal::saying(
                        &NAME_REQUIRED,
                        "your name is needed to make the first person of this installation: your name is enough",
                    ));
                }
                let done = one.birth().await?;
                match name {
                    Some(name) => one.first_profile(&name).await.map(|()| done),
                    None => Ok(done),
                }
            })
            .await
        })
    }
}

impl<R: PersonRepo + 'static> Unit<R> {
    /// The first profile of "me" with `name`, made after the birth by the anchor itself; where a profile already describes "me" it
    /// is left alone (the command is idempotent, nothing is written twice).
    async fn first_profile(&self, name: &str) -> Result<(), Refusal> {
        if !describing_me(&*self.repo).await?.is_empty() {
            return Ok(());
        }
        let anchor = self.owner.anchor();
        let me = anchor.urn();
        let new = NewProfile {
            name: name.to_owned(),
            email: None,
            phone: None,
            organization: None,
            title: None,
            address: None,
            describes: Some(me.clone()),
        };
        self.repo
            .create_profile(&By::new(me, anchor.person_ref()), new)
            .await
            .map(|_| ())
            .map_err(|e| store_failed(&e))
    }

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
