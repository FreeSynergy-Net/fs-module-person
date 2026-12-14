//! The client of the person service for other modules (feature `client`).
//!
//! Pattern: Facade – declares the parts and re-exports `PersonServiceOwner`; the logic is in `owner`, `program` and `read`.

mod installed;
mod owner;
mod pending;
mod program;
mod read;
mod waiting;

pub use installed::{InstalledOwner, installation_owner, installation_owner_late};
pub use owner::PersonServiceOwner;
pub use pending::{NOT_SET_UP_CODE, NotSetUp, Pending};
pub use program::service_program;
pub use read::me_ids;
pub use waiting::{RetryWindow, Waiting, no_me_message};
