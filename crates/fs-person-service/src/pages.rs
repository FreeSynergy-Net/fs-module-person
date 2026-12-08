//! The pages of the module: the form `me`, the lists `rows` and `tiles` and the single record.
//!
//! Pattern: Strategy in a Registry ("Replace Conditional with Polymorphism") – one [`ServedForm`] object per form the module draws;
//! `page` is a lookup by `name@major.minor`, a new form is a new object and one line of [`served_forms`]. Each reads through the
//! ports and projects (`rows.rs`); the check of rights stays in `Guarded`. Deviation: before any read each page asks the rules once whether
//! this context may read at all (`RightsRules::hidden` of the whole context), so a caller who may not (a bot, another person) makes
//! no read of the store and sees no total: an unknown id and a known one look the same to them. Under `AllowAll` rules (a test) it
//! reads, as the wrapper would.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_interfaces::forms::{MARK_CHANNEL, parse_key};
use fs_interfaces::module::{
    Context, HiddenReason, Page, PageQuery, RecordView, Refusal, RightsRules, Value,
};
use fs_interfaces::object::{Keyed, Registry, Reply};
use fs_objects::ObjectId;
use fs_person::{Anchor, NAME, PersonRepo, Profile, list_page, list_total};

use crate::commands::{COMMAND_DELETE, COMMAND_PROFILE_CREATE, COMMAND_UPDATE};
use crate::forms::{
    FORM_ME, FORM_RECORD, FORM_ROWS, FORM_TILES, PAGE_MAX, SCOPE_ALL, broken, refuse,
};
use crate::rows::{me_record, profile_record, profile_records, put_mark};

/// Whether `rules` refuse this context every read (nothing is read for it).
pub(crate) fn refused(rules: &dyn RightsRules, cx: &Context) -> Option<HiddenReason> {
    rules.hidden(cx, "", "")
}

/// Pattern: Strategy – draws ONE form of the module ([`Keyed::key`] = `name@major.minor`, the patch does not count). It never
/// checks rights (`PersonCore::page` asked the rules before).
pub(crate) trait ServedForm<R>: Keyed {
    /// The page `q` asks for, from `repo`.
    fn page<'a>(&'a self, repo: &'a R, q: &'a PageQuery) -> Reply<'a, Page>;
}

/// The forms of the module, by `name@major.minor`.
pub(crate) type ServedForms<R> = Registry<dyn ServedForm<R>>;

/// The key of the registry for a form `name@x.y` or `name@x.y.z`; `None` if the text is no form.
fn key_of(form: &str) -> Option<String> {
    let (name, v) = parse_key(form)?;
    Some(format!("{name}@{}.{}", v.major, v.minor))
}

/// `me@1.0`: the one person.
struct MeForm(String);
/// The profiles as a set: `rows@1.1` and `tiles@1.1` are two objects, the same records, drawn differently.
struct ListForm(String);
/// `single-record@1.3`: one profile as a whole, or the anchor for its own id.
struct RecordForm(String);

impl Keyed for MeForm {
    fn key(&self) -> &str {
        &self.0
    }
}

impl Keyed for ListForm {
    fn key(&self) -> &str {
        &self.0
    }
}

impl Keyed for RecordForm {
    fn key(&self) -> &str {
        &self.0
    }
}

impl<R: PersonRepo> ServedForm<R> for MeForm {
    fn page<'a>(&'a self, repo: &'a R, _: &'a PageQuery) -> Reply<'a, Page> {
        Box::pin(me_page(repo))
    }
}

impl<R: PersonRepo> ServedForm<R> for ListForm {
    fn page<'a>(&'a self, repo: &'a R, q: &'a PageQuery) -> Reply<'a, Page> {
        Box::pin(rows_page(repo, q))
    }
}

impl<R: PersonRepo> ServedForm<R> for RecordForm {
    fn page<'a>(&'a self, repo: &'a R, q: &'a PageQuery) -> Reply<'a, Page> {
        Box::pin(record_page(repo, &q.scope))
    }
}

/// Pattern: Decorator – an older minor of a form, served beside the new one: the same page without the channel `mark`, which
/// that minor does not have. The catalog declares the newest minor only; a frontend that asks the older one is still answered.
struct Unmarked<F>(String, F);

