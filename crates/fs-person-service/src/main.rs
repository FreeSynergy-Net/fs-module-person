//! The program `fs-person-service`: the composition root of the person module as a process of its own. Everything that is taken
//! from the process (the words, the environment, the exit) is here and in `serve.rs`; the library takes a start value.
//!
//! Pattern: Composition Root – one call. The module is the source of "me" itself, so there is no `LocalOwner` to ask first.

mod serve;

fn main() {
    std::process::exit(serve::serve_command(std::env::args_os().skip(1)));
}
