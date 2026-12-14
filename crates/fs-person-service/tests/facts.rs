//! The kit rows of `person.facts`: the answer for an AI, a human and an unknown person, the refusal without the right, and the
//! `supervised` that is always unknown. Each row names what a flipped behaviour would get wrong.
//!
//! Pattern: Contract test (the declared command, the rows of `fs-module`) + Scenario test over the real core and the real door, with
//! a counter-proof (rules that say yes to everybody let a stranger through, so the refusal is the rules of the module).
#![cfg(unix)]

mod common;

use std::sync::Arc;

use common::{invoke, seeded, serve_service};
use fs_interfaces::decision::{Decide, Ruling};
use fs_interfaces::formsource_capnp::form_source;
use fs_interfaces::module::{Allowed, Ask, Context, Denied, HiddenReason, RightsRules, Verdict};
use fs_person::{Anchor, PersonFacts, SampleRepo, sample_anchor, sample_profiles};
use fs_person_service::{COMMAND_FACTS, Owner, PersonCore, PersonService};
use fs_rpc::{AllBots, FixedPerson, OsUserIsPerson, Ports};
use tokio::task::LocalSet;

const UNKNOWN: &str = "agent=unknown supervised=unknown";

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

#[derive(Clone, Copy)]
enum Asker {
    Owner,
    OtherPerson,
    Bot,
}

/// The account the sample card named `label` describes.
fn account_of(label: &str) -> String {
    sample_profiles()
        .into_iter()
        .find(|p| p.card.display_name() == label && p.describes.is_some())
        .and_then(|p| p.describes)
        .expect("a card of the sample that describes an account")
}

/// The answers of `person.facts` for `records`, in order, as `(failed, kind, text)`, for `asker` over the sample data.
async fn ask(asker: Asker, lax: bool, records: &[String]) -> Vec<(bool, String, String)> {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let repo = Arc::new(SampleRepo::new());
    LocalSet::new()
        .run_until(async {
            let owner = Owner::read(&*repo).await.unwrap();
            let ports = match asker {
                Asker::Owner => Ports::new(OsUserIsPerson, owner.clone()),
                Asker::OtherPerson => {
                    Ports::new(OsUserIsPerson, FixedPerson(Anchor::new().person_ref()))
                }
                Asker::Bot => Ports::new(AllBots, owner.clone()),
            };
            let core = if lax {
                PersonCore::with_rules(repo.clone(), owner, Box::new(AllowAll))
            } else {
                PersonCore::new(repo.clone(), owner)
            };
            let service = PersonService::guarding(core, ports, |_| {});
            let (socket, _stop) = serve_service(dir.path(), service).await;
            let c = fs_rpc::connect::<form_source::Client>(&socket)
                .await
                .unwrap();
            let mut got = Vec::new();
            for record in records {
                let a = invoke(&c.client, COMMAND_FACTS, record, &[]).await;
                got.push((a.failed, a.kind, a.text));
            }
            got
        })
        .await
}

async fn owner_says(record: &str) -> String {
    let one = ask(Asker::Owner, false, &[record.to_owned()])
        .await
        .remove(0);
    assert!(!one.0, "the owner is refused: {one:?}");
    one.2
}

/// Row 1: a known AI account is an agent. A `no` or `unknown` here means the mark `core.ai` is not read.
#[tokio::test(flavor = "current_thread")]
async fn a_known_ai_person_is_an_agent() {
    let said = owner_says(&account_of("Assistent Sol")).await;
    assert_eq!(said, "agent=yes supervised=unknown");
}

/// Row 2: a known human, and the anchor, are not. A `yes` or `unknown` here means a human is gated like an agent or the
/// answer is lost.
#[tokio::test(flavor = "current_thread")]
async fn a_known_human_is_not_an_agent() {
    for record in [
        account_of("Soo-jin Marchetti"),
        account_of("Tariq Lindqvist"),
        sample_anchor().urn(),
    ] {
        assert_eq!(
            owner_says(&record).await,
            "agent=no supervised=unknown",
            "{record}"
        );
    }
}

