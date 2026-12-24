//! S1: the read words `people.get`, `people.list` and `people.search` for a RUN (a bot that has a run whose profile permits the
//! words) and for ANOTHER PERSON (a connection that acts for somebody else than the owner). The first lock (the door) lets the run
//! through, so what refuses it is `PersonRules` of the module; for the other person the door has nothing to say, so the module is
//! the only lock. Each row names what a flipped behaviour would get wrong: a known person that answers differently from an unknown
//! one tells the asker who exists; a list or search that counts tells how many there are.
//!
//! Pattern: Scenario test over the real door with a counter-proof (`PersonCore::with_rules` and rules that say yes to everybody:
//! the same asker then reads, so the refusal above is the rules of the module).
#![cfg(unix)]

mod at_support;
mod common;

use std::sync::Arc;

use common::{Repo, invoke, seeded, serve_service};
use fs_kernel_interfaces::decision::{Decide, Ruling};
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::{
    Allowed, Ask, Context, Denied, HiddenReason, RightsRules, Verdict,
};
use fs_kernel_interfaces::object::{
    Budget, Frame, Permit, Permits, ProfileRef, Reply, SECONDS, STEPS,
};
use fs_kernel_types::Utc;
use fs_kernel_types::{CheckedName as _, CommandKey};
use fs_person::{Anchor, sample_anchor, sample_profiles};
use fs_person_service::{FORM_RECORD, FORM_ROWS, NOT_A_PERSON, NOT_THE_OWNER, Owner, PersonCore};
use fs_rpc::handled::{Handled, ReadForms};
use fs_rpc::{AllBots, FixedPerson, Guarded, OsUserIsPerson, Ports, READ_COMMAND};
use tokio::sync::oneshot;
use tokio::task::LocalSet;

const WORDS: [&str; 3] = ["people.get", "people.list", "people.search"];
const UNKNOWN: &str = "urn:uuid:01900000-0000-7000-8000-0000000000ee";

/// Pattern: Strategy (the wrong variant of `RightsRules`) - says yes to everything.
struct AllowAll;

impl<'a> Decide<Ask<'a>> for AllowAll {
    type Yes = Allowed;
    type No = Denied;

    fn decide(&self, _: &Ask<'a>) -> Verdict {
        Ruling::Yes(Allowed::new())
    }
}

impl RightsRules for AllowAll {
    fn hidden(&self, _: &Context, _: &str, _: &str) -> Option<HiddenReason> {
        None
    }
}

/// Pattern: Test double (Fake) - every profile lists the read words, with a large budget.
struct ReadWords;

impl Permits for ReadWords {
    fn permit<'a>(&'a self, _: &'a ProfileRef) -> Reply<'a, Permit> {
        let budget = Budget::of([(STEPS, 1000), (SECONDS, 3600)]);
        let keys = [WORDS[0], WORDS[1], WORDS[2], READ_COMMAND];
        let permit = Permit::of(
            keys.map(|k| CommandKey::parse(k).expect("a key")),
            Vec::new(),
            budget,
        )
        .expect("permit");
        Box::pin(std::future::ready(Ok(permit)))
    }
}

#[derive(Clone, Copy)]
enum Asker {
    Owner,
    OtherPerson,
    Run,
}

/// The account a sample card of `label` describes: a person of the module.
fn account_of(label: &str) -> String {
    sample_profiles()
        .into_iter()
        .find(|p| p.card.display_name() == label && p.describes.is_some())
        .and_then(|p| p.describes)
        .expect("a card of the sample that describes an account")
}

async fn serve_run(
    dir: &std::path::Path,
    repo: Repo,
    lax: bool,
) -> (std::path::PathBuf, oneshot::Sender<()>) {
    let owner = Owner::read(&*repo).await.unwrap();
    let starter = Ports::new(OsUserIsPerson, FixedPerson(owner.person()));
    let by = starter.seat(&common::me(), None).expect("a person");
    let run = starter
        .start_run(
            &by,
            ProfileRef::named("test").expect("a name"),
            Frame::new("test", "test"),
            Utc::from_millis(0),
        )
        .await
        .expect("started");
    let core = if lax {
        PersonCore::with_rules(repo, owner.clone(), Box::new(AllowAll))
    } else {
        PersonCore::new(repo, owner.clone())
    };
    let ports = Ports::new(AllBots, owner).with_permits(ReadWords);
    let core = Handled::new(core).expect("declared = handled");
    // the same read door as the service builds (`PersonService::guarding`): the kind `Person` over its two forms and the name leaf
    let mut forms = ReadForms::new(FORM_ROWS, FORM_RECORD);
    forms.search = Some("people.name".to_owned());
    let door = Guarded::new(core, ports)
        .readable("Person", &forms)
        .door(run);
    let socket = dir.join("person.sock");
    let bound = at_support::at(&socket).listen().await.unwrap();
    let (stop, stopped) = oneshot::channel::<()>();
    tokio::task::spawn_local(async move {
        let _ = fs_rpc::serve_callers(bound, door, async {
            let _ = stopped.await;
        })
        .await;
    });
    (socket, stop)
}

