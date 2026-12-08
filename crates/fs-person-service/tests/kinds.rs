//! The kit rows for the kind `Person` (RN-6), the name on the record of a person, and the feed that says it changed.
//!
//! Pattern: Contract test (the rows of `fs-module`) + Scenario test over the real core.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use fs_interfaces::function_sets::FunctionSets;
use fs_interfaces::module::ModuleRead as _;
use fs_module::{CommandKind, check_kind_names, check_sets, read_commands, read_kinds};
use fs_objects::{By, TursoStore};
use fs_person::{
    Anchor, MeRepo as _, NewProfile, PersonStore, ProfilePatch, ProfileWrite as _, type_registry,
};
use fs_person_service::{Owner, PersonCore};
use tokio::task::LocalSet;

const COMMANDS: &str = include_str!("../../../catalog/commands.json");

#[test]
fn the_person_kind_keeps_the_kit_rows() {
    let kinds = read_kinds(COMMANDS).unwrap();
    let commands = read_commands(COMMANDS, |_| CommandKind::Record).unwrap();
    assert!(
        kinds
            .iter()
            .any(|k| k.object.as_deref() == Some("Person") && k.names.as_deref() == Some("name"))
    );
    let types = type_registry();
    let field_of = |object: &str, field: &str| {
        let t = types.get(object)?;
        t.fields.iter().find(|f| f.name == field).cloned()
    };
    assert_eq!(check_kind_names(&kinds, field_of), []);
    assert_eq!(
        check_sets(&kinds, &commands, &FunctionSets::shipped()),
        []
    );
}

/// The name is read from the profile that describes "me" (no copy), and every write of it is told on the feed.
#[tokio::test(flavor = "current_thread")]
async fn the_name_follows_the_profile_and_the_feed_says_so() {
    LocalSet::new()
        .run_until(async {
            let store = TursoStore::open_in_memory().await.unwrap();
            let repo = Arc::new(PersonStore(store));
            let anchor = Anchor::new();
            repo.create_me_as(anchor.clone()).await.unwrap();
            assert_eq!(anchor.name(&*repo).await.unwrap(), None);
            let core = PersonCore::new(repo.clone(), Owner::read(&*repo).await.unwrap());
            let heard = Rc::new(RefCell::new(Vec::new()));
            let sink = heard.clone();
            core.feed(Box::new(move |c| sink.borrow_mut().push(c.object.clone())));
            let by = By::new(anchor.urn(), anchor.person_ref());
            let new = NewProfile {
                name: "Ada".into(),
                describes: Some(anchor.urn()),
                ..NewProfile::default()
            };
            let made = repo.create_profile(&by, new).await.unwrap();
            assert_eq!(anchor.name(&*repo).await.unwrap().as_deref(), Some("Ada"));
            let patch = ProfilePatch {
                name: Some("Ada L.".into()),
                ..ProfilePatch::default()
            };
            repo.update_profile(&by, made.id, patch).await.unwrap();
            assert_eq!(anchor.name(&*repo).await.unwrap().as_deref(), Some("Ada L."));
            repo.delete_profile(&by, made.id).await.unwrap();
            assert_eq!(anchor.name(&*repo).await.unwrap(), None);
            for _ in 0..20 {
                tokio::task::yield_now().await;
            }
            let about = format!("urn:uuid:{}", made.id);
            assert_eq!(*heard.borrow(), [about.clone(), about.clone(), about]);
        })
        .await;
}
