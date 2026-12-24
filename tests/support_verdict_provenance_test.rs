// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! A support verdict records who judged it and which copy of the source they
//! read (#568).
//!
//! `onto_support_verdict` kept the claim, the verdict and a note. Nothing said
//! whether a person or a model decided, or which copy of the source was in
//! front of them, so a verdict could not be traced and a later reader could not
//! tell whether the source had changed since it was judged. The engine reads no
//! source document, so the hash is the caller's: it is checked for shape and
//! recorded as given.
//!
//! These tests go through the MCP tools and read the state database directly,
//! so a field the tool accepts and then drops fails here.

use open_ontologies::config::{CacheConfig, EmbeddingsConfig};
use open_ontologies::graph::GraphStore;
use open_ontologies::server::OpenOntologiesServer;
use open_ontologies::state::StateDb;
use open_ontologies::toolfilter::ToolFilter;
use rmcp::ServiceExt;
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

const HASH: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";

/// Call each tool in turn on one server over `db`, and return the parsed text
/// of each result.
async fn calls(db: &StateDb, tools: &[(&str, Value)]) -> Vec<Value> {
    let tmp = tempfile::tempdir().unwrap();
    let server = OpenOntologiesServer::new_with_registry_options(
        db.clone(),
        Arc::new(GraphStore::new()),
        None,
        EmbeddingsConfig {
            model_path: Some(
                tmp.path()
                    .join("absent.onnx")
                    .to_string_lossy()
                    .into_owned(),
            ),
            tokenizer_path: Some(
                tmp.path()
                    .join("absent.json")
                    .to_string_lossy()
                    .into_owned(),
            ),
            ..Default::default()
        },
        CacheConfig {
            dir: tmp.path().join("cache").to_string_lossy().into_owned(),
            ..Default::default()
        },
        ToolFilter::default(),
    );
    let (mut client, pipe) = tokio::io::duplex(64 * 1024);
    let mut messages = vec![
        json!({"jsonrpc":"2.0", "id":1, "method":"initialize", "params":{
            "protocolVersion":"2025-06-18", "capabilities":{},
            "clientInfo":{"name":"support-verdict-test", "version":"1"}
        }}),
        json!({"jsonrpc":"2.0", "method":"notifications/initialized"}),
    ];
    for (i, (name, arguments)) in tools.iter().enumerate() {
        messages.push(
            json!({"jsonrpc":"2.0", "id": i + 2, "method":"tools/call", "params":{
                "name": name, "arguments": arguments
            }}),
        );
    }
    for message in messages {
        client
            .write_all(message.to_string().as_bytes())
            .await
            .unwrap();
        client.write_all(b"\n").await.unwrap();
    }
    client.flush().await.unwrap();
    let service = server.serve(pipe).await.unwrap();
    let mut reader = BufReader::new(client).lines();
    let mut results: Vec<Option<Value>> = vec![None; tools.len()];
    while results.iter().any(Option::is_none) {
        let line = tokio::time::timeout(std::time::Duration::from_secs(10), reader.next_line())
            .await
            .expect("MCP response timeout")
            .unwrap()
            .expect("MCP output closed");
        let response: Value = serde_json::from_str(&line).unwrap();
        let Some(id) = response["id"].as_u64() else {
            continue;
        };
        if id < 2 {
            continue;
        }
        assert!(response.get("error").is_none(), "{response}");
        let text = response["result"]["content"][0]["text"].as_str().unwrap();
        results[id as usize - 2] = Some(serde_json::from_str(text).unwrap());
    }
    drop(service);
    results.into_iter().map(Option::unwrap).collect()
}

fn fresh() -> (StateDb, tempfile::TempDir) {
    let dir = tempfile::TempDir::new().unwrap();
    let db = StateDb::open(&dir.path().join("state.db")).unwrap();
    (db, dir)
}

