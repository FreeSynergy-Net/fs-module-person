//! The ONE way the person module comes into being, for both composition roots: the service binary (`serve.rs`) and the maker of
//! a linked program (`maker.rs`).
//!
//! Pattern: Factory Method – everything comes from the start value [`Start`] of the composition root: the data folder, who on a
//! connection is a person, the clock and the work under way. Nothing is read from the process here (no environment variable, no
//! user id, no static) and nothing has a default: a start never births "me" (only `me.create`
//! with a name does); one that says no person is a person gets a door that treats every caller as a bot; a data folder that is
//! not private or a store that fails make no module.
//! Deviation: the owner of the start value ([`Start::owner`]) is never read, because this module IS the source of persons.

use std::io;
use std::sync::Arc;

use fs_objects::TursoStore;
use fs_person::{PersonRepo, PersonStore};
use fs_rpc::{NeighbourRead, NoPermits, Start, prepare_data_dir};

use crate::core::PersonCore;
use crate::owner::Owner;
use crate::readers::shipped_readers;
use crate::seats::shipped_seats;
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

/// The module over `repo` (the store, or the sample data): "me" is read, and only then is there a door. A start NEVER births
/// "me" and never writes: where there is none it stays missing (the door answers as for a missing "me") until the person's first
/// act, `me.create` with a name, which is the only birth. Every connection of the door acts for that person. Over the store (never
/// over the sample data) the door also proves persons to neighbour modules. A stored "me" is told to a root. Call it inside the
/// `LocalSet` of the program.
///
/// # Errors
/// The store fails or holds something that is no anchor.
pub async fn build_over<R: PersonRepo + 'static>(
    repo: Arc<R>,
    start: &Start,
) -> io::Result<PersonService<R>> {
    let sample = repo.is_sample();
    let owner = Owner::read(&*repo).await.map_err(io::Error::other)?;
    let core = PersonCore::new(repo.clone(), owner.clone()).finishing(start.underway());
    // The seat of a read link between modules needs its shipped profile known to the ports.
    // A seat-only command (`person.facts`) is answered to the seat of the module its shipped table lists, nothing else.
    let ports = start
        .ports_with(owner)
        .with_permits(NeighbourRead(NoPermits))
        .with_seat_profiles(shipped_seats().map_err(io::Error::other)?);
    // Only a stored anchor is told, never the one that is merely reserved for a birth.
    let stored = repo.me().await.map_err(io::Error::other)?;
    let service = PersonService::guarding(core, ports, |_| {});
    // Sample data is nobody's person: nothing of it is ever proven or published to a neighbour.
    let service = if sample {
        service
    } else {
        let readers = shipped_readers().map_err(io::Error::other)?;
        service.proving().readable_by(readers)
    };
    // The person of the sample data is nobody's "me": a composition root is never told it.
    Ok(match stored {
        Some(anchor) if !sample => service.born(anchor.person_ref()),
        _ => service,
    })
}
