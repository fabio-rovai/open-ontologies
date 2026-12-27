// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! `diagnose`, `report` and `justify` as shell commands.
//!
//! Each runs with `--no-connect` and its own `--data-dir`, so no test can
//! reach a daemon or another test's store. Output is piped here, so the
//! default is JSON; `--human` asks for the text a terminal gets. The batch
//! case runs the same commands through the arm a daemon would use.

use std::process::{Command, Stdio};

fn fixture(name: &str) -> String {
    format!(
        "{}/tests/fixtures/dl-justify/{name}",
        env!("CARGO_MANIFEST_DIR")
    )
}

fn run(dir: &std::path::Path, args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_open-ontologies"))
        .arg("--no-connect")
        .arg("--data-dir")
        .arg(dir.join("data"))
        .args(args)
        .output()
        .expect("binary should run");
    (
        out.status.code().unwrap_or(-1),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

#[test]
fn diagnose_prints_json_when_piped_and_text_with_human() {
    let d = tempfile::tempdir().unwrap();
    let (code, out) = run(d.path(), &["diagnose", &fixture("root-two-derived.ttl")]);
    assert_eq!(code, 0, "{out}");
    let v: serde_json::Value = serde_json::from_str(out.trim()).expect("piped output is JSON");
    assert_eq!(v["root_count"], 1);
    assert_eq!(v["derived_count"], 2);
    // The document's own prefix shortens the functional syntax.
    let ofn = v["roots"][0]["justifications"][0]["axioms"][0]["ofn"]
        .as_str()
        .unwrap();
    assert!(ofn.contains(":"), "{ofn}");

    let (code, text) = run(
        d.path(),
        &["--human", "diagnose", &fixture("root-two-derived.ttl")],
    );
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("1 root, 2 derived"), "{text}");
    assert!(
        text.contains("DERIVED <http://example.org/rtd#D>"),
        "{text}"
    );
}

#[test]
fn report_writes_one_self_contained_file() {
    let d = tempfile::tempdir().unwrap();
    let out = d.path().join("r.html");
    let (code, text) = run(
        d.path(),
        &[
            "report",
            &fixture("script-label.ttl"),
            "-o",
            out.to_str().unwrap(),
        ],
    );
    assert_eq!(code, 0, "{text}");
    let html = std::fs::read_to_string(&out).unwrap();
    let lower = html.to_lowercase();
    assert!(!lower.contains("<script"));
    assert!(!lower.contains("<link"));
    assert!(!lower.contains("src="));
    assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
}

#[test]
fn justify_explains_a_class_under_owl_dl_and_refuses_a_bad_flag() {
    let d = tempfile::tempdir().unwrap();
    let (code, out) = run(
        d.path(),
        &[
            "justify",
            &fixture("dl-only.ttl"),
            "--profile",
            "owl-dl",
            "--class",
            "http://example.org/dl#Bicycle",
        ],
    );
    assert_eq!(code, 0, "{out}");
    let v: serde_json::Value = serde_json::from_str(out.trim()).unwrap();
    assert_eq!(v["status"], "entailed");
    assert_eq!(v["justification_count"], 1);
    let (code, out) = run(
        d.path(),
        &["justify", &fixture("dl-only.ttl"), "--profile", "owl-dl"],
    );
    assert_eq!(code, 1, "no target is an error: {out}");
    assert!(out.contains("error"), "{out}");
}

#[test]
fn the_batch_runner_answers_the_three_commands_as_the_cli_does() {
    use std::io::Write as _;
    let d = tempfile::tempdir().unwrap();
    let html = d.path().join("b.html");
    let lines = format!(
        "diagnose {f}\nreport {f} --out {h}\njustify {f} --profile owl-dl --class http://example.org/rtd#D\ndiagnose {f} --bogus\n",
        f = fixture("root-two-derived.ttl"),
        h = html.display()
    );
    let mut child = Command::new(env!("CARGO_BIN_EXE_open-ontologies"))
        .arg("--no-connect")
        .arg("--data-dir")
        .arg(d.path().join("data"))
        .args(["batch", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(lines.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    let results: Vec<serde_json::Value> = text
        .lines()
        .filter(|l| l.starts_with('{'))
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(results.len(), 4, "{text}");
    assert_eq!(results[0]["result"]["root_count"], 1, "{text}");
    assert_eq!(results[1]["result"]["path"], html.display().to_string());
    assert!(html.exists());
    assert_eq!(results[2]["result"]["justification_count"], 1);
    let err = results[3]["result"]["error"].as_str().unwrap_or("");
    assert!(
        err.contains("--bogus"),
        "an unknown flag is refused, not dropped: {text}"
    );
}

#[tokio::test]
async fn the_mcp_tools_diagnose_and_report_the_loaded_store_and_leave_it_alone() {
    use open_ontologies::graph::GraphStore;
    use open_ontologies::inputs::{OntoDlDiagnoseInput, OntoDlReportInput, OntoJustifyInput};
    use open_ontologies::server::OpenOntologiesServer;
    use open_ontologies::state::StateDb;
    use rmcp::handler::server::wrapper::Parameters;
    let d = tempfile::tempdir().unwrap();
    let graph = std::sync::Arc::new(GraphStore::new());
    graph.load_file(&fixture("root-two-derived.ttl")).unwrap();
    let n = graph.triple_count();
    let server = OpenOntologiesServer::new_with_graph(
        StateDb::open(&d.path().join("s.db")).unwrap(),
        graph.clone(),
    );
    let v: serde_json::Value = serde_json::from_str(
        &server
            .onto_dl_diagnose(Parameters(OntoDlDiagnoseInput::default()))
            .await,
    )
    .unwrap();
    assert_eq!(v["root_count"], 1, "{v:#}");
    assert_eq!(v["derived_count"], 2);

    let path = d.path().join("m.html");
    let r: serde_json::Value = serde_json::from_str(
        &server
            .onto_dl_report(Parameters(OntoDlReportInput {
                path: path.display().to_string(),
                ..Default::default()
            }))
            .await,
    )
    .unwrap();
    assert_eq!(r["path"], path.display().to_string(), "{r:#}");
    assert!(
        std::fs::read_to_string(&path)
            .unwrap()
            .starts_with("<!DOCTYPE html>")
    );

    let j: serde_json::Value = serde_json::from_str(
        &server
            .onto_justify(Parameters(OntoJustifyInput {
                triple: Some(
                    "<http://example.org/rtd#A> <http://www.w3.org/2000/01/rdf-schema#subClassOf> \
                     <http://www.w3.org/2002/07/owl#Nothing>"
                        .into(),
                ),
                inconsistency: None,
                candidate: None,
                profile: Some("owl-dl".into()),
                max_justifications: None,
                max_oracle_calls: None,
                max_seconds: Some(30),
                laconic: Some(true),
                certificate_dir: None,
            }))
            .await,
    )
    .unwrap();
    assert_eq!(j["status"], "entailed", "{j:#}");
    assert_eq!(j["laconic"], true);
    assert_eq!(graph.triple_count(), n, "the store is not changed");
}
