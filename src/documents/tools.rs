// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The three MCP tools. The agent calling the server is the extractor:
//! `onto_documents_read` hands it the chunks with the instructions, the
//! schema and the terms already in use, `onto_documents_add` runs the gates
//! on the facts it returns, and `onto_documents_report` says what the store
//! holds, the predicates in use among it. There is no settling request here:
//! the terms in use and the rule on predicates in the instructions do its
//! work, and a name that differs from one in use only by a legal form goes
//! under that one's IRI, as on the command line.

use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{Value, json};

use super::chunk::chunk_id;
use super::normalise::normalise;
use super::readers::list_documents;
use super::report::{dropped_sentence, plural};
use super::resolve::{ChunkCache, Extracted};
use super::session::{self, Status};
use super::settle::{Gated, Resolver, Terms};
use super::store;
use super::vocab::Vocabulary;
use super::{DEFAULT_BASE, extract, gates, names};
use crate::graph::GraphStore;

/// The most chunk text one `onto_documents_read` response carries. At least
/// one chunk is always sent, however long.
pub const BUDGET_CHARS: usize = 40_000;

fn err(msg: impl std::fmt::Display) -> Value {
    json!({"error": msg.to_string()})
}

struct Queued {
    path: String,
    extracted: Arc<Extracted>,
    index: usize,
}

impl Queued {
    fn id(&self) -> String {
        chunk_id(&self.extracted.doc.sha256, self.index)
    }
}

/// `onto_documents_read`: read the documents under `paths`, record them in
/// the store, and hand out the chunks still to extract, a budget's worth at a
/// time from `cursor`.
pub fn read(
    graph: &Arc<GraphStore>,
    cache: &ChunkCache,
    paths: &[String],
    cursor: Option<&str>,
) -> Value {
    if paths.is_empty() {
        return err("give at least one file or folder in paths");
    }
    let inputs: Vec<PathBuf> = paths
        .iter()
        .map(|p| PathBuf::from(crate::config::expand_tilde(p)))
        .collect();
    let listing = list_documents(&inputs);
    let mut skipped: Vec<Value> = listing
        .skipped
        .iter()
        .map(|s| json!({"path": s.path, "reason": s.reason}))
        .collect();
    let mut documents = Vec::new();
    let mut queue: Vec<Queued> = Vec::new();
    let mut already_read = 0usize;
    for file in &listing.files {
        match session::open(graph, cache, file) {
            Ok(opened) => {
                if opened.status == Status::AlreadyRead {
                    already_read += 1;
                }
                documents.push(json!({
                    "path": opened.record.path,
                    "sha256": opened.record.sha256,
                    "format": opened.record.format,
                    "chunks": opened.record.chunks,
                    "status": opened.status.words(),
                    "facts_removed": opened.removed_facts,
                }));
                for index in opened.pending() {
                    queue.push(Queued {
                        path: opened.record.path.clone(),
                        extracted: opened.extracted.clone(),
                        index,
                    });
                }
            }
            Err(e) => {
                skipped.push(json!({"path": file.display().to_string(), "reason": e.to_string()}))
            }
        }
    }
    let start = match cursor {
        None => 0,
        Some(c) => match queue.iter().position(|q| q.id() == c) {
            Some(i) => i,
            None => {
                return err(format!(
                    "the cursor {c} names no chunk still to extract in these documents; call onto_documents_read again without a cursor"
                ));
            }
        },
    };
    let mut chunks = Vec::new();
    let mut used = 0usize;
    let mut next = None;
    for q in &queue[start..] {
        let chunk = &q.extracted.chunks[q.index];
        let len = chunk.text.chars().count();
        if !chunks.is_empty() && used + len > BUDGET_CHARS {
            next = Some(q.id());
            break;
        }
        used += len;
        let mut c = json!({
            "chunk_id": q.id(),
            "document": q.path,
            "start": chunk.start,
            "end": chunk.end,
            "text": chunk.text,
        });
        if let Some(p) = chunk.page {
            c["page"] = json!(p);
        }
        chunks.push(c);
    }
    let remaining = queue.len() - start - chunks.len();
    let vocab = match Vocabulary::load(graph, &names::terms_namespace(DEFAULT_BASE)) {
        Ok(v) => v,
        Err(e) => return err(format!("the ontology in the store could not be read: {e}")),
    };
    let total_chunks: usize = documents
        .iter()
        .map(|d| d["chunks"].as_u64().unwrap_or(0) as usize)
        .sum();
    let mut summary = vec![format!(
        "Read {} in {}.",
        plural(documents.len(), "document", "documents"),
        plural(total_chunks, "chunk", "chunks")
    )];
    if already_read > 0 {
        summary.push(format!(
            "{} already read and unchanged.",
            if already_read == 1 {
                "1 was".to_string()
            } else {
                format!("{already_read} were")
            }
        ));
    }
    if !skipped.is_empty() {
        summary.push(format!(
            "Skipped {}, listed under skipped.",
            plural(skipped.len(), "file", "files")
        ));
    }
    summary.push(match (chunks.len(), remaining) {
        (0, _) => "There are no chunks to extract.".to_string(),
        (1, 0) => "Here is 1 chunk to extract.".to_string(),
        (n, 0) => format!("Here are {n} chunks to extract."),
        (n, r) => format!(
            "Here are {n} of {} to extract; call onto_documents_read again with the same paths and this cursor for the other {r}.",
            n + r
        ),
    });
    let mut out = json!({
        "summary": summary.join(" "),
        "documents": documents,
        "skipped": skipped,
        "chunks": chunks,
        "remaining": remaining,
    });
    if let Some(c) = next {
        out["cursor"] = json!(c);
    }
    if !out["chunks"].as_array().is_some_and(|c| c.is_empty()) {
        out["next_step"] = json!(
            "Extract the facts from each chunk as instructions says, then call onto_documents_add with {\"chunks\": [{\"chunk_id\": \"...\", \"facts\": [...]}]}. Copy each quote from the chunk text exactly: a quote the document does not contain is dropped."
        );
        out["instructions"] = json!(format!(
            "{}{}",
            extract::instructions(graph, &vocab),
            extract::TERMS_IN_USE
        ));
        out["fact_schema"] = extract::fact_schema();
        out["terms_in_use"] = match Terms::from_store(graph) {
            Ok(t) => t.to_json(),
            Err(e) => return err(format!("the store could not be read: {e}")),
        };
    }
    out
}

