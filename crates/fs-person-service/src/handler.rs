//! The commands of the person module as objects, and the ONE place where they are registered.
//!
//! Pattern: Command (handler) in a Registry, "Replace Conditional with Polymorphism" - each command is an object of the contract
//! `fs_kernel_interfaces::object::Handler` over [`Unit`]; `fs_rpc::handled::Handled` looks it up by the key of the stamp. A new command
//! is a new object and one line of [`handlers`] (plus its line in `commands.toml`). Deviation: none.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use std::future::Future;
use std::sync::Arc;

use fs_kernel_interfaces::module::{Applied, Refusal};
use fs_kernel_interfaces::object::{Handler, Handlers};
use fs_person::PersonRepo;
use fs_person_ai::AiCatalogs;
use fs_rpc::Underway;

use crate::ai_handlers::{AiCreate, AiRename, AiSetModel, AiSetRole, AiSetTransport};
use crate::facts_handler::Facts;
use crate::forms::refuse;
use crate::me_create::MeCreate;
use crate::names_find_handler::NamesFind;
use crate::names_get_handler::NamesGet;
use crate::owner::Owner;
use crate::profile_handlers::{Delete, KindChange, MeChoose, ProfileCreate, Update};

/// What a command works on: the repository, the owner of this installation (for the birth) and where a write runs to its end.
pub struct Unit<R> {
    pub(crate) repo: Arc<R>,
    pub(crate) owner: Owner,
    pub(crate) underway: Underway,
    pub(crate) catalogs: Arc<AiCatalogs>,
}

impl<R> Clone for Unit<R> {
    fn clone(&self) -> Self {
        Self {
            repo: self.repo.clone(),
            owner: self.owner.clone(),
            underway: self.underway.clone(),
            catalogs: self.catalogs.clone(),
        }
    }
}

impl<R> Unit<R> {
    /// Run `write` to its end also when the caller goes away, and let the end of the module wait for it. A module that is
    /// stopping begins no write. Needs a `LocalSet`.
    pub(crate) async fn to_end(
        &self,
        write: impl Future<Output = Result<Applied, Refusal>> + 'static,
    ) -> Result<Applied, Refusal> {
        self.underway
            .run_to_end(write)
            .await
            .unwrap_or_else(|e| Err(refuse("internal", 500, format!("the write: {e}"))))
    }
}

/// Every command of the module: the ONE place of registration.
pub(crate) fn handlers<R: PersonRepo + 'static>() -> Handlers<Unit<R>> {
    let all: [Box<dyn Handler<Unit<R>>>; 14] = [
        Box::new(MeCreate),
        Box::new(ProfileCreate),
        Box::new(MeChoose),
        Box::new(Update),
        Box::new(Delete),
        Box::new(Facts),
        Box::new(KindChange),
        Box::new(NamesGet),
        Box::new(NamesFind),
        Box::new(AiCreate),
        Box::new(AiRename),
        Box::new(AiSetTransport),
        Box::new(AiSetModel),
        Box::new(AiSetRole),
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
            // a read word is answered by the door, never by a handler
            .filter(|c| c.get("reads").is_none())
            .map(|c| c["capability"].as_str().unwrap())
            .collect();
        let commands = handlers::<PersonStore<TursoStore>>();
        let served: BTreeSet<&str> = commands.keys().collect();
        assert_eq!(served, declared);
    }

    /// What cannot be taken back (the one birth, a delete) and who says what an actor is (the kind change) is declared as a person's own act, and nothing else is.
    #[test]
    fn exactly_the_birth_the_delete_the_choice_of_me_the_kind_change_and_the_ai_commands_are_declared_human_only()
     {
        let file: Value =
            serde_json::from_str(include_str!("../../../catalog/commands.json")).unwrap();
        let human_only: BTreeSet<&str> = file["commands"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["human_only"] == true)
            .map(|c| c["capability"].as_str().unwrap())
            .collect();
        assert_eq!(
            human_only,
            BTreeSet::from([
                "actor.kind.change",
                "me.create",
                "person.ai.create",
                "person.ai.rename",
                "person.ai.set-model",
                "person.ai.set-role",
                "person.ai.set-transport",
                "person.delete",
                "person.me.choose",
            ])
        );
    }

    /// The crate embeds its own copy (a published crate has no `../../catalog`): it is the installed file, byte for byte.
    #[test]
    fn the_embedded_declaration_is_the_installed_file() {
        assert_eq!(
            include_str!("../data/commands.json"),
            include_str!("../../../catalog/commands.json")
        );
    }
}
