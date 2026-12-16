//! The pages of the module: the form `me`, the lists `rows` and `tiles` and the single record.
//!
//! Pattern: Strategy in a Registry ("Replace Conditional with Polymorphism") – one [`ServedForm`] object per form the module draws,
//! registered under the type of its source and `name@major.minor` ([`ServedKey`]); which one answers is the one rule of the contract
//! ([`PageQuery::pick`]), a new form is a new object and one line of [`served_forms`]. Deviation of the registry: it is a list in
//! the order of declaration, because `pick` gives an asker without a type the first one. Each reads through the
//! ports and projects (`rows.rs`); the check of rights stays in `Guarded`. Deviation: before any read each page asks the rules once whether
//! this context may read at all (`RightsRules::hidden` of the whole context), so a caller who may not (a bot, another person) makes
//! no read of the store and sees no total: an unknown id and a known one look the same to them. Under `AllowAll` rules (a test) it
//! reads, as the wrapper would.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_kernel_interfaces::module::{
    Context, HiddenReason, Page, PageQuery, RecordView, Refusal, RightsRules, ServedKey, TargetType,
};
use fs_kernel_interfaces::object::{ConditionMaker, Registry, Reply};
use fs_objects::ObjectId;
use std::sync::Arc;

use fs_person::{Anchor, PROFILE, PersonRepo, Profile, list_page, list_total};
use fs_person_ai::AiCatalogs;

use crate::ai_form::{AiChoicesForm, AiSettingsForm};
use crate::commands::{COMMAND_DELETE, COMMAND_ME_CHOOSE, COMMAND_PROFILE_CREATE, COMMAND_UPDATE};
use crate::facts_form::FactsForm;
use crate::forms::{
    FORM_AI_CHOICES, FORM_AI_SETTINGS, FORM_ME, FORM_RECORD, FORM_ROWS, FORM_TILES, KIND_AI_CHOICE,
    KIND_PERSON, KIND_PERSON_FACTS, PAGE_MAX, SCOPE_ALL, broken, refuse,
};
use crate::mine::describing_me;
use crate::people::{PeopleForm, PersonForm};
use crate::rows::{me_record, profile_record, profile_records, put_mark};
use crate::unmarked::Unmarked;
use crate::viewer::Viewer;

/// Whether `rules` refuse this context every read (nothing is read for it).
pub(crate) fn refused(rules: &dyn RightsRules, cx: &Context) -> Option<HiddenReason> {
    rules.hidden(cx, "", "")
}

/// Pattern: Strategy – draws ONE form of the module. It never checks rights (`PersonCore::page` asked the rules before).
pub(crate) trait ServedForm<R> {
    /// The page `q` asks for, from `repo`.
    fn page<'a>(&'a self, repo: &'a R, q: &'a PageQuery, viewer: &'a Viewer<'a>)
    -> Reply<'a, Page>;

    /// The filter leaves of this form, of those the module has (`search`); the default takes no `where`.
    fn leaves<'a>(
        &self,
        _search: &'a Registry<dyn ConditionMaker>,
    ) -> Option<&'a Registry<dyn ConditionMaker>> {
        None
    }
}

/// One registered form: under what it is served, and who draws it.
pub(crate) struct Served<R> {
    pub(crate) key: ServedKey,
    pub(crate) form: Box<dyn ServedForm<R>>,
}

/// The forms of the module, in the order of declaration (`catalog/forms.json`, then the older minors).
pub(crate) type ServedForms<R> = Vec<Served<R>>;

/// `me@1.0`: the one person.
struct MeForm;
/// The profiles as a set: `rows@1.1` and `tiles@1.1`, the same records, drawn differently.
struct ListForm;
/// `single-record@1.3`: one profile as a whole, or the anchor for its own id.
struct RecordForm;

impl<R: PersonRepo> ServedForm<R> for MeForm {
    fn page<'a>(&'a self, repo: &'a R, _: &'a PageQuery, _: &'a Viewer<'a>) -> Reply<'a, Page> {
        Box::pin(me_page(repo))
    }
}

