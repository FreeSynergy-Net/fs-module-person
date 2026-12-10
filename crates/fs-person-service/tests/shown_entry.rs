//! A field with several entries: the one the list shows, the first one the record serves and the one `person.update` writes are
//! the same entry.
//!
//! Pattern: Scenario test (against the real service).
#![cfg(unix)]

mod common;
#[macro_use]
mod crud_common;

use common::{all, page_with};
use crud_common::{create, id_of, rewrite, update};
use fs_interfaces::formsource_capnp::form_source;
use fs_person::ProfileRepo;
use fs_person_service::{FORM_RECORD, FORM_ROWS};
use serde_json::json;

/// Two entries per field; where the field has a `pref`, the one with the HIGHER id is the preferred one.
fn two_of_each() -> serde_json::Value {
    json!({
        "emails": {
            "e1": {"address": "other@example.org", "pref": 2, "contexts": {"work": true}},
            "e2": {"address": "shown@example.org", "pref": 1, "contexts": {"private": true}}
        },
        "phones": {
            "p1": {"number": "tel:+1", "contexts": {"work": true}},
            "p2": {"number": "tel:+2", "pref": 3}
        },
        "addresses": {
            "a1": {"full": "Other Road 1", "pref": 9, "contexts": {"work": true}},
            "a2": {"full": "Shown Road 2", "pref": 4}
        },
        "organizations": {"o1": {"name": "Shown Ltd"}, "o2": {"name": "Other Ltd"}},
        "titles": {"t1": {"name": "Shown"}, "t2": {"name": "Other"}}
    })
}

/// (parameter, field, the id of the shown entry)
const SHOWN: [(&str, &str, &str); 5] = [
    ("email", "emails", "e2"),
    ("phone", "phones", "p2"),
    ("address", "addresses", "a2"),
    ("organization", "organizations", "o1"),
    ("title", "titles", "t1"),
];

/// The card as JSON with the members of `entries` put over it.
fn put(card: &mut fs_lib_jscontact::Card, entries: &serde_json::Value) {
    let mut v = card.to_value();
    for (k, e) in entries.as_object().unwrap() {
        v[k] = e.clone();
    }
    *card = serde_json::from_value(v).unwrap();
}

/// The values of `field` the record form serves, in its order.
async fn served(source: &form_source::Client, record: &str, field: &str) -> Vec<String> {
    let one = page_with(source, FORM_RECORD, record, "", 0).await.unwrap();
    all(&one.rows[0], field)
        .into_iter()
        .map(str::to_owned)
        .collect()
}

#[tokio::test(flavor = "current_thread")]
async fn the_record_serves_first_what_the_list_shows() {
    connected!(source, repo, {
        let made = create(source, &[("name", "Two Of Each")]).await;
        rewrite(&repo, id_of(&made.record), |c| put(c, &two_of_each())).await;
        for (field, first) in [
            ("emails", "shown@example.org"),
            ("phones", "tel:+2"),
            ("addresses", "Shown Road 2"),
            ("organizations", "Shown Ltd"),
            ("titles", "Shown"),
        ] {
            let values = served(source, &made.record, field).await;
            assert_eq!(values.len(), 2, "{field}");
            assert_eq!(values[0], first, "{field}");
        }
        let list = page_with(source, FORM_ROWS, "", "", 10).await.unwrap();
        assert_eq!(all(&list.rows[0], "emails"), ["shown@example.org"]);
        assert_eq!(all(&list.rows[0], "phones"), ["tel:+2"]);
    });
}

#[tokio::test(flavor = "current_thread")]
async fn a_change_touches_only_the_shown_entry() {
    connected!(source, repo, {
        let made = create(source, &[("name", "Two Of Each")]).await;
        let id = id_of(&made.record);
        let before = rewrite(&repo, id, |c| put(c, &two_of_each())).await;
        let pairs = SHOWN.map(|(param, ..)| (param, "new@example.org"));
        let done = update(source, &repo, &made.record, &pairs).await;
        assert!(!done.failed, "{done:?}");
        let after = repo.get(id).await.unwrap().unwrap().card.to_value();
        let mut expected = before.card.to_value();
        expected["emails"]["e2"]["address"] = json!("new@example.org");
        expected["phones"]["p2"]["number"] = json!("new@example.org");
        expected["addresses"]["a2"]["full"] = json!("new@example.org");
        expected["organizations"]["o1"]["name"] = json!("new@example.org");
        expected["titles"]["t1"]["name"] = json!("new@example.org");
        for (_, field, _) in SHOWN {
            assert_eq!(after[field], expected[field], "{field}");
        }
    });
}

