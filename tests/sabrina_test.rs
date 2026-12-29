// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! `--profile owl-dl-sabrina` reports what SABRINA said and no more.
//!
//! A shell script stands in for `sabrina-query` and prints answers recorded
//! from SABRINA 1.5.0. The last test runs the real program when `OO_SABRINA`
//! names it.

#![cfg(unix)]

mod common;

use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;

const TTL: &str = "@prefix : <http://x/> . @prefix owl: <http://www.w3.org/2002/07/owl#> . \
    @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n\
    <http://x/o> a owl:Ontology ; owl:imports <http://y/z> .\n\
    :A a owl:Class ; rdfs:subClassOf :B . :B a owl:Class ; rdfs:subClassOf :C . :C a owl:Class .\n\
    :D a owl:Class ; rdfs:subClassOf :A , [ a owl:Class ; owl:complementOf :C ] .\n\
    :E a owl:Class ; owl:equivalentClass :A .";

const CLASSIFIED: &str = r#"{"classification":{"classes":["http://x/A","http://x/B","http://x/C","http://x/D","http://x/E"],"consistent":true,"equivalences":[["http://x/A","http://x/E"],["http://x/B"],["http://x/C"]],"subsumptions":[["http://x/A","http://x/A"],["http://x/A","http://x/E"],["http://x/A","http://x/B"],["http://x/A","http://x/C"],["http://x/B","http://x/C"],["http://x/E","http://x/A"],["http://x/E","http://x/B"],["http://x/E","http://x/C"]],"unsatisfiable":["http://x/D"]},"lean_verified":true,"scope":{"dl_profile":"owl2-dl","swrl_profile":"dl-safe"},"verdict":"CLASSIFIED"}"#;

/// Load `TTL`, reason, and return the report and the triples left in the store.
fn reason(dir: &Path, sabrina: &str, config: &str) -> (Value, Value) {
    std::fs::write(dir.join("a.ttl"), TTL).unwrap();
    std::fs::create_dir_all(dir.join("data")).unwrap();
    std::fs::write(dir.join("data/config.toml"), config).unwrap();
    let batch = json!([
        {"command": "load", "args": ["a.ttl"]},
        {"command": "reason", "args": ["--profile", "owl-dl-sabrina"]},
        {"command": "stats"},
    ]);
    std::fs::write(dir.join("batch.json"), batch.to_string()).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_open-ontologies"))
        .arg("--data-dir")
        .arg(dir.join("data"))
        .args(["--no-connect", "batch", "batch.json"])
        .current_dir(dir)
        .env("OO_SABRINA", sabrina)
        .output()
        .unwrap();
    let mut results = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap()["result"].clone())
        .collect::<Vec<_>>();
    let stats = results.pop().unwrap();
    (results.pop().unwrap(), stats["triples"].clone())
}

/// [`reason`] with a stand-in that keeps the document it got and runs `body`.
fn reason_with(body: &str) -> (Value, Value, String) {
    reason_within(body, 180_000)
}

fn reason_within(body: &str, timeout_ms: u32) -> (Value, Value, String) {
    use std::os::unix::fs::PermissionsExt;
    let _gate = common::exec_gate();
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("sabrina-query");
    let seen = dir.path().join("seen.ttl");
    std::fs::write(&script, format!("#!/bin/sh\ncp \"$4\" '{}'\n{body}\n", seen.display())).unwrap();
    std::fs::set_permissions(&script, PermissionsExt::from_mode(0o755)).unwrap();
    let (report, triples) = reason(dir.path(), script.to_str().unwrap(), &format!("[reasoner]\nclassify_timeout_ms = {timeout_ms}\n"));
    (report, triples, std::fs::read_to_string(seen).unwrap_or_default())
}

