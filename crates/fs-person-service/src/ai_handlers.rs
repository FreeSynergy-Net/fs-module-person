//! The five commands of the AI section as handler objects.
//!
//! Pattern: Command (handler, `handler.rs`) – each object names its key and runs the one function of `ai_create.rs` or
//! `ai_change.rs`; a write runs to its end under `Unit::to_end`. Deviation: none.

use fs_kernel_interfaces::module::Applied;
use fs_kernel_interfaces::object::{Handler, Keyed, Reply, Stamped};
use fs_person::PersonRepo;

use crate::ai_change::{
    COMMAND_AI_RENAME, COMMAND_AI_SET_MODEL, COMMAND_AI_SET_ROLE, COMMAND_AI_SET_TRANSPORT, rename,
    set_model, set_role, set_transport,
};
use crate::ai_create::{COMMAND_AI_CREATE, create};
use crate::handler::Unit;

macro_rules! ai_handler {
    ($name:ident, $key:expr, |$repo:ident, $catalogs:ident, $who:ident, $what:ident| $body:expr) => {
        /// The handler of one command of the AI section (its key is the constant it names).
        pub(crate) struct $name;

        impl Keyed for $name {
            fn key(&self) -> &str {
                $key
            }
        }

        impl<R: PersonRepo + 'static> Handler<Unit<R>> for $name {
            fn run<'a>(&'a self, unit: &'a Unit<R>, sent: &'a Stamped) -> Reply<'a, Applied> {
                let ($repo, $catalogs, $who) =
                    (unit.repo.clone(), unit.catalogs.clone(), sent.who().clone());
                let $what = sent.command().what.clone();
                Box::pin(unit.to_end(async move { $body.await }))
            }
        }
    };
}

ai_handler!(AiCreate, COMMAND_AI_CREATE, |repo, catalogs, who, what| {
    create(&*repo, &catalogs, &who, &what)
});
ai_handler!(AiRename, COMMAND_AI_RENAME, |repo, _catalogs, who, what| {
    rename(&*repo, &who, &what)
});
ai_handler!(
    AiSetTransport,
    COMMAND_AI_SET_TRANSPORT,
    |repo, catalogs, who, what| set_transport(&*repo, &catalogs, &who, &what)
);
ai_handler!(
    AiSetModel,
    COMMAND_AI_SET_MODEL,
    |repo, catalogs, who, what| set_model(&*repo, &catalogs, &who, &what)
);
ai_handler!(
    AiSetRole,
    COMMAND_AI_SET_ROLE,
    |repo, catalogs, who, what| set_role(&*repo, &catalogs, &who, &what)
);
