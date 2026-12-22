//! The form of the kind `PersonFacts`: what the module says about one person, as a record a neighbour can read.
//!
//! Pattern: Strategy (one more [`ServedForm`] object) – the same answer as the command `person.facts` (`fs_person::facts_about`, ONE
//! function for both, `facts_wire::to_text` the one place for the words), made a record because a read link carries no command. The scope is the id of the record (`facts:` and
//! the account of the person). A scope that names no person of this module (a profile, an unknown or malformed id) gives the
//! empty page, never a record with `unknown`, so nobody learns which it was and no record of a stranger is invented. Deviation:
//! none.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_kernel_interfaces::module::{Page, PageQuery, RecordView, Refusal, Value};
use fs_kernel_interfaces::object::Reply;
use fs_kernel_types::{BasicValue as _, Reference};
use fs_person::{Person, PersonRepo, facts_about};

use crate::forms::{FACTS_ID_PREFIX, FACTS_VALUE, KIND_PERSON_FACTS, broken};
use crate::pages::ServedForm;
use crate::viewer::Viewer;
use fs_kernel_person_directory::facts_wire::to_text;

/// One person's facts, the scope is the id of the record (`single-record@1.3`, type `PersonFacts`).
pub(crate) struct FactsForm;

impl<R: PersonRepo> ServedForm<R> for FactsForm {
    fn page<'a>(&'a self, repo: &'a R, q: &'a PageQuery, _: &'a Viewer<'a>) -> Reply<'a, Page> {
        Box::pin(facts_page(repo, &q.scope))
    }
}

async fn facts_page<R: PersonRepo + ?Sized>(repo: &R, scope: &str) -> Result<Page, Refusal> {
    let mut page = Page::default();
    let account = scope
        .strip_prefix(FACTS_ID_PREFIX)
        .and_then(|a| Reference::parse(a).ok());
    let Some(account) = account else {
        return Ok(page);
    };
    let known = Person::known(repo).await.map_err(|e| broken(&e))?;
    if !known.iter().any(|p| *p.account() == account) {
        return Ok(page);
    }
    let facts = facts_about(repo, &account).await.map_err(|e| broken(&e))?;
    let mut view = RecordView::default();
    view.id = format!("{FACTS_ID_PREFIX}{}", account.canonical());
    view.values = vec![
        Value::new("id", &view.id),
        Value::new("type", KIND_PERSON_FACTS),
        Value::new(FACTS_VALUE, &to_text(&facts)),
    ];
    page.records = vec![view];
    page.total = Some(1);
    Ok(page)
}
