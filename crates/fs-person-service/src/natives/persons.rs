//! The persons of the module as the host's unit shows them to ONE reader: the anchor and every account a profile (not in the trash)
//! describes.
//!
//! Pattern: Query over the host's unit (read-only; nothing here touches the store but through `HostUnit`, so every profile that goes into
//! a person has already passed the reader's rights). Deviation: none. A person is the ACCOUNT, never a profile; its name is the first
//! describing profile in name order; a person built from profiles the reader cannot see shows only what the reader sees (the account of
//! a profile nobody shows is not there at all); the anchor is always a person when the reader sees it, with no name where no profile
//! of it is shown. The kind an account says is the kind of the anchor, else the kind every describing profile agrees on (open
//! otherwise: a gap and a disagreement are never a `no`).

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use std::collections::BTreeMap;

use fs_kernel_interfaces::decision::Answer;
use fs_kernel_interfaces::module::Refusal;
use fs_kernel_interfaces::object::KindName;
use fs_kernel_types::CheckedName as _;
use fs_object_host::{HostRecord, HostUnit};
use fs_person::{ActorKind, AiAnswer};
use fs_record_words::Fields;

use super::{ANCHOR_OBJECT, DESCRIBES, KIND_FIELD, PROFILE_OBJECT};
use crate::forms::broken;

/// How many profiles one read of the unit takes (the host caps a page itself).
const BATCH: usize = 100;

/// One person for one reader.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PersonView {
    /// The account: the id of the anchor, or what the profiles describe.
    pub account: String,
    /// The display name (the `name` of the first describing profile in name order), `None` where nothing is shown.
    pub name: Option<String>,
    /// What the account says about itself: an AI, not an AI, or nobody has said.
    pub agent: Answer,
}

fn kind_name(object: &str) -> Result<KindName, Refusal> {
    KindName::parse(object).map_err(|_| broken(&format!("{object} is no kind name")))
}

/// The kind a record says it is (`None`: says nothing).
pub(crate) fn stated(fields: &Fields) -> Option<ActorKind> {
    fields
        .get(KIND_FIELD)
        .and_then(|v| v.first())
        .and_then(|k| k.parse().ok())
}

/// The kind a projected value says (`None`: says nothing, or something this version does not read).
pub(crate) fn stated_in(values: Option<&Vec<String>>) -> Option<ActorKind> {
    values.and_then(|v| v.first()).and_then(|k| k.parse().ok())
}

/// The three-way answer of a kind.
pub(crate) fn agent_of(kind: Option<ActorKind>) -> Answer {
    Answer::from(AiAnswer::from(kind))
}

/// Every profile the reader sees (not in the trash), name order (case folded, then id).
async fn profiles(unit: &HostUnit) -> Result<Vec<HostRecord>, Refusal> {
    let kind = kind_name(PROFILE_OBJECT)?;
    let mut all = Vec::new();
    let mut from = None;
    loop {
        let page = unit.list(&kind, from.as_ref(), BATCH).await?;
        all.extend(page.records);
        match page.next {
            Some(next) => from = Some(next),
            None => break,
        }
    }
    all.sort_by_cached_key(|r| (name_of(r).to_lowercase(), r.stored.id.clone()));
    Ok(all)
}

fn name_of(record: &HostRecord) -> String {
    record
        .stored
        .fields
        .get("name")
        .and_then(|v| v.first())
        .cloned()
        .unwrap_or_default()
}

/// The persons this reader sees, in the order of what is shown (name, then account).
///
/// # Errors
/// The unit refuses.
pub async fn known(unit: &HostUnit) -> Result<Vec<PersonView>, Refusal> {
    let mut by_account: BTreeMap<String, Vec<HostRecord>> = BTreeMap::new();
    let me = unit.anchor(&kind_name(ANCHOR_OBJECT)?).await?;
    if let Some(me) = &me {
        by_account.entry(me.stored.id.clone()).or_default();
    }
    for profile in profiles(unit).await? {
        let described = profile
            .stored
            .fields
            .get(DESCRIBES)
            .and_then(|v| v.first())
            .cloned();
        if let Some(account) = described {
            by_account.entry(account).or_default().push(profile);
        }
    }
    let mut persons: Vec<PersonView> = by_account
        .into_iter()
        .map(|(account, cards)| {
            let kind = match me.as_ref().filter(|m| m.stored.id == account) {
                Some(me) => stated(&me.stored.fields),
                None => agreed(&cards),
            };
            let name = cards.first().map(name_of).filter(|n| !n.is_empty());
            PersonView {
                account,
                name,
                agent: agent_of(kind),
            }
        })
        .collect();
    persons.sort_by_cached_key(|p| (p.name.as_deref().map(str::to_lowercase), p.account.clone()));
    Ok(persons)
}

/// The kind every card states, if they all state the same one.
fn agreed(cards: &[HostRecord]) -> Option<ActorKind> {
    let (first, rest) = cards.split_first()?;
    let first = stated(&first.stored.fields);
    rest.iter()
        .all(|c| stated(&c.stored.fields) == first)
        .then_some(first)
        .flatten()
}
