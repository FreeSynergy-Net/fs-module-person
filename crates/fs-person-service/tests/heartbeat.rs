//! The service keeps a heartbeat next to its socket (ADR 0104): `fs_rpc::ask_beat` on the socket the service binds is answered
//! `alive`, and the loop that serves ticks it. On every system (Unix socket, Windows pipe): the test has no `cfg(unix)`.
//! Both ways of starting count: the store and `--sample`.

mod at_support;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use fs_rpc::Beat;

const BIN: &str = env!("CARGO_BIN_EXE_fs-person-service");

/// Stops the service at the end, also when an assertion failed.
struct Service(Child);

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Starts the binary on a socket in a temporary folder with `extra` words.
fn start(dir: &std::path::Path, extra: &[&str]) -> (Service, std::path::PathBuf) {
    let socket = dir.join("p.sock");
    let child = Command::new(BIN)
        .args(["serve", "--socket"])
        .arg(&socket)
        .arg("--data")
        .arg(dir.join("data"))
        .args(extra)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    (Service(child), socket)
}

/// Asks the heartbeat until it says `alive` (the service needs a moment to bind); fails with the last answer after 10 s.
fn alive_within_ten_seconds(socket: &std::path::Path) -> fs_rpc::Pulse {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        match runtime.block_on(fs_rpc::ask_beat(
            &at_support::at(socket),
            Duration::from_secs(1),
        )) {
            Ok(pulse) if pulse.beat == Beat::Alive => return pulse,
            other => assert!(
                Instant::now() < until,
                "no heartbeat `alive` in 10 s, last answer: {other:?}"
            ),
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn the_service_over_the_store_answers_alive() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let (_service, socket) = start(dir.path(), &[]);
    alive_within_ten_seconds(&socket);
}

#[test]
fn the_sample_service_answers_alive_and_its_loop_ticks() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let (_service, socket) = start(dir.path(), &["--sample"]);
    alive_within_ten_seconds(&socket);
    // the loop that serves ticks every second: after a moment the age of the last tick is known and young
    std::thread::sleep(Duration::from_millis(1500));
    let pulse = alive_within_ten_seconds(&socket);
    let age = pulse
        .tick_age
        .expect("the serving loop ticks the heartbeat");
    assert!(age < Duration::from_secs(3), "the tick is {age:?} old");
}
