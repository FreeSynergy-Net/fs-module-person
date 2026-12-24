//! The library takes nothing from its process (cut CUT-linked-stage1 §2): no program start, no environment variable, no user or
//! process id, no static, no `process::exit`. That code stands in the composition root (`main.rs`, `serve.rs`) and, for OTHER
//! composition roots, in the client of the service (`client/`, feature `client`).
//!
//! Pattern: Specification (a list of forbidden words held against every source file of the two library crates); counter-proof: the
//! same check finds them in the files of the composition root. Deviation: it reads words, not the syntax tree, so it cannot see
//! what a dependency does.

use std::path::{Path, PathBuf};

const FORBIDDEN: [&str; 22] = [
    "env",
    "process",
    "static",
    "thread_local",
    "lazy_static",
    "OnceLock",
    "LazyLock",
    "OnceCell",
    "libc",
    "rustix",
    "nix",
    "getuid",
    "geteuid",
    "getpid",
    "own_user_id",
    "default_socket",
    "default_data_dir",
    "OsUserIsPerson",
    "ServerOptions",
    "CommandStarter",
    "ensure_single",
    "Command::new",
];

/// What belongs to a composition root, relative to the source folder of the service crate.
const ROOTS: [&str; 3] = ["main.rs", "serve.rs", "client"];

/// The forbidden words of `source`; comments, `'static` and the compile-time `env!` are no reads.
fn found(source: &str) -> Vec<&'static str> {
    let mut hits = Vec::new();
    for line in source.lines() {
        let code = line.split("//").next().unwrap_or_default();
        let code = code.replace("'static", "").replace("env!", "");
        for word in code.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':')) {
            let parts = word.split("::");
            hits.extend(
                FORBIDDEN
                    .iter()
                    .filter(|f| **f == word || parts.clone().any(|p| p == **f)),
            );
        }
    }
    hits
}

fn sources(dir: &Path, skip: &[&str], into: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if skip.iter().any(|s| path.ends_with(s)) {
            continue;
        }
        if path.is_dir() {
            sources(&path, skip, into);
        } else {
            into.push(path);
        }
    }
}

#[test]
fn the_library_reads_nothing_of_its_process() {
    let service = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&service, &ROOTS, &mut files);
    sources(&service.join("../../fs-person/src"), &[], &mut files);
    assert!(files.len() > 30, "the sources were not found: {files:?}");
    for file in files {
        let source = std::fs::read_to_string(&file).unwrap();
        assert_eq!(found(&source), Vec::<&str>::new(), "{}", file.display());
    }
}

#[test]
fn the_check_sees_what_a_composition_root_does() {
    let service = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let read = |name: &str| found(&std::fs::read_to_string(service.join(name)).unwrap());
    assert!(read("main.rs").contains(&"process"));
    assert!(read("main.rs").contains(&"env"));
    assert!(read("serve.rs").contains(&"OsUserIsPerson"));
    assert!(read("serve.rs").contains(&"default_data_dir"));
    // (the owner client that used to show this row is gone; a planted line shows it instead)
    assert!(found("let s = CommandStarter::new(p, a);").contains(&"CommandStarter"));
    for planted in [
        "static X: u8 = 0;",
        "use std::{env, fs};",
        "let h = std::env::var(\"HOME\");",
        "std::process::exit(1);",
        "thread_local! {}",
    ] {
        assert!(!found(planted).is_empty(), "{planted}");
    }
    assert_eq!(
        found("fn a(x: &'static str) {} // std::env"),
        Vec::<&str>::new()
    );
}
