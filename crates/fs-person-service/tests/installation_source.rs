//! `installation_source` is the owner source the module kit takes (`serve_late`): a plain `LocalOwner` with no window and no wait.
//!
//! Pattern: Adapter check - the source of the module person fits the one owner slot of the shell.
#![cfg(feature = "client")]

use std::path::Path;
use std::time::{Duration, Instant};

use fs_kernel_interfaces::owner::{LocalOwner, OwnerProblem};
use fs_kernel_service_shell::{DoorStart, Words, serve_late};
use fs_person_service::installation_source;

/// Compile-level: what `installation_source` gives is accepted by the owner slot of `serve_late` (never called).
#[allow(
    dead_code,
    reason = "only has to compile: the signature of serve_late takes the source"
)]
fn hands_the_source_to_the_shell<S: DoorStart + 'static>(module: S, running: &Path) {
    let _ = serve_late(
        module,
        Words::from_env(),
        installation_source(running),
        std::io::stderr(),
    );
}

/// Without an absolute path of the program there is no place to ask: the source says so at once, every time (no wait).
#[test]
fn a_program_without_a_place_is_unreachable_at_once() {
    let source = installation_source(Path::new("some-service"));
    let start = Instant::now();
    for _ in 0..2 {
        let Err(OwnerProblem::Unreachable { reason }) = source.owner() else {
            panic!("expected Unreachable");
        };
        assert!(reason.contains("module person"), "{reason}");
    }
    assert!(start.elapsed() < Duration::from_millis(500));
}
