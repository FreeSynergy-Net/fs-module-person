//! S3 of CUT-person-hybrid: `people.names.get` and `people.names.find` as natives over the host's PROJECTION. Pattern: Conformance kit
//! (the rows of the old contract: the same refusal for everything absent, the DISPLAY name decides a find, paging, only name, account and mark).
#![allow(clippy::result_large_err)]

mod at_support;
mod common;

use common::host_world::{CREATE, KIND, NAMES_FIND, NAMES_GET, World, describing, world};
use fs_kernel_interfaces::module::Applied;
use fs_kernel_interfaces::module::Refusal;

fn get(w: &World, reference: &str) -> Result<Applied, Refusal> {
    w.run(NAMES_GET, &[("ref", reference)])
}

fn find(w: &World, text: &str, limit: &str, cursor: &str) -> Applied {
    w.run(
        NAMES_FIND,
        &[("text", text), ("limit", limit), ("cursor", cursor)],
    )
    .expect("a page")
}

#[test]
fn get_answers_the_name_and_the_agent_mark_of_me_and_nothing_else() {
    let w = world(false);
    let me = w.run(CREATE, &[("name", "Ada")]).unwrap().record;
    let said = get(&w, &me).expect("an answer").text;
    assert!(said.contains("Ada") && said.contains(&me), "{said}");
    for hidden in ["emails", "phones", "notes", "organizations"] {
        assert!(!said.contains(hidden), "{said}");
    }
}

#[test]
fn an_unknown_account_a_bad_ref_and_a_person_without_a_name_are_refused_alike() {
    let w = world(true); // the anchor has no profile: no name
    let nameless = get(&w, &w.anchor).unwrap_err();
    let unknown = get(&w, "urn:uuid:00000000-0000-0000-0000-0000000000ee").unwrap_err();
    let bad = get(&w, "not-an-id").unwrap_err();
    assert_eq!(format!("{nameless:?}"), format!("{unknown:?}"));
    assert_eq!(format!("{unknown:?}"), format!("{bad:?}"));
    assert!(format!("{bad:?}").contains("unknown-record") || format!("{bad:?}").contains("404"));
    assert!(
        w.run(NAMES_GET, &[]).is_err(),
        "a missing ref is bad-arguments"
    );
}

#[test]
fn the_mark_of_an_ai_account_is_in_the_answer() {
    let w = world(true);
    let account = "urn:uuid:00000000-0000-0000-0000-0000000000b1";
    let id = describing(&w, "Bot", account);
    let before = get(&w, account).unwrap().text;
    let seen = w.revision(&id);
    w.run_on_with(
        KIND,
        &id,
        Some(&seen),
        &[("to", "core.ai"), ("reason", "x")],
    )
    .unwrap();
    let after = get(&w, account).unwrap().text;
    assert_ne!(before, after, "the answer changes with the mark");
}

#[test]
fn find_judges_the_display_name_not_every_card() {
    let w = world(true);
    let account = "urn:uuid:00000000-0000-0000-0000-0000000000c1";
    describing(&w, "Amy", account);
    describing(&w, "Zed", account); // the display name is Amy: "zed" finds nobody
    describing(&w, "Zora", "urn:uuid:00000000-0000-0000-0000-0000000000c2");
    let by_zed = find(&w, "zed", "", "").text;
    assert!(!by_zed.contains(account), "{by_zed}");
    let by_amy = find(&w, "AMY", "", "").text;
    assert!(by_amy.contains(account), "{by_amy}");
    let by_z = find(&w, "z", "", "").text;
    assert!(
        by_z.contains("0000000000c2") && !by_z.contains(account),
        "{by_z}"
    );
}

#[test]
fn find_pages_with_the_cursor_of_this_module() {
    let w = world(true);
    for (n, name) in ["Ada", "Bea", "Cy"].iter().enumerate() {
        describing(
            &w,
            name,
            &format!("urn:uuid:00000000-0000-0000-0000-00000000000{n}"),
        );
    }
    let first = find(&w, "", "2", "");
    assert!(first.text.contains("Ada") && first.text.contains("Bea") && !first.text.contains("Cy"));
    let rest = find(&w, "", "2", "2");
    assert!(rest.text.contains("Cy") && !rest.text.contains("Ada"));
    assert!(
        w.run(NAMES_FIND, &[("text", ""), ("cursor", "nope")])
            .is_err(),
        "a cursor of another module is refused"
    );
    assert!(w.run(NAMES_FIND, &[("limit", "many")]).is_err());
}

/// K1 (advisors 23.12.): the agent answer is ONE function over all cards: a core.ai card beside a core.human card disagrees, so the answer
/// is `unknown` (the same in `names.get` and in the persons page), never `no`.
#[test]
fn two_cards_that_disagree_answer_unknown_everywhere() {
    let w = world(true);
    let account = "urn:uuid:00000000-0000-0000-0000-0000000000d1";
    let a = describing(&w, "Dee", account);
    let _b = describing(&w, "Dee Two", account);
    let seen = w.revision(&a);
    w.run_on_with(KIND, &a, Some(&seen), &[("to", "core.ai"), ("reason", "x")])
        .unwrap();
    let said = get(&w, account).unwrap().text;
    assert!(said.contains("agent=unknown"), "{said}");
}
