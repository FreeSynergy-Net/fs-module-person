//! The ONE way the person module comes into being, for both composition roots: the service binary (`serve.rs`) and the maker of
//! a linked program (`maker.rs`).
//!
//! Pattern: Factory Method – everything comes from the start value [`Start`] of the composition root: the data folder, who on a
//! connection is a person, the clock and the work under way. Nothing is read from the process here (no environment variable, no
//! user id, no static) and nothing has a default: a start value that says no person is a person gets a door that treats every
//! caller as a bot; a data folder that is not private, a store that fails or a birth that is refused make no module at all.
//! Deviation: the owner of the start value ([`Start::owner`]) is never read, because this module IS the source of persons.

use std::io;
use std::sync::Arc;

use fs_objects::TursoStore;
use fs_person::{PersonRepo, PersonStore};
use fs_rpc::{Start, prepare_data_dir};

use crate::core::PersonCore;
use crate::owner::Owner;
use crate::service::PersonService;

/// The module over its store `objects.db` in [`Start::data`]; see [`build_over`].
///
/// # Errors
/// The data folder is not private to this user or cannot be made, the store does not open, or as [`build_over`].
pub async fn build(start: &Start) -> io::Result<PersonService<PersonStore<TursoStore>>> {
    let data = prepare_data_dir(start.data())?;
    let store = TursoStore::open(data.join("objects.db"))
        .await
        .map_err(io::Error::other)?;
    build_over(Arc::new(PersonStore(store)), start).await
}

/// The module over `repo` (the store, or the sample data): "me" is read ONCE, born if there is none (the first start, by the same
/// birth and the same rules as `me.create`, see `bootstrap.rs`), and only then is there a door. Every connection of the door acts
/// for that person. Call it inside the `LocalSet` of the program.
///
/// # Errors
/// The store fails or holds something that is no anchor, the rules refuse the module its own birth, or the birth fails.
pub async fn build_over<R: PersonRepo + 'static>(
    repo: Arc<R>,
    start: &Start,
) -> io::Result<PersonService<R>> {
    let sample = repo.is_sample();
    let owner = Owner::read(&*repo).await.map_err(io::Error::other)?;
    let core = PersonCore::new(repo, owner.clone()).finishing(start.underway());
    core.ensure_me((start.clock())())
        .await
        .map_err(|r| io::Error::other(format!("{}: {}", r.kind, r.detail)))?;
    let ports = start.ports_with(owner.clone());
    let service = PersonService::guarding(core, ports, |_| {});
    // The person of the sample data is nobody's "me": a composition root is never told it.
    Ok(if sample {
        service
    } else {
        service.born(owner.person())
    })
}
