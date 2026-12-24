//! M3: the sample provider over a real socket: the same forms from fixed test data, `hello` says `fake`, nothing is written, and
//! the rights are the same as for a store: the sample does not let a bot or a stranger read.
//!
//! Pattern: Scenario test + Oracle (the store seeded with the sample is the oracle of the list the sample provider serves).
//! FIRST LOCK for a bot: the door of fs-rpc refuses a bot without a run (`outside profile`); another person is refused by the
//! rules of the module (`PersonRules`).
#![cfg(unix)]

mod at_support;
mod common;

use std::sync::Arc;

use common::{all, field, invoke, page_with, refused_at_the_door, seeded, serve_service};
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::SAMPLE_PROVIDER;
use fs_person::{Anchor, SampleRepo, sample_anchor};
use fs_person_service::{
    COMMAND_CREATE, FORM_ME, FORM_RECORD, FORM_ROWS, Owner, PersonCore, PersonService,
};
use fs_rpc::{AllBots, FixedPerson, OsUserIsPerson, Ports};
use tokio::task::LocalSet;

enum Asker {
    Owner,
    Bot,
    Other,
}

/// What a client of the sample service gets: the ids of the list, the single record of the first profile, `me`, the provider word.
struct Seen {
    list: Vec<String>,
    one: usize,
    me: usize,
    provider: String,
}

async fn ask(asker: Asker) -> Seen {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let repo = Arc::new(SampleRepo::new());
    LocalSet::new()
        .run_until(async {
            let owner = Owner::read(&*repo).await.unwrap();
            let ports = match asker {
                Asker::Owner => Ports::new(OsUserIsPerson, owner.clone()),
                Asker::Bot => Ports::new(AllBots, owner.clone()),
                Asker::Other => Ports::new(OsUserIsPerson, FixedPerson(Anchor::new().person_ref())),
            };
            let core = PersonCore::new(repo.clone(), owner);
            let service = PersonService::guarding(core, ports, |_| {});
            let (socket, _stop) = serve_service(dir.path(), service).await;
            let c = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let s = &c.client;
            let hello = s.hello_request().send().promise.await.unwrap();
            let provider = hello
                .get()
                .unwrap()
                .get_provider()
                .unwrap()
                .to_str()
                .unwrap()
                .to_owned();
            if matches!(asker, Asker::Bot) {
                for (form, scope) in [
                    (FORM_ROWS, "all"),
                    (FORM_RECORD, "urn:uuid:01900000-0000-7000-8000-000000000001"),
                    (FORM_ME, ""),
                ] {
                    refused_at_the_door(page_with(s, form, scope, "", 0).await);
                }
                return Seen {
                    list: Vec::new(),
                    one: 0,
                    me: 0,
                    provider,
                };
            }
            let list = page_with(s, FORM_ROWS, "all", "", 0).await.unwrap();
            let one = page_with(
                s,
                FORM_RECORD,
                "urn:uuid:01900000-0000-7000-8000-000000000001",
                "",
                0,
            )
            .await
            .unwrap();
            let me = page_with(s, FORM_ME, "", "", 0).await.unwrap();
            Seen {
                list: list.rows.iter().map(|r| r.0.clone()).collect(),
                one: one.rows.len(),
                me: me.rows.len(),
                provider,
            }
        })
        .await
}

/// The sample serves the list, the record and `me`, says `fake`, and is the same on every run.
#[tokio::test(flavor = "current_thread")]
async fn the_sample_serves_the_forms_and_says_it_is_sample_data() {
    let a = ask(Asker::Owner).await;
    assert_eq!(a.provider, SAMPLE_PROVIDER);
    assert_eq!((a.list.len(), a.one, a.me), (7, 1, 1));
    let b = ask(Asker::Owner).await;
    assert_eq!(a.list, b.list, "the same ids on every run");
}

