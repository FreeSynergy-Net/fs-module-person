//! The name of a person is read from the profile that describes it, and every write of that profile is told (RN-6).
//!
//! Pattern: Scenario test over a real store and the real core.
#![cfg(unix)]

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use fs_kernel_interfaces::module::ModuleRead as _;
use fs_objects::{By, TursoStore};
use fs_person::{
    Anchor, MeRepo as _, Naming, NewProfile, Person, PersonStore, ProfilePatch, ProfileRepo as _,
    ProfileWrite as _,
};
use fs_person_service::{Owner, PersonCore};
use tokio::task::LocalSet;

fn urn(id: impl std::fmt::Display) -> String {
    format!("urn:uuid:{id}")
}

/// The name of "me", as a person of the module says it.
async fn named(repo: &PersonStore<TursoStore>) -> Option<String> {
    let known = Person::known(repo).await.unwrap();
    assert_eq!(known.len(), 1);
    match known[0].naming(|_| true) {
        Naming::Named(name) => Some(name.as_str().to_owned()),
        Naming::Unnamed => None,
        Naming::Withheld => panic!("nothing is withheld here"),
    }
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
            assert_eq!(named(&repo).await, None);
            let core = PersonCore::new(repo.clone(), Owner::read(&*repo).await.unwrap());
            let heard = Rc::new(RefCell::new(Vec::new()));
            let sink = heard.clone();
            core.feed(Box::new(move |c| sink.borrow_mut().push(c.object.clone())));
            let by = By::new(anchor.urn(), anchor.person_ref());
            let mut new = NewProfile::named("Ada");
            new.describes = Some(anchor.urn());
            let made = repo.create_profile(&by, new).await.unwrap();
            assert_eq!(named(&repo).await.as_deref(), Some("Ada"));
            let patch = ProfilePatch {
                name: Some("Ada L.".into()),
                ..ProfilePatch::default()
            };
            let at = repo.get(made.id).await.unwrap().unwrap().rev;
            repo.update_profile(&by, made.id, at, patch).await.unwrap();
            assert_eq!(named(&repo).await.as_deref(), Some("Ada L."));
            let at = repo.get(made.id).await.unwrap().unwrap().rev;
            repo.delete_profile(&by, made.id, at).await.unwrap();
            assert_eq!(named(&repo).await, None);
            for _ in 0..20 {
                tokio::task::yield_now().await;
            }
            let about = urn(made.id);
            assert_eq!(*heard.borrow(), [about.clone(), about.clone(), about]);
        })
        .await;
}
