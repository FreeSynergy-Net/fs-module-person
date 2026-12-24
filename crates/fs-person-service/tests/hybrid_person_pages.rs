//! S3 of CUT-person-hybrid: the two computed forms of the persons (`persons@1.0.0`, `person@1.0.0`) as page sources of the host. Pattern:
//! Conformance kit ("golden" rows of the old contract: scope, order, paging, same empty page for anything that is no person, the mark).
#![allow(clippy::result_large_err)]

mod at_support;
mod common;

use common::host_world::{CREATE, KIND, World, describing, rt, world};
use fs_kernel_interfaces::module::{Page, PageQuery};
use fs_object_host::PageSource as _;
use fs_person_service::natives::{FORM_PERSON, FORM_PERSONS, OnePerson, PeopleList};

fn query(form: &str, scope: &str, cursor: &str, limit: u32) -> PageQuery {
    let mut q = PageQuery::default();
    q.form = form.into();
    q.scope = scope.into();
    q.cursor = cursor.into();
    q.limit = limit;
    q
}

fn list(w: &World, cursor: &str, limit: u32) -> Result<Page, String> {
    rt().block_on(PeopleList.page(&w.unit, &query(FORM_PERSONS, "", cursor, limit)))
        .map_err(|e| format!("{e:?}"))
}

fn one(w: &World, scope: &str) -> Page {
    rt().block_on(OnePerson.page(&w.unit, &query(FORM_PERSON, scope, "", 0)))
        .expect("a page")
}

fn value<'a>(page: &'a Page, at: usize, path: &str) -> Option<&'a str> {
    page.records[at]
        .values
        .iter()
        .find(|v| v.path == path)
        .map(|v| v.text.as_str())
}

#[test]
fn the_list_shows_me_with_its_name_type_and_no_mark() {
    let w = world(false);
    let me = w.run(CREATE, &[("name", "Ada")]).unwrap().record;
    let page = list(&w, "", 0).unwrap();
    assert_eq!((page.records.len(), page.total), (1, Some(1)));
    assert_eq!(page.records[0].id, me);
    assert_eq!(value(&page, 0, "type"), Some("Person"));
    assert_eq!(value(&page, 0, "name"), Some("Ada"));
    assert_eq!(value(&page, 0, "mark"), None, "a human has no mark");
}

#[test]
fn an_account_the_profiles_describe_is_a_person_and_an_ai_carries_the_mark() {
    let w = world(true);
    let account = "urn:uuid:00000000-0000-0000-0000-0000000000a1";
    let id = describing(&w, "Bot", account);
    let seen = w.revision(&id);
    w.run_on_with(
        KIND,
        &id,
        Some(&seen),
        &[("to", "core.ai"), ("reason", "x")],
    )
    .unwrap();
    let page = list(&w, "", 0).unwrap();
    let at = page.records.iter().position(|r| r.id == account).unwrap();
    assert_eq!(value(&page, at, "name"), Some("Bot"));
    assert_eq!(value(&page, at, "mark"), Some("core.ai"));
}

#[test]
fn paging_gives_the_cursor_and_the_total_and_a_bad_cursor_is_refused() {
    let w = world(true);
    for (n, name) in ["Ada", "Bea", "Cy"].iter().enumerate() {
        describing(
            &w,
            name,
            &format!("urn:uuid:00000000-0000-0000-0000-00000000000{n}"),
        );
    }
    let first = list(&w, "", 2).unwrap();
    assert_eq!((first.records.len(), first.total), (2, Some(4)));
    assert_eq!(first.next, "2");
    let rest = list(&w, &first.next, 2).unwrap();
    assert_eq!(rest.records.len(), 2);
    assert_eq!(rest.next, "", "the end has no cursor");
    assert!(
        list(&w, "not-a-number", 2)
            .unwrap_err()
            .contains("bad-arguments")
    );
}

#[test]
fn the_list_has_the_one_scope_all() {
    let w = world(true);
    let q = query(FORM_PERSONS, "somebody", "", 0);
    let said = rt().block_on(PeopleList.page(&w.unit, &q)).unwrap_err();
    assert!(format!("{said:?}").contains("unknown-scope"));
    let all = rt().block_on(PeopleList.page(&w.unit, &query(FORM_PERSONS, "all", "", 0)));
    assert!(all.is_ok());
}

#[test]
fn one_person_by_account_and_the_same_empty_page_for_everything_else() {
    let w = world(false);
    let me = w.run(CREATE, &[("name", "Ada")]).unwrap().record;
    let profile = w.profile("Loose");
    assert_eq!(one(&w, &me).records.len(), 1);
    assert_eq!(one(&w, &me).total, Some(1));
    for scope in [
        profile.as_str(),
        "urn:uuid:00000000-0000-0000-0000-0000000000ff",
        "not-an-id",
        "",
    ] {
        let page = one(&w, scope);
        assert!(page.records.is_empty() && page.total.is_none(), "{scope:?}");
    }
}