impl<R: PersonRepo> ServedForm<R> for ListForm {
    fn page<'a>(&'a self, repo: &'a R, q: &'a PageQuery, _: &'a Viewer<'a>) -> Reply<'a, Page> {
        Box::pin(rows_page(repo, q))
    }
}

impl<R: PersonRepo> ServedForm<R> for RecordForm {
    fn page<'a>(&'a self, repo: &'a R, q: &'a PageQuery, _: &'a Viewer<'a>) -> Reply<'a, Page> {
        Box::pin(record_page(repo, &q.scope))
    }
}

/// Every form of the module: the ONE place of registration.
pub(crate) fn served_forms<R: PersonRepo + 'static>(catalogs: &Arc<AiCatalogs>) -> ServedForms<R> {
    fn under<R>(source: &str, form: &str, draws: impl ServedForm<R> + 'static) -> Served<R> {
        let key = TargetType::parse(source).and_then(|t| ServedKey::new(t, form));
        Served {
            key: key.expect("the types and form constants are well formed"),
            form: Box::new(draws),
        }
    }
    vec![
        under(KIND_PERSON, FORM_ME, MeForm),
        under(PROFILE, FORM_ROWS, ListForm),
        under(PROFILE, FORM_TILES, ListForm),
        under(PROFILE, FORM_RECORD, RecordForm),
        under(KIND_PERSON, FORM_ROWS, PeopleForm),
        under(KIND_PERSON, FORM_RECORD, PersonForm),
        under(PROFILE, FORM_AI_SETTINGS, AiSettingsForm),
        under(
            KIND_AI_CHOICE,
            FORM_AI_CHOICES,
            AiChoicesForm(catalogs.clone()),
        ),
        under(PROFILE, "rows@1.0.0", Unmarked(ListForm)),
        under(PROFILE, "single-record@1.2.0", Unmarked(RecordForm)),
        // A form of the read link between modules only: no host draws it, so `catalog/forms.json` does not declare it.
        under(KIND_PERSON_FACTS, FORM_RECORD, FactsForm),
    ]
}

/// The form that answers `q` (type and form, [`PageQuery::pick`]), or `unknown-form`.
pub(crate) fn served<'a, R>(
    forms: &'a ServedForms<R>,
    q: &PageQuery,
) -> Result<&'a Served<R>, Refusal> {
    q.pick(forms.iter().map(|s| (&s.key, s))).ok_or_else(|| {
        let why = "this module does not draw this form for this type";
        refuse("unknown-form", 404, why)
    })
}

async fn me_page<R: PersonRepo + ?Sized>(repo: &R) -> Result<Page, Refusal> {
    let me = repo.me().await.map_err(|e| broken(&e))?;
    let mut page = Page::default();
    page.total = Some(u64::from(me.is_some()));
    // the set may "create" while there is no "me"; the one record has nothing to run
    if me.is_none() {
        page.may = vec![crate::forms::COMMAND_CREATE.to_owned()];
    }
    page.records = me.iter().map(me_record).collect();
    Ok(page)
}

pub(crate) fn limit_of(limit: u32) -> usize {
    (match limit {
        0 => PAGE_MAX,
        n => n.min(PAGE_MAX),
    }) as usize
}

/// The place a cursor of this module says (empty = the start); anything else is `bad-arguments`.
pub(crate) fn place_of(cursor: &str) -> Result<usize, Refusal> {
    if cursor.is_empty() {
        return Ok(0);
    }
    cursor
        .parse()
        .map_err(|_| refuse("bad-arguments", 400, "the cursor is not one of this module"))
}

async fn rows_page<R: PersonRepo + ?Sized>(repo: &R, q: &PageQuery) -> Result<Page, Refusal> {
    if !(q.scope.is_empty() || q.scope == SCOPE_ALL) {
        let why = format!(
            "the list of profiles has the scope {SCOPE_ALL:?}, not {:?}",
            q.scope
        );
        return Err(refuse("unknown-scope", 404, why));
    }
    let from = place_of(&q.cursor)?;
    let me = repo.me().await.map_err(|e| broken(&e))?;
    let listing = list_page(repo, from, limit_of(q.limit))
        .await
        .map_err(|e| broken(&e))?;
    let total = list_total(repo).await.map_err(|e| broken(&e))?;
    let mut page = Page::default();
    page.records = profile_records(&listing.profiles, me.as_ref());
    mark(repo, &listing.profiles, &mut page.records).await?;
    offer(repo, &mut page);
    offer_choice(repo, &mut page).await?;
    page.total = u64::try_from(total).ok();
    page.next = listing.next.map(|n| n.to_string()).unwrap_or_default();
    Ok(page)
}