#[tokio::test(flavor = "current_thread")]
async fn clearing_removes_only_the_shown_entry() {
    connected!(source, repo, {
        let made = create(source, &[("name", "Two Of Each")]).await;
        let id = id_of(&made.record);
        let before = rewrite(&repo, id, |c| put(c, &two_of_each())).await;
        let pairs = SHOWN.map(|(param, ..)| (param, ""));
        let done = update(source, &repo, &made.record, &pairs).await;
        assert!(!done.failed, "{done:?}");
        let after = repo.get(id).await.unwrap().unwrap().card.to_value();
        let mut expected = before.card.to_value();
        for (_, field, key) in SHOWN {
            expected[field].as_object_mut().unwrap().remove(key);
            assert_eq!(after[field], expected[field], "{field}");
        }
    });
}

/// Entries that hold no text (an address of a country only, an organisation of units only, a blank text) are shown nowhere, so
/// no save writes over them or removes them.
#[tokio::test(flavor = "current_thread")]
async fn an_entry_without_text_is_never_written_over() {
    connected!(source, repo, {
        let made = create(source, &[("name", "Textless")]).await;
        let id = id_of(&made.record);
        let before = rewrite(&repo, id, |c| {
            put(
                c,
                &json!({
                    "addresses": {
                        "a1": {"countryCode": "DE", "pref": 1},
                        "a2": {"full": " ", "countryCode": "AT"},
                        "a3": {"full": "Second Road 3"}
                    },
                    "organizations": {
                        "o1": {"units": [{"name": "Unit"}]},
                        "o2": {"name": "Named Ltd"}
                    }
                }),
            );
        })
        .await;
        assert_eq!(
            served(source, &made.record, "addresses").await,
            ["Second Road 3"]
        );
        // the dialog sends what it shows, unchanged: nothing of the card changes
        let same = [("address", "Second Road 3"), ("organization", "Named Ltd")];
        let done = update(source, &repo, &made.record, &same).await;
        assert!(!done.failed, "{done:?}");
        let after = repo.get(id).await.unwrap().unwrap();
        assert_eq!(after.card.addresses, before.card.addresses);
        assert_eq!(after.card.organizations, before.card.organizations);
        // clearing removes the shown ones; the textless stay
        let none = [("address", ""), ("organization", "")];
        let done = update(source, &repo, &made.record, &none).await;
        assert!(!done.failed, "{done:?}");
        let after = repo.get(id).await.unwrap().unwrap().card;
        assert_eq!(after.addresses.keys().collect::<Vec<_>>(), ["a1", "a2"]);
        assert_eq!(after.organizations.keys().collect::<Vec<_>>(), ["o1"]);
        // with nothing shown, a text is a new entry
        let new = [("address", "New Road 4"), ("organization", "New Ltd")];
        let done = update(source, &repo, &made.record, &new).await;
        assert!(!done.failed, "{done:?}");
        let card = repo.get(id).await.unwrap().unwrap().card;
        assert_eq!(card.addresses.len(), 3);
        assert_eq!(card.addresses["a1"], before.card.addresses["a1"]);
        assert_eq!(card.addresses["a2"], before.card.addresses["a2"]);
        assert_eq!(card.organizations["o1"], before.card.organizations["o1"]);
        assert_eq!(
            served(source, &made.record, "addresses").await,
            ["New Road 4"]
        );
    });
}

/// The address input is one line: a multi-line address that comes back with its line breaks dropped or turned into blanks keeps
/// its text and its parts; another text replaces them.
#[tokio::test(flavor = "current_thread")]
async fn a_one_line_input_keeps_a_multi_line_address() {
    connected!(source, repo, {
        let made = create(source, &[("name", "Two Lines")]).await;
        let id = id_of(&made.record);
        let before = rewrite(&repo, id, |c| {
            put(
                c,
                &json!({"addresses": {"a1": {
                    "full": "Long Road 1\n12345 Town",
                    "components": [{"kind": "locality", "value": "Town"}]
                }}}),
            );
        })
        .await;
        for sent in [
            "Long Road 1 12345 Town",
            "Long Road 112345 Town",
            "  Long   Road 1\t12345\u{a0}Town ",
            "Long Road 1\r\n12345 Town",
        ] {
            let done = update(source, &repo, &made.record, &[("address", sent)]).await;
            assert!(!done.failed, "{done:?}");
            let after = repo.get(id).await.unwrap().unwrap().card;
            assert_eq!(after.addresses, before.card.addresses, "{sent:?}");
        }
        let other = [("address", "Long Road 2 12345 Town")];
        let done = update(source, &repo, &made.record, &other).await;
        assert!(!done.failed, "{done:?}");
        let after = repo.get(id).await.unwrap().unwrap().card.to_value();
        assert_eq!(after["addresses"]["a1"]["full"], "Long Road 2 12345 Town");
        assert!(after["addresses"]["a1"].get("components").is_none());
    });
}

