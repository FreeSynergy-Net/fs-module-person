//! The kit rows of `people.names.get` and `people.names.find`: name and mark of one person, pages with a cursor, a service without a run
//! may call these two keys and nothing else, one line per name, a gap is `unknown` and never a human.
//!
//! Pattern: Contract test (the declared commands) + Scenario test over the real core and the real door, with a counter-proof (the
//! rules without the per-key exception refuse the service, so the exception is the rules of the module).
#![cfg(unix)]

mod common;

use std::sync::Arc;

use common::{Answer, invoke, seeded, serve_service};
use fs_kernel_interfaces::decision::Decide;
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::{
    Actor, Allowed, Ask, Caller, Connection, Context, Denied, HiddenReason, RightsRules, Verdict,
};
use fs_kernel_interfaces::object::Answer as Tri;
use fs_kernel_person_directory::{PersonNamesAnswer, PersonNamesPage};
use fs_person::{Anchor, PersonRepo, SampleRepo, sample_anchor, sample_profiles};
use fs_person_service::{
    COMMAND_FACTS, COMMAND_NAMES_FIND, COMMAND_NAMES_GET, Owner, PersonCore, PersonRules,
    PersonService, is_names_read,
};
use fs_rpc::{FixedPerson, OsUserIsPerson, Ports, READ_COMMAND};
use fs_types::{BasicValue as _, PersonRef, Utc};
use tokio::task::LocalSet;

/// Pattern: Strategy (the wrong variant of `RightsRules`) - the rules of the module as they were before the exception: owner only.
struct OwnerOnly(PersonRules);

impl<'a> Decide<Ask<'a>> for OwnerOnly {
    type Yes = Allowed;
    type No = Denied;

    fn decide(&self, ask: &Ask<'a>) -> Verdict {
        // the same rules, asked for another key, so the per-key exception never applies
        let other = Ask::new(ask.who, "people.get", ask.record, ask.at);
        self.0.decide(&other)
    }
}

impl RightsRules for OwnerOnly {
    fn hidden(&self, who: &Context, record: &str, field: &str) -> Option<HiddenReason> {
        self.0.hidden(who, record, field)
    }
}

/// A context on a living connection (the returned `Connection` keeps it alive).
fn context(actor: Actor, person: PersonRef) -> (Context, Connection) {
    let connection = Connection::new();
    let who = Caller::Connection {
        system_id: "1000".into(),
        system_name: None,
    };
    let cx = Context::from_connection(who, actor, person).over(&connection);
    (cx, connection)
}

#[derive(Clone, Copy)]
enum Asker {
    Owner,
    OtherPerson,
}

fn account_of(label: &str) -> String {
    sample_profiles()
        .into_iter()
        .find(|p| p.card.display_name() == label && p.describes.is_some())
        .and_then(|p| p.describes)
        .expect("a card of the sample that describes an account")
}

/// One call: the command, the record and the arguments.
type Call<'a> = (&'a str, &'a str, Vec<(&'a str, &'a str)>);

/// Every call of `calls` as `(command, record, pairs)`, answered for `asker` over `repo`; `strict` swaps in the rules without the exception.
async fn ask<R: PersonRepo + 'static>(
    repo: Arc<R>,
    asker: Asker,
    strict: bool,
    calls: &[Call<'_>],
) -> Vec<Answer> {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let owner = Owner::read(&*repo).await.unwrap();
            let ports = match asker {
                Asker::Owner => Ports::new(OsUserIsPerson, owner.clone()),
                Asker::OtherPerson => {
                    Ports::new(OsUserIsPerson, FixedPerson(Anchor::new().person_ref()))
                }
            };
            let core = if strict {
                let rules = OwnerOnly(PersonRules::new(owner.clone()));
                PersonCore::with_rules(repo.clone(), owner, Box::new(rules))
            } else {
                PersonCore::new(repo.clone(), owner)
            };
            let service = PersonService::guarding(core, ports, |_| {});
            let (socket, _stop) = serve_service(dir.path(), service).await;
            let c = fs_rpc::connect::<form_source::Client>(&socket)
                .await
                .unwrap();
            let mut got = Vec::new();
            for (command, record, pairs) in calls {
                got.push(invoke(&c.client, command, record, pairs).await);
            }
            got
        })
        .await
}

