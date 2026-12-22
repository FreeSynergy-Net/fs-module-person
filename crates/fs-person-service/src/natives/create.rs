//! `me.create` on the host: the ONE birth of "me" (a start never births it).
//!
//! Pattern: Command over the host's unit. Deviation: none. The rules are the ones of `me_create.rs` (the old service); here the
//! anchor is born by `ensure_anchor` (idempotent: the same person is answered and nothing is written twice), it says `core.human` from its
//! birth, and the first profile of "me" is one `Create` after it (`name` is required where "me" does not exist yet).

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{Applied, Refusal};
use fs_kernel_interfaces::object::{Handler, Keyed, KindName, Reply, Stamped};
use fs_kernel_types::CheckedName as _;
use fs_object_host::{HostUnit, Trashed};
use fs_person::ActorKind;
use fs_record_words::{Fields, RecordUnit as _, ResolvedKind, Write};

use super::{ANCHOR_OBJECT, DESCRIBES, KIND_FIELD, PROFILE_OBJECT};
use crate::commands::{no_expect, text_args};
use crate::forms::{COMMAND_CREATE, NAME_REQUIRED, broken, refuse};
use crate::me_create::ME_CREATE_ARGS;

/// `me.create`: the one person of this installation, and its first profile with `name`. The person's own act (`human_only` in the
/// declaration). Answers `me-created` the first time and `me-exists` after it.
pub struct MeCreate {
    profile: ResolvedKind,
}

impl MeCreate {
    /// The word over the resolved kind of the profile (read from the sheet at start).
    #[must_use]
    pub fn over(profile: ResolvedKind) -> Self {
        Self { profile }
    }
}

impl Keyed for MeCreate {
    fn key(&self) -> &str {
        COMMAND_CREATE
    }
}

fn kind(object: &str) -> Result<KindName, Refusal> {
    KindName::parse(object).map_err(|_| broken(&format!("{object} is no kind name")))
}

impl Handler<HostUnit> for MeCreate {
    fn run<'a>(&'a self, unit: &'a HostUnit, sent: &'a Stamped) -> Reply<'a, Applied> {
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
            let person = kind(ANCHOR_OBJECT)?;
            let there = unit.anchor(&person).await?;
            if there.is_none() && name.is_none() {
                return Err(Refusal::saying(
                    &NAME_REQUIRED,
                    "your name is needed to make the first person of this installation: your name is enough",
                ));
            }
            let mut says = Fields::new();
            says.insert(KIND_FIELD.into(), vec![ActorKind::Human.key().into()]);
            let anchor = unit.ensure_anchor(&person, &says).await?;
            if let Some(name) = name {
                self.first_profile(unit, &anchor.stored.id, &name).await?;
            }
            let mut done = Applied::default();
            done.record.clone_from(&anchor.stored.id);
            (if there.is_some() {
                "me-exists"
            } else {
                "me-created"
            })
            .clone_into(&mut done.text);
            Ok(done)
        })
    }
}

impl MeCreate {
    /// The first profile of "me" with `name`; where a profile already describes "me" it is left alone (nothing is written twice).
    async fn first_profile(&self, unit: &HostUnit, me: &str, name: &str) -> Result<(), Refusal> {
        let describing = unit
            .referencing(&kind(PROFILE_OBJECT)?, DESCRIBES, me, Trashed::With)
            .await?;
        if !describing.is_empty() {
            return Ok(());
        }
        let mut fields = Fields::new();
        fields.insert("name".into(), vec![name.to_owned()]);
        fields.insert(DESCRIBES.into(), vec![me.to_owned()]);
        unit.scoped(&self.profile)
            .write(vec![Write::create(fields)])
            .await?;
        Ok(())
    }
}
