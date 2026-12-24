//! The kit rows of `person.facts`: seat-only (a person, a bot without a seat, a connection without a module seat and a seat the
//! table does not list are refused; the seat of the group module is answered), the typed answer for an AI, a human and an
//! unknown person, and the `supervised` that is always `Open`. Each row names what a flipped behaviour would get wrong.
//!
//! Pattern: Contract test (the declared command, the rows of `fs-kernel-module`) + Scenario test over the real core and the real door
//! (the host is the test: it attests the module, as the starter will), with a counter-proof (rules that say yes to everybody
//! change nothing, so the refusal is the door's).
#![cfg(unix)]

mod at_support;
mod common;

use std::sync::Arc;

use common::{invoke, seeded, serve_service};
use fs_kernel_interfaces::decision::{Answer, Decide, Ruling};
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::{
    Allowed, Ask, Context, Denied, HiddenReason, ProgramName, RightsRules, Verdict,
};
use fs_kernel_person_directory::PersonFactsAnswer;
use fs_kernel_person_directory::facts_wire::from_text;
use fs_kernel_types::CheckedName as _;
use fs_person::{Anchor, SampleRepo, sample_anchor, sample_profiles};
use fs_person_service::{COMMAND_FACTS, Owner, PersonCore, PersonService, shipped_seats};
use fs_rpc::{AllBots, Attested, FixedPerson, OsUserIsPerson, Ports, ProviderName};
use tokio::task::LocalSet;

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

/// Who is on the other end of the connection, as the HOST proved it (the test is the host, as the starter will be).
#[derive(Clone, Copy)]
enum Asker {
    /// The owner, a person, with no module seat.
    Owner,
    /// Another person.
    OtherPerson,
    /// A bot, no seat.
    Bot,
    /// The seat of the group module (the table lists it).
    GroupSeat,
    /// The seat of a module the table does not list.
    UnlistedSeat,
    /// A program (the host attests a program, no module seat).
    Program,
}

/// The account the sample card named `label` describes.
fn account_of(label: &str) -> String {
    sample_profiles()
        .into_iter()
        .find(|p| p.card.display_name() == label && p.describes.is_some())
        .and_then(|p| p.describes)
        .expect("a card of the sample that describes an account")
}

/// What one call of `person.facts` came to: `Err(code of the refusal)` or the typed answer.
type Said = Result<PersonFactsAnswer, String>;

fn read(a: &common::Answer) -> Said {
    if a.failed {
        assert_eq!(a.text, "", "a refusal carries no answer");
        return Err(a.detail.clone());
    }
    Ok(from_text(&a.text)
        .unwrap_or_else(|e| panic!("the answer is no PersonFactsAnswer ({e}): {:?}", a.text)))
}

fn provider(name: &str) -> ProviderName {
    ProviderName::parse(name).expect("a provider name")
}

/// The answers of `person.facts` for `records`, in order, for `asker` over the sample data.
async fn ask(asker: Asker, lax: bool, records: &[String]) -> Vec<Said> {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let repo = Arc::new(SampleRepo::new());
    LocalSet::new()
        .run_until(async {
            let owner = Owner::read(&*repo).await.unwrap();
            let ports = match asker {
                Asker::OtherPerson => {
                    Ports::new(OsUserIsPerson, FixedPerson(Anchor::new().person_ref()))
                }
                Asker::Bot => Ports::new(AllBots, owner.clone()),
                _ => Ports::new(OsUserIsPerson, owner.clone()),
            }
            .with_seat_profiles(shipped_seats().unwrap());
            let core = if lax {
                PersonCore::with_rules(repo.clone(), owner, Box::new(AllowAll))
            } else {
                PersonCore::new(repo.clone(), owner)
            };
            let service = PersonService::guarding(core, ports, |_| {});
            let service = match asker {
                Asker::GroupSeat => service.attested_as(Attested::Module(provider("group"))),
                Asker::UnlistedSeat => service.attested_as(Attested::Module(provider("other"))),
                Asker::Program => service.attested_as(Attested::Program(
                    ProgramName::parse("people").expect("a program name"),
                )),
                _ => service,
            };
            let (socket, _stop) = serve_service(dir.path(), service).await;
            let c = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let mut got = Vec::new();
            for record in records {
                got.push(read(&invoke(&c.client, COMMAND_FACTS, record, &[]).await));
            }
            got
        })
        .await
}

async fn group_says(record: &str) -> PersonFactsAnswer {
    ask(Asker::GroupSeat, false, &[record.to_owned()])
        .await
        .remove(0)
        .unwrap_or_else(|no| panic!("the group seat is refused: {no}"))
}

fn open() -> PersonFactsAnswer {
    PersonFactsAnswer::unknown()
}

fn of(agent: Answer) -> PersonFactsAnswer {
    PersonFactsAnswer::until_seat_rule(agent)
}

/// Row 1: a known AI account is an agent. A `No` or `Open` here means the mark `core.ai` is not read.
#[tokio::test(flavor = "current_thread")]
async fn a_known_ai_person_is_an_agent() {
    assert_eq!(
        group_says(&account_of("Assistent Sol")).await,
        of(Answer::Yes)
    );
}

