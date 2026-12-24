//! The sample service is never the real "me": it has a socket name of its own.
//!
//! Pattern: Scenario test (the names of the two sockets differ). The refusal of a sample service by the owner client moved with the
//! client: the shell's `installation_source` owns that row.
#![cfg(unix)]

use fs_kernel_types::CheckedName as _;
use fs_person_service::{PROGRAM, SAMPLE_PROGRAM, socket_program};

/// `--sample` binds `person-sample.sock`, never `person.sock` (the one a host and planning look at for the real "me").
#[test]
fn the_sample_has_a_socket_of_its_own() {
    assert_eq!(socket_program(false), PROGRAM);
    assert_eq!(socket_program(true), SAMPLE_PROGRAM);
    assert_ne!(PROGRAM, SAMPLE_PROGRAM);
    let default = |program: &str| {
        fs_rpc::Reach::default_of(
            fs_kernel_service_shell::edge_way(),
            &fs_kernel_types::ProviderName::parse(program).unwrap(),
        )
        .map(|reach| reach.path().to_path_buf())
    };
    assert_ne!(default(PROGRAM), default(SAMPLE_PROGRAM), "two sockets");
}
