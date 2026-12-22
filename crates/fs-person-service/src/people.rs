//! The two forms of the kind `people`: the list of the persons and the record of one.
//!
//! Pattern: Strategy (two more [`ServedForm`] objects) – they hold records of type `Person` only, never a profile. Any id that is
//! no person of this module (a profile, an unknown or malformed text) and a person this asker may not be told give the SAME empty
//! page, so nobody learns which it was. Deviation: none.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_kernel_interfaces::forms::MARK_CHANNEL;
use fs_kernel_interfaces::module::{Page, PageQuery, RecordView, Refusal, Value};
use fs_kernel_interfaces::object::{ConditionMaker, Registry, Reply};
use fs_kernel_types::{BasicValue as _, CheckedName as _};
use fs_person::{NAME, Naming, Person, PersonRepo};

use crate::forms::{SCOPE_ALL, broken, refuse};
use crate::pages::{ServedForm, limit_of, place_of};
use crate::viewer::Viewer;

/// The persons (`rows@1.1`, type `Person`).
pub(crate) struct PeopleForm;
/// One person, the scope is its account id (`single-record@1.3`, type `Person`).
pub(crate) struct PersonForm;

impl<R: PersonRepo> ServedForm<R> for PeopleForm {
    fn page<'a>(
        &'a self,
        repo: &'a R,
        q: &'a PageQuery,
        viewer: &'a Viewer<'a>,
    ) -> Reply<'a, Page> {
        Box::pin(people_page(repo, q, viewer))
    }

    fn leaves<'a>(
        &self,
        search: &'a Registry<dyn ConditionMaker>,
    ) -> Option<&'a Registry<dyn ConditionMaker>> {
        Some(search)
    }
}

impl<R: PersonRepo> ServedForm<R> for PersonForm {
    fn page<'a>(
        &'a self,
        repo: &'a R,
        q: &'a PageQuery,
        viewer: &'a Viewer<'a>,
    ) -> Reply<'a, Page> {
        Box::pin(person_page(repo, &q.scope, viewer))
    }
}

/// The record of `person` for this asker: `id`, `type`, `name` (if one is written down) and `mark` (an AI). `None` = not for
/// this asker.
async fn record_of<R: PersonRepo + ?Sized>(
    repo: &R,
    person: &Person,
    viewer: &Viewer<'_>,
) -> Result<Option<RecordView>, Refusal> {
    // A person the asker may read as a whole (a neighbour reads the published kind) is shown with its name.
    let shown = viewer.may_show_person(&person.account().canonical());
    let name = match person.naming(|p| shown || viewer.may_name(p)) {
        Naming::Withheld => return Ok(None),
        Naming::Named(name) => Some(name),
        Naming::Unnamed => None,
    };
    let mut view = RecordView::default();
    view.id = person.account().canonical();
    view.values = vec![Value::new("id", &view.id), Value::new("type", "Person")];
    if let Some(name) = name {
        view.values.push(Value::new(NAME, name.as_str()));
    }
    if let Some(mark) = person.mark(repo).await.map_err(|e| broken(&e))? {
        view.values.push(Value::new(MARK_CHANNEL, mark.as_str()));
    }
    Ok(Some(view))
}

async fn people_page<R: PersonRepo + ?Sized>(
    repo: &R,
    q: &PageQuery,
    viewer: &Viewer<'_>,
) -> Result<Page, Refusal> {
    if !(q.scope.is_empty() || q.scope == SCOPE_ALL) {
        let why = format!("the list of persons has the scope {SCOPE_ALL:?}");
        return Err(refuse("unknown-scope", 404, why));
    }
    let from = place_of(&q.cursor)?;
    let mut records = Vec::new();
    for person in Person::known(repo).await.map_err(|e| broken(&e))? {
        records.extend(record_of(repo, &person, viewer).await?);
    }
    // in the order of what is shown, never of what is not
    records.sort_by_cached_key(|r| {
        let name = r.values.iter().find(|v| v.path == NAME);
        (name.map(|v| v.text.to_lowercase()), r.id.clone())
    });
    let total = records.len();
    let mut page = Page::default();
    page.records = records
        .into_iter()
        .skip(from)
        .take(limit_of(q.limit))
        .collect();
    let end = from.saturating_add(page.records.len());
    if end < total {
        page.next = end.to_string();
    }
    page.total = u64::try_from(total).ok();
    Ok(page)
}

async fn person_page<R: PersonRepo + ?Sized>(
    repo: &R,
    scope: &str,
    viewer: &Viewer<'_>,
) -> Result<Page, Refusal> {
    let known = Person::known(repo).await.map_err(|e| broken(&e))?;
    let mut page = Page::default();
    if let Some(person) = known.iter().find(|p| p.account().canonical() == scope)
        && let Some(record) = record_of(repo, person, viewer).await?
    {
        page.records = vec![record];
        page.total = Some(1);
    }
    Ok(page)
}
