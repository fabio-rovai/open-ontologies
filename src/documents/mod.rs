// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Documents in, a knowledge graph out, in which every fact carries the
//! sentence it came from.
//!
//! [`readers`] turns a file into text, [`chunk`] cuts the text into chunks
//! with their offsets and pages, and [`resolve`] turns a chunk id back into
//! its chunk, refusing one whose file has changed since it was handed out.
//! [`extract`] is what the extractor is asked and how its reply is read,
//! [`gates`] decides which facts are kept, and [`store`] writes them with
//! their sources, reads a changed document again, and finds the
//! contradictions. [`session`] and [`report`] are the steps and the output
//! the command line and the MCP tools share.

pub mod chunk;
pub mod extract;
pub mod gates;
pub mod names;
pub mod normalise;
pub mod readers;
pub mod report;
pub mod resolve;
pub mod session;
pub mod store;
pub mod vocab;

use std::sync::Arc;

use serde_json::{Value, json};

use crate::graph::GraphStore;

/// The base IRI entities are minted under unless another is given: the one
/// `ingest` uses.
pub const DEFAULT_BASE: &str = "http://example.org/data/";

/// What the store holds: every document read, the facts kept and dropped,
/// the chunks the extractor failed on, the chunks handed out with no facts
/// added yet, and the contradictions, with a summary first.
pub fn store_report(graph: &Arc<GraphStore>) -> anyhow::Result<Value> {
    let docs = store::documents(graph)?;
    let rejected = store::rejected(graph)?;
    let conflicts = store::conflicts(graph)?;
    let mut pending = Vec::new();
    let mut failed = Vec::new();
    for d in &docs {
        for i in d.pending() {
            let id = chunk::chunk_id(&d.sha256, i);
            match d.failed.get(&i) {
                Some(reason) => {
                    failed.push(json!({"document": d.path, "chunk_id": id, "reason": reason}))
                }
                None => pending.push(json!({"document": d.path, "chunk_id": id})),
            }
        }
    }
    let tally = report::Tally {
        documents: docs.len(),
        chunks: docs.iter().map(|d| d.chunks).sum(),
        kept: store::kept(graph)?,
        rejected: rejected.clone(),
        failed_chunks: failed.len(),
        pending_chunks: pending.len(),
        conflicts: conflicts.clone(),
        ..Default::default()
    };
    let documents: Vec<Value> = docs
        .iter()
        .map(|d| json!({"path": d.path, "sha256": d.sha256, "format": d.format, "chunks": d.chunks, "read_at": d.read_at, "status": if d.pending().is_empty() { "read" } else { "chunks pending" }}))
        .collect();
    Ok(json!({
        "summary": report::summary(&tally),
        "documents": documents,
        "kept": tally.kept,
        "dropped": rejected.len(),
        "conflicts": conflicts,
        "rejected": rejected,
        "failed_chunks": failed,
        "pending_chunks": pending,
    }))
}
