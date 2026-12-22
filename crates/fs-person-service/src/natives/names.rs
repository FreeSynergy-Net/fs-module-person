//! `people.names.get` and `people.names.find` on the host: the narrow names read of the module, answered from the projection `names`.
//!
//! Pattern: Command over the host's PROJECTION (one read that returns only the fields the sheet declares: for a profile `name`, `describes`
//! and `actorKind`, for the anchor `actorKind`). Deviation: none. The persons are computed from the projected rows only, so nothing but the
//! account, the display name and the agent mark can ever leave (never a note, a contact or a count). The audience of the two words is the
//! one the sheet declares for the commands (the door enforces it); the projection reads with the host's own authority, for these words
//! only. A person without a name, an unknown account and a malformed `ref` are refused alike (`unknown-record`). Rules as in
//! `names_get_handler.rs` and `names_find_handler.rs` (the old service).

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{Applied, Refusal};
use fs_kernel_interfaces::object::{Handler, Keyed, Reply, Stamped};
use fs_kernel_person_directory::{
    COMMAND_NAMES_FIND, COMMAND_NAMES_GET, DisplayName, PersonName, PersonNamesAnswer,
    PersonNamesPage,
};
use fs_kernel_types::{BasicValue as _, PageCursor, Reference};
use fs_object_host::{HostUnit, Match, ProjectedRow};

use super::persons::{agent_of, stated_in};
use crate::commands::{bad, no_expect, text_args};
use crate::forms::{PAGE_MAX, refuse};
use crate::names_read::{NAMES_FIND_ARGS, NAMES_GET_ARGS};

/// The name of the projection of the sheet.
const PROJECTION: &str = "names";
/// The kind key of the profiles and of the anchor in the sheet.
const PROFILE: &str = "profile";
const PEOPLE: &str = "people";
/// How many rows one read of the projection takes.
const BATCH: usize = 100;

fn no_name() -> Refusal {
    refuse("unknown-record", 404, "no such person with a name")
}

fn first(row: &ProjectedRow, field: &str) -> Option<String> {
    row.fields.get(field).and_then(|v| v.first()).cloned()
}

fn name_key(row: &ProjectedRow) -> (String, String) {
    (
        first(row, "name").unwrap_or_default().to_lowercase(),
        row.id.clone(),
    )
}

/// A person as the projected rows say it: its account, display name and agent mark. `None` where no name is shown.
struct Named {
    account: String,
    name: String,
    agent: fs_kernel_interfaces::decision::Answer,
}

/// The cards (profiles) that describe `account`, in name order.
async fn cards(unit: &HostUnit, account: &str) -> Result<Vec<ProjectedRow>, Refusal> {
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

/// The person of `account`, named, or `None` (unknown, or nothing shows a name).
async fn person(unit: &HostUnit, account: &str) -> Result<Option<Named>, Refusal> {
    let cards = cards(unit, account).await?;
    let anchor = unit.project_get(PROJECTION, PEOPLE, account).await.ok();
    let Some(name) = cards
        .first()
        .and_then(|c| first(c, "name"))
        .filter(|n| !n.is_empty())
    else {
        return Ok(None);
    };
    let kind = if let Some(me) = &anchor {
        stated_in(me.fields.get("actorKind"))
    } else {
        let kinds: Vec<_> = cards
            .iter()
            .map(|c| stated_in(c.fields.get("actorKind")))
            .collect();
        match kinds.split_first() {
            Some((first, rest)) if rest.iter().all(|k| k == first) => *first,
            _ => None,
        }
    };
    Ok(Some(Named {
        account: account.to_owned(),
        name,
        agent: agent_of(kind),
    }))
}

/// `people.names.get`: the display name and the agent mark of one person (param `ref`).
pub struct NamesGet;

impl Keyed for NamesGet {
    fn key(&self) -> &str {
        COMMAND_NAMES_GET
    }
}

impl Handler<HostUnit> for NamesGet {
    fn run<'a>(&'a self, unit: &'a HostUnit, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            let what = &sent.command().what;
            let mut got = text_args(&what.args, &NAMES_GET_ARGS)?;
            no_expect(what)?;
            let asked = got
                .remove("ref")
                .ok_or_else(|| bad("`ref` is missing: the account id of the person"))?;
            let account = Reference::parse(&asked).map_err(|_| no_name())?;
            let found = person(unit, &account.canonical())
                .await?
                .ok_or_else(no_name)?;
            let display = DisplayName::new(&found.name).ok_or_else(no_name)?;
            let mut done = Applied::default();
            done.text = PersonNamesAnswer::new(account, display, found.agent).encode();
            Ok(done)
        })
    }
}

/// `people.names.find`: a page of display names (params `text`, `limit`, `cursor`).
pub struct NamesFind;

impl Keyed for NamesFind {
    fn key(&self) -> &str {
        COMMAND_NAMES_FIND
    }
}

fn limit_of(limit: u32) -> usize {
    (match limit {
        0 => PAGE_MAX,
        n => n.min(PAGE_MAX),
    }) as usize
}

fn place_of(cursor: &str) -> Result<usize, Refusal> {
    if cursor.is_empty() {
        return Ok(0);
    }
    cursor
        .parse()
        .map_err(|_| refuse("bad-arguments", 400, "the cursor is not one of this module"))
}

impl Handler<HostUnit> for NamesFind {
    fn run<'a>(&'a self, unit: &'a HostUnit, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            let what = &sent.command().what;
            let mut got = text_args(&what.args, &NAMES_FIND_ARGS)?;
            no_expect(what)?;
            let needle = got.remove("text").unwrap_or_default().to_lowercase();
            let limit = match got.remove("limit").as_deref() {
                None | Some("") => 0,
                Some(n) => n
                    .parse::<u32>()
                    .map_err(|_| bad("`limit` is a whole number"))?,
            };
            let from = place_of(&got.remove("cursor").unwrap_or_default())?;
            // the candidates: the accounts of the cards whose name has the text; each person is then judged by its DISPLAY name
            let mut accounts: Vec<String> = Vec::new();
            let mut after: Option<String> = None;
            loop {
                let page = unit
                    .project_find(
                        PROJECTION,
                        PROFILE,
                        &Match::Text(needle.clone()),
                        after.as_deref(),
                        BATCH,
                    )
                    .await?;
                for row in &page.rows {
                    if let Some(account) = first(row, "describes").filter(|a| !accounts.contains(a))
                    {
                        accounts.push(account);
                    }
                }
                match page.next {
                    Some(next) => after = Some(next),
                    None => break,
                }
            }
            let mut rows: Vec<PersonName> = Vec::new();
            for account in accounts {
                let Some(found) = person(unit, &account).await? else {
                    continue;
                };
                if !found.name.to_lowercase().contains(&needle) {
                    continue;
                }
                let (Ok(reference), Some(display)) = (
                    Reference::parse(&found.account),
                    DisplayName::new(&found.name),
                ) else {
                    continue;
                };
                rows.push(PersonName::new(reference, display));
            }
            rows.sort_by_cached_key(|r| (r.name().text().to_lowercase(), r.person().canonical()));
            let total = rows.len();
            let page: Vec<PersonName> = rows.into_iter().skip(from).take(limit_of(limit)).collect();
            let end = from.saturating_add(page.len());
            let next = (end < total).then(|| PageCursor(end.to_string()));
            let mut done = Applied::default();
            done.text = PersonNamesPage::new(page, next).encode();
            Ok(done)
        })
    }
}
