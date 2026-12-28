// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The MCP `onto_lint` and `onto_diff` handlers must read a file the way
//! `onto_load` and CLI `lint` do.
//!
//! They used to pass the raw file to the Turtle parser, so an RDF/XML `.owl`
//! file failed with "Invalid IRI code point" and Turtle with relative IRIs
//! failed with "No scheme found in an absolute IRI", while CLI `lint` and
//! `onto_validate` accepted the same files. CLI `drift` and the `batch` forms
//! of `diff` and `drift` did the same, and are tested here too.

use open_ontologies::graph::GraphStore;
use open_ontologies::inputs::{OntoDiffInput, OntoLintInput};
use open_ontologies::server::OpenOntologiesServer;
use open_ontologies::state::StateDb;
use rmcp::ServiceExt;
use rmcp::handler::server::wrapper::Parameters;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

const TURTLE: &str = r#"
    @prefix owl: <http://www.w3.org/2002/07/owl#> .
    @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
    @prefix ex: <http://ex.org/> .
    ex:Animal a owl:Class ; rdfs:label "Animal" .
    ex:Dog a owl:Class ; rdfs:subClassOf ex:Animal .
"#;

/// The same two classes as `TURTLE`, serialised as RDF/XML.
const RDF_XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
         xmlns:rdfs="http://www.w3.org/2000/01/rdf-schema#">
  <rdf:Description rdf:about="http://ex.org/Animal">
    <rdf:type rdf:resource="http://www.w3.org/2002/07/owl#Class"/>
    <rdfs:label>Animal</rdfs:label>
  </rdf:Description>
  <rdf:Description rdf:about="http://ex.org/Dog">
    <rdf:type rdf:resource="http://www.w3.org/2002/07/owl#Class"/>
    <rdfs:subClassOf rdf:resource="http://ex.org/Animal"/>
  </rdf:Description>
</rdf:RDF>
"#;

fn server() -> (tempfile::TempDir, OpenOntologiesServer) {
    let tmp = tempfile::tempdir().unwrap();
    let db = StateDb::open(&tmp.path().join("state.db")).unwrap();
    let server = OpenOntologiesServer::new_with_graph(db, Arc::new(GraphStore::new()));
    (tmp, server)
}

fn write(dir: &tempfile::TempDir, name: &str, content: &str) -> String {
    let path = dir.path().join(name);
    std::fs::write(&path, content).unwrap();
    path.to_str().unwrap().to_string()
}

async fn lint(server: &OpenOntologiesServer, path: &str) -> serde_json::Value {
    let out = server
        .onto_lint(Parameters(OntoLintInput {
            input: path.to_string(),
            inline: None,
        }))
        .await;
    serde_json::from_str(&out).unwrap()
}

#[tokio::test]
async fn onto_lint_reads_rdf_xml_like_turtle() {
    let (tmp, server) = server();
    let ttl = write(&tmp, "a.ttl", TURTLE);
    let owl = write(&tmp, "a.owl", RDF_XML);

    let from_ttl = lint(&server, &ttl).await;
    let from_owl = lint(&server, &owl).await;
    assert!(
        from_owl.get("error").is_none(),
        "onto_lint failed on RDF/XML: {from_owl}"
    );
    assert_eq!(
        from_owl["issue_count"], from_ttl["issue_count"],
        "{from_owl}"
    );
}

#[tokio::test]
async fn onto_lint_resolves_relative_iris_against_the_file() {
    let (tmp, server) = server();
    let rel = write(
        &tmp,
        "rel.ttl",
        "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n<#Dog> a owl:Class .\n",
    );

    let out = lint(&server, &rel).await;
    assert!(
        out.get("error").is_none(),
        "onto_lint failed on relative IRIs: {out}"
    );
    assert!(out["issue_count"].as_u64().unwrap() > 0, "{out}");
}

#[tokio::test]
async fn onto_diff_reads_rdf_xml_like_turtle() {
    let (tmp, server) = server();
    let ttl = write(&tmp, "a.ttl", TURTLE);
    let owl = write(&tmp, "a.owl", RDF_XML);

    let out: serde_json::Value = serde_json::from_str(
        &server
            .onto_diff(Parameters(OntoDiffInput {
                old_path: owl,
                new_path: ttl,
            }))
            .await,
    )
    .unwrap();
    assert!(
        out.get("error").is_none(),
        "onto_diff failed on RDF/XML: {out}"
    );
    assert_eq!(out["added"], 0, "{out}");
    assert_eq!(out["removed"], 0, "{out}");
}

/// Two versions of a relative-IRI ontology: v2 adds one class.
const REL_V1: &str = "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n<#Dog> a owl:Class .\n<#Cat> a owl:Class .\n";
const REL_V2: &str = "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n<#Dog> a owl:Class .\n<#Cat> a owl:Class .\n<#Cow> a owl:Class .\n";

