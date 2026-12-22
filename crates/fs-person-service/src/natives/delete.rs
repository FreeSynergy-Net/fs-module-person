//! `person.delete` on the host: the chosen profile goes to the trash, never "me", never the profile that describes "me".
//!
//! Pattern: Command over the host's unit. Deviation: none. The rules are the ones of `write_commands.rs` (the old service) plus the one
//! the cut adds: the profile of "me" is not deleted either (it would leave "me" without a name). The trash is entered with ONE
//! `Trash` write under the revision the caller saw (`expect` is required: a stale revision is a conflict, never a pass).

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::Applied;
use fs_kernel_interfaces::object::{Handler, Keyed, KindName, Reply, Stamped};
use fs_kernel_types::CheckedName as _;
use fs_object_host::HostUnit;
use fs_record_words::{RecordUnit as _, ResolvedKind, Write, WriteKind};

use super::{ANCHOR_OBJECT, DESCRIBES};
use crate::commands::{COMMAND_DELETE, DELETE_ARGS, bad, text_args};
use crate::forms::{broken, refuse};

/// `person.delete`: the chosen profile (the record of the call) is moved to the trash. The person's own act (`human_only`).
pub struct Delete {
    profile: ResolvedKind,
}

impl Delete {
    /// The word over the resolved kind of the profile (read from the sheet at start).
    #[must_use]
    pub fn over(profile: ResolvedKind) -> Self {
        Self { profile }
    }
}

impl Keyed for Delete {
    fn key(&self) -> &str {
        COMMAND_DELETE
    }
}

impl Handler<HostUnit> for Delete {
    fn run<'a>(&'a self, unit: &'a HostUnit, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            let c = &sent.command().what;
            text_args(&c.args, &DELETE_ARGS)?;
            let id = c
                .record
                .as_deref()
                .filter(|r| !r.is_empty())
                .ok_or_else(|| bad("no record: choose the profile first"))?;
            let seen = c
                .expect
                .as_ref()
                .ok_or_else(|| bad("the revision you saw is needed (expect)"))?;
            let person =
                KindName::parse(ANCHOR_OBJECT).map_err(|_| broken(&"Person is no kind name"))?;
            let me = unit.anchor(&person).await?;
            if me.as_ref().is_some_and(|m| m.stored.id == id) {
                return Err(refuse(
                    "rejected",
                    422,
                    "the one person of this installation (me) is never deleted",
                ));
            }
            let profiles = unit.scoped(&self.profile);
            let profile = profiles
                .get(id)
                .await?
                .ok_or_else(|| refuse("unknown-record", 404, format!("no profile {id}")))?;
            let describes_me = me.as_ref().is_some_and(|m| {
                profile
                    .fields
                    .get(DESCRIBES)
                    .is_some_and(|v| v.contains(&m.stored.id))
            });
            if describes_me {
                return Err(refuse(
                    "rejected",
                    422,
                    "the profile of me is never deleted: it names the one person of this installation",
                ));
            }
            profiles
                .write(vec![Write::on(id, seen.wire(), WriteKind::Trash(true))])
                .await?;
            let mut done = Applied::default();
            id.clone_into(&mut done.record);
            "profile-deleted".clone_into(&mut done.text);
            Ok(done)
        })
    }
}
