//! The owner source of an installed program: the person "me" of the module `person`.
//!
//! Pattern: Factory Method - builds the `LocalOwner` of a shipped service: the [`PersonServiceOwner`] of the usual place
//! behind [`Waiting`]; where the program cannot tell that place, a Null Object that fails closed says so (`Unreachable`).

use std::path::Path;

use fs_interfaces::owner::{LocalOwner, OwnerProblem};
use fs_types::PersonRef;

use super::{PersonServiceOwner, Waiting};

/// The source [`installation_owner`] builds: the module person, or the answer that its place is unknown.
pub struct InstalledOwner(Box<dyn LocalOwner>);

impl LocalOwner for InstalledOwner {
    fn owner(&self) -> Result<PersonRef, OwnerProblem> {
        self.0.owner()
    }
}

/// The owner for the program that runs as `running` (an absolute path): the service of the module person on its usual
/// socket, started if none runs (never found on `PATH`), asked again while there is no "me" yet.
#[must_use]
pub fn installation_owner(running: &Path) -> Waiting<InstalledOwner> {
    Waiting::new(InstalledOwner(
        match PersonServiceOwner::standard(running) {
            Some(owner) => Box::new(owner),
            None => Box::new(NoPlace),
        },
    ))
}

/// The program knows neither its own place nor a place for the socket: the module person cannot be asked.
struct NoPlace;

impl LocalOwner for NoPlace {
    fn owner(&self) -> Result<PersonRef, OwnerProblem> {
        Err(OwnerProblem::Unreachable {
            reason: "the place of the module person is unknown (no absolute path of this program, or no place for the socket)".into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::RetryWindow;

    /// A relative path of the program gives no place to look for the service: it is told, never guessed.
    #[test]
    fn a_program_without_an_absolute_path_cannot_ask_the_module_person() {
        let once = RetryWindow::new(Duration::ZERO, Duration::ZERO);
        let got = installation_owner(Path::new("some-service"))
            .within(once)
            .owner();
        let Err(OwnerProblem::Unreachable { reason }) = got else {
            panic!("{got:?}");
        };
        assert!(reason.contains("module person"), "{reason}");
    }
}