/// Each file used to get its own `@base`, so `<#Dog>` was two IRIs and every
/// triple came back as both added and removed (3 and 2 here).
#[tokio::test]
async fn onto_diff_resolves_both_sides_against_one_base() {
    let (tmp, server) = server();
    let v1 = write(&tmp, "v1.ttl", REL_V1);
    let v2 = write(&tmp, "v2.ttl", REL_V2);

    let out: serde_json::Value = serde_json::from_str(
        &server
            .onto_diff(Parameters(OntoDiffInput {
                old_path: v1,
                new_path: v2,
            }))
            .await,
    )
    .unwrap();
    assert!(out.get("error").is_none(), "{out}");
    assert_eq!(out["added"], 1, "{out}");
    assert_eq!(out["removed"], 0, "{out}");
}

fn cli_diff(old: &str, new: &str) -> (Option<i32>, serde_json::Value) {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_open-ontologies"))
        .args(["diff", old, new])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    let json = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("not JSON ({e}): {stdout}"));
    (out.status.code(), json)
}

#[test]
fn cli_diff_resolves_both_sides_against_one_base() {
    let tmp = tempfile::tempdir().unwrap();
    let v1 = write(&tmp, "v1.ttl", REL_V1);
    let v2 = write(&tmp, "v2.ttl", REL_V2);

    let (_, out) = cli_diff(&v1, &v2);
    assert!(out.get("error").is_none(), "{out}");
    assert_eq!(out["added"], 1, "{out}");
    assert_eq!(out["removed"], 0, "{out}");
}

#[test]
fn cli_diff_names_the_file_it_cannot_read() {
    let tmp = tempfile::tempdir().unwrap();
    let v1 = write(&tmp, "v1.ttl", REL_V1);
    let missing = tmp.path().join("missing.ttl");
    let missing = missing.to_str().unwrap();

    let (code, out) = cli_diff(&v1, missing);
    assert_eq!(code, Some(1), "{out}");
    let err = out["error"].as_str().unwrap_or_default();
    assert!(err.starts_with(&format!("Cannot read {missing}: ")), "{out}");
}

/// Runs `args` in a data directory of its own and parses the one JSON line.
fn cli(tmp: &tempfile::TempDir, args: &[&str]) -> serde_json::Value {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_open-ontologies"))
        .arg("--data-dir")
        .arg(tmp.path().join("data"))
        .args(args)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    serde_json::from_str(stdout.trim()).unwrap_or_else(|e| panic!("not JSON ({e}): {stdout}"))
}

/// The same command as a `batch` line.
fn batch(tmp: &tempfile::TempDir, command: &str, old: &str, new: &str) -> serde_json::Value {
    let commands = serde_json::json!([{"command": command, "args": [old, new]}]);
    let file = write(tmp, "commands.json", &commands.to_string());
    cli(tmp, &["batch", &file])["result"].clone()
}

/// `batch` has its own `diff`, and it still gave the raw file to the Turtle
/// parser after the CLI and MCP ones stopped.
#[test]
fn batch_diff_reads_what_cli_diff_reads() {
    let tmp = tempfile::tempdir().unwrap();
    let ttl = write(&tmp, "a.ttl", TURTLE);
    let owl = write(&tmp, "a.owl", RDF_XML);
    let out = batch(&tmp, "diff", &owl, &ttl);
    assert!(out.get("error").is_none(), "{out}");
    assert_eq!(
        (&out["added"], &out["removed"]),
        (&0.into(), &0.into()),
        "{out}"
    );

    let v1 = write(&tmp, "v1.ttl", REL_V1);
    let v2 = write(&tmp, "v2.ttl", REL_V2);
    let out = batch(&tmp, "diff", &v1, &v2);
    assert!(out.get("error").is_none(), "{out}");
    assert_eq!(
        (&out["added"], &out["removed"]),
        (&1.into(), &0.into()),
        "{out}"
    );
}

#[test]
fn drift_reads_rdf_xml_and_relative_iris() {
    let tmp = tempfile::tempdir().unwrap();
    let ttl = write(&tmp, "a.ttl", TURTLE);
    let owl = write(&tmp, "a.owl", RDF_XML);
    let v1 = write(&tmp, "v1.ttl", REL_V1);
    let v2 = write(&tmp, "v2.ttl", REL_V2);

    for same in [
        cli(&tmp, &["drift", &owl, &ttl]),
        batch(&tmp, "drift", &owl, &ttl),
    ] {
        assert!(same.get("error").is_none(), "{same}");
        assert_eq!(same["v1_count"], 2, "{same}");
        assert_eq!(same["drift_velocity"], 0.0, "{same}");
    }
    for grown in [
        cli(&tmp, &["drift", &v1, &v2]),
        batch(&tmp, "drift", &v1, &v2),
    ] {
        assert!(grown.get("error").is_none(), "{grown}");
        assert_eq!(grown["removed"], serde_json::json!([]), "{grown}");
        let added = grown["added"].as_array().unwrap();
        assert_eq!(added.len(), 1, "{grown}");
        assert!(
            added[0].as_str().unwrap().ends_with("v1.ttl#Cow"),
            "{grown}"
        );
    }
}

