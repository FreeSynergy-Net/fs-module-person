//! The anchor is born at the start of a LINKED module (a root that names a self caller), by the same birth and the same rules as `me.create`.
//! The service BINARY never does this: on an installation "me" is made by the person's first act (the form "This is you", bound to
//! `me.create`), never by the service.
//!
//! Pattern: Lazy Initialization (bootstrap) – the first start makes the one thing every other part needs (the anchor, "me"), every
//! later start finds it and writes nothing (the repository answers `me-exists`). Deviation: it is not lazy at first use but at first
//! start, because the module is the source of "me" and nobody else calls `me.create` at installation.
//! No way round the rights: the service asks `RightsRules` for `me.create` on a living connection (the user it runs for), for the
//! person of this installation and as whatever the actor source of the start value says that caller is (`build.rs` asks it),
//! exactly as `Guarded` asks for a caller; a refusal ends the start. The birth is `PersonCore::birth`, the same step `me.create`
//! runs, and the log names the new anchor as the actor of its own birth.
//! The module makes no id up: the caller is the one of the composition root (`Start::self_caller`); without it nothing is born.
//! The service BINARY does not use it: its start value has no self caller (`serve.rs`), so it never births "me"; only a linked root
//! that names a self caller does (F1).
//! Limit: under `OsUserIsPerson` whatever runs as the same OS user is a person (`rules.rs`).

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_kernel_interfaces::decision::{Ruling, Why};
use fs_kernel_interfaces::module::{Actor, Applied, Ask, Caller, Context, ModuleRead, Refusal};
use fs_person::PersonRepo;
use fs_types::Utc;

use crate::core::PersonCore;
use crate::forms::{COMMAND_CREATE, refuse};

impl<R: PersonRepo + 'static> PersonCore<R> {
    /// Make sure the one anchor exists: births it if the folder has none, else changes nothing (`me-exists`, no second write).
    /// `me` is the caller the composition root named for the module, `actor` what its actor source says that caller is, `at` is
    /// "now" of its clock.
    ///
    /// # Errors
    /// The rules refuse the service (`form-source-forbidden` 403, with the reason) or the store fails (`internal` 500).
    pub async fn ensure_me(
        &self,
        me: &fs_rpc::Caller,
        actor: Actor,
        at: Utc,
    ) -> Result<Applied, Refusal> {
        let cx = Context::from_connection(
            Caller::Connection {
                system_id: me.id().to_owned(),
                system_name: me.name().map(str::to_owned),
            },
            actor,
            self.owner().person(),
        );
        match self
            .rules()
            .decide(&Ask::new(&cx, COMMAND_CREATE, None, at))
        {
            Ruling::Yes(_) => self.birth().await,
            Ruling::No(denied) => Err(refuse(
                "form-source-forbidden",
                403,
                format!(
                    "the service may not birth its own anchor: {}",
                    denied.code()
                ),
            )),
            // a verdict this code does not know counts as a refusal (fail closed)
            _ => Err(refuse(
                "form-source-forbidden",
                403,
                "the service may not birth its own anchor",
            )),
        }
    }
}
