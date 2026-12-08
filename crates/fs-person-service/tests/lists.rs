//! M3: the list `rows@1.1.0` and the single record `single-record@1.3.0` of the person module over a real socket and the real
//! `Guarded<PersonCore>`: page, order, filter, state column, repeated values, no second person, and a bot sees nothing.
//!
//! Pattern: Scenario test (given a store with the sample profiles, when a client reads, then the records of the forms).
#![cfg(unix)]

mod common;

use common::{Repo, Shown, all, field, page_with, seeded, serve_service};
use fs_interfaces::formsource_capnp::form_source;
use fs_objects::{Query, Store};
use fs_person::{MeRepo, sample_anchor, sample_profiles};
use fs_person_service::{
    COMMAND_DELETE, COMMAND_PROFILE_CREATE, COMMAND_UPDATE, FORM_RECORD, FORM_ROWS, record_fields,
};
use tokio::task::LocalSet;

const FIRST: &str = "urn:uuid:01900000-0000-7000-8000-000000000001"; // Amara Zolenko (describes me)

async fn owner_reads<F, Fut>(repo: Repo, body: F)
where
    F: FnOnce(form_source::Client) -> Fut,
    Fut: std::future::Future<Output = ()>,
{
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let service = common::open(repo).await;
            let (socket, _stop) = serve_service(dir.path(), service).await;
            let c = fs_rpc::connect::<form_source::Client>(&socket)
                .await
                .unwrap();
            body(c.client.clone()).await;
        })
        .await;
}

fn labels(shown: &Shown) -> Vec<&str> {
    shown.rows.iter().map(|r| field(r, "label")).collect()
}

/// The list: people only, in name order, the state of each row, one value per column, the first picture as `media`.
#[tokio::test(flavor = "current_thread")]
async fn the_list_shows_people_with_state_and_one_value_per_column() {
    owner_reads(seeded().await, |source| async move {
        let list = page_with(&source, FORM_ROWS, "all", "", 0).await.unwrap();
        assert_eq!(
            labels(&list),
            [
                "A. Zolenko",
                "Amara Z.",
                "Amara Zolenko",
                "Assistent Sol",
                "Mr. John Q. Public, Esq.",
                "Soo-jin Marchetti",
                "Tariq Lindqvist"
            ]
        );
        assert_eq!(list.total, Some(7));
        assert_eq!(list.next, "");
        assert_eq!(
            list.may,
            [COMMAND_PROFILE_CREATE],
            "the owner may make a profile"
        );
        assert!(
            list.rows
                .iter()
                .all(|r| r.1 == [COMMAND_UPDATE, COMMAND_DELETE]),
            "the owner may change and delete each profile"
        );
        let states: Vec<_> = list.rows.iter().map(|r| field(r, "state")).collect();
        assert_eq!(
            states,
            [
                "contact", "me", "me", "account", "contact", "account", "account"
            ]
        );
        let amara = &list.rows[2];
        assert_eq!(
            all(amara, "emails"),
            ["amara@example.org"],
            "ONE e-mail, the preferred one, not both"
        );
        assert_eq!(all(amara, "phones"), ["tel:+493023125000"]);
        assert_eq!(
            field(amara, "media"),
            "https://example.org/sample/amara.jpg"
        );
        let tariq = &list.rows[6];
        assert_eq!(field(tariq, "label"), "Tariq Lindqvist");
        assert_eq!(all(tariq, "phones"), ["tel:+493023125002"]);
        let john = &list.rows[4];
        assert_eq!(field(john, "nicknames"), "Johnny");
        assert_eq!(field(john, "organizations"), "Example Inc.");
        assert_eq!(field(john, "titles"), "Research Scientist");
        for row in &list.rows {
            for path in ["uid", "prodId", "name", "notes"] {
                assert!(all(row, path).is_empty(), "{path} is not a column");
            }
        }
    })
    .await;
}

/// Filter and paging together over the wire: page size 2 with the device and the group between the people.
#[tokio::test(flavor = "current_thread")]
async fn pages_with_a_cursor_join_to_the_list_and_never_show_a_group() {
    owner_reads(seeded().await, |source| async move {
        let whole = page_with(&source, FORM_ROWS, "", "", 0).await.unwrap();
        assert_eq!(whole.total, Some(7), "the total counts the listed people");
        let (mut joined, mut cursor, mut pages) = (Vec::new(), String::new(), 0);
        loop {
            let p = page_with(&source, FORM_ROWS, "all", &cursor, 2)
                .await
                .unwrap();
            assert_eq!(
                p.total, None,
                "the door counts only a set read whole in one call"
            );
            joined.extend(p.rows.iter().map(|r| r.0.clone()));
            pages += 1;
            if p.next.is_empty() {
                break;
            }
            assert_eq!(p.rows.len(), 2);
            cursor = p.next;
        }
        assert_eq!((joined.len(), pages), (7, 4));
        assert_eq!(
            joined,
            whole.rows.iter().map(|r| r.0.clone()).collect::<Vec<_>>()
        );
        for kind in [
            "Quillon Team",
            "Tamarind Works Ltd",
            "Rathaus Beispielstadt",
            "Laptop Amara",
        ] {
            assert!(!labels(&whole).contains(&kind), "{kind} is no person");
        }
        let bad = page_with(&source, FORM_ROWS, "all", "not-a-number", 2)
            .await
            .err()
            .unwrap();
        assert!(
            bad.to_string().contains("form-source-bad-arguments"),
            "{bad}"
        );
        let scope = page_with(&source, FORM_ROWS, "everybody", "", 2)
            .await
            .err()
            .unwrap();
        assert!(
            scope.to_string().contains("form-source-unknown-scope"),
            "{scope}"
        );
    })
    .await;
}

