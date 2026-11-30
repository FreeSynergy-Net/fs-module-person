//! The three fields of the dialog beyond name, e-mail and phone: `organization`, `title`, `address` at create and update, through a
//! real socket. Each test names what a wrong implementation would get wrong.
//!
//! Pattern: Scenario test (given a store, when the owner calls, then the card shows exactly that).
#![cfg(unix)]

mod common;
#[macro_use]
mod crud_common;

use common::invoke;
use crud_common::{create, id_of};
use fs_person::ProfileRepo;
use fs_person_service::COMMAND_UPDATE;

/// A new profile keeps organization, title and address as the first entry of their field; an empty one is no field.
#[tokio::test(flavor = "current_thread")]
async fn create_takes_organization_title_and_address() {
    connected!(source, repo, {
        let made = create(
            source,
            &[
                ("name", "Ada Example"),
                ("organization", "Example Ltd"),
                ("title", "Engineer"),
                ("address", "1 Main Street, Springfield"),
            ],
        )
        .await;
        assert!(!made.failed, "{made:?}");
        let p = repo.get(id_of(&made.record)).await.unwrap().unwrap();
        assert_eq!(p.values("organizations").unwrap(), ["Example Ltd"]);
        assert_eq!(p.values("titles").unwrap(), ["Engineer"]);
        assert_eq!(
            p.values("addresses").unwrap(),
            ["1 Main Street, Springfield"]
        );
        let bare = create(source, &[("name", "Bob"), ("title", " ")]).await;
        let p = repo.get(id_of(&bare.record)).await.unwrap().unwrap();
        assert!(
            p.values("titles").unwrap().is_empty(),
            "a blank title is no title"
        );
    });
}

/// A change sets the new fields, replaces the first entry (not adds a second), and an empty text removes it; the other fields stay.
#[tokio::test(flavor = "current_thread")]
async fn update_sets_replaces_and_removes_the_new_fields() {
    connected!(source, repo, {
        let made = create(source, &[("name", "Ada"), ("email", "a@example.org")]).await;
        let id = id_of(&made.record);
        let set = invoke(
            source,
            COMMAND_UPDATE,
            "",
            &[
                ("id", &made.record),
                ("organization", "One"),
                ("title", "Boss"),
                ("address", "Road 1"),
            ],
        )
        .await;
        assert!(!set.failed, "{set:?}");
        let again = invoke(
            source,
            COMMAND_UPDATE,
            "",
            &[("id", &made.record), ("organization", "Two"), ("title", "")],
        )
        .await;
        assert!(!again.failed, "{again:?}");
        let p = repo.get(id).await.unwrap().unwrap();
        assert_eq!(
            p.values("organizations").unwrap(),
            ["Two"],
            "replaced, not added"
        );
        assert!(p.values("titles").unwrap().is_empty(), "empty removes");
        assert_eq!(p.values("addresses").unwrap(), ["Road 1"]);
        assert_eq!(p.values("emails").unwrap(), ["a@example.org"], "untouched");
    });
}
