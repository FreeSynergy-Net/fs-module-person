//! The agent answer of ONE account, defined once: over the projection `names` (the host's authority, ALL cards of the account), never over
//! the cards one reader happens to see. `person.facts`, the persons pages and `people.names.*` all ask this, so the answer cannot depend on
//! who asks (a hidden `core.ai` card beside a visible `core.human` card answers `unknown` for everybody).
//!
//! Pattern: Value function over the projection (one input, one rule). Deviation: none. AI-ness is always shown (an AI is always labelled),
//! so reading the projection for it leaks nothing.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::decision::Answer;
use fs_kernel_interfaces::module::Refusal;
use fs_object_host::{HostUnit, Match, ProjectedRow};
use fs_person::ActorKind;

use super::persons::{agent_of, stated_in};

/// The name of the projection of the sheet.
pub(crate) const PROJECTION: &str = "names";
/// The kind key of the profiles and of the anchor in the sheet.
pub(crate) const PROFILE: &str = "profile";
pub(crate) const PEOPLE: &str = "people";
/// How many rows one read of the projection takes.
pub(crate) const BATCH: usize = 100;

pub(crate) fn first(row: &ProjectedRow, field: &str) -> Option<String> {
    row.fields.get(field).and_then(|v| v.first()).cloned()
}

pub(crate) fn name_key(row: &ProjectedRow) -> (String, String) {
    (
        first(row, "name").unwrap_or_default().to_lowercase(),
        row.id.clone(),
    )
}

/// The cards (profiles) that describe `account`, in name order.
pub(crate) async fn cards(unit: &HostUnit, account: &str) -> Result<Vec<ProjectedRow>, Refusal> {
    let by = Match::Field("describes".into(), account.into());
    let mut all = Vec::new();
    let mut after: Option<String> = None;
    loop {
        let page = unit
            .project_find(PROJECTION, PROFILE, &by, after.as_deref(), BATCH)
            .await?;
        all.extend(page.rows);
        match page.next {
            Some(next) => after = Some(next),
            None => break,
        }
    }
    all.sort_by_cached_key(name_key);
    Ok(all)
}

/// What the account is: the anchor (with the kind its record states) or an account only cards describe.
#[derive(Clone, Copy)]
pub(crate) enum Standing {
    Anchor(Option<ActorKind>),
    Described,
}

/// THE rule, defined once: the kind an account says it is = the kind of the anchor when the account is the anchor (`anchor`: `Some(its
/// kind)`), else the kind every describing card agrees on (open otherwise: a gap and a disagreement are never a `no`). Only the INPUT
/// differs between callers (the projection, or the cards a reader sees); the rule does not.
pub(crate) fn kind_of(standing: Standing, cards: &[Option<ActorKind>]) -> Option<ActorKind> {
    if let Standing::Anchor(me) = standing {
        return me;
    }
    match cards.split_first() {
        Some((first, rest)) if rest.iter().all(|k| k == first) => *first,
        _ => None,
    }
}

/// The kind over the projection rows (the host's authority, ALL cards).
pub(crate) fn kind_over(
    anchor: Option<&ProjectedRow>,
    cards: &[ProjectedRow],
) -> Option<ActorKind> {
    let kinds: Vec<_> = cards
        .iter()
        .map(|c| stated_in(c.fields.get("actorKind")))
        .collect();
    let standing = anchor.map_or(Standing::Described, |me| {
        Standing::Anchor(stated_in(me.fields.get("actorKind")))
    });
    kind_of(standing, &kinds)
}

/// The agent answer of `account`: ONE function over the projection (all cards), used by facts, pages and names.
///
/// # Errors
/// The projection read is refused.
pub(crate) async fn agent_of_account(unit: &HostUnit, account: &str) -> Result<Answer, Refusal> {
    let all = cards(unit, account).await?;
    let anchor = unit.project_get(PROJECTION, PEOPLE, account).await.ok();
    Ok(agent_of(kind_over(anchor.as_ref(), &all)))
}