async fn get_of(asker: Asker, account: &str) -> Answer {
    let repo = Arc::new(SampleRepo::new());
    let call = [(COMMAND_NAMES_GET, "", vec![("ref", account)])];
    ask(repo, asker, false, &call).await.remove(0)
}

/// Row 1: get answers the name and the mark: an AI is `agent=yes`, a human `agent=no`. A flipped mark gates a human as an AI.
#[tokio::test(flavor = "current_thread")]
async fn get_answers_the_name_and_the_mark() {
    for (label, agent) in [("Assistent Sol", Tri::Yes), ("Soo-jin Marchetti", Tri::No)] {
        let account = account_of(label);
        let said = get_of(Asker::Owner, &account).await;
        assert!(!said.failed, "{said:?}");
        let got = PersonNamesAnswer::parse(&said.text).expect("the grammar");
        assert_eq!(got.name().text(), label);
        assert_eq!(got.agent(), agent, "{label}");
        assert_eq!(got.person().canonical(), account);
        // nothing but the three lines
        assert_eq!(said.text.lines().count(), 3, "{}", said.text);
        assert!(!said.text.contains("supervised"));
    }
}

/// Row 2: a person nobody is known about, a malformed ref and a missing ref are refused and answer nothing.
#[tokio::test(flavor = "current_thread")]
async fn get_of_a_stranger_is_refused() {
    for ask_ref in ["urn:uuid:01900000-0000-7000-8000-0000000000ee", "junk"] {
        let said = get_of(Asker::Owner, ask_ref).await;
        assert!(said.failed, "{said:?}");
        assert_eq!(said.text, "");
    }
    let repo = Arc::new(SampleRepo::new());
    let none = [(COMMAND_NAMES_GET, "", vec![])];
    assert!(ask(repo, Asker::Owner, false, &none).await[0].failed);
}

/// Row 3: find pages by the name shown, with a cursor while more follow and none on the last page; a text narrows it.
#[tokio::test(flavor = "current_thread")]
async fn find_pages_with_a_cursor() {
    let repo = Arc::new(SampleRepo::new());
    let all = [(COMMAND_NAMES_FIND, "", vec![])];
    let every = PersonNamesPage::parse(&ask(repo.clone(), Asker::Owner, false, &all).await[0].text)
        .expect("the grammar");
    assert!(every.rows().len() >= 3, "the sample has people");
    assert!(every.next().is_none(), "one page holds them all");
    let first = [(COMMAND_NAMES_FIND, "", vec![("limit", "2")])];
    let page =
        PersonNamesPage::parse(&ask(repo.clone(), Asker::Owner, false, &first).await[0].text)
            .expect("the grammar");
    assert_eq!(page.rows().len(), 2);
    assert_eq!(page.rows(), &every.rows()[..2]);
    let cursor = page.next().expect("more follow").0.clone();
    let second = [(
        COMMAND_NAMES_FIND,
        "",
        vec![("limit", "2"), ("cursor", cursor.as_str())],
    )];
    let page2 =
        PersonNamesPage::parse(&ask(repo.clone(), Asker::Owner, false, &second).await[0].text)
            .expect("the grammar");
    assert_eq!(page2.rows(), &every.rows()[2..(2 + page2.rows().len())]);
    let narrow = [(COMMAND_NAMES_FIND, "", vec![("text", "SOL")])];
    let few =
        PersonNamesPage::parse(&ask(repo.clone(), Asker::Owner, false, &narrow).await[0].text)
            .expect("the grammar");
    assert!(
        few.rows()
            .iter()
            .all(|r| r.name().text().to_lowercase().contains("sol"))
    );
    assert_ne!(few.rows().len(), 0);
    let none = [(COMMAND_NAMES_FIND, "", vec![("text", "zzzz-nobody")])];
    assert_eq!(ask(repo, Asker::Owner, false, &none).await[0].text, "");
}