/// Marks `records`, which are the records of `profiles` in the same order.
async fn mark<R: PersonRepo + ?Sized>(
    repo: &R,
    profiles: &[Profile],
    records: &mut [RecordView],
) -> Result<(), Refusal> {
    for (profile, record) in profiles.iter().zip(records) {
        let found = profile.mark(repo).await.map_err(|e| broken(&e))?;
        put_mark(record, found.as_ref());
    }
    Ok(())
}

/// What this module offers on a page: a new profile on the set, change and delete on every record. The wrapper (`Guarded`) strikes
/// what the person may not do; the sample data is read only, so it offers nothing.
fn offer<R: PersonRepo + ?Sized>(repo: &R, page: &mut Page) {
    if repo.is_sample() {
        return;
    }
    page.may = vec![COMMAND_PROFILE_CREATE.to_owned()];
    for record in &mut page.records {
        record.may = vec![COMMAND_UPDATE.to_owned(), COMMAND_DELETE.to_owned()];
    }
}

/// `person.me.choose` on every profile, but only while no profile describes "me" (the module's fact "nobody describes me", told through what it offers: a declared form has no field for it, and the contract has no field state). The wrapper
/// strikes it for whoever may not (it is the person's own act).
async fn offer_choice<R: PersonRepo + ?Sized>(repo: &R, page: &mut Page) -> Result<(), Refusal> {
    if repo.is_sample() || page.records.is_empty() || !describing_me(repo).await?.is_empty() {
        return Ok(());
    }
    if repo.me().await.map_err(|e| broken(&e))?.is_none() {
        return Ok(());
    }
    for record in &mut page.records {
        record.may.push(COMMAND_ME_CHOOSE.to_owned());
    }
    Ok(())
}

/// The id a scope names: `urn:uuid:<uuid>` (as in the rows) or the bare UUID.
pub(crate) fn profile_id(scope: &str) -> Option<ObjectId> {
    scope
        .strip_prefix("urn:uuid:")
        .unwrap_or(scope)
        .parse()
        .ok()
}

async fn record_page<R: PersonRepo + ?Sized>(repo: &R, scope: &str) -> Result<Page, Refusal> {
    let me: Option<Anchor> = repo.me().await.map_err(|e| broken(&e))?;
    let Some(id) = profile_id(scope) else {
        // The first start reads the form `me` of a store that has no "me" yet: nothing exists to name, so the answer is the EMPTY page
        // (the form opens and the person types the name), never a refusal. Once "me" exists a scope that is no id stays unknown.
        if me.is_none() {
            let mut page = Page::default();
            page.total = Some(0);
            return Ok(page);
        }
        let why = "the scope of a single profile is the id of the profile (urn:uuid:...)";
        return Err(refuse("unknown-scope", 404, why));
    };
    // The anchor is a person too: the read door of kind `Person` covers its id. Only a STORED anchor, and nothing to run.
    if let Some(anchor) = me.as_ref().filter(|a| a.id == id) {
        let mut page = Page::default();
        page.records = vec![me_record(anchor)];
        page.total = Some(1);
        return Ok(page);
    }
    let found = repo.get(id).await.map_err(|e| broken(&e))?;
    let mut page = Page::default();
    page.records = found
        .iter()
        .map(|p| profile_record(p, me.as_ref()))
        .collect();
    mark(repo, found.as_slice(), &mut page.records).await?;
    offer(repo, &mut page);
    offer_choice(repo, &mut page).await?;
    page.total = Some(u64::from(!page.records.is_empty()));
    Ok(page)
}

#[cfg(test)]
#[path = "pages_tests.rs"]
mod tests;