/// The facts an agent sent for one chunk: a list of facts, an object with a
/// `facts` list, or the reply text itself.
fn facts_of(value: &Value) -> Result<Vec<Value>, String> {
    match value {
        Value::Array(items) => Ok(items.clone()),
        Value::Object(o) => match o.get("facts") {
            Some(Value::Array(items)) => Ok(items.clone()),
            _ => Err("facts must be a list of fact objects".to_string()),
        },
        Value::String(s) => extract::parse_reply(s),
        _ => Err("facts must be a list of fact objects".to_string()),
    }
}

/// One chunk's facts as `onto_documents_add` receives them.
pub struct ChunkFacts<'a> {
    pub chunk_id: &'a str,
    pub facts: &'a Value,
}

/// `onto_documents_add`: run the gates on each chunk's facts and store the
/// ones that pass, with their sources. A chunk id that is malformed, unknown
/// or stale is refused with the reason.
pub fn add(
    graph: &Arc<GraphStore>,
    cache: &ChunkCache,
    chunks: &[ChunkFacts<'_>],
    base: &str,
) -> Value {
    if chunks.is_empty() {
        return err("give at least one chunk in chunks, each with its chunk_id and facts");
    }
    let vocab = match Vocabulary::load(graph, &names::terms_namespace(base)) {
        Ok(v) => v,
        Err(e) => return err(format!("the ontology in the store could not be read: {e}")),
    };
    let mut accepted = Vec::new();
    let mut rejected = Vec::new();
    let mut refused = Vec::new();
    let mut added = 0usize;
    let mut ready = Vec::new();
    for c in chunks {
        let facts = match facts_of(c.facts) {
            Ok(f) => f,
            Err(why) => {
                refused.push(json!({"chunk_id": c.chunk_id, "reason": why}));
                continue;
            }
        };
        match session::resolve_chunk(graph, cache, c.chunk_id) {
            Ok((record, extracted, index)) => {
                ready.push((c.chunk_id, record, extracted, index, facts))
            }
            Err(e) => refused.push(json!({"chunk_id": c.chunk_id, "reason": e.to_string()})),
        }
    }
    // Names are resolved across every chunk of the call and the store, so a
    // name and the same name with a legal form go under one IRI.
    let mut terms = match Terms::from_store(graph) {
        Ok(t) => t,
        Err(e) => return err(format!("the store could not be read: {e}")),
    };
    for (_, _, extracted, index, facts) in &ready {
        let normalised = normalise(&extracted.chunks[*index].text);
        for raw in facts {
            if let Ok(acc) = gates::check(raw, &normalised, &vocab, base) {
                terms.add(&acc);
            }
        }
    }
    let resolver = Resolver::build(base, &terms, &Gated::default());
    for (chunk_id, record, extracted, index, facts) in ready {
        match store::add_chunk_settled(
            graph,
            &vocab,
            base,
            &record,
            &extracted.chunks[index],
            &facts,
            &resolver,
        ) {
            Ok(outcome) => {
                added += 1;
                accepted.extend(outcome.accepted);
                rejected.extend(outcome.rejected);
            }
            Err(e) => refused.push(json!({"chunk_id": chunk_id, "reason": format!("the store refused the facts: {e}")})),
        }
    }
    let mut summary = vec![format!("Added {}.", plural(added, "chunk", "chunks"))];
    summary.push(match accepted.len() {
        0 => "Kept no facts.".to_string(),
        1 => "Kept 1 fact, with the sentence it came from.".to_string(),
        n => format!("Kept {n} facts, each with the sentence it came from."),
    });
    summary.push(dropped_sentence(&rejected));
    if !refused.is_empty() {
        summary.push(format!(
            "Refused {}, listed under refused.",
            plural(refused.len(), "chunk", "chunks")
        ));
    }
    json!({
        "summary": summary.join(" "),
        "accepted": accepted,
        "rejected": rejected,
        "refused": refused,
    })
}

/// `onto_documents_report`: the summary, the contradictions, the dropped
/// facts, the chunks handed out with no facts added yet, and the SHACL and
/// owl-dl checks when shapes or an ontology are loaded.
pub fn report(graph: &Arc<GraphStore>) -> Value {
    let mut out = match super::store_report(graph) {
        Ok(r) => r,
        Err(e) => return err(format!("the store could not be read: {e}")),
    };
    let vocab = Vocabulary::load(graph, &names::terms_namespace(DEFAULT_BASE)).unwrap_or(
        Vocabulary::Open {
            namespace: names::terms_namespace(DEFAULT_BASE),
        },
    );
    out["checks"] = session::checks(graph, &vocab);
    out
}
