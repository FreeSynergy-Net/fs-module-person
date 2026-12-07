//! One command of the person module as an object, and the ONE place where the commands are registered.
//!
//! Pattern: Command (handler) in a Registry, "Replace Conditional with Polymorphism" - `apply` is a lookup by key, a new command is
//! a new object and one line of [`handlers`]. Deviation from the contract `fs_interfaces::object::Handler`: that one takes a
//! `Stamped`, which only the receiving end of a link may make; a module core is handed the context and the invocation. So
//! [`PersonCommand`] takes those two (the same two values a `Stamped` carries) until the generic core (OM-4) stamps them.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use fs_interfaces::module::{Applied, Context, Invocation, Refusal};
use fs_kernel_registry::{Keyed, Registry};
use fs_person::PersonRepo;

use crate::me_create::MeCreate;
use crate::owner::Owner;
use crate::profile_handlers::{Delete, ProfileCreate, Update};

/// What a command works on: the repository, and the owner of this installation (for the birth).
pub(crate) struct Unit<R> {
    pub repo: Arc<R>,
    pub owner: Owner,
}

/// The answer of a command: a boxed local future (modules run in a `LocalSet`).
pub(crate) type Reply<'a> = Pin<Box<dyn Future<Output = Result<Applied, Refusal>> + 'a>>;

/// Pattern: Command (handler) - runs ONE command key ([`Keyed::key`] = the contract key). It never checks rights (`Guarded` asked
/// the rules before) and never reads a sender from the arguments. `Send + Sync` so that `PersonCore` stays both (public API).
pub(crate) trait PersonCommand<R>: Keyed + Send + Sync {
    /// Run the command `what` of `who` on `unit`.
    fn run<'a>(&'a self, unit: &'a Unit<R>, who: &'a Context, what: &'a Invocation) -> Reply<'a>;
}

/// The commands of the module, by key.
pub(crate) type Handlers<R> = Registry<dyn PersonCommand<R>>;

/// Every command of the module: the ONE place of registration.
pub(crate) fn handlers<R: PersonRepo + 'static>() -> Handlers<R> {
    let all: [Box<dyn PersonCommand<R>>; 4] = [
        Box::new(MeCreate),
        Box::new(ProfileCreate),
        Box::new(Update),
        Box::new(Delete),
    ];
    let mut handlers = Handlers::new();
    for one in all {
        handlers
            .register(one)
            .expect("the command keys are different, non-empty constants");
    }
    handlers
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use fs_objects::TursoStore;
    use fs_person::PersonStore;
    use serde_json::Value;

    use super::handlers;

    #[test]
    fn every_capability_of_the_file_is_served_and_nothing_else_is() {
        let file: Value =
            serde_json::from_str(include_str!("../../../catalog/commands.json")).unwrap();
        let declared: BTreeSet<&str> = file["commands"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["capability"].as_str().unwrap())
            .collect();
        let commands = handlers::<PersonStore<TursoStore>>();
        let served: BTreeSet<&str> = commands.keys().collect();
        assert_eq!(served, declared);
    }
}
