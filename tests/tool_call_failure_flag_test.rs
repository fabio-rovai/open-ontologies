// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! **A failed tool call says so in the field a client reads.**
//!
//! Every tool returns a `String`, and rmcp marks any `String` as a success.
//! These tests send real `tools/call` requests over a pipe and read `isError`
//! from the reply, because the flag is set on the way out and calling the tool
//! method directly would not see it.

use open_ontologies::config::{CacheConfig, EmbeddingsConfig};
use open_ontologies::graph::GraphStore;
use open_ontologies::output::is_failure;
use open_ontologies::server::OpenOntologiesServer;
use open_ontologies::state::StateDb;
use open_ontologies::toolfilter::ToolFilter;
use rmcp::ServiceExt;
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

/// Call one tool on a fresh server and return the `result` object.
async fn call(tool: &str, arguments: Value) -> Value {
    let tmp = tempfile::tempdir().unwrap();
    let db = StateDb::open(&tmp.path().join("state.db")).unwrap();
    let absent = |f: &str| Some(tmp.path().join(f).to_string_lossy().into_owned());
    let server = OpenOntologiesServer::new_with_registry_options(
        db,
        Arc::new(GraphStore::new()),
        None,
        EmbeddingsConfig {
            model_path: absent("absent.onnx"),
            tokenizer_path: absent("absent.json"),
            ..Default::default()
        },
        CacheConfig {
            dir: tmp.path().join("cache").to_string_lossy().into_owned(),
            ..Default::default()
        },
        ToolFilter::default(),
    );

    let (mut client, pipe) = tokio::io::duplex(256 * 1024);
    for message in [
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "failure-flag", "version": "0"}}}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call",
               "params": {"name": tool, "arguments": arguments}}),
    ] {
        client.write_all(format!("{message}\n").as_bytes()).await.unwrap();
    }
    client.flush().await.unwrap();

    let service = server.serve(pipe).await.expect("the handshake completes");
    let mut lines = BufReader::new(client).lines();
    let reply = loop {
        let line = tokio::time::timeout(std::time::Duration::from_secs(30), lines.next_line())
            .await
            .expect("a reply within 30 s")
            .unwrap()
            .expect("the pipe stays open");
        let v: Value = serde_json::from_str(&line).unwrap();
        if v["id"] == 2 {
            break v;
        }
    };
    drop(service);
    reply["result"].clone()
}

#[tokio::test]
async fn a_failed_call_is_flagged_and_keeps_its_text() {
    let result = call("onto_query", json!({"query": "this is not SPARQL"})).await;
    assert_eq!(result["isError"], true, "{result}");
    let text = result["content"][0]["text"].as_str().expect("the text survives");
    let body: Value = serde_json::from_str(text).expect("and is still JSON");
    assert!(body["error"].is_string(), "{body}");
}

#[tokio::test]
async fn a_call_that_works_is_not_flagged() {
    let result = call("onto_stats", json!({})).await;
    assert_ne!(result["isError"], true, "{result}");
}

#[test]
fn only_a_top_level_error_string_is_a_failure() {
    assert!(is_failure(r#"{"error":"no such file"}"#));
    assert!(is_failure(r#"{"error":"checksum mismatch","loaded":false}"#));

    // Findings, severity counts, nested errors and plain text are results.
    assert!(!is_failure(r#"{"ok":false,"errors":["line 3"]}"#));
    assert!(!is_failure(r#"{"error":0,"warning":2}"#));
    assert!(!is_failure(r#"{"error":null,"ok":true}"#));
    assert!(!is_failure(r#"{"items":[{"error":"one bad row"}]}"#));
    assert!(!is_failure(r#"error: "error" in prose"#));
}
