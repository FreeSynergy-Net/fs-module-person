//! The owner source of an installed program: the person "me" of the module `person`.
//!
//! Pattern: Factory Method - builds the `LocalOwner` of a shipped service: the [`PersonServiceOwner`] of the usual place
//! behind [`Waiting`]; where the program cannot tell that place, a Null Object that fails closed says so (`Unreachable`).

use std::path::Path;

use fs_kernel_interfaces::owner::{LocalOwner, OwnerProblem};
use fs_kernel_types::PersonRef;

#[allow(
    deprecated,
    reason = "installation_owner_late keeps working until 0.7.0"
)]
use super::Pending;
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
    Waiting::new(InstalledOwner::at(running))
}

/// The same place, but LATE: never gives up; it answers at once from the remembered problem and asks the service at most once per window, so a module can stay up showing
/// "not set up yet" and find "me" when the person has done the first act (no restart). Swap `installation_owner` for this.
#[deprecated(
    since = "0.6.6",
    note = "use fs_kernel_service_shell::serve_late with installation_source; removed in 0.7.0"
)]
#[allow(deprecated, reason = "it hands out the deprecated Pending until 0.7.0")]
#[must_use]
pub fn installation_owner_late(running: &Path) -> Pending<InstalledOwner> {
    Pending::new(InstalledOwner::at(running))
}

/// The source to hand to `fs_kernel_service_shell::serve_late`: the same place as [`installation_owner`], but with no
/// window and no waiting (the kit asks on its own thread, at its own pace, and keeps asking to see a drift).
#[must_use]
pub fn installation_source(running: &Path) -> InstalledOwner {
    InstalledOwner::at(running)
}

impl InstalledOwner {
    fn at(running: &Path) -> Self {
        Self(match PersonServiceOwner::standard(running) {
            Some(owner) => Box::new(owner),
            None => Box::new(NoPlace),
        })
    }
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

    /// The late owner of a program without a place asks again at every call and answers at once (from memory).
    #[test]
    #[allow(
        deprecated,
        reason = "the deprecated late owner keeps working until 0.7.0 and is still tested"
    )]
    fn the_late_owner_answers_at_once_and_every_time() {
        let late = installation_owner_late(Path::new("some-service"));
        let start = std::time::Instant::now();
        assert!(matches!(
            late.owner(),
            Err(OwnerProblem::Unreachable { .. })
        ));
        assert!(matches!(
            late.owner(),
            Err(OwnerProblem::Unreachable { .. })
        ));
        assert!(start.elapsed() < Duration::from_millis(500));
    }
}
