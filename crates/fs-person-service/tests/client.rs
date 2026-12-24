//! P1 (client) and P8 of the Geburtsstein (ENTSCHEID N2): `PersonServiceOwner` against the REAL service binary (the owner starts
//! it through `ensure_single`), in a temporary folder; and without a service it can start.
#![cfg(unix)]

mod at_support;
mod common;

use std::path::{Path, PathBuf};
use std::time::Duration;

use common::invoke;
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::owner::fake::check;
use fs_kernel_interfaces::owner::{LocalOwner, OwnerProblem};
use fs_kernel_types::BasicValue as _;
use fs_person_service::{COMMAND_CREATE, PersonServiceOwner};
use fs_rpc::{RestartTimes, SingleTimes};

const BIN: &str = env!("CARGO_BIN_EXE_fs-person-service");

/// Stops the service the owner started, also when a test fails, and proves its END (no SIGKILL on the way): after `stop_server`
/// the process must be gone from `/proc` before the folder is removed. A folder removed under a service that is still ending
/// makes it hang for good (fs-rpc `heartbeat/server_unix.rs:107-109`, see BERICHT-g4); only then the test kills it and fails.
struct Stop(PathBuf);

impl Stop {
    fn pids(&self) -> Vec<std::ffi::OsString> {
        let want = self.0.to_string_lossy().into_owned();
        let all = std::fs::read_dir("/proc").unwrap().flatten();
        all.filter(|e| {
            let line = std::fs::read(e.path().join("cmdline")).unwrap_or_default();
            String::from_utf8_lossy(&line).contains(&want)
        })
        .map(|e| e.file_name())
        .collect()
    }
}

impl Drop for Stop {
    fn drop(&mut self) {
        let socket = self.0.clone();
        let _ = std::thread::spawn(move || {
            local(async move { fs_rpc::stop_server(&at_support::at(&socket)).await })
        })
        .join();
        let until = std::time::Instant::now() + Duration::from_secs(5);
        while !self.pids().is_empty() && std::time::Instant::now() < until {
            std::thread::sleep(Duration::from_millis(50));
        }
        let left = self.pids();
        for pid in &left {
            let _ = std::process::Command::new("kill")
                .arg("-KILL")
                .arg(pid)
                .status();
        }
        assert!(
            left.is_empty() || std::thread::panicking(),
            "the service did not end on Control.stop"
        );
    }
}

fn local<T>(work: impl std::future::Future<Output = T>) -> T {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    tokio::task::LocalSet::new().block_on(&runtime, work)
}

fn short() -> SingleTimes {
    let ms = Duration::from_millis;
    SingleTimes {
        handshake: RestartTimes {
            call: ms(300),
            stop: ms(500),
            start: ms(800),
        },
        overall: Duration::from_secs(4),
        ..SingleTimes::default()
    }
}

fn owner_in(dir: &Path) -> (PersonServiceOwner, Stop) {
    let socket = dir.join("p.sock");
    let owner = PersonServiceOwner::new(at_support::at(&socket), BIN).with_data(dir.join("data"));
    (owner, Stop(socket))
}

/// What the person does in the module (not the client): `me.create` at the running service.
fn create_me(socket: &Path) -> String {
    local(async {
        let c = fs_rpc::connect::<form_source::Client>(&at_support::at(socket))
            .await
            .unwrap();
        let made = invoke(&c.client, COMMAND_CREATE, "", &[("name", "Ana")]).await;
        assert!(!made.failed, "{made:?}");
        made.record
    })
}

fn tmp() -> tempfile::TempDir {
    tempfile::Builder::new().prefix("fs").tempdir().unwrap()
}

/// The first question starts the service, which has no "me" (the binary never births it): the client reads the lack as `NoMe`
/// and creates nothing. The person then makes "me" in the module (`me.create`, the real account flow); from then on the client
/// reads it.
fn started_with_me(owner: &PersonServiceOwner, stop: &Stop) -> fs_kernel_types::PersonRef {
    let first = owner.owner();
    assert!(matches!(first, Err(OwnerProblem::NoMe { .. })), "{first:?}");
    let made = create_me(&stop.0);
    let me = owner.owner().expect("the client reads the made me");
    assert_eq!(made, me.id.canonical());
    me
}

