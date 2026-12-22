//! S2 of CUT-person-hybrid: `person.facts` as a native of the host. Pattern: Conformance kit (one row per way the word answers; the
//! answer is decoded with the wire's own reader).
#![allow(clippy::result_large_err)]

mod common;

use common::host_world::{CREATE, FACTS, KIND, World, rt, world};
use fs_kernel_interfaces::decision::Answer;
use fs_kernel_person_directory::facts_wire::from_text;
use fs_record_words::RecordUnit as _;

fn agent(w: &World, record: &str) -> Answer {
    let done = w.run_on(FACTS, record, None).expect("an answer");
    from_text(&done.text).expect("the wire text").agent()
}

fn mark(w: &World, id: &str, to: &str) {
    let seen = w.revision(id);
    w.run_on_with(KIND, id, Some(&seen), &[("to", to), ("reason", "checked")])
        .expect("marked");
}

fn describing(w: &World, name: &str, account: &str) -> String {
    let id = w.profile(name);
    let _ = rt()
        .block_on(
            w.unit
                .scoped(&w.kind.kind)
                .write(vec![fs_record_words::Write::on(
                    &id,
                    &w.revision(&id),
                    fs_record_words::WriteKind::Update({
                        let mut f = fs_record_words::Fields::new();
                        f.insert("describes".into(), vec![account.to_owned()]);
                        f
                    }),
                )]),
        )
        .expect("describes");
    id
}

#[test]
fn an_unknown_account_an_empty_record_and_a_malformed_one_answer_open() {
    let w = world(true);
    for record in [
        "urn:uuid:00000000-0000-0000-0000-0000000000aa",
        "",
        "not-an-id",
    ] {
        assert_eq!(agent(&w, record), Answer::Open, "{record}");
    }
}

#[test]
fn me_born_by_me_create_says_human_so_the_answer_is_no() {
    let w = world(false);
    let me = w.run(CREATE, &[("name", "Ada")]).unwrap().record;
    assert_eq!(agent(&w, &me), Answer::No);
}

#[test]
fn an_anchor_that_states_nothing_is_open_never_no() {
    let w = world(true);
    assert_eq!(agent(&w, &w.anchor), Answer::Open);
}

#[test]
fn an_account_whose_profiles_agree_answers_and_one_that_disagrees_is_open() {
    let w = world(true);
    let account = "urn:uuid:00000000-0000-0000-0000-0000000000bb";
    let (a, b) = (describing(&w, "A", account), describing(&w, "B", account));
    assert_eq!(agent(&w, account), Answer::Open, "nobody has said");
    mark(&w, &a, "core.ai");
    assert_eq!(
        agent(&w, account),
        Answer::Open,
        "one says, one says nothing"
    );
    mark(&w, &b, "core.ai");
    assert_eq!(agent(&w, account), Answer::Yes);
}