/// Calls one MCP tool the way a client does, on a server that has `loaded` in
/// its store: the methods of these tools are private.
async fn tool(loaded: &str, name: &str, arguments: serde_json::Value) -> serde_json::Value {
    let tmp = tempfile::tempdir().unwrap();
    let db = StateDb::open(&tmp.path().join("state.db")).unwrap();
    let graph = Arc::new(GraphStore::new());
    graph.load_turtle(loaded, None).unwrap();
    let server = OpenOntologiesServer::new_with_graph(db, graph);

    let (mut client, pipe) = tokio::io::duplex(256 * 1024);
    for message in [
        serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "formats", "version": "0"}}}),
        serde_json::json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        serde_json::json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": {"name": name, "arguments": arguments}}),
    ] {
        client
            .write_all(format!("{message}\n").as_bytes())
            .await
            .unwrap();
    }
    let service = server.serve(pipe).await.unwrap();
    let mut lines = BufReader::new(client).lines();
    loop {
        let line = lines.next_line().await.unwrap().unwrap();
        let reply: serde_json::Value = serde_json::from_str(&line).unwrap();
        if reply["id"] == 2 {
            drop(service);
            let text = reply["result"]["content"][0]["text"].as_str().unwrap();
            return serde_json::from_str(text).unwrap();
        }
    }
}

/// Runs `lines` as one `batch` and returns each command's result.
fn batch_lines(tmp: &tempfile::TempDir, lines: &[(&str, &[&str])]) -> Vec<serde_json::Value> {
    let commands: Vec<_> = lines
        .iter()
        .map(|(command, args)| serde_json::json!({"command": command, "args": args}))
        .collect();
    let file = write(tmp, "lines.json", &serde_json::json!(commands).to_string());
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_open-ontologies"))
        .arg("--data-dir")
        .arg(tmp.path().join("data"))
        .args(["batch", &file])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap()["result"].clone())
        .collect()
}

/// `plan` proposes a file, and `load` reads the same file in any format.
#[test]
fn plan_reads_what_load_reads() {
    let tmp = tempfile::tempdir().unwrap();
    let ttl = write(&tmp, "a.ttl", TURTLE);
    let owl = write(&tmp, "a.owl", RDF_XML);
    let rel = write(&tmp, "v1.ttl", REL_V1);

    let quick = ["--no-conservativity", "--no-logic-check"];
    let out = cli(&tmp, &["plan", &owl, quick[0], quick[1]]);
    assert!(out.get("error").is_none(), "{out}");
    assert_eq!(out["added_classes"].as_array().unwrap().len(), 2, "{out}");
    let out = cli(&tmp, &["plan", &rel, quick[0], quick[1]]);
    assert!(out.get("error").is_none(), "{out}");
    assert_eq!(out["added_classes"].as_array().unwrap().len(), 2, "{out}");

    // Planning what is loaded changes nothing, whatever format each came in,
    // and a relative IRI is the IRI `load` made of it.
    for (loaded, planned) in [(&ttl, &owl), (&owl, &ttl), (&rel, &rel)] {
        let out = batch_lines(
            &tmp,
            &[("load", &[loaded]), ("plan", &[planned, quick[0], quick[1]])],
        );
        let plan = &out[1];
        assert!(plan.get("error").is_none(), "{plan}");
        for kind in ["added_classes", "removed_classes"] {
            assert_eq!(plan[kind], serde_json::json!([]), "{kind}: {plan}");
        }
    }
}

/// `align` told RDF/XML from Turtle already, but had no base for relative IRIs.
#[tokio::test]
async fn align_resolves_relative_iris_against_the_file() {
    let tmp = tempfile::tempdir().unwrap();
    let relative = "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n<#Animal> a owl:Class ; rdfs:label \"Animal\" .\n";
    let rel = write(&tmp, "rel.ttl", relative);
    let other = write(&tmp, "b.owl", RDF_XML);

    let args = |source: &str, target: &str| {
        serde_json::json!({"source": source, "target": target, "dry_run": true})
    };
    for out in [
        cli(&tmp, &["align", &rel, &other, "--dry-run"]),
        cli(&tmp, &["align", &other, &rel, "--dry-run"]),
        tool(TURTLE, "onto_align", args(&rel, &other)).await,
        tool(TURTLE, "onto_align", args(&other, &rel)).await,
    ] {
        assert!(out.get("error").is_none(), "{out}");
        assert!(!out["candidates"].as_array().unwrap().is_empty(), "{out}");
        assert!(out["candidates"].to_string().contains("rel.ttl#Animal"), "{out}");
    }
}

/// `batch` read the data file this way already.
#[tokio::test]
async fn vocab_check_reads_rdf_xml_like_turtle() {
    let tmp = tempfile::tempdir().unwrap();
    let data = write(
        &tmp,
        "data.owl",
        &RDF_XML.replace("http://www.w3.org/2002/07/owl#Class", "http://ex.org/Dogg"),
    );
    let out = cli(&tmp, &["vocab-check", &data]);
    assert!(out.get("error").is_none(), "{out}");

    let out = tool(TURTLE, "onto_vocab_check", serde_json::json!({"data": data})).await;
    assert!(out.get("error").is_none(), "{out}");
    assert_eq!(out["conforms"], false, "{out}");
}