/// Clearing the organization takes the `organizationId` off every title that pointed at it; the titles and the links to other
/// organizations stay, and the next organization inherits nothing. Renaming keeps the link.
#[tokio::test(flavor = "current_thread")]
async fn clearing_an_organization_leaves_no_title_pointing_at_it() {
    connected!(source, repo, {
        let made = create(source, &[("name", "Linked")]).await;
        let id = id_of(&made.record);
        rewrite(&repo, id, |c| {
            put(
                c,
                &json!({
                    "organizations": {"o1": {"name": "Shown Ltd"}, "o2": {"name": "Other Ltd"}},
                    "titles": {
                        "t1": {"name": "Chair", "organizationId": "o1"},
                        "t2": {"name": "Member", "organizationId": "o2"},
                        "t3": {"name": "Treasurer", "organizationId": "o1"}
                    }
                }),
            );
        })
        .await;
        let renamed = [("organization", "Shown GmbH")];
        let done = update(source, &repo, &made.record, &renamed).await;
        assert!(!done.failed, "{done:?}");
        let card = repo.get(id).await.unwrap().unwrap().card.to_value();
        assert_eq!(card["titles"]["t1"]["organizationId"], "o1");

        let done = update(source, &repo, &made.record, &[("organization", "")]).await;
        assert!(!done.failed, "{done:?}");
        let card = repo.get(id).await.unwrap().unwrap().card.to_value();
        assert!(card["organizations"].get("o1").is_none());
        for (key, name) in [("t1", "Chair"), ("t3", "Treasurer")] {
            assert_eq!(card["titles"][key]["name"], name);
            assert!(card["titles"][key].get("organizationId").is_none(), "{key}");
        }
        assert_eq!(card["titles"]["t2"]["organizationId"], "o2");
    });
}

/// A link that is already dangling in foreign data (a title whose organization is not on the card) is not made worse and does not
/// lock the card: another field changes, the link stays as it was. (A change that WOULD leave a title pointing at a missing
/// organization is refused: the unit row of `profile_patch.rs`; the clearing above unlinks first, so it never gets there.)
#[tokio::test(flavor = "current_thread")]
async fn a_foreign_dangling_title_link_is_not_made_worse() {
    connected!(source, repo, {
        let made = create(source, &[("name", "Dangling")]).await;
        let id = id_of(&made.record);
        rewrite(&repo, id, |c| {
            put(
                c,
                &json!({"titles": {"t1": {"name": "Chair", "organizationId": "o9"}}}),
            );
        })
        .await;
        let done = update(source, &repo, &made.record, &[("phone", "1")]).await;
        assert!(!done.failed, "{done:?}");
        let card = repo.get(id).await.unwrap().unwrap().card.to_value();
        assert_eq!(card["titles"]["t1"]["organizationId"], "o9");
    });
}

/// The edit dialog sends the name back as the record serves it, stored (`full`) or composed from the parts: the name stays as it
/// is, with its parts. Another name replaces them.
#[tokio::test(flavor = "current_thread")]
async fn an_unchanged_name_keeps_its_parts() {
    let parts = json!([
        {"kind": "surname", "value": "Doe"},
        {"kind": "given", "value": "Jane"}
    ]);
    let names = [
        json!({"full": "Jane Doe", "components": parts}),
        json!({"components": parts}),
        json!({"components": parts, "isOrdered": true, "defaultSeparator": ", "}),
        json!({"components": [
            {"kind": "given", "value": "Jane"},
            {"kind": "separator", "value": "-"},
            {"kind": "given2", "value": "Ann"}
        ], "isOrdered": true, "defaultSeparator": ""}),
    ];
    connected!(source, repo, {
        let made = create(source, &[("name", "Before")]).await;
        let id = id_of(&made.record);
        for name in names {
            let before = rewrite(&repo, id, |c| put(c, &json!({"name": name}))).await;
            let shown = served(source, &made.record, "name").await.remove(0);
            let same = [("name", shown.as_str())];
            let done = update(source, &repo, &made.record, &same).await;
            assert!(!done.failed, "{done:?}");
            let after = repo.get(id).await.unwrap().unwrap().card;
            assert_eq!(after.name, before.card.name, "{shown:?}");
        }
        let other = [("name", "John Roe")];
        let done = update(source, &repo, &made.record, &other).await;
        assert!(!done.failed, "{done:?}");
        let after = repo.get(id).await.unwrap().unwrap().card.to_value();
        assert_eq!(after["name"]["full"], "John Roe");
        assert!(after["name"].get("components").is_none());
    });
}
