//! The revision the caller saw: `person.update` and `person.delete` declare `expect: required` and take it as the expected revision
//! of the invocation (the `revision` of the row of `single-record`, `rows` and `tiles` is what the caller sends back); the store's
//! compare-and-set is the guard, so a record that moved on is never overwritten or deleted. Each test names what a wrong implementation would get wrong.
//!
//! Pattern: Scenario test (given a stored profile and the revision a dialog read, when the record moves on or not, then the call
//! is a conflict or it is applied).
#![cfg(unix)]

mod at_support;
mod common;
#[macro_use]
mod crud_common;

use common::{all, invoke, invoke_expect, page_with};
use crud_common::{create, id_of, refused, rev_of, rewrite};
use fs_person::ProfileRepo;
use fs_person_service::{
    COMMAND_DELETE, COMMAND_FACTS, COMMAND_PROFILE_CREATE, COMMAND_UPDATE, FORM_RECORD, FORM_ROWS,
    FORM_TILES,
};

/// What the dialog read: the `revision` of the single record (never a value of the row).
async fn read_rev(
    source: &fs_kernel_interfaces::formsource_capnp::form_source::Client,
    record: &str,
) -> String {
    let shown = page_with(source, FORM_RECORD, record, "", 1).await.unwrap();
    assert!(
        all(&shown.rows[0], "rev").is_empty(),
        "rev is no value any more"
    );
    assert_eq!(shown.revisions.len(), 1);
    assert!(
        !shown.revisions[0].is_empty(),
        "the record carries no revision"
    );
    shown.revisions[0].clone()
}

/// `single-record`, `rows` and `tiles` hand out the stored revision as `RecordView.revision`, and it is the one the store has;
/// a row never carries an empty one (conformance rule 11c) and never a value `rev`.
#[tokio::test(flavor = "current_thread")]
async fn the_reads_hand_out_the_stored_revision() {
    connected!(source, repo, {
        let made = create(source, &[("name", "Ada")]).await;
        let stored = rev_of(&repo, &made.record).await;
        assert_eq!(read_rev(source, &made.record).await, stored);
        let list = page_with(source, FORM_ROWS, "", "", 10).await.unwrap();
        let at = list.rows.iter().position(|r| r.0 == made.record).unwrap();
        assert_eq!(list.revisions[at], stored);
        assert!(
            all(&list.rows[at], "rev").is_empty(),
            "rev is no value any more"
        );
        // every row of every list form that offers update or delete carries one
        for form in [FORM_ROWS, FORM_TILES] {
            let shown = page_with(source, form, "", "", 10).await.unwrap();
            for (row, revision) in shown.rows.iter().zip(&shown.revisions) {
                let may_write = row
                    .1
                    .iter()
                    .any(|m| m == COMMAND_UPDATE || m == COMMAND_DELETE);
                assert!(
                    !may_write || !revision.is_empty(),
                    "{form}: {} has no revision",
                    row.0
                );
            }
        }
        // a change moves it, and the reads follow
        let done = crud_common::update(source, &repo, &made.record, &[("name", "Ada L.")]).await;
        assert!(!done.failed, "{done:?}");
        let moved = read_rev(source, &made.record).await;
        assert_ne!(moved, stored, "a write did not move the revision");
        assert_eq!(moved, rev_of(&repo, &made.record).await);
    });
}

/// The right revision is applied and the revision moves; the old one is stale at once.
#[tokio::test(flavor = "current_thread")]
async fn the_revision_the_dialog_read_is_applied_and_moves_on() {
    connected!(source, repo, {
        let made = create(source, &[("name", "Ada"), ("phone", "1")]).await;
        let id = id_of(&made.record);
        let read = read_rev(source, &made.record).await;
        let done = invoke_expect(
            source,
            COMMAND_UPDATE,
            &made.record,
            &[("name", "Ada Lovelace")],
            &read,
        )
        .await;
        assert!(!done.failed, "{done:?}");
        let after = repo.get(id).await.unwrap().unwrap();
        assert_eq!(after.card.display_name(), "Ada Lovelace");
        assert_ne!(after.rev.number().to_string(), read);
        // the same (old) revision again: stale
        let stale = invoke_expect(
            source,
            COMMAND_UPDATE,
            &made.record,
            &[("name", "Second")],
            &read,
        )
        .await;
        refused(&stale, "form-source-conflict");
        assert_eq!(
            repo.get(id).await.unwrap().unwrap(),
            after,
            "a stale call wrote"
        );
    });
}

/// A change made by someone else after the dialog read the record: the dialog's call is a conflict, nothing is written, and the
/// refusal names the revision the record has now (what the dialog reads again).
#[tokio::test(flavor = "current_thread")]
async fn a_foreign_change_in_between_is_a_conflict_that_names_the_current_revision() {
    connected!(source, repo, {
        let made = create(source, &[("name", "Ada"), ("email", "ada@example.org")]).await;
        let id = id_of(&made.record);
        let read = read_rev(source, &made.record).await;
        let theirs = rewrite(&repo, id, |c| {
            c.add_email("other@example.org");
        })
        .await;
        let now = rev_of(&repo, &made.record).await;
        assert_ne!(now, read, "the foreign write did not move the revision");
        let mine = invoke_expect(
            source,
            COMMAND_UPDATE,
            &made.record,
            &[("email", "mine@example.org")],
            &read,
        )
        .await;
        refused(&mine, "form-source-conflict");
        assert!(mine.detail.contains(&format!("rev {now}")), "{mine:?}");
        assert_eq!(
            repo.get(id).await.unwrap().unwrap(),
            theirs,
            "the stale call wrote over the foreign change"
        );
    });
}