/// Row 4: a caller who is not the owner may call these two keys, and NOT `person.facts` or `people.get`. The counter-proof: the
/// rules without the exception refuse it, so the exception is what lets it in.
#[tokio::test(flavor = "current_thread")]
async fn a_stranger_may_read_names_and_nothing_else() {
    let account = account_of("Assistent Sol");
    let calls = [
        (COMMAND_NAMES_GET, "", vec![("ref", account.as_str())]),
        (COMMAND_NAMES_FIND, "", vec![]),
        (COMMAND_FACTS, account.as_str(), vec![]),
        ("people.get", account.as_str(), vec![]),
    ];
    let repo = Arc::new(SampleRepo::new());
    let got = ask(repo.clone(), Asker::OtherPerson, false, &calls).await;
    assert!(!got[0].failed && !got[1].failed, "{got:?}");
    assert!(got[2].failed && got[3].failed, "{got:?}");
    assert_eq!(got[2].text, "");
    let strict = ask(repo, Asker::OtherPerson, true, &calls[..2]).await;
    assert!(strict.iter().all(|a| a.failed), "{strict:?}");
}

/// Row 4b: the rules themselves, for a bot without a run on a living connection (a service): the two keys are allowed, every other
/// key of the module (facts, the reads, the writes) is still `not-a-person`.
#[tokio::test(flavor = "current_thread")]
async fn the_rules_let_a_service_read_names_and_nothing_else() {
    let repo = SampleRepo::new();
    let owner = Owner::read(&repo).await.unwrap();
    let rules = PersonRules::new(owner);
    let (cx, _alive) = context(Actor::Bot, Anchor::new().person_ref());
    let at = Utc::from_millis(0);
    for key in [COMMAND_NAMES_GET, COMMAND_NAMES_FIND] {
        assert!(
            rules
                .decide(&Ask::new(&cx, key, None, at))
                .granted()
                .is_some(),
            "{key}"
        );
    }
    for key in [
        COMMAND_FACTS,
        "people.get",
        "people.list",
        "people.search",
        READ_COMMAND,
        "person.update",
    ] {
        let said = rules.decide(&Ask::new(&cx, key, None, at));
        assert!(
            said.granted().is_none(),
            "{key} must stay refused for a service"
        );
    }
    assert!(is_names_read(COMMAND_NAMES_GET) && !is_names_read(COMMAND_FACTS));
}

/// Row 5: a name with a line break is one line, so the grammar cannot be broken by a name.
#[tokio::test(flavor = "current_thread")]
async fn a_name_with_a_newline_is_one_line() {
    use fs_objects::{By, Envelope, Store, StoredObject, Write};
    use fs_person::{CONTENT_TYPE, MeRepo, PROFILE_TYPE};
    let repo = seeded().await;
    let anchor = sample_anchor();
    let mut card = sample_profiles()
        .into_iter()
        .find(|p| p.card.display_name() == "Soo-jin Marchetti")
        .expect("a card");
    let account = card.describes.clone().expect("it describes an account");
    let mut e = Envelope::new(PROFILE_TYPE, "Mia\nOwner");
    e.id = card.id;
    e.describes = card.describes.take();
    let mut value = card.card.to_value();
    value["name"]["full"] = serde_json::Value::String("Mia\nOwner".to_owned());
    let by = By::new(anchor.urn(), anchor.person_ref());
    let write = Write::Put {
        object: StoredObject::new(e, CONTENT_TYPE, value),
        expect: None,
    };
    repo.0.write_by(&by, vec![write]).await.unwrap();
    let _ = repo.me().await;
    let said = ask(
        repo.clone(),
        Asker::Owner,
        false,
        &[(COMMAND_NAMES_GET, "", vec![("ref", account.as_str())])],
    )
    .await;
    assert!(!said.is_empty() && !said[0].failed, "{said:?}");
    assert_eq!(said[0].text.lines().count(), 3, "{:?}", said[0].text);
    let got = PersonNamesAnswer::parse(&said[0].text).expect("the grammar");
    assert_eq!(got.name().text(), "Mia Owner");
}

/// Row 6: a person whose account nobody has answered for is `agent=unknown` (Open), never a human, in a store that keeps no kind.
#[tokio::test(flavor = "current_thread")]
async fn an_unknown_kind_is_open_never_a_human() {
    let repo = seeded().await;
    let me = sample_anchor().urn();
    let said = ask(
        repo,
        Asker::Owner,
        false,
        &[(COMMAND_NAMES_GET, "", vec![("ref", me.as_str())])],
    )
    .await;
    assert!(!said[0].failed, "{said:?}");
    assert!(said[0].text.ends_with("agent=unknown"), "{}", said[0].text);
    assert_eq!(
        PersonNamesAnswer::parse(&said[0].text).unwrap().agent(),
        Tri::Open
    );
}
