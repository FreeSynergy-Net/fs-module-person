//! Who may read the names: `people.names.get` and `people.names.find` are the owner's, the seat of a module that the shipped door data
//! lists for them (`seat.group`), and a run whose permit profile lists them. Nobody else: not another module seat, not a person that
//! is not the owner, not a run whose profile does not list the keys. The lists are DATA (`data/seats.toml`, the permit profile), asked
//! by the door; the counter-proof runs the same seat over seat data without the names keys.
//!
//! Pattern: Scenario test over the real core and the real door, Test double (Fake of the port `Permits`), counter-proof by data.
#![cfg(unix)]

mod at_support;
mod common;

use std::sync::Arc;

use common::{Answer, invoke, serve_service};
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::object::{
    Budget, Frame, Permit, Permits, ProfileRef, Reply, SECONDS, STEPS,
};
use fs_kernel_types::{CheckedName as _, CommandKey, Utc};
use fs_person::{Anchor, SampleRepo, sample_profiles};
use fs_person_service::{
    COMMAND_FACTS, COMMAND_NAMES_FIND, COMMAND_NAMES_GET, Owner, PersonCore, PersonService,
    shipped_seats,
};
use fs_rpc::handled::Handled;
use fs_rpc::{Attested, FixedPerson, Guarded, OsUserIsPerson, Ports, ProviderName, SeatProfiles};
use tokio::sync::oneshot;
use tokio::task::LocalSet;

/// The seat data of the shipped module with the two names keys taken out (what the data was before the narrowing).
const SEATS_WITHOUT_NAMES: &str = "[group]\ncommands = [\"person.facts\"]\n";

/// Who calls.
#[derive(Clone, Copy)]
enum Caller {
    Owner,
    OtherPerson,
    Seat(&'static str),
}

fn account() -> String {
    sample_profiles()
        .into_iter()
        .find(|p| p.card.display_name() == "Assistent Sol" && p.describes.is_some())
        .and_then(|p| p.describes)
        .expect("a card that describes an account")
}

/// `get` of one person and `find` of all, as `caller` through a door with the seat data `seats`, plus `person.facts` for contrast.
async fn names_as(caller: Caller, seats: SeatProfiles) -> Vec<Answer> {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let repo = Arc::new(SampleRepo::new());
            let owner = Owner::read(&*repo).await.unwrap();
            let ports = match caller {
                Caller::OtherPerson => {
                    Ports::new(OsUserIsPerson, FixedPerson(Anchor::new().person_ref()))
                }
                _ => Ports::new(OsUserIsPerson, owner.clone()),
            }
            .with_seat_profiles(seats);
            let core = PersonCore::new(repo.clone(), owner);
            let service = PersonService::guarding(core, ports, |_| {});
            let service = match caller {
                Caller::Seat(module) => {
                    service.attested_as(Attested::Module(ProviderName::parse(module).unwrap()))
                }
                _ => service,
            };
            let (socket, _stop) = serve_service(dir.path(), service).await;
            let c = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let who = account();
            let mut got = Vec::new();
            for (command, record, pairs) in [
                (COMMAND_NAMES_GET, "", vec![("ref", who.as_str())]),
                (COMMAND_NAMES_FIND, "", vec![]),
                (COMMAND_FACTS, who.as_str(), vec![]),
            ] {
                got.push(invoke(&c.client, command, record, &pairs).await);
            }
            got
        })
        .await
}

fn shipped() -> SeatProfiles {
    shipped_seats().unwrap()
}

/// The two names reads were answered, and nothing of them leaked in a refusal.
fn names_yes(got: &[Answer]) {
    assert!(!got[0].failed && !got[1].failed, "{got:?}");
    assert!(!got[0].text.is_empty() && !got[1].text.is_empty());
}

fn names_no(got: &[Answer]) {
    assert!(got[0].failed && got[1].failed, "{got:?}");
    assert!(got[0].text.is_empty() && got[1].text.is_empty(), "{got:?}");
}

/// The owner reads both keys (and the facts are not for the owner: they are seat-only).
#[tokio::test(flavor = "current_thread")]
async fn the_owner_reads_the_names() {
    let got = names_as(Caller::Owner, shipped()).await;
    names_yes(&got);
}

