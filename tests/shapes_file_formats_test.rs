// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! A SHACL shapes file must be read the way `load` reads an ontology.
//!
//! The shapes went to the Turtle parser as they were, so shapes published as
//! RDF/XML failed with "Invalid IRI code point" and shapes named with a
//! relative IRI (`<#PersonShape>`) with "No scheme found in an absolute IRI".

use open_ontologies::graph::GraphStore;
use open_ontologies::server::OpenOntologiesServer;
use open_ontologies::state::StateDb;
use rmcp::ServiceExt;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

/// `ex:ann` has a name and `ex:bob` has none.
const DATA: &str = r#"
    @prefix owl: <http://www.w3.org/2002/07/owl#> .
    @prefix ex: <http://ex.org/> .
    ex:Person a owl:Class .
    ex:name a owl:DatatypeProperty .
    ex:ann a ex:Person ; ex:name "Ann" .
    ex:bob a ex:Person .
"#;

const RELATIVE: &str = r#"@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
<#PersonShape> a sh:NodeShape ;
    sh:targetClass ex:Person ;
    sh:property [ sh:path ex:name ; sh:minCount 1 ] .
"#;

/// The same shape as `RELATIVE`, serialised as RDF/XML.
const RDF_XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
         xmlns:sh="http://www.w3.org/ns/shacl#">
  <sh:NodeShape rdf:about="http://ex.org/PersonShape">
    <sh:targetClass rdf:resource="http://ex.org/Person"/>
    <sh:property rdf:parseType="Resource">
      <sh:path rdf:resource="http://ex.org/name"/>
      <sh:minCount rdf:datatype="http://www.w3.org/2001/XMLSchema#integer">1</sh:minCount>
    </sh:property>
  </sh:NodeShape>
</rdf:RDF>
"#;

fn write(dir: &tempfile::TempDir, name: &str, content: &str) -> String {
    let path = dir.path().join(name);
    std::fs::write(&path, content).unwrap();
    path.to_str().unwrap().to_string()
}

/// The two shapes files, each of which finds that `ex:bob` has no name.
fn shapes_files(tmp: &tempfile::TempDir) -> [String; 2] {
    [
        write(tmp, "shapes.ttl", RELATIVE),
        write(tmp, "shapes.rdf", RDF_XML),
    ]
}

fn finds_bob(report: &serde_json::Value) {
    assert!(report.get("error").is_none(), "{report}");
    assert_eq!(report["conforms"], false, "{report}");
    let violations = report["violations"].as_array().unwrap();
    assert_eq!(violations.len(), 1, "{report}");
    assert!(
        violations[0].to_string().contains("http://ex.org/bob"),
        "{report}"
    );
}

fn cli(tmp: &tempfile::TempDir, args: &[&str]) -> std::process::Output {
    std::process::Command::new(env!("CARGO_BIN_EXE_open-ontologies"))
        .arg("--data-dir")
        .arg(tmp.path().join("data"))
        .args(args)
        .output()
        .unwrap()
}

/// Calls one MCP tool the way a client does, on a server that holds `DATA`.
async fn tool(name: &str, arguments: serde_json::Value) -> serde_json::Value {
    let tmp = tempfile::tempdir().unwrap();
    let db = StateDb::open(&tmp.path().join("state.db")).unwrap();
    let graph = Arc::new(GraphStore::new());
    graph.load_turtle(DATA, None).unwrap();
    let server = OpenOntologiesServer::new_with_graph(db, graph);

    let (mut client, pipe) = tokio::io::duplex(256 * 1024);
    for message in [
        serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "shapes", "version": "0"}}}),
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

#[test]
fn batch_shacl_reads_what_load_reads() {
    let tmp = tempfile::tempdir().unwrap();
    let data = write(&tmp, "data.ttl", DATA);
    let [relative, rdf_xml] = shapes_files(&tmp);
    let commands = serde_json::json!([
        {"command": "load", "args": [data]},
        {"command": "shacl", "args": [relative]},
        {"command": "shacl", "args": [rdf_xml]},
    ]);
    let file = write(&tmp, "lines.json", &commands.to_string());

    let out = cli(&tmp, &["batch", &file]);
    let results: Vec<serde_json::Value> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap()["result"].clone())
        .collect();
    assert_eq!(results.len(), 3, "{results:?}");
    finds_bob(&results[1]);
    finds_bob(&results[2]);
}

/// The CLI store starts empty, so the shape has nothing to check: what is
/// tested is that the file is read, and that one that cannot be read is an
/// error with exit code 1.
#[test]
fn cli_shacl_reads_what_load_reads() {
    let tmp = tempfile::tempdir().unwrap();
    for shapes in shapes_files(&tmp) {
        let out = cli(&tmp, &["shacl", &shapes]);
        let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert!(report.get("error").is_none(), "{report}");
        assert_eq!(
            report["unmatched_shapes"].as_array().unwrap().len(),
            1,
            "{report}"
        );
    }
    let broken = write(&tmp, "broken.rdf", "<?xml version=\"1.0\"?>\n<rdf:RDF");
    for shapes in [
        broken,
        tmp.path().join("missing.ttl").to_str().unwrap().to_string(),
    ] {
        let out = cli(&tmp, &["shacl", &shapes]);
        let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert!(report["error"].is_string(), "{report}");
        assert_eq!(out.status.code(), Some(1), "{report}");
    }
}

#[tokio::test]
async fn mcp_shacl_tools_read_what_load_reads() {
    let tmp = tempfile::tempdir().unwrap();
    for shapes in shapes_files(&tmp) {
        finds_bob(&tool("onto_shacl", serde_json::json!({"shapes": shapes})).await);

        let check = tool("onto_shacl_check", serde_json::json!({"shapes": shapes})).await;
        assert_eq!(check["ok"], true, "{check}");
        assert_eq!(check["shape_count"], 1, "{check}");
    }
}

/// `extend` and `onto_extend` check the rows they load against a shapes file.
#[tokio::test]
async fn extend_reads_what_load_reads() {
    let tmp = tempfile::tempdir().unwrap();
    let rows = write(&tmp, "rows.csv", "id,name\n1,Ann\n");
    for shapes in shapes_files(&tmp) {
        let out = cli(&tmp, &["extend", &rows, "--shapes", &shapes]);
        let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert!(!report.to_string().contains("error"), "{report}");

        let out = tool(
            "onto_extend",
            serde_json::json!({"data_path": rows, "shapes": shapes, "stop_on_violations": false}),
        )
        .await;
        finds_bob(&out["shacl"]);
    }
}
