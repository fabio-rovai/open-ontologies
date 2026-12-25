// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! A search deeper than the stack of the thread that runs it.
//!
//! The owl-dl tableau opens a choice point at each level of its search, and
//! `tableaux_max_depth` bounds how many are open on one branch. It used to
//! recurse once per level on the calling thread, so with the cap raised in
//! `config.toml` a deep enough search overflowed that thread's stack and the
//! process aborted ("has overflowed its stack", SIGABRT) instead of answering.
//! A rayon worker's stack is 2 MiB. These tests run the binary, as a user
//! does, so the abort fails a test instead of taking the test harness down.

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Output, Stdio};

/// One individual with `n` disjunctions `A_i ⊔ B_i`, none decided by any
/// other axiom, so the search on it opens `n` choice points on one branch.
/// HermiT: consistent, no class unsatisfiable.
fn open_choices(n: usize) -> String {
    let mut s = String::from(
        "@prefix : <http://example.org/deep#> .\n\
         @prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
         @prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .\n\n\
         :x a owl:NamedIndividual .\n",
    );
    for i in 0..n {
        s.push_str(&format!(
            ":A{i} a owl:Class . :B{i} a owl:Class .\n\
             :x rdf:type [ a owl:Class ; owl:unionOf ( :A{i} :B{i} ) ] .\n"
        ));
    }
    s
}

/// Load `ttl` and run owl-dl in one `batch` process, over a data directory
/// whose `config.toml` sets the depth cap and the phase budget (`0`: none).
fn owl_dl_with_depth_cap(dir: &Path, ttl: &str, max_depth: usize, phase_ms: u64) -> Output {
    let data = dir.join("data");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(
        data.join("config.toml"),
        format!(
            "[reasoner]\ntableaux_max_depth = {max_depth}\ntableaux_test_timeout_ms = {phase_ms}\n"
        ),
    )
    .unwrap();
    let file = dir.join("open_choices.ttl");
    std::fs::write(&file, ttl).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_open-ontologies"))
        .arg("--no-connect")
        .arg("--data-dir")
        .arg(&data)
        .args(["batch", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("binary should run");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(format!("load {}\nreason --profile owl-dl\n", file.display()).as_bytes())
        .unwrap();
    child.wait_with_output().expect("binary should finish")
}

/// The owl-dl report from the `reason` line of a batch run.
fn reason_report(out: &Output) -> serde_json::Value {
    let stdout = String::from_utf8_lossy(&out.stdout);
    let line = stdout
        .lines()
        .find(|l| l.contains("\"command\":\"reason\""))
        .unwrap_or_else(|| panic!("no reason line in:\n{stdout}"));
    let v: serde_json::Value = serde_json::from_str(line).expect("a JSON line");
    let result = &v["result"];
    // `reason` hands back the report as JSON text or as an object.
    match result.as_str() {
        Some(text) => serde_json::from_str(text).expect("the report is JSON"),
        None => result.clone(),
    }
}

/// 1,000 open choices under a cap of 2,000, with no phase budget: the
/// search goes 1,000 levels deep and finds the model. On one thread this
/// aborted on a stack overflow in a debug build from between 400 and 800
/// levels. HermiT: consistent.
#[test]
fn a_search_deeper_than_its_threads_stack_answers() {
    let dir = tempfile::tempdir().unwrap();
    let out = owl_dl_with_depth_cap(dir.path(), &open_choices(1_000), 2_000, 0);
    assert!(
        out.status.success(),
        "the run must answer, not abort: {:?}\n{}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let v = reason_report(&out);
    assert_eq!(v["consistent"], true, "{v:#}");
}

/// The same ontology under the default cap of 100: the search stops at the
/// cap and abstains, as it must at a limit. It never answers "inconsistent",
/// since stopping at a bound refutes nothing. The phase budget is short
/// because the branches left at the cap are too many to finish.
#[test]
fn a_search_stopped_by_the_depth_cap_abstains() {
    let dir = tempfile::tempdir().unwrap();
    let out = owl_dl_with_depth_cap(dir.path(), &open_choices(1_000), 100, 1_000);
    assert!(
        out.status.success(),
        "{:?}\n{}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let v = reason_report(&out);
    assert_ne!(v["consistent"], false, "{v:#}");
}
