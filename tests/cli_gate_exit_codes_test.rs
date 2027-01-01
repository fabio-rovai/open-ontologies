// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! A gate command must tell the shell what its verdict was (#323).
//!
//! `cli_exit_codes_test.rs` covers commands whose failure is an `error` field.
//! The commands here fail with a VERDICT instead: `shacl` with
//! `conforms: false`, `unpack` with `certificate_refused`, `enforce` with an
//! error-severity violation, `monitor` with a blocking watcher. All of them
//! exited 0, so `open-ontologies shacl shapes.ttl || exit 1` passed on exactly
//! the data it exists to catch. The codes are 0 pass, 1 fail, 2 not determined.

mod common;

use open_ontologies::graph::GraphStore;
use open_ontologies::pack::{PackRequest, Packer};
use open_ontologies::reason::{InferenceTarget, Reasoner};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

/// Every invocation shares one persistent store under `dir`, so a `load` in
/// one process is what the next process validates. `--no-connect` keeps a
/// developer's running daemon out of it.
fn run(dir: &Path, args: &[&str]) -> (i32, String) {
    let out = {
        let _gate = common::exec_gate();
        Command::new(env!("CARGO_BIN_EXE_open-ontologies"))
            .env("OPEN_ONTOLOGIES_STORAGE_MODE", "persistent")
            .arg("--data-dir")
            .arg(dir.join("data"))
            .arg("--no-connect")
            .args(args)
            .output()
            .expect("binary should run")
    };
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.code().unwrap_or(-1), text)
}

fn store_dir() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("data")).unwrap();
    std::fs::write(
        d.path().join("data").join("config.toml"),
        "[storage]\nmode = 'persistent'\n",
    )
    .unwrap();
    d
}

fn write(dir: &Path, name: &str, body: &str) -> String {
    let p = dir.join(name);
    std::fs::write(&p, body).unwrap();
    p.to_str().unwrap().to_string()
}

const DATA: &str = r#"
@prefix ex: <http://ex.org/> .
ex:alice a ex:Person ; ex:name "Alice" .
ex:bob a ex:Person .
"#;

const NAME_REQUIRED: &str = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:PersonShape a sh:NodeShape ;
    sh:targetClass ex:Person ;
    sh:property [ sh:path ex:name ; sh:minCount 1 ] .
"#;

/// Targets only people with a name, so every focus node conforms.
const NAME_REQUIRED_OF_ALICE: &str = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:AliceShape a sh:NodeShape ;
    sh:targetNode ex:alice ;
    sh:property [ sh:path ex:name ; sh:minCount 1 ] .
"#;

/// A length bound that is not an integer is skipped by name, so the engine
/// cannot say the data conforms and reports `conforms: null`.
const UNEVALUABLE: &str = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:PersonShape a sh:NodeShape ;
    sh:targetClass ex:Person ;
    sh:property [ sh:path ex:name ; sh:minLength "three" ] .
"#;

fn loaded_store() -> tempfile::TempDir {
    let d = store_dir();
    let data = write(d.path(), "data.ttl", DATA);
    let (code, out) = run(d.path(), &["load", &data]);
    assert_eq!(code, 0, "load failed: {out}");
    d
}

#[test]
fn shacl_exits_1_when_the_data_does_not_conform() {
    let d = loaded_store();
    let shapes = write(d.path(), "s.ttl", NAME_REQUIRED);
    let (code, out) = run(d.path(), &["shacl", &shapes]);
    assert!(out.contains("\"conforms\":false"), "precondition: {out}");
    assert_eq!(code, 1, "non-conforming data must fail the process: {out}");
}