/// One profile as a whole: several e-mails and phones come as the same path repeated, in the order of the card; `describes`
/// is the anchor; `uid` and `prodId` are not sent; a card that is no person is still readable by its id.
#[tokio::test(flavor = "current_thread")]
async fn the_single_record_repeats_the_values_of_a_field() {
    owner_reads(seeded().await, |source| async move {
        let anchor = sample_anchor().urn();
        let one = page_with(&source, FORM_RECORD, FIRST, "", 0).await.unwrap();
        assert_eq!(one.rows.len(), 1);
        let r = &one.rows[0];
        assert_eq!(r.0, FIRST);
        assert_eq!(field(r, "label"), "Amara Zolenko");
        assert_eq!(field(r, "state"), "me");
        assert_eq!(
            all(r, "emails"),
            ["amara@example.org", "amara.zolenko@arbeit.example.org"],
            "two mails, two values, never joined"
        );
        assert_eq!(all(r, "phones"), ["tel:+493023125000", "tel:+491713920001"]);
        assert_eq!(all(r, "addresses"), ["Musterweg 12\n10115 Berlin"]);
        assert_eq!(all(r, "describes"), [anchor.as_str()]);
        assert_eq!(all(r, "kind"), ["individual"]);
        for path in ["uid", "prodId"] {
            assert!(all(r, path).is_empty(), "{path} is not sent");
        }
        let allowed = record_fields();
        for (path, _) in &r.2 {
            assert!(
                ["label", "state", "media"].contains(&path.as_str()) || allowed.contains(path),
                "{path}"
            );
        }
        // the bare UUID names the same profile; an unknown id is an empty page, not an error
        let bare = page_with(&source, FORM_RECORD, &FIRST["urn:uuid:".len()..], "", 0)
            .await
            .unwrap();
        assert_eq!(bare.rows.len(), 1);
        let none = page_with(
            &source,
            FORM_RECORD,
            "urn:uuid:01900000-0000-7000-8000-0000000000ff",
            "",
            0,
        )
        .await
        .unwrap();
        assert_eq!(none.rows.len(), 0);
        let junk = page_with(&source, FORM_RECORD, "no id", "", 0)
            .await
            .err()
            .unwrap();
        assert!(
            junk.to_string().contains("form-source-unknown-scope"),
            "{junk}"
        );
        // the group card (directory entry 5) is no row of the list but a record of its own id
        let group = page_with(
            &source,
            FORM_RECORD,
            "urn:uuid:00000000-0000-7000-8000-000000000005",
            "",
            0,
        )
        .await
        .unwrap();
        assert_eq!(field(&group.rows[0], "label"), "Quillon Team");
    })
    .await;
}

/// "One person": the anchor is never a row, no profile has its id (the single record of that id is the anchor itself), reading makes no person, and the stored persons stay one.
#[tokio::test(flavor = "current_thread")]
async fn no_second_person_next_to_the_anchor() {
    let repo = seeded().await;
    let persons = |repo: Repo| async move {
        repo.0
            .query(&Query::new().of_type("Person"))
            .await
            .unwrap()
            .len()
    };
    assert_eq!(persons(repo.clone()).await, 1);
    let kept = repo.clone();
    owner_reads(repo, |source| async move {
        let list = page_with(&source, FORM_ROWS, "all", "", 0).await.unwrap();
        let anchor = sample_anchor().urn();
        assert!(
            list.rows.iter().all(|r| r.0 != anchor),
            "the anchor is no row"
        );
        assert!(
            sample_profiles()
                .iter()
                .all(|p| format!("urn:uuid:{}", p.id) != anchor)
        );
        // the single record of the anchor's id is the anchor itself, no profile, with nothing to run
        let own = page_with(&source, FORM_RECORD, &anchor, "", 0)
            .await
            .unwrap();
        assert_eq!(own.rows.len(), 1);
        assert_eq!(own.rows[0].0, anchor);
        assert_eq!(field(&own.rows[0], "type"), "Person");
        assert_eq!(all(&own.rows[0], "label"), [] as [&str; 0]);
        // its name is the one of a profile that describes it (RN-6); a bot sees no record and so no name (below, bot.rs)
        assert_eq!(all(&own.rows[0], "name"), ["Amara Z."]);
        assert!(own.may.is_empty() && own.rows[0].1.is_empty());
        // two profiles describe the anchor and are two rows with the same state, not two people
        let mine = list
            .rows
            .iter()
            .filter(|r| field(r, "state") == "me")
            .count();
        assert_eq!(mine, 2);
    })
    .await;
    assert_eq!(persons(kept.clone()).await, 1);
    assert_eq!(kept.me().await.unwrap(), Some(sample_anchor()));
}
