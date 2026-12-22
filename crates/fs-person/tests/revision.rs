//! The revision of a profile: its wire text, and the compare-and-set of `update_profile` and `delete_profile` over a real store
//! (in memory). A stale revision is a result (`Written::Stale` with the profile as it is now), never an overwrite.
//!
//! Pattern: Scenario test; the counter-proof of each row is the same call with the revision the caller read.

use fs_kernel_types::Revision;
use fs_objects::{By, TursoStore};
use fs_person::{
    MeRepo, NewProfile, PersonStore, ProfilePatch, ProfileWrite as _, RevisionWire as _, Written,
};

#[test]
fn only_the_canonical_decimal_text_is_a_revision() {
    assert_eq!(Revision::from_wire("0"), Some(Revision(0)));
    assert_eq!(Revision::from_wire("17"), Some(Revision(17)));
    assert_eq!(Revision(17).wire(), "17");
    for bad in [
        "",
        " ",
        "01",
        "+1",
        "-1",
        "1 ",
        " 1",
        "1.5",
        "0x10",
        "x",
        "18446744073709551616",
    ] {
        assert_eq!(Revision::from_wire(bad), None, "{bad:?}");
    }
    assert_eq!(
        Revision::from_wire("18446744073709551615"),
        Some(Revision(u64::MAX))
    );
}

fn rename(to: &str) -> ProfilePatch {
    ProfilePatch {
        name: Some(to.into()),
        ..ProfilePatch::default()
    }
}

#[tokio::test]
async fn a_stale_revision_changes_and_deletes_nothing_and_hands_out_the_current_profile() {
    let repo = PersonStore(TursoStore::open_in_memory().await.unwrap());
    let anchor = repo.create_me().await.unwrap().anchor;
    let by = By::new(anchor.urn(), anchor.person_ref());
    let made = repo
        .create_profile(&by, NewProfile::named("Ada"))
        .await
        .unwrap();
    let first = repo
        .update_profile(&by, made.id, made.rev, rename("Ada B."))
        .await
        .unwrap()
        .done()
        .unwrap();
    assert!(first.rev > made.rev);
    // the revision as read before the first change is stale now
    match repo
        .update_profile(&by, made.id, made.rev, rename("Ada C."))
        .await
        .unwrap()
    {
        Written::Stale(stale) => {
            assert_eq!(
                stale.current, first,
                "the stale answer is the current profile"
            );
            assert_eq!(stale.by.revision, first.rev.number());
        }
        other => panic!("not stale: {other:?}"),
    }
    assert!(matches!(
        repo.delete_profile(&by, made.id, made.rev).await.unwrap(),
        Written::Stale(_)
    ));
    // the right revision deletes; then the profile is unknown
    assert!(matches!(
        repo.delete_profile(&by, made.id, first.rev).await.unwrap(),
        Written::Done(())
    ));
    assert!(matches!(
        repo.delete_profile(&by, made.id, first.rev).await.unwrap(),
        Written::Unknown
    ));
    assert!(matches!(
        repo.update_profile(&by, made.id, first.rev, rename("Ada D."))
            .await
            .unwrap(),
        Written::Unknown
    ));
}
