//! M3: a bot sees nothing of the lists. FIRST LOCK (what this file shows for a bot): the door of fs-rpc refuses a bot without a run
//! (`outside profile`), even where the rules of the module would allow everything. The second lock, `PersonRules`, is proven in
//! `rights_module.rs`.
//!
//! Pattern: Scenario test.
#![cfg(unix)]

mod at_support;
mod common;

use common::{invoke, page_with, refused_at_the_door, seeded, serve_service};
use fs_kernel_interfaces::decision::{Decide, Ruling};
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::{
    Allowed, Ask, Context, Denied, HiddenReason, RightsRules, Verdict,
};
use fs_person_service::{FORM_RECORD, FORM_ROWS, FORM_TILES, Owner, PersonCore, PersonService};
use fs_rpc::{AllBots, FixedPerson, OsUserIsPerson, Ports};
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

const FIRST: &str = "urn:uuid:01900000-0000-7000-8000-000000000001"; // Amara Zolenko (describes me)

/// A bot without a run gets no row and no total on any form, and cannot tell an unknown id from a known one, whatever the rules
/// of the module say.
#[tokio::test(flavor = "current_thread")]
async fn a_bot_sees_nothing_not_even_with_lax_rules() {
    for lax in [false, true] {
        let repo = seeded().await;
        let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
        LocalSet::new()
            .run_until(async {
                let owner = Owner::read(&*repo).await.unwrap();
                let core = if lax {
                    PersonCore::with_rules(repo.clone(), owner.clone(), Box::new(AllowAll))
                } else {
                    PersonCore::new(repo.clone(), owner.clone())
                };
                let service = PersonService::guarding(core, Ports::new(AllBots, owner), |_| {});
                let (socket, _stop) = serve_service(dir.path(), service).await;
                let c = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                    .await
                    .unwrap();
                // the record of the person carries its name (RN-6): refused like every record
                let anchor = fs_person::sample_anchor().urn();
                for (form, scope) in [
                    (FORM_RECORD, anchor.as_str()),
                    (FORM_ROWS, "all"),
                    (FORM_TILES, "all"),
                    (FORM_RECORD, FIRST),
                    (FORM_RECORD, "urn:uuid:01900000-0000-7000-8000-0000000000ff"),
                ] {
                    refused_at_the_door(page_with(&c.client, form, scope, "", 0).await);
                }
                // nor through the read words: a known person and an unknown one are refused alike
                let unknown = "urn:uuid:01900000-0000-7000-8000-0000000000ff";
                let mut answers = Vec::new();
                for (command, record, args) in [
                    ("people.get", anchor.as_str(), &[][..]),
                    ("people.get", unknown, &[]),
                    ("people.list", "", &[]),
                    ("people.search", "", &[("text", "a")]),
                ] {
                    let a = invoke(&c.client, command, record, args).await;
                    assert!(a.failed && a.record.is_empty(), "{command}: {a:?}");
                    answers.push(a);
                }
                assert_eq!(
                    (&answers[0].kind, &answers[0].detail),
                    (&answers[1].kind, &answers[1].detail)
                );
            })
            .await;
    }
}

/// Another person (a connection that acts for somebody else) gets an empty, refused page on the tiles as on the list.
#[tokio::test(flavor = "current_thread")]
async fn another_person_sees_no_tiles() {
    let repo = seeded().await;
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let owner = Owner::read(&*repo).await.unwrap();
            let core = PersonCore::new(repo.clone(), owner);
            let other = fs_person::Anchor::new().person_ref();
            let service = PersonService::guarding(
                core,
                Ports::new(OsUserIsPerson, FixedPerson(other)),
                |_| {},
            );
            let (socket, _stop) = serve_service(dir.path(), service).await;
            let c = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            for form in [FORM_TILES, FORM_ROWS] {
                let shown = page_with(&c.client, form, "all", "", 0).await.unwrap();
                assert!(shown.rows.is_empty() && shown.may.is_empty(), "{form}");
                assert_eq!((shown.total, shown.next.as_str()), (None, ""), "{form}");
            }
        })
        .await;
}