/// The store seeded with the sample serves the very list the sample provider does (the sample is no second truth about the order).
#[tokio::test(flavor = "current_thread")]
async fn the_sample_list_is_the_list_of_a_store_with_the_sample() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let repo = seeded().await;
    let from_store = LocalSet::new()
        .run_until(async {
            let service = common::open(repo).await;
            let (socket, _stop) = serve_service(dir.path(), service).await;
            let c = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let list = page_with(&c.client, FORM_ROWS, "all", "", 0).await.unwrap();
            list.rows
        })
        .await;
    let ids: Vec<_> = from_store.iter().map(|r| r.0.clone()).collect();
    assert_eq!(ids, ask(Asker::Owner).await.list);
    assert_eq!(field(&from_store[2], "label"), "Amara Zolenko");
    assert_eq!(all(&from_store[2], "emails"), ["amara@example.org"]);
}

/// The sample is no way round the rights: a bot and a connection for another person see nothing of it.
#[tokio::test(flavor = "current_thread")]
async fn the_sample_does_not_get_round_the_rights() {
    for asker in [Asker::Bot, Asker::Other] {
        let s = ask(asker).await;
        assert_eq!(
            s.provider, SAMPLE_PROVIDER,
            "hello is not a read of records"
        );
        assert_eq!((s.list.len(), s.one, s.me), (0, 0, 0));
    }
}

/// `me.create` on the sample: "me" is there, nothing is made (it answers `me-exists` with the sample anchor).
#[tokio::test(flavor = "current_thread")]
async fn me_create_on_the_sample_makes_nothing() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let repo = Arc::new(SampleRepo::new());
            let service = common::open(repo).await;
            let (socket, _stop) = serve_service(dir.path(), service).await;
            let c = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let made = invoke(&c.client, COMMAND_CREATE, "", &[]).await;
            assert!(!made.failed, "{made:?}");
            assert_eq!(
                (made.text.as_str(), made.record),
                ("me-exists", sample_anchor().urn())
            );
        })
        .await;
}

/// Over the wire: exactly the AI account of the sample carries `mark`, in the list and in its single record.
#[tokio::test(flavor = "current_thread")]
async fn the_ai_account_is_marked_in_the_list_and_in_its_record() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let repo = Arc::new(SampleRepo::new());
    LocalSet::new()
        .run_until(async {
            let owner = Owner::read(&*repo).await.unwrap();
            let ports = Ports::new(OsUserIsPerson, owner.clone());
            let core = PersonCore::new(repo.clone(), owner);
            let service = PersonService::guarding(core, ports, |_| {});
            let (socket, _stop) = serve_service(dir.path(), service).await;
            let c = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let list = page_with(&c.client, FORM_ROWS, "all", "", 0).await.unwrap();
            let mut marked = 0;
            for row in &list.rows {
                let ai = field(row, "label") == "Assistent Sol";
                let want: &[&str] = if ai { &["core.ai"] } else { &[] };
                assert_eq!(all(row, "mark"), want, "{}", field(row, "label"));
                let one = page_with(&c.client, FORM_RECORD, &row.0, "", 0)
                    .await
                    .unwrap();
                assert_eq!(all(&one.rows[0], "mark"), want);
                marked += usize::from(ai);
            }
            assert_eq!(marked, 1);
        })
        .await;
}

/// The older minors still answer, with the same records and without the channel they do not have.
#[tokio::test(flavor = "current_thread")]
async fn the_older_minors_still_answer_without_the_mark() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let repo = Arc::new(SampleRepo::new());
    LocalSet::new()
        .run_until(async {
            let owner = Owner::read(&*repo).await.unwrap();
            let ports = Ports::new(OsUserIsPerson, owner.clone());
            let core = PersonCore::new(repo.clone(), owner);
            let service = PersonService::guarding(core, ports, |_| {});
            let (socket, _stop) = serve_service(dir.path(), service).await;
            let c = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let new = page_with(&c.client, FORM_ROWS, "all", "", 0).await.unwrap();
            let old = page_with(&c.client, "rows@1.0.0", "all", "", 0)
                .await
                .unwrap();
            assert_eq!(old.rows.len(), new.rows.len());
            for (before, row) in old.rows.iter().zip(&new.rows) {
                assert_eq!(before.0, row.0);
                assert_eq!(all(before, "mark"), [] as [&str; 0]);
                let one = page_with(&c.client, "single-record@1.2.0", &row.0, "", 0)
                    .await
                    .unwrap();
                assert_eq!(field(&one.rows[0], "label"), field(row, "label"));
                assert_eq!(all(&one.rows[0], "mark"), [] as [&str; 0]);
            }
        })
        .await;
}