/// The group module, the seat the shipped data lists for the names keys, reads both.
#[tokio::test(flavor = "current_thread")]
async fn the_group_seat_reads_the_names() {
    let got = names_as(Caller::Seat("group"), shipped()).await;
    names_yes(&got);
    assert!(!got[2].failed, "the group still asks the facts: {got:?}");
}

/// Another module seat is not listed: refused at the door, and the facts stay the group's.
#[tokio::test(flavor = "current_thread")]
async fn another_module_seat_is_refused() {
    let got = names_as(Caller::Seat("other"), shipped()).await;
    names_no(&got);
    assert!(got[2].failed, "{got:?}");
}

/// A person that is not the owner is refused by the rules (`not-the-owner`), the names keys included.
#[tokio::test(flavor = "current_thread")]
async fn a_person_that_is_not_the_owner_is_refused() {
    let got = names_as(Caller::OtherPerson, shipped()).await;
    names_no(&got);
    assert_eq!(got[0].detail, "not-the-owner", "{got:?}");
}

/// Counter-proof: the same group seat over seat data WITHOUT the names keys is refused (so the data is what lets the group in),
/// while its facts still answer.
#[tokio::test(flavor = "current_thread")]
async fn counter_proof_the_seat_data_without_the_names_keys_refuses_the_group() {
    let seats = SeatProfiles::from_toml(SEATS_WITHOUT_NAMES).unwrap();
    let got = names_as(Caller::Seat("group"), seats).await;
    names_no(&got);
    assert!(!got[2].failed, "{got:?}");
}

/// Pattern: Test double (Fake) - every profile lists exactly `keys`, with a large budget.
struct Lists(Vec<&'static str>);

impl Permits for Lists {
    fn permit<'a>(&'a self, _: &'a ProfileRef) -> Reply<'a, Permit> {
        let budget = Budget::of([(STEPS, 1000), (SECONDS, 3600)]);
        let keys = self.0.iter().map(|k| CommandKey::parse(k).expect("a key"));
        let permit = Permit::of(keys, Vec::new(), budget).expect("permit");
        Box::pin(std::future::ready(Ok(permit)))
    }
}

/// `get` and `find` as a bot of ONE run (every connection on the socket) whose permit profile lists `keys`.
async fn names_in_a_run(keys: Vec<&'static str>) -> Vec<Answer> {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let repo = Arc::new(SampleRepo::new());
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
            let core = Handled::new(PersonCore::new(repo, owner.clone())).expect("handled");
            let ports = Ports::new(fs_rpc::AllBots, owner).with_permits(Lists(keys));
            let door = Guarded::new(core, ports).door(run);
            let socket = dir.path().join("person.sock");
            let bound = at_support::at(&socket).listen().await.unwrap();
            let (stop, stopped) = oneshot::channel::<()>();
            tokio::task::spawn_local(async move {
                let _ = fs_rpc::serve_callers(bound, door, async {
                    let _ = stopped.await;
                })
                .await;
            });
            let c = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let who = account();
            let mut got = Vec::new();
            for (command, pairs) in [
                (COMMAND_NAMES_GET, vec![("ref", who.as_str())]),
                (COMMAND_NAMES_FIND, vec![]),
            ] {
                got.push(invoke(&c.client, command, "", &pairs).await);
            }
            drop(stop);
            got
        })
        .await
}

/// An AI run whose profile does NOT list the names keys is refused on get AND on find (no shipped profile lists them).
#[tokio::test(flavor = "current_thread")]
async fn a_run_without_the_keys_in_its_profile_is_refused() {
    for keys in [vec![], vec!["people.get", "people.list"]] {
        names_no(&names_in_a_run(keys).await);
    }
}

/// A run whose profile lists the keys is let in: the permit is the data that decides, no run is named in code.
#[tokio::test(flavor = "current_thread")]
async fn a_run_whose_profile_lists_the_keys_reads_the_names() {
    let got = names_in_a_run(vec![COMMAND_NAMES_GET, COMMAND_NAMES_FIND]).await;
    names_yes(&got);
    let one_only = names_in_a_run(vec![COMMAND_NAMES_GET]).await;
    assert!(!one_only[0].failed && one_only[1].failed, "{one_only:?}");
}