/// What `asker` is told by the three words: `(command, failed, kind, detail, record, text)` for a known person, an unknown id, the
/// list and a search that would find somebody.
async fn answers(asker: Asker, lax: bool) -> Vec<(String, bool, String, String, String, String)> {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let repo = seeded().await;
    let known = account_of("Soo-jin Marchetti");
    let anchor = sample_anchor().urn();
    LocalSet::new()
        .run_until(async {
            let (socket, _stop) = match asker {
                Asker::Run => serve_run(dir.path(), repo.clone(), lax).await,
                other => {
                    let owner = Owner::read(&*repo).await.unwrap();
                    let ports = match other {
                        Asker::OtherPerson => {
                            Ports::new(OsUserIsPerson, FixedPerson(Anchor::new().person_ref()))
                        }
                        _ => Ports::new(OsUserIsPerson, owner.clone()),
                    };
                    let core = if lax {
                        PersonCore::with_rules(Arc::clone(&repo), owner, Box::new(AllowAll))
                    } else {
                        PersonCore::new(Arc::clone(&repo), owner)
                    };
                    let service = fs_person_service::PersonService::guarding(core, ports, |_| {});
                    serve_service(dir.path(), service).await
                }
            };
            let c = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let mut got = Vec::new();
            for (command, record, args) in [
                ("people.get", known.as_str(), &[][..]),
                ("people.get", anchor.as_str(), &[]),
                ("people.get", UNKNOWN, &[]),
                ("people.list", "", &[]),
                ("people.search", "", &[("text", "soo-jin")]),
            ] {
                let a = invoke(&c.client, command, record, args).await;
                got.push((
                    command.to_owned(),
                    a.failed,
                    a.kind,
                    a.detail,
                    a.record,
                    a.text,
                ));
            }
            got
        })
        .await
}

/// The owner reads: the contrast of every row below (a known person is found, the list and the search count).
#[tokio::test(flavor = "current_thread")]
async fn the_owner_reads_the_persons() {
    let a = answers(Asker::Owner, false).await;
    assert!(
        a.iter()
            .all(|r| (r.0 == "people.get" && r.5.is_empty()) || !r.1),
        "{a:?}"
    );
    assert!(
        !a[0].1 && !a[1].1,
        "the owner does not find a known person: {a:?}"
    );
    assert!(a[2].1, "an unknown id is found: {a:?}");
    assert_eq!(a[4].5, "people-search:1", "{a:?}");
}

/// A run and another person are refused on all three words, alike for a known person, an unknown id, the list and the search:
/// the answer does not say who exists or how many there are.
#[tokio::test(flavor = "current_thread")]
async fn a_run_and_another_person_are_refused_on_every_read_word() {
    for asker in [Asker::Run, Asker::OtherPerson] {
        let a = answers(asker, false).await;
        for r in &a {
            assert!(r.1 && r.4.is_empty(), "{}: told something: {r:?}", r.0);
            assert!(r.5.is_empty(), "{}: told a text: {r:?}", r.0);
        }
        // the module's own words, not the door's: a run is no person, the other person is not the owner
        let why = if matches!(asker, Asker::Run) {
            NOT_A_PERSON
        } else {
            NOT_THE_OWNER
        };
        for r in a.iter().filter(|r| r.0 != "people.get") {
            assert_eq!(
                (r.2.as_str(), r.3.as_str()),
                ("form-source-forbidden", why),
                "{}",
                r.0
            );
        }
        // the three `people.get` say `unknown-record` alike: a known person is not told apart from an unknown id
        for r in a.iter().filter(|r| r.0 == "people.get") {
            assert_eq!(r.2, "form-source-unknown-record", "{r:?}");
        }
        // a known person and an unknown one: the very same refusal
        assert_eq!(
            (&a[0].2, &a[0].3),
            (&a[2].2, &a[2].3),
            "get tells who exists"
        );
        assert_eq!(
            (&a[1].2, &a[1].3),
            (&a[2].2, &a[2].3),
            "get tells the anchor"
        );
    }
}

/// Counter-proof: with rules that say yes to everybody the same asker reads, so the refusal above is the rules of the module.
#[tokio::test(flavor = "current_thread")]
async fn counter_proof_lax_rules_let_the_run_and_the_other_person_read() {
    for asker in [Asker::Run, Asker::OtherPerson] {
        let a = answers(asker, true).await;
        assert!(
            !a[0].1 && a[0].4 == account_of("Soo-jin Marchetti"),
            "get: {a:?}"
        );
        assert!(!a[3].1 && a[3].5.starts_with("people-list:"), "list: {a:?}");
        assert_eq!(a[4].5, "people-search:1", "search: {a:?}");
    }
}
