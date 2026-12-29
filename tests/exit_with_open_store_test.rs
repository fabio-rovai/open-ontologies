// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! A command that fails with a persistent store open exits with its own code
//! (#616).
//!
//! `std::process::exit` runs the C++ static destructors. RocksDB's timer
//! thread was still using what they free, so on a busy machine about 1 in 20
//! failing commands died with SIGSEGV after printing their error.

use std::path::Path;
use std::process::{Command, Output};

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_open-ontologies"))
        .env("OPEN_ONTOLOGIES_STORAGE_MODE", "persistent")
        .arg("--data-dir")
        .arg(dir.join("data"))
        .arg("--no-connect")
        .args(args)
        .output()
        .expect("binary should run")
}

/// The crash was a race that needs a busy machine: 4 stores in parallel gave 0
/// crashes in 829 runs, and 16 gave 87 in 1,899. So this runs 16 at once, 256
/// runs in all. An empty store never crashed, so each store is loaded first.
#[test]
fn a_failing_command_on_a_loaded_store_always_exits_1() {
    std::thread::scope(|s| {
        for _ in 0..16 {
            s.spawn(|| {
                let d = tempfile::tempdir().unwrap();
                std::fs::create_dir_all(d.path().join("data")).unwrap();
                std::fs::write(
                    d.path().join("data").join("config.toml"),
                    "[storage]\nmode = 'persistent'\n",
                )
                .unwrap();
                let ttl = d.path().join("c.ttl");
                std::fs::write(
                    &ttl,
                    "@prefix ex: <urn:example:> .\n\
                     @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n\
                     ex:A rdfs:subClassOf ex:B .",
                )
                .unwrap();
                let load = run(d.path(), &["load", ttl.to_str().unwrap()]);
                assert!(load.status.success(), "{load:?}");
                for i in 0..16 {
                    let out = run(d.path(), &["enforce", "no-such-pack"]);
                    let text = String::from_utf8_lossy(&out.stdout);
                    assert!(text.contains("unknown rule pack"), "run {i}: {out:?}");
                    assert_eq!(out.status.code(), Some(1), "run {i}: {out:?}");
                }
            });
        }
    });
}

/// The race cannot show that a new exit is safe, so the source is checked too:
/// the CLI calls `std::process::exit` in one place, the non-Unix arm of `leave`.
#[test]
fn the_cli_leaves_through_one_function() {
    let source = include_str!("../src/main.rs");
    assert_eq!(
        source.matches("process::exit(").count(),
        1,
        "use `quit` in src/main.rs, not `std::process::exit`"
    );
}
