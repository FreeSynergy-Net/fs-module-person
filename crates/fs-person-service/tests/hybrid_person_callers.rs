//! S3 of CUT-person-hybrid, the golden table PER CALLER: the same data read as the owner, another person, a bot, an AI seat, a run a
//! person started, a run an AI started and a neighbour module. Pattern: Conformance kit (one table, one row per caller and word).
#![allow(clippy::result_large_err)]

mod common;

use common::host_world::{CREATE, World, owner_context, person_of, rt, world};
use fs_kernel_interfaces::module::{Actor, Caller, Context, Initiator, ModuleRead as _, PageQuery};
use fs_kernel_interfaces::object::ProfileRef;
use fs_objects::ObjectId;
use fs_person_service::natives::{FORM_PERSON, FORM_PERSONS};
use fs_rpc::NEIGHBOUR_READ;

fn conn(actor: Actor, person: fs_kernel_types::PersonRef) -> Context {
    let caller = Caller::Connection {
        system_id: "2000".into(),
        system_name: None,
    };
    Context::from_connection(caller, actor, person)
}

/// The seven callers: (label, context).
fn callers(w: &World) -> Vec<(&'static str, Context)> {
    let other = person_of(ObjectId::new());
    let run = ProfileRef::named("reader").unwrap();
    vec![
        ("owner", owner_context(&w.owner)),
        ("other person", conn(Actor::Person, other.clone())),
        ("bot", conn(Actor::Bot, w.owner.clone())),
        ("ai seat", conn(Actor::Person, w.owner.clone()).as_ai()),
        (
            "person run",
            conn(Actor::Person, w.owner.clone())
                .started_by(Initiator::Person)
                .in_run(run.clone()),
        ),
        (
            "ai run",
            conn(Actor::Person, w.owner.clone()).as_ai().in_run(run),
        ),
        (
            "neighbour",
            conn(Actor::Bot, w.owner.clone()).in_run(ProfileRef::named(NEIGHBOUR_READ).unwrap()),
        ),
    ]
}

fn page_of(w: &World, cx: &Context, form: &str, scope: &str) -> String {
    let mut q = PageQuery::default();
    q.form = form.into();
    q.scope = scope.into();
    match rt().block_on(w.host.page(cx, q)) {
        Ok(p) => format!("page:{}:{:?}", p.records.len(), p.total),
        Err(e) => format!("refused:{e:?}"),
    }
}

const UNKNOWN_FORM: &str = "unknown-form";

fn refused_alike(said: &str) -> bool {
    said.starts_with("refused:") && said.contains(UNKNOWN_FORM)
}

/// The golden rows of the two computed forms per caller. Today's core (`tests/people_reads_refused.rs`): the owner reads; a run and
/// another person are refused. Here: the owner and a run a PERSON started read (the run reads as that person: a CHANGE, more than
/// the old core gave a run, flagged to the advisors); another person gets an EMPTY page (nothing leaks; the old core refused:
/// "Changed (behaviour)"); a bot, an AI seat, an AI run and a neighbour get the refusal of a form nobody has.
#[test]
fn the_two_forms_per_caller() {
    let w = world(false);
    let me = w.run(CREATE, &[("name", "Ada")]).unwrap().record;
    for (label, cx) in callers(&w) {
        let list = page_of(&w, &cx, FORM_PERSONS, "");
        let one = page_of(&w, &cx, FORM_PERSON, &me);
        match label {
            "owner" | "person run" => {
                assert_eq!(list, "page:1:Some(1)", "{label}");
                assert_eq!(one, "page:1:Some(1)", "{label}");
            }
            "other person" => {
                assert_eq!(list, "page:0:Some(0)", "{label}");
                assert_eq!(one, "page:0:None", "{label}");
            }
            _ => {
                assert!(refused_alike(&list), "{label}: {list}");
                assert_eq!(list, one, "{label}: both forms refuse alike");
            }
        }
    }
}

/// The ask of a refused caller is the same for a known and an unknown record (nothing says who exists).
#[test]
fn a_refused_caller_cannot_tell_a_known_person_from_an_unknown_one() {
    let w = world(false);
    let me = w.run(CREATE, &[("name", "Ada")]).unwrap().record;
    let unknown = "urn:uuid:00000000-0000-0000-0000-0000000000ee";
    for (label, cx) in callers(&w) {
        if label == "owner" || label == "person run" {
            continue; // these read the person: the known one is told
        }
        assert_eq!(
            page_of(&w, &cx, FORM_PERSON, &me),
            page_of(&w, &cx, FORM_PERSON, unknown),
            "{label}"
        );
    }
}

/// M1 (advisors 23.12.): the names projection reads with the HOST's authority, so the check inside the word is the only guard of the private
/// profile names. One row per word and caller on the host path (the handler the host runs): the owner is answered; another person, a bot, an
/// AI seat, a run (person's or AI's) and a neighbour seat are refused ALIKE. NOT wired yet: `seat.group` and a run whose permit lists the
/// key (door data of S4): the word says only what is enforced.
#[test]
fn the_three_projection_words_are_the_owners_only_on_the_host_path() {
    use fs_kernel_interfaces::object::{Command, CommandKey, KindName};
    use fs_kernel_types::{CheckedName as _, Utc};
    use fs_rpc::handled::Parts;
    let w = world(false);
    let me = w.run(CREATE, &[("name", "Ada")]).unwrap().record;
    for word in ["people.names.get", "people.names.find", "person.facts"] {
        let mut refusals = Vec::new();
        for (label, cx) in callers(&w) {
            let mut c = Command::new(
                KindName::parse("Person").unwrap(),
                "View",
                &CommandKey::parse(word).unwrap(),
            );
            c = if word == "people.names.get" {
                c.arg("ref", &me)
            } else if word == "people.names.find" {
                c.arg("text", "ad")
            } else {
                c.on(&me)
            };
            let asked = c.stamped_by_connection(cx, Utc::from_millis(0));
            let handler = Parts::handlers(&w.host).get(word).expect("a handler");
            let said = rt().block_on(handler.run(&w.unit, &asked));
            if label == "owner" {
                assert!(said.is_ok(), "{word}: the owner is answered: {said:?}");
            } else {
                refusals.push((label, format!("{:?}", said.expect_err("refused"))));
            }
        }
        let first = refusals[0].1.clone();
        assert!(first.contains("forbidden"), "{word}: {first}");
        for (label, said) in &refusals {
            assert_eq!(said, &first, "{word}: {label} is refused alike");
        }
    }
}

/// The guard of K1 (advisors 23.12.): while the persons pages read the cards of the reader, no profile may be shown beyond the owner: the
/// kind `profile` must not gain `sees` (published or any source). When the host grants a projection to page sources, this row goes.
#[test]
fn the_profile_kind_declares_no_sees_while_the_pages_read_the_readers_cards() {
    let sheet: serde_json::Value = serde_json::from_str(common::host_world::COMMANDS).unwrap();
    let kinds = sheet["kinds"].as_array().expect("kinds");
    let profile = kinds
        .iter()
        .find(|k| k["kind"] == "profile")
        .expect("the kind profile");
    assert!(profile.get("sees").is_none(), "{profile}");
}
