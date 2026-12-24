//! Who gets a read link to the person module in a linked program: the module the list names, and no other, whatever it says it
//! reads.
//!
//! Pattern: Scenario test through the composition root (`hold_linked`); the holders are test doubles that ask their neighbours
//! once when they are made. Counter-proof: the same holder, not on the list, reads nothing.
#![cfg(unix)]

use std::io;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use fs_kernel_interfaces::module::{Actor, PageQuery};
use fs_kernel_interfaces::object::{Dispatch as _, Keyed, Registry};
use fs_kernel_types::{CheckedName as _, KindName};
use fs_objects::TursoStore;
use fs_person::{MeRepo as _, PersonStore, SampleRepo};
use fs_person_service::{FORM_ROWS, PROVIDER, build_over, maker};
use fs_rpc::{
    CatalogFile, Composition, FixedActor, KindSet, Made, Maker, Start, hold_linked, own_user_id,
};

/// What a holder was told when it asked for the persons.
type Answers = Arc<Mutex<Vec<(String, Result<usize, String>)>>>;

/// Pattern: Test double (Spy) - a module that needs `person`, reads its kinds, and asks for the persons once when made.
struct Holder {
    key: &'static str,
    answers: Answers,
}

impl Keyed for Holder {
    fn key(&self) -> &str {
        self.key
    }
}

impl Maker for Holder {
    fn needs(&self) -> &[&str] {
        &[PROVIDER]
    }

    fn reads(&self) -> &KindSet {
        static READS: std::sync::OnceLock<KindSet> = std::sync::OnceLock::new();
        READS.get_or_init(|| {
            KindSet::of(["Person", "PersonFacts"].map(|k| KindName::parse(k).unwrap()))
        })
    }

    fn catalog(&self) -> &'static [CatalogFile] {
        &[]
    }

    fn make(&self, start: Start) -> Pin<Box<dyn Future<Output = io::Result<Box<dyn Made>>> + '_>> {
        Box::pin(async move {
            let mut query = PageQuery::default();
            FORM_ROWS.clone_into(&mut query.form);
            "all".clone_into(&mut query.scope);
            let seen = start
                .neighbours()
                .page(&KindName::parse("Person").expect("a kind"), query)
                .await;
            let seen = seen
                .map(|p| p.records.len())
                .map_err(|no| no.kind().key().to_owned());
            self.answers
                .lock()
                .unwrap()
                .push((self.key.to_owned(), seen));
            // The module itself is the sample data of this crate: nothing of it is read by anyone.
            let sample = build_over(Arc::new(SampleRepo::new()), &start).await?;
            Ok(Box::new(sample) as Box<dyn Made>)
        })
    }
}

fn answered(holders: &[&'static str]) -> Vec<(String, Result<usize, String>)> {
    let answers: Answers = Arc::default();
    let mut makers: Registry<dyn Maker> = Registry::new();
    makers.register(maker()).unwrap();
    for key in holders {
        let holder = Holder {
            key,
            answers: answers.clone(),
        };
        makers.register(Box::new(holder)).unwrap();
    }
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let root = dir.path().to_owned();
    // A start never births "me" and this starter wants the owner module to tell one: the person of the installation is in the
    // store before the start, as after its first act (`me.create`).
    let data = fs_rpc::PrivateDataDir::prepare(&root.join(PROVIDER)).unwrap();
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let store = TursoStore::open(data.path().join("objects.db"))
                .await
                .unwrap();
            PersonStore(store).create_me().await.unwrap();
        });
    let composition = Composition::new(PROVIDER, move |key| root.join(key))
        .as_os_user(fs_kernel_way::Caller::made_up(own_user_id().unwrap(), None))
        .with_link_actor(PROVIDER, FixedActor(Actor::Person));
    let held = hold_linked(composition, Arc::new(makers)).unwrap();
    drop(held);
    let mut seen = answers.lock().unwrap().clone();
    seen.sort();
    seen
}

/// The list names `group`: it reads the one person that is in the store at the start (a start never births it); a holder with the same needs and the same
/// declared reads, but not on the list, gets no link at all.
#[test]
fn only_the_listed_module_reads_the_persons() {
    let seen = answered(&["group", "intruder"]);
    assert_eq!(seen.len(), 2, "{seen:?}");
    assert_eq!(seen[0], ("group".to_owned(), Ok(1)), "{seen:?}");
    assert_eq!(seen[1].0, "intruder");
    assert!(
        seen[1].1.is_err(),
        "an unlisted holder reads nothing: {seen:?}"
    );
}