#[test]
fn shacl_exits_0_when_the_data_conforms() {
    let d = loaded_store();
    let shapes = write(d.path(), "s.ttl", NAME_REQUIRED_OF_ALICE);
    let (code, out) = run(d.path(), &["shacl", &shapes]);
    assert!(out.contains("\"conforms\":true"), "precondition: {out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn shacl_exits_2_when_conformance_was_not_determined() {
    let d = loaded_store();
    let shapes = write(d.path(), "s.ttl", UNEVALUABLE);
    let (code, out) = run(d.path(), &["shacl", &shapes]);
    assert!(out.contains("\"conforms\":null"), "precondition: {out}");
    assert_eq!(code, 2, "an undetermined verdict is neither pass nor fail: {out}");
}

/// The daemon path computes its own exit code, so the verdict has to survive it.
#[test]
fn shacl_and_enforce_through_a_daemon_exit_with_the_verdict() {
    let d = tempfile::tempdir().unwrap();
    let config = write(d.path(), "config.toml", "[storage]\nmode = 'memory'\n");
    let oo = || {
        let mut c = Command::new(env!("CARGO_BIN_EXE_open-ontologies"));
        c.env("OPEN_ONTOLOGIES_STORAGE_MODE", "memory")
            .arg("--data-dir")
            .arg(d.path());
        c
    };
    let run = |args: &[&str]| {
        let _gate = common::exec_gate();
        oo().args(args).output().unwrap()
    };
    let mut serve = oo();
    serve.args(["serve-http", "--config", &config]);
    let server = {
        let _gate = common::exec_gate();
        common::spawn_serve_http(serve)
    };
    let info = open_ontologies::daemon::DaemonInfo {
        pid: server.child.id(),
        url: format!("http://{}", server.addr),
        token: None,
    };
    write(
        d.path(),
        "daemon.json",
        &serde_json::to_string(&info).unwrap(),
    );
    let data = write(d.path(), "data.ttl", DATA);
    assert!(run(&["load", &data]).status.success());

    for (shapes, verdict, expected) in [
        (NAME_REQUIRED, "false", 1),
        (NAME_REQUIRED_OF_ALICE, "true", 0),
        (UNEVALUABLE, "null", 2),
    ] {
        let shapes = write(d.path(), "shapes.ttl", shapes);
        let out = run(&["shacl", &shapes]);
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.contains(&format!("\"conforms\":{verdict}")), "{text}");
        assert_eq!(out.status.code(), Some(expected), "{text}");
    }

    let enforce = || run(&["enforce", "ies4"]).status.code();
    assert_eq!(enforce(), Some(0));
    let clash = write(d.path(), "ies.ttl", IES4_CLASH);
    assert!(run(&["load", &clash]).status.success());
    assert_eq!(enforce(), Some(1));
}

#[test]
fn batch_exits_with_the_shacl_verdict() {
    let d = loaded_store();
    for (shapes, verdict, expected) in [
        (NAME_REQUIRED, "false", 1),
        (NAME_REQUIRED_OF_ALICE, "true", 0),
        (UNEVALUABLE, "null", 2),
    ] {
        let shapes = write(d.path(), "shapes.ttl", shapes);
        let command = serde_json::json!([{"command": "shacl", "args": [shapes]}]);
        let batch = write(d.path(), "batch.json", &command.to_string());
        let (code, out) = run(d.path(), &["batch", &batch]);
        assert!(out.contains(&format!("\"conforms\":{verdict}")), "{out}");
        assert_eq!(code, expected, "{out}");
    }
}