/// Clearing a field twice with the same revision: the second is a conflict (the first moved the revision).
#[tokio::test(flavor = "current_thread")]
async fn clearing_twice_with_the_same_revision_is_a_conflict() {
    connected!(source, _repo, {
        let made = create(source, &[("name", "Ada"), ("phone", "1")]).await;
        let read = read_rev(source, &made.record).await;
        let args = [("phone", "")];
        let first = invoke_expect(source, COMMAND_UPDATE, &made.record, &args, &read).await;
        assert!(!first.failed, "{first:?}");
        let second = invoke_expect(source, COMMAND_UPDATE, &made.record, &args, &read).await;
        refused(&second, "form-source-conflict");
    });
}

/// A delete after a foreign change is a conflict and the profile stays; the revision as read deletes it.
#[tokio::test(flavor = "current_thread")]
async fn delete_with_a_stale_revision_is_a_conflict_and_the_right_one_deletes() {
    connected!(source, repo, {
        let made = create(source, &[("name", "Ada")]).await;
        let id = id_of(&made.record);
        let read = read_rev(source, &made.record).await;
        rewrite(&repo, id, |c| {
            c.add_email("other@example.org");
        })
        .await;
        let stale = invoke_expect(source, COMMAND_DELETE, &made.record, &[], &read).await;
        refused(&stale, "form-source-conflict");
        assert!(
            repo.get(id).await.unwrap().is_some(),
            "a stale delete deleted"
        );
        let now = rev_of(&repo, &made.record).await;
        let gone = invoke_expect(source, COMMAND_DELETE, &made.record, &[], &now).await;
        assert!(!gone.failed, "{gone:?}");
        assert!(repo.get(id).await.unwrap().is_none());
    });
}

/// Without `expect`, or with a text that is no revision, nothing is read or written: `bad-arguments`, for both commands.
#[tokio::test(flavor = "current_thread")]
async fn a_missing_or_malformed_expect_is_bad_arguments() {
    connected!(source, repo, {
        let made = create(source, &[("name", "Ada")]).await;
        let id = id_of(&made.record);
        let before = repo.get(id).await.unwrap().unwrap();
        let bare = [("name", "x")];
        refused(
            &invoke(source, COMMAND_UPDATE, &made.record, &bare).await,
            "form-source-bad-arguments",
        );
        refused(
            &invoke(source, COMMAND_DELETE, &made.record, &[]).await,
            "form-source-bad-arguments",
        );
        for bad in [
            "",
            " 1",
            "1 ",
            "-1",
            "+1",
            "01",
            "1.0",
            "x",
            "99999999999999999999999",
        ] {
            refused(
                &invoke_expect(source, COMMAND_UPDATE, &made.record, &bare, bad).await,
                "form-source-bad-arguments",
            );
            refused(
                &invoke_expect(source, COMMAND_DELETE, &made.record, &[], bad).await,
                "form-source-bad-arguments",
            );
        }
        assert_eq!(
            repo.get(id).await.unwrap().unwrap(),
            before,
            "a refused call wrote"
        );
    });
}

/// The old argument `rev` is gone: sent as an argument it is an unknown argument, even beside the right `expect`.
#[tokio::test(flavor = "current_thread")]
async fn the_old_rev_argument_is_an_unknown_argument() {
    connected!(source, repo, {
        let made = create(source, &[("name", "Ada")]).await;
        let id = id_of(&made.record);
        let before = repo.get(id).await.unwrap().unwrap();
        let read = read_rev(source, &made.record).await;
        let update = [("name", "x"), ("rev", read.as_str())];
        let done = invoke_expect(source, COMMAND_UPDATE, &made.record, &update, &read).await;
        refused(&done, "form-source-bad-arguments");
        assert!(done.detail.contains("unknown argument"), "{done:?}");
        let rev = [("rev", read.as_str())];
        let gone = invoke_expect(source, COMMAND_DELETE, &made.record, &rev, &read).await;
        refused(&gone, "form-source-bad-arguments");
        // without `expect` the argument does not stand in for it either
        let only = invoke(source, COMMAND_DELETE, &made.record, &rev).await;
        refused(&only, "form-source-bad-arguments");
        assert_eq!(
            repo.get(id).await.unwrap().unwrap(),
            before,
            "a refused call wrote"
        );
    });
}

/// `expect` is taken by update and delete only: on a create and on a read it is refused as before, never dropped.
#[tokio::test(flavor = "current_thread")]
async fn expect_on_any_other_command_is_still_refused() {
    connected!(source, repo, {
        let made = create(source, &[("name", "Ada")]).await;
        let read = read_rev(source, &made.record).await;
        let count = repo.count().await.unwrap();
        let on_create =
            invoke_expect(source, COMMAND_PROFILE_CREATE, "", &[("name", "B")], &read).await;
        refused(&on_create, "form-source-unsupported");
        assert_eq!(repo.count().await.unwrap(), count, "a refused create wrote");
        let on_facts = invoke_expect(source, COMMAND_FACTS, &made.record, &[], &read).await;
        // `person.facts` is for module seats only: the door refuses the owner (`seat-only`) before it looks at `expect`
        refused(&on_facts, "form-source-forbidden");
    });
}