/// Row 3: whoever is not a person of the module is unknown, never `no`: an unknown account, a malformed id, an empty record, and
/// the id of a profile (a contact is no person). A `no` here lets a gap through as "not an agent".
#[tokio::test(flavor = "current_thread")]
async fn an_unknown_person_is_unknown_never_no() {
    let contact = sample_profiles()
        .into_iter()
        .find(|p| p.describes.is_none())
        .expect("a contact of the sample");
    for record in [
        "urn:uuid:01900000-0000-7000-8000-0000000000ee".to_owned(),
        "not an id at all".to_owned(),
        String::new(),
        format!("urn:uuid:{}", contact.id),
    ] {
        assert_eq!(owner_says(&record).await, UNKNOWN, "{record:?}");
    }
}

/// Row 4: a caller without the right (another person, a bot) is refused with no answer at all, for the AI and for the unknown
/// one alike. The counter-proof: rules that allow everybody let the other person through, so the refusal is the rules.
#[tokio::test(flavor = "current_thread")]
async fn a_caller_without_the_right_gets_a_refusal_and_no_answer() {
    let records = [account_of("Assistent Sol"), "urn:uuid:nobody".to_owned()];
    for asker in [Asker::OtherPerson, Asker::Bot] {
        for (failed, kind, text) in ask(asker, false, &records).await {
            assert!(failed, "the stranger got an answer: {text:?}");
            assert_eq!(kind, "form-source-forbidden");
            assert_eq!(text, "", "a refusal carries no answer");
        }
    }
    let lax = ask(Asker::OtherPerson, true, &records).await;
    assert!(lax.iter().all(|(failed, ..)| !failed), "{lax:?}");
}

/// Row 5: `supervised` is unknown for everybody for now (AK-7): an AI, a human, an unknown one. A `yes` or `no` would invent a
/// fact nobody has said.
#[tokio::test(flavor = "current_thread")]
async fn supervised_is_always_unknown() {
    for record in [
        account_of("Assistent Sol"),
        account_of("Soo-jin Marchetti"),
        "urn:uuid:01900000-0000-7000-8000-0000000000ee".to_owned(),
    ] {
        let said: PersonFacts = owner_says(&record).await.parse().unwrap();
        assert_eq!(said.supervised().to_string(), "unknown", "{record}");
    }
}

/// An argument is refused, not dropped: the command takes none.
#[tokio::test(flavor = "current_thread")]
async fn an_argument_is_refused() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let repo = Arc::new(SampleRepo::new());
    LocalSet::new()
        .run_until(async {
            let owner = Owner::read(&*repo).await.unwrap();
            let ports = Ports::new(OsUserIsPerson, owner.clone());
            let service = PersonService::guarding(PersonCore::new(repo, owner), ports, |_| {});
            let (socket, _stop) = serve_service(dir.path(), service).await;
            let c = fs_rpc::connect::<form_source::Client>(&socket)
                .await
                .unwrap();
            let a = invoke(&c.client, COMMAND_FACTS, "", &[("agent", "no")]).await;
            assert!(a.failed, "{a:?}");
            assert_eq!(a.text, "");
        })
        .await;
}

/// A known person whose account nobody has answered for is unknown, never `no` (a store keeps no answer of an account: the
/// default of the port). A `no` here lets an account nobody vouches for count as "not an agent".
#[tokio::test(flavor = "current_thread")]
async fn a_known_person_nobody_has_answered_for_is_unknown() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let repo = seeded().await;
    LocalSet::new()
        .run_until(async {
            let owner = Owner::read(&*repo).await.unwrap();
            let me = fs_person::MeRepo::me(&*repo).await.unwrap().unwrap().urn();
            let ports = Ports::new(OsUserIsPerson, owner.clone());
            let service = PersonService::guarding(PersonCore::new(repo, owner), ports, |_| {});
            let (socket, _stop) = serve_service(dir.path(), service).await;
            let c = fs_rpc::connect::<form_source::Client>(&socket)
                .await
                .unwrap();
            let a = invoke(&c.client, COMMAND_FACTS, &me, &[]).await;
            assert!(!a.failed, "{a:?}");
            assert_eq!(a.text, UNKNOWN);
        })
        .await;
}