impl<F: Send + Sync> Keyed for Unmarked<F> {
    fn key(&self) -> &str {
        &self.0
    }
}

impl<R: PersonRepo, F: ServedForm<R> + Send + Sync> ServedForm<R> for Unmarked<F> {
    fn page<'a>(&'a self, repo: &'a R, q: &'a PageQuery) -> Reply<'a, Page> {
        let newer = self.1.page(repo, q);
        Box::pin(async move {
            let mut page = newer.await?;
            for record in &mut page.records {
                record.values.retain(|v| v.path != MARK_CHANNEL);
            }
            Ok(page)
        })
    }
}

/// Every form of the module: the ONE place of registration.
pub(crate) fn served_forms<R: PersonRepo + 'static>() -> ServedForms<R> {
    let key = |form| key_of(form).expect("the form constants are `name@x.y.z`");
    let all: [Box<dyn ServedForm<R>>; 6] = [
        Box::new(MeForm(key(FORM_ME))),
        Box::new(ListForm(key(FORM_ROWS))),
        Box::new(ListForm(key(FORM_TILES))),
        Box::new(RecordForm(key(FORM_RECORD))),
        Box::new(Unmarked(key("rows@1.0.0"), ListForm(key(FORM_ROWS)))),
        Box::new(Unmarked(
            key("single-record@1.2.0"),
            RecordForm(key(FORM_RECORD)),
        )),
    ];
    let mut forms = ServedForms::new();
    for one in all {
        forms
            .register(one)
            .expect("the form keys are different, non-empty constants");
    }
    forms
}

/// The object that draws `form`, or `unknown-form` with the forms there are.
pub(crate) fn served<'a, R>(
    forms: &'a ServedForms<R>,
    form: &str,
) -> Result<&'a dyn ServedForm<R>, Refusal> {
    key_of(form).and_then(|key| forms.get(&key)).ok_or_else(|| {
        let draws: Vec<&str> = forms.keys().collect();
        let why = format!("this module draws {}", draws.join(", "));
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

/// The id a scope names: `urn:uuid:<uuid>` (as in the rows) or the bare UUID.
pub(crate) fn profile_id(scope: &str) -> Option<ObjectId> {
    scope
        .strip_prefix("urn:uuid:")
        .unwrap_or(scope)
        .parse()
        .ok()
}

async fn record_page<R: PersonRepo + ?Sized>(repo: &R, scope: &str) -> Result<Page, Refusal> {
    let Some(id) = profile_id(scope) else {
        let why = "the scope of a single profile is the id of the profile (urn:uuid:...)";
        return Err(refuse("unknown-scope", 404, why));
    };
    let me: Option<Anchor> = repo.me().await.map_err(|e| broken(&e))?;
    // The anchor is a person too: the read door of kind `Person` covers its id. Only a STORED anchor, and nothing to run.
    if let Some(anchor) = me.as_ref().filter(|a| a.id == id) {
        let mut page = Page::default();
        // the name is a field of the record: whoever may not read the record gets neither (asked above, `PersonCore::page`)
        let mut record = me_record(anchor);
        if let Some(name) = anchor.name(repo).await.map_err(|e| broken(&e))? {
            record.values.push(Value::new(NAME, &name));
        }
        page.records = vec![record];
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
    page.total = Some(u64::from(!page.records.is_empty()));
    Ok(page)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use fs_objects::TursoStore;
    use fs_person::PersonStore;
    use serde_json::Value;

    use super::{key_of, served_forms};

    #[test]
    fn every_form_of_the_file_is_served_and_beside_it_only_the_older_minors() {
        let file: Value =
            serde_json::from_str(include_str!("../../../catalog/forms.json")).unwrap();
        let declared: BTreeSet<String> = file
            .as_array()
            .unwrap()
            .iter()
            .map(|f| {
                let (name, version) = (f["name"].as_str(), f["version"].as_str());
                key_of(&format!("{}@{}", name.unwrap(), version.unwrap())).unwrap()
            })
            .collect();
        let forms = served_forms::<PersonStore<TursoStore>>();
        let served: BTreeSet<String> = forms.keys().map(str::to_owned).collect();
        let mut want = declared;
        want.extend(["rows@1.0", "single-record@1.2"].map(str::to_owned));
        assert_eq!(served, want);
    }
}
