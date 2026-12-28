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
//! contradictions. [`settle`] brings two wordings of one term together: by
//! rule for a legal form, and for anything else by asking the model and
//! gating its answer. [`session`] and [`report`] are the steps and the output
//! the command line and the MCP tools share; [`tools`] are the MCP tools, and
//! [`run`] and [`client`] the command line's reading through an
//! OpenAI-compatible endpoint.

pub mod chunk;
pub mod client;
pub mod extract;
pub mod gates;
pub mod names;
pub mod normalise;
pub mod readers;
pub mod report;
pub mod resolve;
pub mod run;
pub mod session;
pub mod settle;
pub mod store;
pub mod tools;
pub mod vocab;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde_json::{Value, json};

use crate::graph::GraphStore;

/// The base IRI entities are minted under unless another is given: the one
/// `ingest` uses.
pub const DEFAULT_BASE: &str = "http://example.org/data/";

/// What a report covers. The default is the whole store.
#[derive(Default)]
pub struct Scope {
    /// Only the documents at these paths, when given. Contradictions are
    /// always found across the whole store, since one document contradicting
    /// another read earlier is what they are for.
    pub only: Option<BTreeSet<String>>,
    /// What this run did to each document, by path, in place of the status
    /// read off the store.
    pub statuses: BTreeMap<String, &'static str>,
    /// Documents this run found already read and unchanged.
    pub already_read: usize,
    /// Files this run did not read, each with the reason.
    pub skipped: Vec<Value>,
    /// What this run's settling pass did, when it ran.
    pub settling: Option<settle::Settling>,
}

/// What the store holds: every document read, the facts kept and dropped,
/// how many facts read from them a later change took out of the store,
/// the chunks the extractor failed on, the chunks handed out with no facts
/// added yet, and the contradictions, with a summary first.
pub fn store_report(graph: &Arc<GraphStore>) -> anyhow::Result<Value> {
    report_on(graph, &Scope::default())
}

/// [`store_report`] narrowed to `scope`.
pub fn report_on(graph: &Arc<GraphStore>, scope: &Scope) -> anyhow::Result<Value> {
    let wanted = |path: &str| scope.only.as_ref().is_none_or(|o| o.contains(path));
    let docs: Vec<_> = store::documents(graph)?
        .into_iter()
        .filter(|d| wanted(&d.path))
        .collect();
    let rejected: Vec<_> = store::rejected(graph)?
        .into_iter()
        .filter(|r| wanted(&r.document))
        .collect();
    let kept_by = store::kept_by_document(graph)?;
    let removed_by = store::removed_by_document(graph)?;
    let conflicts = store::conflicts(graph)?;
    let settled: Vec<_> = store::settled(graph)?
        .into_iter()
        .filter(|m| m.documents.iter().any(|d| wanted(d)))
        .collect();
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
        already_read: scope.already_read,
        kept: docs
            .iter()
            .map(|d| kept_by.get(&d.iri).copied().unwrap_or(0))
            .sum(),
        removed: docs
            .iter()
            .map(|d| removed_by.get(&d.iri).copied().unwrap_or(0))
            .sum(),
        rejected: rejected.clone(),
        failed_chunks: failed.len(),
        skipped: scope.skipped.len(),
        pending_chunks: pending.len(),
        conflicts: conflicts.clone(),
        settled: settled.iter().map(|m| m.merge.clone()).collect(),
        refused_groups: scope.settling.as_ref().map_or(0, |s| s.gated.refused.len()),
        not_settled: scope
            .settling
            .as_ref()
            .map(|s| s.not_settled())
            .unwrap_or_default(),
    };
    let documents: Vec<Value> = docs
        .iter()
        .map(|d| {
            let status = scope.statuses.get(&d.path).copied().unwrap_or(
                if d.pending().is_empty() {
                    "read"
                } else {
                    "chunks pending"
                },
            );
            json!({"path": d.path, "sha256": d.sha256, "format": d.format, "chunks": d.chunks, "facts": kept_by.get(&d.iri).copied().unwrap_or(0), "removed": removed_by.get(&d.iri).copied().unwrap_or(0), "read_at": d.read_at, "status": status})
        })
        .collect();
    let mut out = json!({
        "summary": report::summary(&tally),
        "documents": documents,
        "kept": tally.kept,
        "removed": tally.removed,
        "dropped": rejected.len(),
        "conflicts": conflicts,
        "settled": settled,
        "predicates": store::predicates_in_use(graph, scope.only.as_ref())?,
        "rejected": rejected,
        "failed_chunks": failed,
        "pending_chunks": pending,
        "skipped": scope.skipped,
    });
    if let Some(s) = &scope.settling {
        out["settling"] = s.to_json();
    }
    Ok(out)
}