/// (verdict, note, judge, source_sha256) as stored for `claim`.
fn stored(db: &StateDb, claim: &str) -> (String, Option<String>, Option<String>, Option<String>) {
    db.conn()
        .query_row(
            "SELECT verdict, note, judge, source_sha256 FROM support_verdicts WHERE claim_id = ?1",
            [claim],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap()
}

fn verdicts_stored(db: &StateDb) -> i64 {
    db.conn()
        .query_row("SELECT COUNT(*) FROM support_verdicts", [], |r| r.get(0))
        .unwrap()
}

#[tokio::test]
async fn a_verdict_records_who_judged_and_the_hash_of_the_copy_they_read() {
    let (db, _dir) = fresh();
    let out = calls(
        &db,
        &[(
            "onto_support_verdict",
            json!({"claim_id": "c1", "verdict": "supported", "note": "section 2",
                   "judge": "Marco Del Pin", "source_sha256": HASH}),
        )],
    )
    .await;
    assert_eq!(out[0]["ok"], true, "{}", out[0]);
    assert_eq!(out[0]["judge"], "Marco Del Pin", "{}", out[0]);
    assert_eq!(out[0]["source_sha256"], HASH, "{}", out[0]);
    assert_eq!(
        stored(&db, "c1"),
        (
            "supported".to_string(),
            Some("section 2".to_string()),
            Some("Marco Del Pin".to_string()),
            Some(HASH.to_string())
        )
    );
}

/// A hash in capitals is the same hash, and is stored in the one spelling the
/// report and a later comparison expect.
#[tokio::test]
async fn a_hash_in_capitals_is_stored_in_lower_case() {
    let (db, _dir) = fresh();
    let out = calls(
        &db,
        &[(
            "onto_support_verdict",
            json!({"claim_id": "c1", "verdict": "refuted", "judge": "model:qwen3",
                   "source_sha256": format!("  {}  ", HASH.to_uppercase())}),
        )],
    )
    .await;
    assert_eq!(out[0]["ok"], true, "{}", out[0]);
    assert_eq!(stored(&db, "c1").3, Some(HASH.to_string()));
}

/// Something that is not a SHA-256 is refused, and nothing is written: a
/// verdict that cites a copy no one can identify is worse than one that cites
/// none, because it looks traced.
#[tokio::test]
async fn a_source_hash_that_is_not_a_sha256_is_refused_and_nothing_is_written() {
    let (db, _dir) = fresh();
    let too_short = &HASH[..63];
    let not_hex = format!("{}g", &HASH[..63]);
    let out = calls(
        &db,
        &[
            ("onto_support_verdict", json!({"claim_id": "c1", "verdict": "supported", "source_sha256": too_short})),
            ("onto_support_verdict", json!({"claim_id": "c2", "verdict": "supported", "source_sha256": not_hex})),
            ("onto_support_verdict", json!({"claim_id": "c3", "verdict": "supported", "source_sha256": format!("sha256:{HASH}")})),
            ("onto_support_verdict", json!({"claim_id": "c4", "verdict": "supported", "source_sha256": ""})),
        ],
    )
    .await;
    for r in &out {
        assert!(r.get("error").is_some(), "{r}");
        assert!(
            r["error"].as_str().unwrap().contains("source_sha256"),
            "{r}"
        );
    }
    assert_eq!(verdicts_stored(&db), 0);
}

/// A judge given as blank names no one, and is refused the same way.
#[tokio::test]
async fn a_blank_judge_is_refused_and_nothing_is_written() {
    let (db, _dir) = fresh();
    let out = calls(
        &db,
        &[(
            "onto_support_verdict",
            json!({"claim_id": "c1", "verdict": "supported", "judge": "   "}),
        )],
    )
    .await;
    assert!(
        out[0]["error"]
            .as_str()
            .is_some_and(|e| e.contains("judge")),
        "{}",
        out[0]
    );
    assert_eq!(verdicts_stored(&db), 0);
}

/// The fields stay optional, and a verdict without them is recorded as before
/// with neither filled in.
#[tokio::test]
async fn a_verdict_without_them_is_recorded_with_neither() {
    let (db, _dir) = fresh();
    let out = calls(
        &db,
        &[(
            "onto_support_verdict",
            json!({"claim_id": "c1", "verdict": "unrelated"}),
        )],
    )
    .await;
    assert_eq!(out[0]["ok"], true, "{}", out[0]);
    assert_eq!(
        stored(&db, "c1"),
        ("unrelated".to_string(), None, None, None)
    );
}

/// Judging a claim again replaces the verdict whole: the new verdict does not
/// inherit the judge or the copy of the one it replaces.
#[tokio::test]
async fn judging_again_replaces_the_judge_and_the_copy_too() {
    let (db, _dir) = fresh();
    calls(
        &db,
        &[
            (
                "onto_support_verdict",
                json!({"claim_id": "c1", "verdict": "supported",
                                            "judge": "a person", "source_sha256": HASH}),
            ),
            (
                "onto_support_verdict",
                json!({"claim_id": "c1", "verdict": "refuted"}),
            ),
        ],
    )
    .await;
    assert_eq!(stored(&db, "c1"), ("refuted".to_string(), None, None, None));
}

/// The report says how many verdicts cannot be traced, so a support rate is
/// never read without knowing how much of it rests on an unnamed judge or an
/// unidentified copy.
#[tokio::test]
async fn the_report_counts_the_verdicts_with_no_judge_and_with_no_source_hash() {
    let (db, _dir) = fresh();
    let out = calls(
        &db,
        &[
            (
                "onto_support_verdict",
                json!({"claim_id": "c1", "verdict": "supported",
                                            "judge": "a person", "source_sha256": HASH}),
            ),
            (
                "onto_support_verdict",
                json!({"claim_id": "c2", "verdict": "supported", "judge": "a person"}),
            ),
            (
                "onto_support_verdict",
                json!({"claim_id": "c3", "verdict": "refuted"}),
            ),
            ("onto_support_report", json!({})),
        ],
    )
    .await;
    let report = &out[3];
    assert_eq!(report["judged"], 3, "{report}");
    assert_eq!(report["verdicts_without_judge"], 1, "{report}");
    assert_eq!(report["verdicts_without_source_sha256"], 2, "{report}");
}

/// With no verdicts at all both counts are zero, not missing.
#[tokio::test]
async fn the_report_counts_zero_when_nothing_is_judged() {
    let (db, _dir) = fresh();
    let out = calls(&db, &[("onto_support_report", json!({}))]).await;
    assert_eq!(out[0]["verdicts_without_judge"], 0, "{}", out[0]);
    assert_eq!(out[0]["verdicts_without_source_sha256"], 0, "{}", out[0]);
}
