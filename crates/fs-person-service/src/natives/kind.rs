//! `actor.kind.change` on the host: say what another record is.
//!
//! Pattern: Command over the host's unit. Deviation: none. The rule of the change is `ActorKind::becomes` (a first mark, or `core.human`
//! -> `core.ai`: the mark is a declaration corrected only toward the safe side); the own record of the owner is refused here, because
//! nothing marks itself ("me" says `core.human` from its birth only). The mark is ONE `Update` under the revision the caller saw.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::Applied;
use fs_kernel_interfaces::object::{Handler, Keyed, KindName, Reply, Stamped};
use fs_kernel_types::CheckedName as _;
use fs_object_host::HostUnit;
use fs_person::ActorKind;
use fs_record_words::{Fields, RecordUnit as _, ResolvedKind, Write, WriteKind};

use super::{ANCHOR_OBJECT, DESCRIBES, KIND_FIELD, KIND_REASON_FIELD};
use crate::commands::{COMMAND_KIND_CHANGE, KIND_CHANGE_ARGS, bad, text_args};
use crate::forms::{broken, refuse};

/// `actor.kind.change`: the chosen record says `to` (`core.human` or `core.ai`) for `reason`. The person's own act (`human_only`).
pub struct KindChange {
    profile: ResolvedKind,
}

impl KindChange {
    /// The word over the resolved kind of the profile (read from the sheet at start).
    #[must_use]
    pub fn over(profile: ResolvedKind) -> Self {
        Self { profile }
    }
}

impl Keyed for KindChange {
    fn key(&self) -> &str {
        COMMAND_KIND_CHANGE
    }
}

impl Handler<HostUnit> for KindChange {
    fn run<'a>(&'a self, unit: &'a HostUnit, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            let c = &sent.command().what;
            let mut got = text_args(&c.args, &KIND_CHANGE_ARGS)?;
            let id = c
                .record
                .as_deref()
                .filter(|r| !r.is_empty())
                .ok_or_else(|| bad("no record: choose the profile first"))?;
            let to: ActorKind = got
                .remove("to")
                .unwrap_or_default()
                .parse()
                .map_err(|e: fs_person::NotAKind| bad(e.to_string()))?;
            let reason = got.remove("reason").unwrap_or_default();
            if reason.trim().is_empty() {
                return Err(bad("`reason` is missing or empty: a mark says why"));
            }
            let seen = c
                .expect
                .as_ref()
                .ok_or_else(|| bad("the revision you saw is needed (expect)"))?;
            let person =
                KindName::parse(ANCHOR_OBJECT).map_err(|_| broken(&"Person is no kind name"))?;
            if unit
                .anchor(&person)
                .await?
                .is_some_and(|me| me.stored.id == id)
            {
                return Err(refuse(
                    "rejected",
                    422,
                    "nothing marks itself: the record of the owner says core.human from its birth",
                ));
            }
            let profiles = unit.scoped(&self.profile);
            let profile = profiles
                .get(id)
                .await?
                .ok_or_else(|| refuse("unknown-record", 404, format!("no profile {id}")))?;
            let describes_me = unit.anchor(&person).await?.is_some_and(|me| {
                profile
                    .fields
                    .get(DESCRIBES)
                    .is_some_and(|v| v.contains(&me.stored.id))
            });
            if describes_me {
                return Err(refuse(
                    "rejected",
                    422,
                    "the profile of me is never marked: it names the one person of this installation, who is core.human from its birth",
                ));
            }
            let from = profile
                .fields
                .get(KIND_FIELD)
                .and_then(|v| v.first())
                .and_then(|k| k.parse::<ActorKind>().ok());
            ActorKind::becomes(from, to).map_err(|why| refuse("rejected", 422, why))?;
            let mut fields = Fields::new();
            fields.insert(KIND_FIELD.into(), vec![to.key().into()]);
            fields.insert(KIND_REASON_FIELD.into(), vec![reason.trim().to_owned()]);
            profiles
                .write(vec![Write::on(id, seen.wire(), WriteKind::Update(fields))])
                .await?;
            let mut done = Applied::default();
            id.clone_into(&mut done.record);
            "kind-marked".clone_into(&mut done.text);
            Ok(done)
        })
    }
}
