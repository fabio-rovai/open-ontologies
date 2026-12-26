// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The steps both paths share: open a document for reading, resolve a chunk id
//! handed out earlier, and run the store-wide checks once the chunks are in.

use std::path::Path;
use std::sync::Arc;

use serde::Serialize;
use serde_json::{Value, json};

use super::chunk::parse_chunk_id;
use super::readers::{ReadError, read_document};
use super::resolve::{ChunkCache, Extracted, ResolveError};
use super::store::{self, Begin, DocumentRecord};
use super::vocab::Vocabulary;
use crate::graph::GraphStore;

/// What opening a document found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Not read before.
    Read,
    /// Read before with another SHA-256; the old facts were removed first.
    ReadAgain,
    /// Read before with this SHA-256 and every chunk added: nothing to do.
    AlreadyRead,
    /// Read before with this SHA-256, with chunks still to add.
    Resumed,
}

impl Status {
    pub fn words(self) -> &'static str {
        match self {
            Status::Read => "read",
            Status::ReadAgain => "read again, it had changed",
            Status::AlreadyRead => "already read",
            Status::Resumed => "resumed",
        }
    }
}

/// A document opened for reading.
pub struct Opened {
    pub record: DocumentRecord,
    pub extracted: Arc<Extracted>,
    pub status: Status,
    /// How many facts reading it again removed.
    pub removed_facts: usize,
}

impl Opened {
    /// The chunks still to extract.
    pub fn pending(&self) -> Vec<usize> {
        match self.status {
            Status::AlreadyRead => Vec::new(),
            Status::Resumed => self.record.pending(),
            Status::Read | Status::ReadAgain => (0..self.extracted.chunks.len()).collect(),
        }
    }
}

/// Read the file at `path`, cut it into chunks, and record it in the store,
/// removing an older version read from the same path.
pub fn open(graph: &Arc<GraphStore>, cache: &ChunkCache, path: &Path) -> Result<Opened, ReadError> {
    let doc = read_document(path)?;
    let extracted = cache.keep(Extracted::new(doc));
    let begin = store::begin(graph, &extracted.doc, extracted.chunks.len())
        .map_err(|e| ReadError::Unreadable(format!("the store refused the document: {e}")))?;
    let (status, removed_facts) = match &begin {
        Begin::AlreadyRead(_) => (Status::AlreadyRead, 0),
        Begin::Resume(_) => (Status::Resumed, 0),
        Begin::New {
            replaced: false, ..
        } => (Status::Read, 0),
        Begin::New {
            replaced: true,
            removed_facts,
            ..
        } => (Status::ReadAgain, *removed_facts),
    };
    Ok(Opened {
        record: begin.record().clone(),
        extracted,
        status,
        removed_facts,
    })
}

/// The document and chunk a chunk id handed out earlier names, the file read
/// again and its hash checked.
pub fn resolve_chunk(
    graph: &Arc<GraphStore>,
    cache: &ChunkCache,
    chunk_id: &str,
) -> Result<(DocumentRecord, Arc<Extracted>, usize), ResolveError> {
    let (prefix, _) = parse_chunk_id(chunk_id).ok_or(ResolveError::Malformed)?;
    let found = store::document_for_prefix(graph, &prefix)
        .map_err(|e| ResolveError::Unreadable(e.to_string()))?;
    match found {
        None => Err(ResolveError::Unknown),
        Some((record, false)) => Err(ResolveError::Stale(format!(
            "{} has been read again since this chunk was handed out; use the chunk ids of the new reading",
            record.path
        ))),
        Some((record, true)) => {
            let (extracted, index) =
                cache.resolve(chunk_id, Path::new(&record.path), &record.sha256)?;
            Ok((record, extracted, index))
        }
    }
}

/// The checks run once every chunk is in: SHACL when shapes are in the store,
/// and the owl-dl consistency check when an ontology is. Each finding names
/// the sources of the facts it is about. Neither blocks the load.
pub fn checks(graph: &Arc<GraphStore>, vocab: &Vocabulary) -> Value {
    let mut out = serde_json::Map::new();
    let has_shapes = super::vocab::rows(
        graph,
        "SELECT ?s WHERE { ?s a <http://www.w3.org/ns/shacl#NodeShape> } LIMIT 1",
    )
    .map(|r| !r.is_empty())
    .unwrap_or(false);
    if has_shapes {
        out.insert("shacl".to_string(), shacl(graph));
    }
    if matches!(vocab, Vocabulary::Ontology(_)) {
        out.insert("owl_dl".to_string(), owl_dl(graph));
    }
    Value::Object(out)
}

fn with_sources(graph: &Arc<GraphStore>, iri: &str) -> Value {
    json!(store::sources_naming(graph, iri).unwrap_or_default())
}

fn shacl(graph: &Arc<GraphStore>) -> Value {
    let shapes = match graph.serialize("turtle") {
        Ok(s) => s,
        Err(e) => return json!({"error": e.to_string()}),
    };
    let report: Value = match crate::shacl::ShaclValidator::validate(graph, &shapes)
        .map(|s| serde_json::from_str(&s))
    {
        Ok(Ok(v)) => v,
        Ok(Err(e)) => return json!({"error": e.to_string()}),
        Err(e) => return json!({"error": e.to_string()}),
    };
    let violations: Vec<Value> = report["violations"]
        .as_array()
        .map(|vs| {
            vs.iter()
                .map(|v| {
                    let focus = v["focus_node"].as_str().unwrap_or_default();
                    json!({
                        "focus_node": focus,
                        "path": v["path"],
                        "message": v["message"],
                        "sources": with_sources(graph, focus),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    json!({"conforms": report["conforms"], "violation_count": violations.len(), "violations": violations})
}

fn owl_dl(graph: &Arc<GraphStore>) -> Value {
    let report: Value = match crate::reason::Reasoner::run(graph, "owl-dl", false)
        .map(|s| serde_json::from_str(&s))
    {
        Ok(Ok(v)) => v,
        Ok(Err(e)) => return json!({"error": e.to_string()}),
        Err(e) => return json!({"error": e.to_string()}),
    };
    let consistent = report["consistent"].clone();
    let mut out = json!({"consistent": consistent});
    if consistent != Value::Bool(true) {
        // The individuals the report names, with the sources of the facts
        // about them.
        let text = report.to_string();
        let mut named = std::collections::BTreeSet::new();
        for part in text.split(['<', '"', ' ']) {
            if part.starts_with("http") {
                named.insert(part.trim_end_matches(['>', '\\']).to_string());
            }
        }
        let sources: Vec<Value> = named
            .iter()
            .filter_map(|iri| {
                let s = store::sources_naming(graph, iri).ok()?;
                (!s.is_empty()).then(|| json!({"iri": iri, "sources": s}))
            })
            .take(20)
            .collect();
        out["named"] = json!(sources);
        for key in ["reason", "explanation", "unsatisfiable_classes", "owl2_dl"] {
            if let Some(v) = report.get(key) {
                out[key] = v.clone();
            }
        }
    }
    out
}
