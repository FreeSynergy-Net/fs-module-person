//! `fs-person-service serve`: the options, the data folder, the start value, the serving.
//!
//! Pattern: Composition Root (way `process`) over fs-rpc `run_until_signal_serving` – registers the signals, binds the socket (a
//! second server on the same socket does not start: it is served by somebody else, so one service per person), makes the start
//! value ("the OS user is the person", `OsUserIsPerson`, chosen HERE and nowhere in the library), builds the module with the one
//! `build` and serves until a signal or `Control.stop`. The data lives in `$XDG_DATA_HOME/freesynergy/modules/person/` (0700).
//! Returns the exit code. Deviation: none.

use std::ffi::{OsStr, OsString};
use std::io::{self, Write};
use std::path::Path;
use std::sync::Arc;

use fs_kernel_service_shell::edge_way;
use fs_kernel_types::{CheckedName as _, ProviderName};
use fs_kernel_way::CallerError;
use fs_person::{PersonRepo, SampleRepo};
use fs_person_service::{PROGRAM, PersonService, build, build_over, socket_program};
use fs_rpc::{
    OsUserIsPerson, PrivateDataDir, Reach, ServerIdentity, ServerOptions, Serving, Start,
    default_data_dir, run_until_signal_serving,
};

const USAGE: &str = "fs-person-service [serve] [--socket PATH] [--data DIR] [--instance DOMAIN] [--sample]\nDefaults: $XDG_RUNTIME_DIR/freesynergy/person.sock (person-sample.sock with --sample), $XDG_DATA_HOME/freesynergy/modules/person\nServes the form source of the module person (forms me, rows, tiles, single-record; command me.create); nobody names an actor, the connection (same user) only decides who may call.\n--sample serves fixed test data instead of the store (for frontends and tests; the same rights, hello says fake, its own socket person-sample.sock). The data folder is still made private (0700) and checked, but nothing is written into it.";

/// There is no `--actor`: the words that name one are refused with the reason (fs-rpc would take it; this module does not).
fn reject_actor<'a>(args: impl IntoIterator<Item = &'a OsStr>) -> Result<(), String> {
    let named = args.into_iter().any(|a| {
        let a = a.to_string_lossy();
        a == "--actor" || a.starts_with("--actor=")
    });
    if named {
        return Err("there is no --actor: nobody names an actor, neither on the command line nor in a message".into());
    }
    Ok(())
}

/// The words of `serve` with the data folder of this module where none was given; a leading `serve` is dropped.
fn words(args: impl IntoIterator<Item = OsString>) -> Vec<OsString> {
    let mut args: Vec<OsString> = args.into_iter().collect();
    if args.first().is_some_and(|a| a == "serve") {
        args.remove(0);
    }
    if !args.iter().any(|a| a == "--data")
        && let Some(dir) = default_data_dir(&format!("modules/{PROGRAM}"))
    {
        args.push("--data".into());
        args.push(dir.into_os_string());
    }
    args
}

/// The words without `--sample`, and whether it was there (the one word of this module that fs-rpc does not know).
fn take_sample(args: Vec<OsString>) -> (bool, Vec<OsString>) {
    let sample = args.iter().any(|a| a == "--sample");
    let rest = args.into_iter().filter(|a| a != "--sample").collect();
    (sample, rest)
}

/// Run the server with `args`; the exit code: 0 after a signal or `--help`, 2 for a mistake in the words, 1 when serving failed.
pub fn serve_command(args: impl IntoIterator<Item = OsString>) -> i32 {
    let mut err = io::stderr();
    let (sample, args) = take_sample(words(args));
    let options = reject_actor(args.iter().map(OsString::as_os_str)).and_then(|()| {
        ServerOptions::parse(
            edge_way(),
            &ProviderName::parse(socket_program(sample))
                .expect("the socket name of this module is a provider name"),
            args,
        )
    });
    let options = match options {
        Ok(Some(options)) => options,
        Ok(None) => {
            println!("{USAGE}");
            return 0;
        }
        Err(problem) => {
            let _ = writeln!(err, "fs-person-service: {problem}");
            return 2;
        }
    };
    match run(&options.socket, &options.data, sample) {
        Ok(()) => 0,
        Err(e) if e.kind() == io::ErrorKind::Interrupted => {
            let _ = writeln!(err, "fs-person-service: {e}");
            0
        }
        Err(e) => {
            let _ = writeln!(err, "fs-person-service: {e}");
            1
        }
    }
}

/// Make the start value of this process and serve what `build` makes of it. The binary NEVER births "me": its start value has
/// no self caller (`Start::with_serving` would add the user of the process, so only the ending of the serving is taken), and
/// `build_over` births only for a self caller. "Me" is born by the real account flow (`me.create`), never by a start.
fn run(socket: &Reach, data: &Path, sample: bool) -> io::Result<()> {
    let identity = ServerIdentity::new("fs-person-service", env!("CARGO_PKG_VERSION"));
    // The heartbeat (ADR 0104, a duty of every module service) is the one of fs-rpc: started once the socket is bound, before the
    // module is built, ticked every second by the loop that serves, on every system.
    let serving = Serving::new(identity).with_heartbeat();
    let start = Start::new(PrivateDataDir::prepare(data)?, OsUserIsPerson)
        .with_ending(serving.stop.clone(), serving.underway.clone());
    if sample {
        // fixed test data: no folder, no store, the same rights (`hello` says `fake`)
        run_until_signal_serving(socket, serving, || async move {
            build_over(Arc::new(SampleRepo::new()), &start)
                .await
                .map(reporting)
        })
    } else {
        run_until_signal_serving(socket, serving, || async move {
            build(&start).await.map(reporting)
        })
    }
}

fn reporting<R: PersonRepo + 'static>(service: PersonService<R>) -> PersonService<R> {
    service.reporting(|why: &CallerError| {
        eprintln!(
            "fs-person-service: connection dropped, the system did not say who it is: {why:?}"
        );
    })
}

#[cfg(test)]
mod tests {
    use super::reject_actor;

    #[test]
    fn nobody_names_an_actor_on_the_command_line() {
        assert!(reject_actor(["serve".as_ref(), "--actor".as_ref(), "urn:evil".as_ref()]).is_err());
        assert!(reject_actor(["--actor=urn:evil".as_ref()]).is_err());
        assert!(reject_actor(["serve".as_ref(), "--data".as_ref(), "d".as_ref()]).is_ok());
    }
}
