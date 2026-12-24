//! The group module's view of the person module: `person.facts` through a door whose peer is attested as a module seat.
#![allow(dead_code)]

use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_person_service::{Owner, PersonCore, PersonService};
use fs_rpc::{OsUserIsPerson, Ports};

use super::{Repo, invoke, serve_service};

/// What the group module is told about `account` (`person.facts` is for module seats only): a second door over the SAME store, whose
/// only connection is attested as the seat of the module `group`, as the starter will attest it. The answer in the words of the
/// two facts, `agent=<yes|no|open> supervised=<yes|no|open>`, for a test to compare (these words are the test's, not the wire).
pub async fn facts_as_group(repo: &Repo, account: &str) -> String {
    use fs_kernel_interfaces::decision::Answer;
    use fs_kernel_types::CheckedName as _;
    let word = |a: Answer| match a {
        Answer::Yes => "yes",
        Answer::No => "no",
        Answer::Open => "open",
    };
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let owner = Owner::read(&**repo).await.unwrap();
    let ports = Ports::new(OsUserIsPerson, owner.clone())
        .with_seat_profiles(fs_person_service::shipped_seats().unwrap());
    let service = PersonService::guarding(PersonCore::new(repo.clone(), owner), ports, |_| {})
        .attested_as(fs_rpc::Attested::Module(
            fs_rpc::ProviderName::parse("group").unwrap(),
        ));
    let (socket, _stop) = serve_service(dir.path(), service).await;
    let c = fs_rpc::connect::<form_source::Client>(&crate::at_support::at(&socket))
        .await
        .unwrap();
    let said = invoke(&c.client, fs_person_service::COMMAND_FACTS, account, &[]).await;
    assert!(!said.failed, "{said:?}");
    let facts =
        fs_kernel_person_directory::facts_wire::from_text(&said.text).expect("a PersonFactsAnswer");
    format!(
        "agent={} supervised={}",
        word(facts.agent()),
        word(facts.supervised())
    )
}
