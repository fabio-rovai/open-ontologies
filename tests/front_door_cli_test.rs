// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! What a newcomer meets first on the command line.
//!
//! The README sends people to `--version`, to `--help` and to
//! `certificate-check <dir>`. The last one used to exist only inside `batch`,
//! so the README's command failed as written. These tests run each one as a
//! newcomer would, as a separate process on a fresh data directory.

use std::process::Command;

fn oo(data_dir: &std::path::Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_open-ontologies"));
    c.arg("--no-connect")
        .arg("--data-dir")
        .arg(data_dir)
        .env("OPEN_ONTOLOGIES_STORAGE_MODE", "persistent");
    c
}

const COFFEE: &str = r#"@prefix ex:   <http://example.org/> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .

ex:Espresso rdfs:subClassOf ex:Coffee .
ex:Coffee   rdfs:subClassOf ex:Drink .
ex:myCup    a               ex:Espresso .
"#;

#[test]
fn version_prints_the_package_version() {
    let d = tempfile::tempdir().unwrap();
    let out = oo(d.path()).arg("--version").output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let s = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        s.trim(),
        format!("open-ontologies {}", env!("CARGO_PKG_VERSION")),
        "--version must print the version Cargo.toml carries"
    );
}

#[test]
fn help_is_plain_and_names_certificate_check() {
    let d = tempfile::tempdir().unwrap();
    let out = oo(d.path()).arg("--help").output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("certificate-check"), "{s}");
    assert!(
        !s.contains("Terraform"),
        "the help still says Terraform: {s}"
    );
    assert!(
        !s.contains("persistent in-memory"),
        "the daemon help contradicts itself: {s}"
    );
    let first = s.lines().next().unwrap_or_default();
    assert!(
        !first.contains('\u{2014}'),
        "the first line of --help has an em dash: {first}"
    );
}

/// `read`, `conflicts`, `diagnose`, `report` and `justify` print text on a
/// terminal, so the `--json` help must not say JSON is the default without
/// naming them.
#[test]
fn json_help_names_the_commands_that_print_text_on_a_terminal() {
    let d = tempfile::tempdir().unwrap();
    let out = oo(d.path()).args(["help", "read"]).output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let s = String::from_utf8_lossy(&out.stdout);
    // The option's own entry: the line that is `--json` alone, and the
    // lines under it until the next option.
    let json_help: String = s
        .lines()
        .skip_while(|line| line.trim() != "--json")
        .skip(1)
        .take_while(|line| !line.trim_start().starts_with("--"))
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        json_help.contains("except read, conflicts, diagnose, report and justify"),
        "the --json help says JSON is the default for read: {json_help}"
    );
}

/// The README's sequence: load, reason with a certificate, then check the
/// certificate against the store, each as its own command.
#[test]
fn certificate_check_runs_as_a_top_level_command() {
    let d = tempfile::tempdir().unwrap();
    let ttl = d.path().join("coffee.ttl");
    std::fs::write(&ttl, COFFEE).unwrap();
    let store = d.path().join("store");
    let cert = d.path().join("cert");

    let load = oo(&store).arg("load").arg(&ttl).output().unwrap();
    assert!(load.status.success(), "{load:?}");
    let reason = oo(&store)
        .args(["reason", "--profile", "rdfs", "--certificate"])
        .arg(&cert)
        .output()
        .unwrap();
    assert!(reason.status.success(), "{reason:?}");
    assert!(
        cert.join("asserted.sha256").exists(),
        "the run wrote no digest"
    );

    let check = oo(&store)
        .args(["--json", "certificate-check"])
        .arg(&cert)
        .output()
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&check.stdout)
        .unwrap_or_else(|e| panic!("not JSON ({e}): {check:?}"));
    assert!(v.get("error").is_none(), "{v}");
    assert!(
        v["recorded"].is_string() && v["recomputed"].is_string(),
        "{v}"
    );
    assert_eq!(v["dir"], serde_json::json!(cert.to_string_lossy()), "{v}");
    assert_eq!(v["ok"], v["matches"], "ok must be the verdict: {v}");
    assert_eq!(
        check.status.code(),
        Some(if v["matches"] == true { 0 } else { 1 }),
        "the exit code must follow the verdict: {v}"
    );
}

/// `--human` renders the check as text, with the verdict and the likely
/// cause, rather than refusing for want of a renderer.
#[test]
fn certificate_check_renders_as_text_under_human() {
    let d = tempfile::tempdir().unwrap();
    let ttl = d.path().join("coffee.ttl");
    std::fs::write(&ttl, COFFEE).unwrap();
    let store = d.path().join("store");
    let cert = d.path().join("cert");
    assert!(oo(&store).arg("load").arg(&ttl).status().unwrap().success());
    assert!(
        oo(&store)
            .args(["reason", "--profile", "rdfs", "--certificate"])
            .arg(&cert)
            .status()
            .unwrap()
            .success()
    );

    let check = oo(&store)
        .args(["--human", "certificate-check"])
        .arg(&cert)
        .output()
        .unwrap();
    let s = String::from_utf8_lossy(&check.stdout);
    assert!(s.starts_with("matches: "), "{s}");
    assert!(s.contains("Assertions: "), "{s}");
    assert!(
        serde_json::from_str::<serde_json::Value>(&s).is_err(),
        "--human printed JSON: {s}"
    );
    assert!(
        !String::from_utf8_lossy(&check.stderr).contains("No human rendering"),
        "{check:?}"
    );
}

/// A store that holds a triple the run never saw is a different graph, and
/// the command says so with exit 1.
#[test]
fn certificate_check_refuses_a_different_graph() {
    let d = tempfile::tempdir().unwrap();
    let ttl = d.path().join("coffee.ttl");
    std::fs::write(&ttl, COFFEE).unwrap();
    let extra = d.path().join("tea.ttl");
    std::fs::write(
        &extra,
        "<http://example.org/Tea> a <http://example.org/Herbal> .\n",
    )
    .unwrap();
    let store = d.path().join("store");
    let cert = d.path().join("cert");

    assert!(oo(&store).arg("load").arg(&ttl).status().unwrap().success());
    assert!(
        oo(&store)
            .args(["reason", "--profile", "rdfs", "--certificate"])
            .arg(&cert)
            .status()
            .unwrap()
            .success()
    );
    assert!(
        oo(&store)
            .arg("load")
            .arg(&extra)
            .status()
            .unwrap()
            .success()
    );

    let check = oo(&store)
        .args(["--json", "certificate-check"])
        .arg(&cert)
        .output()
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&check.stdout)
        .unwrap_or_else(|e| panic!("not JSON ({e}): {check:?}"));
    assert_eq!(v["matches"], false, "a different graph was accepted: {v}");
    assert_eq!(v["likely_cause"], "different_graph", "{v}");
    assert_eq!(check.status.code(), Some(1), "{v}");
}

#[test]
fn certificate_check_without_a_directory_fails_cleanly() {
    let d = tempfile::tempdir().unwrap();
    let missing = d.path().join("no-such-cert");
    let check = oo(&d.path().join("store"))
        .args(["--json", "certificate-check"])
        .arg(&missing)
        .output()
        .unwrap();
    assert_eq!(check.status.code(), Some(1), "{check:?}");
    let v: serde_json::Value = serde_json::from_slice(&check.stdout).unwrap();
    assert!(v.get("error").is_some(), "{v}");
}