/// Row 2: a known human, and the anchor, are not. A `Yes` or `Open` here means a human is gated like an agent or the answer is lost.
#[tokio::test(flavor = "current_thread")]
async fn a_known_human_is_not_an_agent() {
    for record in [
        account_of("Soo-jin Marchetti"),
        account_of("Tariq Lindqvist"),
        sample_anchor().urn(),
    ] {
        assert_eq!(group_says(&record).await, of(Answer::No), "{record}");
    }
}

/// Row 3: whoever is not a person of the module is `Open`, never `No`: an unknown account, a malformed id, an empty record, and the
/// id of a profile (a contact is no person). A `No` here lets a gap through as "not an agent".
#[tokio::test(flavor = "current_thread")]
async fn an_unknown_person_is_open_never_no() {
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
        assert_eq!(group_says(&record).await, open(), "{record:?}");
    }
}

/// Row 4 (person caller refused): the owner and another person get a refusal and no answer: the command is for module seats only.
/// The counter-proof: rules that allow everybody change nothing, so the refusal is the door's `seat-only`.
#[tokio::test(flavor = "current_thread")]
async fn a_person_is_refused_whatever_the_rules_say() {
    let records = [account_of("Assistent Sol"), "urn:uuid:nobody".to_owned()];
    for asker in [Asker::Owner, Asker::OtherPerson] {
        for lax in [false, true] {
            for said in ask(asker, lax, &records).await {
                assert_eq!(said, Err("seat-only".to_owned()), "lax={lax}");
            }
        }
    }
}

/// Row 5 (bot without a seat refused): a bot of the service's own user, with or without lax rules, is refused.
#[tokio::test(flavor = "current_thread")]
async fn a_bot_without_a_seat_is_refused() {
    let records = [account_of("Assistent Sol")];
    for lax in [false, true] {
        for said in ask(Asker::Bot, lax, &records).await {
            assert_eq!(said, Err("seat-only".to_owned()), "lax={lax}");
        }
    }
}

/// Row 6 (seat-less refused): a connection the host attests as a program has no module seat, so it is refused.
#[tokio::test(flavor = "current_thread")]
async fn a_connection_without_a_module_seat_is_refused() {
    let said = ask(Asker::Program, false, &[account_of("Assistent Sol")]).await;
    assert_eq!(said, [Err("seat-only".to_owned())]);
}

/// Row 7: the seat of a module the shipped table does not list is refused (`outside-profile`), never answered.
#[tokio::test(flavor = "current_thread")]
async fn a_seat_the_table_does_not_list_is_refused() {
    let said = ask(Asker::UnlistedSeat, false, &[account_of("Assistent Sol")]).await;
    assert_eq!(said, [Err("outside-profile".to_owned())]);
}

/// Row 8 (group seat answered): see rows 1 to 3 and the next rows. `supervised` is `Open` for everybody until the seat rule is in
/// force: an AI, a human, an unknown one. A `Yes` or `No` would invent a fact nobody has said.
#[tokio::test(flavor = "current_thread")]
async fn supervised_is_always_open() {
    for record in [
        account_of("Assistent Sol"),
        account_of("Soo-jin Marchetti"),
        "urn:uuid:01900000-0000-7000-8000-0000000000ee".to_owned(),
    ] {
        assert_eq!(
            group_says(&record).await.supervised(),
            Answer::Open,
            "{record}"
        );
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
            let ports = Ports::new(OsUserIsPerson, owner.clone())
                .with_seat_profiles(shipped_seats().unwrap());
            let service = PersonService::guarding(PersonCore::new(repo, owner), ports, |_| {})
                .attested_as(Attested::Module(provider("group")));
            let (socket, _stop) = serve_service(dir.path(), service).await;
            let c = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let a = invoke(&c.client, COMMAND_FACTS, "", &[("agent", "no")]).await;
            assert!(a.failed, "{a:?}");
            assert_eq!(a.text, "");
        })
        .await;
}

/// A known person whose account nobody has answered for is `Open`, never `No` (a store keeps no answer of an account: the default
/// of the port). A `No` here lets an account nobody vouches for count as "not an agent".
#[tokio::test(flavor = "current_thread")]
async fn a_known_person_nobody_has_answered_for_is_open() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let repo = seeded().await;
    LocalSet::new()
        .run_until(async {
            let owner = Owner::read(&*repo).await.unwrap();
            let me = fs_person::MeRepo::me(&*repo).await.unwrap().unwrap().urn();
            let ports = Ports::new(OsUserIsPerson, owner.clone())
                .with_seat_profiles(shipped_seats().unwrap());
            let service = PersonService::guarding(PersonCore::new(repo, owner), ports, |_| {})
                .attested_as(Attested::Module(provider("group")));
            let (socket, _stop) = serve_service(dir.path(), service).await;
            let c = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let a = invoke(&c.client, COMMAND_FACTS, &me, &[]).await;
            assert_eq!(read(&a), Ok(open()));
        })
        .await;
}
