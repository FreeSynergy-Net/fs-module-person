//! The two computed forms of the persons on the host: the list of persons and the record of one.
//!
//! Pattern: Strategy (two [`PageSource`] objects over the persons query `known`). Deviation: none. The rules are the ones of `people.rs` (the
//! old service): the list has the scope `all`, a person is the ACCOUNT (never a profile), its record holds `id`, `type`, the `name` where one
//! is shown and the `mark` of an AI; an id that is no person this reader sees, a profile id and a malformed one answer the SAME empty
//! page, so nobody learns which it was. The reader is the unit's: a profile it may not see names nobody, and the host lets only a person
//! reach a computed form (an AI, a bot, a neighbour or a module seat is refused before this runs).

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use async_trait::async_trait;
use fs_kernel_interfaces::decision::Answer;
use fs_kernel_interfaces::forms::MARK_CHANNEL;
use fs_kernel_interfaces::module::{Page, PageQuery, RecordView, Refusal, Value};
use fs_object_host::{HostUnit, PageSource};
use fs_person::NAME;

use super::persons::{PersonView, known};
use crate::forms::{PAGE_MAX, SCOPE_ALL, refuse};

/// The form of the list of persons.
pub const FORM_PERSONS: &str = "persons@1.0.0";
/// The form of one person (the scope is its account id).
pub const FORM_PERSON: &str = "person@1.0.0";

/// The list of the persons the reader sees.
pub struct PeopleList;
/// One person, the scope is its account id.
pub struct OnePerson;

fn limit_of(limit: u32) -> usize {
    (match limit {
        0 => PAGE_MAX,
        n => n.min(PAGE_MAX),
    }) as usize
}

/// The place a cursor of this module says (empty = the start); anything else is `bad-arguments`.
fn place_of(cursor: &str) -> Result<usize, Refusal> {
    if cursor.is_empty() {
        return Ok(0);
    }
    cursor
        .parse()
        .map_err(|_| refuse("bad-arguments", 400, "the cursor is not one of this module"))
}

fn record_of(person: &PersonView) -> RecordView {
    let mut view = RecordView::default();
    view.id.clone_from(&person.account);
    view.values = vec![Value::new("id", &view.id), Value::new("type", "Person")];
    if let Some(name) = &person.name {
        view.values.push(Value::new(NAME, name));
    }
    if person.agent == Answer::Yes {
        view.values.push(Value::new(MARK_CHANNEL, "core.ai"));
    }
    view
}

#[async_trait(?Send)]
impl PageSource for PeopleList {
    fn form(&self) -> &str {
        FORM_PERSONS
    }

    async fn page(&self, unit: &HostUnit, q: &PageQuery) -> Result<Page, Refusal> {
        if !(q.scope.is_empty() || q.scope == SCOPE_ALL) {
            let why = format!("the list of persons has the scope {SCOPE_ALL:?}");
            return Err(refuse("unknown-scope", 404, why));
        }
        let from = place_of(&q.cursor)?;
        let all = known(unit).await?;
        let total = all.len();
        let mut page = Page::default();
        page.records = all
            .iter()
            .skip(from)
            .take(limit_of(q.limit))
            .map(record_of)
            .collect();
        let end = from.saturating_add(page.records.len());
        if end < total {
            page.next = end.to_string();
        }
        page.total = u64::try_from(total).ok();
        Ok(page)
    }
}

#[async_trait(?Send)]
impl PageSource for OnePerson {
    fn form(&self) -> &str {
        FORM_PERSON
    }

    async fn page(&self, unit: &HostUnit, q: &PageQuery) -> Result<Page, Refusal> {
        let mut page = Page::default();
        if let Some(person) = known(unit).await?.iter().find(|p| p.account == q.scope) {
            page.records = vec![record_of(person)];
            page.total = Some(1);
        }
        Ok(page)
    }
}