#[test]
fn batch_exits_1_on_an_owl_rl_clash_and_keeps_running() {
    let d = store_dir();
    let data = write(
        d.path(),
        "clash.ttl",
        "@prefix ex: <urn:example:> .\n\
         @prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
         ex:B owl:disjointWith ex:A . ex:x a ex:A, ex:B .",
    );
    let commands = serde_json::json!([
        {"command": "load", "args": [data]},
        {"command": "reason", "args": ["--profile", "owl-rl"]},
        {"command": "stats"}
    ]);
    let batch = write(d.path(), "batch.json", &commands.to_string());
    let (code, out) = run(d.path(), &["batch", &batch]);
    assert!(out.contains("\"clash_count\":1"), "{out}");
    assert!(out.contains("\"command\":\"stats\""), "{out}");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn shacl_verified_exits_1_when_the_data_does_not_conform() {
    let d = loaded_store();
    let shapes = write(d.path(), "s.ttl", NAME_REQUIRED);
    let (code, out) = run(d.path(), &["shacl", &shapes, "--verified"]);
    // Without a Lean checker the verified path answers null, which is 2; with
    // one it answers false, which is 1. Either way it is not a pass.
    assert_ne!(code, 0, "{out}");
    if out.contains("\"conforms\":false") {
        assert_eq!(code, 1, "{out}");
    }
}

/// `ies4_particular_class_overlap` is an error-severity rule.
const IES4_CLASH: &str = r#"
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix ies: <http://ies.data.gov.uk/ontology/ies4#> .
@prefix ex: <http://ex.org/> .
ex:Thing rdfs:subClassOf ies:Particular , ies:ClassOfEntity .
"#;

#[test]
fn enforce_exits_1_on_an_error_severity_violation_and_0_without_one() {
    let d = store_dir();
    let f = write(d.path(), "ies.ttl", IES4_CLASH);
    let (code, out) = run(d.path(), &["load", &f]);
    assert_eq!(code, 0, "load failed: {out}");
    let (code, out) = run(d.path(), &["enforce", "ies4"]);
    assert!(out.contains("ies4_particular_class_overlap"), "precondition: {out}");
    assert_eq!(code, 1, "an error-severity violation must fail the process: {out}");

    let clean = store_dir();
    let (code, out) = run(clean.path(), &["enforce", "ies4"]);
    assert_eq!(code, 0, "an empty store has no violations: {out}");
}

#[test]
fn monitor_exits_0_with_no_blocking_watcher() {
    let d = store_dir();
    let (code, out) = run(d.path(), &["monitor"]);
    assert!(out.contains("\"status\":\"ok\""), "precondition: {out}");
    assert_eq!(code, 0, "{out}");
}

/// A store whose only watcher has a query that does not parse.
fn store_with_a_broken_watcher(action: open_ontologies::monitor::WatcherAction) -> tempfile::TempDir {
    use open_ontologies::monitor::{Monitor, Watcher};
    let d = store_dir();
    let db = open_ontologies::state::StateDb::open(&d.path().join("data/open-ontologies.db")).unwrap();
    Monitor::new(db, Arc::new(GraphStore::new())).add_watcher(Watcher {
        id: "typo".into(),
        check_type: "sparql".into(),
        threshold: 0.0,
        severity: "error".into(),
        action,
        query: Some("SELCT (COUNT(?s) AS ?count) WHERE { ?s ?p ?o }".into()),
        message: None,
        webhook_url: None,
        webhook_headers: None,
    });
    d
}

#[test]
fn monitor_exits_2_when_a_watcher_could_not_run() {
    let d = store_with_a_broken_watcher(open_ontologies::monitor::WatcherAction::Notify);
    let (code, out) = run(d.path(), &["monitor"]);
    assert_eq!(code, 2, "{out}");
    let (_, human) = run(d.path(), &["--human", "monitor"]);
    assert!(human.contains("Could not run typo: "), "{human}");
}

#[test]
fn monitor_exits_1_when_a_blocking_watcher_could_not_run() {
    let d = store_with_a_broken_watcher(open_ontologies::monitor::WatcherAction::BlockNextApply);
    let (code, out) = run(d.path(), &["monitor"]);
    assert!(out.contains("\"status\":\"blocked\""), "{out}");
    assert_eq!(code, 1, "{out}");
}

fn fake_checker(dir: &Path, code: i32) -> PathBuf {
    let ext = if cfg!(windows) { "cmd" } else { "sh" };
    let p = dir.join(format!("exit{code}.{ext}"));
    let say = r#"{"ok":true,"theorem":"OOCert.certificate_sound","checker":{"name":"fake","sha256":"0"}}"#;
    let body = if cfg!(windows) {
        format!("@echo off\r\necho {say}\r\nexit /b {code}\r\n")
    } else {
        format!("#!/bin/sh\necho '{say}'\nexit {code}\n")
    };
    let _gate = common::exec_gate();
    std::fs::write(&p, body).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    p
}

fn certified_pack(dir: &Path) -> String {
    let cert_dir = dir.join("cert");
    std::fs::create_dir_all(&cert_dir).unwrap();
    let store = Arc::new(GraphStore::new());
    store
        .load_turtle(
            "@prefix : <http://ex.org/> . \
             @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> . \
             :A rdfs:subClassOf :B . :B rdfs:subClassOf :C . :a a :A .",
            None,
        )
        .unwrap();
    Reasoner::run_full(&store, "owl-rl-ext", true, InferenceTarget::DefaultGraph, Some(&cert_dir))
        .unwrap();
    let path = dir.join("carried.oopack");
    Packer::new(store)
        .pack(&PackRequest {
            path: path.to_str().unwrap(),
            name: "carried",
            version: "1.0.0",
            evidence: None,
            certificate_dir: Some(&cert_dir),
            profile_claimed: Some("owl-rl-ext"),
        })
        .expect("pack with a certificate");
    path.to_str().unwrap().to_string()
}

#[test]
fn unpack_exit_code_follows_the_certificate_verdict() {
    let d = store_dir();
    let pack = certified_pack(d.path());
    let accept = fake_checker(d.path(), 0);
    let refuse = fake_checker(d.path(), 1);

    let (code, out) = run(d.path(), &["unpack", &pack, "--checker", accept.to_str().unwrap()]);
    assert!(out.contains("certificate_accepted"), "precondition: {out}");
    assert_eq!(code, 0, "{out}");

    let (code, out) = run(d.path(), &["unpack", &pack, "--checker", refuse.to_str().unwrap()]);
    assert!(out.contains("certificate_refused"), "precondition: {out}");
    assert_eq!(code, 1, "a refused certificate must fail the process: {out}");

    let (code, out) = run(d.path(), &["unpack", &pack, "--no-check"]);
    assert!(out.contains("checker_absent_nothing_was_checked"), "precondition: {out}");
    assert_eq!(code, 2, "nothing was checked, which is not a pass: {out}");
}

/// #456 at the CLI: a subclass cycle is an error, so `enforce generic` exits 1
/// on its own and inside `batch`, and a pack nothing defines is refused.
#[test]
fn enforce_exits_1_on_a_structural_fault_and_refuses_an_unknown_pack() {
    let d = store_dir();
    let data = write(
        d.path(),
        "cycle.ttl",
        "@prefix ex: <urn:example:> .\n\
         @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n\
         ex:A rdfs:subClassOf ex:B . ex:B rdfs:subClassOf ex:A .",
    );
    let commands = serde_json::json!([
        {"command": "load", "args": [data]},
        {"command": "enforce", "args": ["generic"]}
    ]);
    let batch = write(d.path(), "batch.json", &commands.to_string());
    let (code, out) = run(d.path(), &["batch", &batch]);
    assert!(out.contains("\"subclass_cycle\""), "{out}");
    assert_eq!(code, 1, "a structural error inside batch must fail the run: {out}");

    let (code, out) = run(d.path(), &["load", &data]);
    assert_eq!(code, 0, "{out}");
    let (code, out) = run(d.path(), &["enforce", "generic"]);
    assert!(out.contains("subclass_cycle"), "{out}");
    assert_eq!(code, 1, "{out}");

    let (code, out) = run(d.path(), &["enforce", "no-such-pack"]);
    assert!(out.contains("unknown rule pack"), "{out}");
    assert_eq!(code, 1, "an unknown pack is not a pass: {out}");
}

/// #455 at the CLI: an apply that would remove a locked IRI is refused and
/// fails the run; the plan said so, and now the apply agrees.
#[test]
fn apply_exits_1_when_the_plan_removes_a_locked_iri() {
    let d = store_dir();
    let v1 = write(
        d.path(),
        "v1.ttl",
        "@prefix ex: <urn:case#> . @prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
         ex:A a owl:Class . ex:B a owl:Class .",
    );
    let v2 = write(
        d.path(),
        "v2.ttl",
        "@prefix ex: <urn:case#> . @prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
         ex:B a owl:Class .",
    );
    let commands = serde_json::json!([
        {"command": "load", "args": [v1]},
        {"command": "lock", "args": ["urn:case#A"]},
        {"command": "plan", "args": [v2]},
        {"command": "apply", "args": ["safe"]},
        {"command": "stats"}
    ]);
    let batch = write(d.path(), "batch.json", &commands.to_string());
    let (code, out) = run(d.path(), &["batch", &batch]);
    assert!(out.contains("\"locked_violations\""), "{out}");
    assert!(out.contains("Apply refused"), "{out}");
    assert_eq!(code, 1, "a refused apply must fail the run: {out}");
}


/// #464 at the CLI: a locked IRI that keeps its name and changes its parent
/// and its comment is a locked change. The plan reports it under
/// `locked_changes` with a risk above `low`, and the apply is refused and
/// fails the run.
#[test]
fn apply_exits_1_when_the_plan_changes_a_locked_terms_statements() {
    let d = store_dir();
    let v1 = write(
        d.path(),
        "v1.ttl",
        "@prefix ex: <urn:case#> . @prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
         @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n\
         ex:P a owl:Class . ex:Q a owl:Class .\n\
         ex:A a owl:Class ; rdfs:subClassOf ex:P ; rdfs:comment \"A is a kind of P.\" .",
    );
    let v2 = write(
        d.path(),
        "v2.ttl",
        "@prefix ex: <urn:case#> . @prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
         @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n\
         ex:P a owl:Class . ex:Q a owl:Class .\n\
         ex:A a owl:Class ; rdfs:subClassOf ex:Q ; rdfs:comment \"A is a kind of Q.\" .",
    );
    let commands = serde_json::json!([
        {"command": "load", "args": [v1]},
        {"command": "lock", "args": ["urn:case#A"]},
        {"command": "plan", "args": [v2, "--no-conservativity"]},
        {"command": "apply", "args": ["safe"]}
    ]);
    let batch = write(d.path(), "batch.json", &commands.to_string());
    let (code, out) = run(d.path(), &["batch", &batch]);
    assert!(out.contains("\"locked_changes\""), "{out}");
    assert!(!out.contains("\"risk_score\":\"low\""), "a locked change is not low risk: {out}");
    assert!(out.contains("Apply refused"), "{out}");
    assert_eq!(code, 1, "a refused apply must fail the run: {out}");

    // The plan subcommand, outside batch, reports the same.
    let (code, out) = run(d.path(), &["plan", &v2, "--no-conservativity"]);
    assert_eq!(code, 0, "a plan is a report: {out}");
    assert!(out.contains("\"locked_changes\""), "{out}");
    let (code, out) = run(d.path(), &["apply", "safe"]);
    assert!(out.contains("urn:case#A"), "the refusal names the IRI: {out}");
    assert_eq!(code, 1, "{out}");
}
