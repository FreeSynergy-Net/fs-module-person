//! The names the module is reached by, for the service binary and for the clients of the service.
//!
//! Pattern: Constant Registry – the one place of the two socket names; plain values, nothing is read.

/// The name of the module for the socket (`$XDG_RUNTIME_DIR/freesynergy/person.sock`, `default_socket("person")`), for
/// `Control.version` and for the data folder `modules/person`.
pub const PROGRAM: &str = "person";

/// The name of the sample service for its socket (`$XDG_RUNTIME_DIR/freesynergy/person-sample.sock`): another file than the one of the
/// real module, so the sample "me" is never found where the real "me" is looked for.
pub const SAMPLE_PROGRAM: &str = "person-sample";

/// The socket name of the service: the real one, or the sample one.
#[must_use]
pub const fn socket_program(sample: bool) -> &'static str {
    if sample { SAMPLE_PROGRAM } else { PROGRAM }
}