fn assert_classified(report: &Value) {
    assert_eq!(report["consistent"], true, "{report}");
    assert_eq!(report["complete"], true, "{report}");
    assert_eq!(report["unsatisfiable_classes"], json!(["<http://x/D>"]), "{report}");
    assert_eq!(report["inferred_count"], 7, "a class is not listed below itself: {report}");
    assert_eq!(report["equivalences"].as_array().unwrap().len(), 1, "{report}");
    assert_eq!(report["imports_not_followed"], json!(["<http://y/z>"]), "{report}");
}

#[test]
fn a_verified_answer_is_reported_and_materialised() {
    let (report, triples, seen) = reason_with(&format!("echo '{CLASSIFIED}'"));
    assert_classified(&report);
    // Seven subsumptions, two of which were asserted.
    assert_eq!(triples.as_u64(), report["initial_triples"].as_u64().map(|n| n + 5), "{report}");
    assert!(seen.contains("<http://x/A>") && !seen.contains("imports"), "{seen}");
}

#[test]
fn an_unverified_answer_decides_nothing_and_writes_nothing() {
    for body in [
        format!("echo '{}'", CLASSIFIED.replace("\"lean_verified\":true", "\"lean_verified\":false")),
        r#"echo '{"lean_verified":false,"reason":"not supported","verdict":"UNSUPPORTED"}'; exit 2"#.to_string(),
        r#"echo '{"lean_verified":true,"reason":"refused","verdict":"REJECTED"}'; exit 1"#.to_string(),
        "exec sleep 600".to_string(),
    ] {
        // Only the last one is meant to run out of time.
        let timeout_ms = if body.contains("sleep") { 500 } else { 180_000 };
        let (report, triples, _) = reason_within(&body, timeout_ms);
        assert_eq!(report["consistent"], Value::Null, "{body}: {report}");
        assert_eq!(report["complete"], false, "{body}: {report}");
        assert_eq!(report["classification"], json!([]), "{body}: {report}");
        assert_eq!(report["unsatisfiable_classes"], json!([]), "{body}: {report}");
        assert_eq!(triples, report["initial_triples"], "{body}: {report}");
    }
}

/// SABRINA gives no `reason` when it withdraws its proof for one of these.
#[test]
fn what_sabrina_left_out_is_passed_on() {
    let left_out = r#""ill_formed_literals":["\"300\"^^<http://www.w3.org/2001/XMLSchema#byte>"],"unmapped_triples":3,"lean_verified":false"#;
    let (report, ..) = reason_with(&format!("echo '{}'", CLASSIFIED.replace("\"lean_verified\":true", left_out)));
    assert_eq!(report["consistent"], Value::Null, "{report}");
    assert_eq!(report["sabrina"]["ill_formed_literals"].as_array().map(Vec::len), Some(1), "{report}");
    assert_eq!(report["sabrina"]["unmapped_triples"], 3, "{report}");
}

#[test]
fn an_inconsistent_ontology_is_reported_and_nothing_is_written() {
    let (report, triples, _) = reason_with(
        r#"echo '{"classification":{"classes":[],"consistent":false,"subsumptions":[],"unsatisfiable":["http://x/A"]},"lean_verified":true,"verdict":"INCONSISTENT_ONTOLOGY"}'"#,
    );
    assert_eq!(report["consistent"], false, "{report}");
    assert_eq!(triples, report["initial_triples"], "{report}");
}

#[test]
fn a_missing_or_broken_program_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let (report, _) = reason(dir.path(), "/nonexistent/sabrina-query", "");
    assert!(report["error"].as_str().unwrap().contains("OO_SABRINA"), "{report}");
    let (report, ..) = reason_with("echo 'crashed here' >&2; exit 139");
    assert!(report["error"].as_str().unwrap().contains("crashed here"), "{report}");
}

#[test]
fn the_real_program_gives_the_recorded_answer() {
    let sabrina = std::env::var("OO_SABRINA").unwrap_or_default();
    if common::skip_unless(
        Path::new(&sabrina).is_file(),
        "OO_SABRINA",
        "Set it to the sabrina-query of https://github.com/TheHugoHypothesis/sabrina-reasoner/releases",
    ) {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    assert_classified(&reason(dir.path(), &sabrina, "").0);
}