/// P1 (client): the contract of `LocalOwner` (the three rules) holds against the real service; two questions, one id; and the
/// id is the one of the module, which the client did not make (the person made it with `me.create`).
#[test]
fn p1_client_owner_passes_the_contract() {
    let dir = tmp();
    let (owner, stop) = owner_in(dir.path());
    let me = started_with_me(&owner, &stop);
    check(&owner).unwrap();
    assert_eq!(owner.owner().unwrap(), me, "two questions, one id");
    assert_eq!(
        create_me(&stop.0),
        me.id.canonical(),
        "me.create finds the same one"
    );
}

/// The client never creates: asking many times before "me" exists makes none (`NoMe` every time), and the one anchor is the one
/// `me.create` made; a second `me.create` finds it, it is never a second one.
#[test]
fn p1_client_never_creates() {
    let dir = tmp();
    let (owner, stop) = owner_in(dir.path());
    for _ in 0..3 {
        let got = owner.owner();
        assert!(matches!(got, Err(OwnerProblem::NoMe { .. })), "{got:?}");
    }
    let made = create_me(&stop.0);
    for _ in 0..3 {
        assert_eq!(owner.owner().unwrap().id.canonical(), made);
    }
    assert_eq!(create_me(&stop.0), made, "the made anchor is the only one");
}

/// P8: no program file to start → `Unreachable`, with a reason.
#[test]
fn p8_unstartable_service_is_unreachable() {
    let dir = tmp();
    let owner = PersonServiceOwner::new(
        at_support::at(dir.path().join("p.sock")),
        dir.path().join("none"),
    )
    .with_times(short());
    let got = owner.owner();
    let Err(OwnerProblem::Unreachable { reason }) = &got else {
        panic!("{got:?}");
    };
    assert_ne!(reason.trim(), "");
    assert!(check(&owner).is_ok());
}

/// P8: a program that starts but never serves → `Unreachable`, not a hang and not an `Ok`.
#[test]
fn p8_program_that_does_not_serve_is_unreachable() {
    let dir = tmp();
    let owner = PersonServiceOwner::new(at_support::at(dir.path().join("p.sock")), "/bin/true")
        .with_times(short());
    let got = owner.owner();
    let Err(OwnerProblem::Unreachable { reason }) = &got else {
        panic!("{got:?}");
    };
    assert!(reason.contains("p.sock"), "{reason}");
}

/// The program file is never looked for on `PATH` or in the working folder, and a relative `running` gives none at all. With the
/// package installed on this machine it is the system's file, else the place next to the running program; a file put there
/// afterwards changes neither.
#[test]
fn program_is_never_a_bare_name() {
    let dir = tmp();
    let running = dir.path().join("app");
    let next = dir.path().join("fs-person-service");
    let got = fs_person_service::service_program(&running).unwrap();
    assert!(got == next || got.starts_with("/usr/"), "{got:?}");
    assert_eq!(fs_person_service::service_program(Path::new("app")), None);
    std::fs::write(&next, b"").unwrap();
    assert_eq!(fs_person_service::service_program(&running).unwrap(), got);
}

/// A running person service of ANOTHER version is the one service: the client uses it and never stops it. A module carries the
/// client of the version it was built with, so after an update of one of the two packages the versions differ.
#[test]
fn a_service_of_another_version_is_used_and_not_stopped() {
    let dir = tmp();
    let socket = dir.path().join("p.sock");
    let bound = socket.clone();
    let other = std::thread::spawn(move || {
        let identity = fs_rpc::ServerIdentity::new("fs-person-service", "999.0.0");
        fs_rpc::run_until_signal_serving(
            &at_support::at(&bound),
            fs_rpc::Serving::new(identity),
            || async {
                let repo = common::seeded().await;
                Ok(common::open(repo).await)
            },
        )
    });
    let until = std::time::Instant::now() + Duration::from_secs(5);
    while !socket.exists() && std::time::Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    // No program to start a replacement from, as in the packages.
    // The default times: the socket exists before the module is built, which on a busy machine takes longer than `short()`.
    let owner = PersonServiceOwner::new(at_support::at(&socket), dir.path().join("none"));
    let first = owner.owner();
    let second = owner.owner();
    let _ = local(fs_rpc::stop_server(&at_support::at(&socket)));
    other.join().unwrap().unwrap();
    assert_eq!(first.expect("the running service answers"), second.unwrap());
}
