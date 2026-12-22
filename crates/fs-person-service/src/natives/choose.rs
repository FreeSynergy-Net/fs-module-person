//! `person.me.choose` on the host: an existing profile is the one that describes "me".
//!
//! Pattern: Command over the host's unit. Deviation: none. The rules are the ones of `me_choose.rs` (the old service); here they run
//! over the unit: the anchor is read with `anchor`, the profiles that describe it with `referencing`, and the write is ONE `Update` of
//! `describes` under the revision just read (a stale revision is a conflict, never a pass).

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{Applied, Refusal};
use fs_kernel_interfaces::object::{Handler, Keyed, KindName, Reply, Stamped};
use fs_kernel_types::CheckedName as _;
use fs_object_host::{HostUnit, Trashed};
use fs_record_words::{Fields, RecordUnit as _, ResolvedKind, Write, WriteKind};

use super::{ANCHOR_OBJECT, DESCRIBES, PROFILE_OBJECT};
use crate::commands::{CHOOSE_ARGS, bad, set_level, text_args};
use crate::forms::{broken, refuse};

/// The key of the word.
pub const KEY: &str = "person.me.choose";

/// `person.me.choose`: the profile `id` is the one that describes "me". The person's own act (`human_only` in the declaration: the
/// door refuses a bot, an AI seat and a run before this runs). Refused 422 `rejected` where ANOTHER profile already describes "me"
/// (a trashed one counts: the anchor rule), and for a profile in the trash; the same profile again answers as done and writes nothing.
pub struct MeChoose {
    profile: ResolvedKind,
}

impl MeChoose {
    /// The word over the resolved kind of the profile (read from the sheet at start).
    #[must_use]
    pub fn over(profile: ResolvedKind) -> Self {
        Self { profile }
    }
}

impl Keyed for MeChoose {
    fn key(&self) -> &str {
        KEY
    }
}

fn kind(object: &str) -> Result<KindName, Refusal> {
    KindName::parse(object).map_err(|_| broken(&format!("{object} is no kind name")))
}

fn done(id: &str, text: &str) -> Applied {
    let mut applied = Applied::default();
    id.clone_into(&mut applied.record);
    text.clone_into(&mut applied.text);
    applied
}

impl Handler<HostUnit> for MeChoose {
    fn run<'a>(&'a self, unit: &'a HostUnit, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            let c = &sent.command().what;
            let mut got = text_args(&c.args, &CHOOSE_ARGS)?;
            set_level(c)?;
            let id = got.remove("id").unwrap_or_default();
            let id = id.trim();
            if id.is_empty() {
                return Err(bad("`id` is missing: the profile that is me"));
            }
            let anchor = unit
                .anchor(&kind(ANCHOR_OBJECT)?)
                .await?
                .ok_or_else(|| refuse("unknown-record", 404, "\"me\" is not created yet"))?;
            let profiles = unit.scoped(&self.profile);
            let profile = profiles
                .get(id)
                .await?
                .ok_or_else(|| refuse("unknown-record", 404, format!("no profile {id}")))?;
            if profile.trashed {
                return Err(refuse(
                    "rejected",
                    422,
                    "the profile is in the trash: restore it first",
                ));
            }
            let describing = unit
                .referencing(
                    &kind(PROFILE_OBJECT)?,
                    DESCRIBES,
                    &anchor.stored.id,
                    Trashed::With,
                )
                .await?;
            if describing.iter().any(|r| r.stored.id == id) {
                return Ok(done(id, "me-chosen"));
            }
            if !describing.is_empty() {
                return Err(refuse(
                    "rejected",
                    422,
                    "a profile already describes \"me\": there is one profile of me; moving it to another is not offered yet",
                ));
            }
            let mut fields = Fields::new();
            fields.insert(DESCRIBES.into(), vec![anchor.stored.id.clone()]);
            profiles
                .write(vec![Write::on(
                    id,
                    &profile.revision,
                    WriteKind::Update(fields),
                )])
                .await?;
            Ok(done(id, "me-chosen"))
        })
    }
}
