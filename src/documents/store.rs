// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Facts into the store, with their sources, and back out as a report.
//!
//! Each accepted fact is a set of plain triples in the default graph, so
//! `query`, `reason` and `shacl` see them unchanged. Where it came from is one
//! node in [`SOURCES_GRAPH`]: `rdf:subject`, `rdf:predicate` and `rdf:object`,
//! the quote, the document, the page and the quote's start and end in the
//! document's text, and every default-graph triple the fact asserts. Each
//! document has one node there too, keyed by its path, with its SHA-256 and
//! the time it was read, and each chunk a record of whether facts were added
//! for it. Rejected facts are kept there with their reasons. Everything a
//! report says is read back from the store, so a restart loses nothing a
//! persistent store keeps.
//!
//! Reading a document again is keyed by its path. The same SHA-256 is "already
//! read". A new one removes the old document's sources, and every
//! default-graph triple left with no source, before the file is read again; a
//! triple another document also supports stays.
//!
//! A fact settled under another term ([`super::settle`]) keeps the wording its
//! document used in its source node, links to one `oop:Merge` node for each
//! merge it rests on, and is marked `oop:inverse` when it is stored turned
//! round. A merge node no fact links to any more is removed with the last one.
//!
//! A change made outside this module, such as `apply`, can take a fact's triple
//! out of the store and leave its source node (#603). Every reader here that
//! says what the store holds reads only the source nodes whose triple the
//! store still holds; [`removed_by_document`] counts the others. The node is
//! kept, so a change that puts the triple back finds its sentence again.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use oxigraph::model::{Literal, NamedNode, Term, Triple};
use serde::Serialize;
use serde_json::Value;

use super::chunk::{Chunk, chunk_id};
use super::gates::{self, Accepted, Rejected};
use super::names::normalise_label;
use super::normalise::normalise;
use super::readers::Document;
use super::settle::{Gated, Merge, Resolver, Terms};
use super::vocab::{OOP, OWL, Vocabulary, iri_of, rows, text_of};
use crate::graph::{GraphStore, SOURCES_GRAPH};

const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const PROV: &str = "http://www.w3.org/ns/prov#";
const XSD: &str = "http://www.w3.org/2001/XMLSchema#";
const NODE: &str = "https://open-ontologies.org/provenance/";
const RDFS_LABEL: &str = "http://www.w3.org/2000/01/rdf-schema#label";

/// One writer at a time, so that reading the store and writing what it
/// decided cannot interleave with another call doing the same.
static WRITE: Mutex<()> = Mutex::new(());

fn lock() -> std::sync::MutexGuard<'static, ()> {
    WRITE.lock().unwrap_or_else(|e| e.into_inner())
}

fn short_hash(parts: &[&str]) -> String {
    super::readers::sha256_hex(parts.join("\u{1f}").as_bytes())[..32].to_string()
}

/// The node of the document at `path`. Keyed by the path alone, so a document
/// read again keeps its node.
pub fn document_iri(path: &str) -> String {
    format!(
        "{NODE}document/{}",
        &super::readers::sha256_hex(path.as_bytes())[..16]
    )
}

fn chunk_iri(sha256: &str, index: usize) -> String {
    format!("{NODE}chunk/{}-{index}", &sha256[..16])
}

/// What the store records about a document.
#[derive(Clone, Debug, Serialize)]
pub struct DocumentRecord {
    #[serde(skip)]
    pub iri: String,
    pub path: String,
    pub sha256: String,
    pub format: String,
    pub chunks: usize,
    pub read_at: String,
    /// Chunks whose facts have been added.
    #[serde(skip)]
    pub added: BTreeSet<usize>,
    /// Chunks the extractor failed on, with the reason.
    #[serde(skip)]
    pub failed: BTreeMap<usize, String>,
    /// Hashes of earlier versions read from the same path.
    #[serde(skip)]
    pub replaced: Vec<String>,
}

impl DocumentRecord {
    /// The chunks not added yet, failed ones included.
    pub fn pending(&self) -> Vec<usize> {
        (0..self.chunks)
            .filter(|i| !self.added.contains(i))
            .collect()
    }

    pub fn file_name(&self) -> String {
        std::path::Path::new(&self.path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.path.clone())
    }
}

fn nt(s: &str) -> Term {
    Term::Literal(Literal::new_simple_literal(s))
}

fn int(n: usize) -> Term {
    Term::Literal(Literal::new_typed_literal(
        n.to_string(),
        NamedNode::new_unchecked(format!("{XSD}integer")),
    ))
}

fn node(iri: &str) -> NamedNode {
    NamedNode::new_unchecked(iri)
}

fn oop(local: &str) -> NamedNode {
    node(&format!("{OOP}{local}"))
}

/// Write triples into the sources graph and the default graph.
fn write(graph: &Arc<GraphStore>, sources: &[Triple], facts: &[Triple]) -> anyhow::Result<()> {
    let mut nq = String::new();
    for t in sources {
        nq.push_str(&format!(
            "{} {} {} <{SOURCES_GRAPH}> .\n",
            t.subject, t.predicate, t.object
        ));
    }
    for t in facts {
        nq.push_str(&format!("{} {} {} .\n", t.subject, t.predicate, t.object));
    }
    if !nq.is_empty() {
        graph.load_nquads(&nq)?;
    }
    Ok(())
}

fn update(graph: &Arc<GraphStore>, sparql: &str) -> anyhow::Result<()> {
    graph.sparql_update(sparql)?;
    Ok(())
}

/// Every document the store records, by path.
pub fn documents(graph: &Arc<GraphStore>) -> anyhow::Result<Vec<DocumentRecord>> {
    let q = format!(
        "SELECT ?d ?path ?sha ?format ?n ?at WHERE {{ GRAPH <{SOURCES_GRAPH}> {{
            ?d a <{OOP}Document> ; <{OOP}path> ?path ; <{OOP}sha256> ?sha ; <{OOP}format> ?format ;
               <{OOP}chunkCount> ?n ; <{OOP}readAt> ?at . }} }} ORDER BY ?path"
    );
    let mut out: Vec<DocumentRecord> = Vec::new();
    for r in rows(graph, &q)? {
        let (Some(iri), Some(path), Some(sha256)) = (
            iri_of(r.get("d")),
            text_of(r.get("path")),
            text_of(r.get("sha")),
        ) else {
            continue;
        };
        out.push(DocumentRecord {
            iri,
            path,
            sha256,
            format: text_of(r.get("format")).unwrap_or_default(),
            chunks: text_of(r.get("n"))
                .and_then(|n| n.parse().ok())
                .unwrap_or(0),
            read_at: text_of(r.get("at")).unwrap_or_default(),
            added: BTreeSet::new(),
            failed: BTreeMap::new(),
            replaced: Vec::new(),
        });
    }
    let by_iri: BTreeMap<String, usize> = out
        .iter()
        .enumerate()
        .map(|(i, d)| (d.iri.clone(), i))
        .collect();
    let q = format!(
        "SELECT ?d ?i ?status ?why WHERE {{ GRAPH <{SOURCES_GRAPH}> {{
            ?c <{OOP}chunkOf> ?d ; <{OOP}index> ?i ; <{OOP}status> ?status . OPTIONAL {{ ?c <{OOP}failure> ?why }} }} }}"
    );
    for r in rows(graph, &q)? {
        let Some(&k) = iri_of(r.get("d")).and_then(|d| by_iri.get(&d)) else {
            continue;
        };
        let Some(i) = text_of(r.get("i")).and_then(|i| i.parse::<usize>().ok()) else {
            continue;
        };
        match text_of(r.get("status")).as_deref() {
            Some("added") => {
                out[k].added.insert(i);
            }
            Some(_) => {
                out[k]
                    .failed
                    .insert(i, text_of(r.get("why")).unwrap_or_default());
            }
            None => {}
        }
    }
    let q = format!(
        "SELECT ?d ?old WHERE {{ GRAPH <{SOURCES_GRAPH}> {{ ?d <{OOP}replacedSha256> ?old }} }}"
    );
    for r in rows(graph, &q)? {
        if let (Some(&k), Some(old)) = (
            iri_of(r.get("d")).and_then(|d| by_iri.get(&d)),
            text_of(r.get("old")),
        ) {
            out[k].replaced.push(old);
        }
    }
    for d in &mut out {
        for i in d.added.clone() {
            d.failed.remove(&i);
        }
    }
    Ok(out)
}

/// The record of the document at `path`, if the store has one.
pub fn document_at(graph: &Arc<GraphStore>, path: &str) -> anyhow::Result<Option<DocumentRecord>> {
    Ok(documents(graph)?.into_iter().find(|d| d.path == path))
}

/// The document a chunk id's hash prefix names: the current version first,
/// then any document read again since, whose old ids are stale.
pub fn document_for_prefix(
    graph: &Arc<GraphStore>,
    prefix: &str,
) -> anyhow::Result<Option<(DocumentRecord, bool)>> {
    let docs = documents(graph)?;
    if let Some(d) = docs.iter().find(|d| d.sha256.starts_with(prefix)) {
        return Ok(Some((d.clone(), true)));
    }
    Ok(docs
        .into_iter()
        .find(|d| d.replaced.iter().any(|r| r.starts_with(prefix)))
        .map(|d| (d, false)))
}

/// What starting to read a document found.
#[derive(Clone, Debug)]
pub enum Begin {
    /// The same path with the same SHA-256, every chunk added.
    AlreadyRead(DocumentRecord),
    /// The same path and hash, with chunks still to add.
    Resume(DocumentRecord),
    /// Not read before, or read with another hash and removed first.
    New {
        record: DocumentRecord,
        replaced: bool,
        removed_facts: usize,
    },
}

impl Begin {
    pub fn record(&self) -> &DocumentRecord {
        match self {
            Begin::AlreadyRead(r) | Begin::Resume(r) | Begin::New { record: r, .. } => r,
        }
    }
}

/// Record that `doc`, cut into `chunks` chunks, is being read, after removing
/// an older version read from the same path.
pub fn begin(graph: &Arc<GraphStore>, doc: &Document, chunks: usize) -> anyhow::Result<Begin> {
    let _w = lock();
    let path = doc.path.display().to_string();
    let mut replaced_hashes = Vec::new();
    let mut removed_facts = 0;
    let mut replaced = false;
    if let Some(old) = document_at(graph, &path)? {
        if old.sha256 == doc.sha256 {
            return Ok(if old.pending().is_empty() {
                Begin::AlreadyRead(old)
            } else {
                Begin::Resume(old)
            });
        }
        removed_facts = remove_locked(graph, &old)?;
        replaced_hashes = old.replaced.clone();
        replaced_hashes.push(old.sha256.clone());
        replaced = true;
    }
    let record = DocumentRecord {
        iri: document_iri(&path),
        path,
        sha256: doc.sha256.clone(),
        format: doc.format.name().to_string(),
        chunks,
        read_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        added: BTreeSet::new(),
        failed: BTreeMap::new(),
        replaced: replaced_hashes,
    };
    let d = node(&record.iri);
    let a = node(&format!("{RDF}type"));
    let mut t = vec![
        Triple::new(d.clone(), a.clone(), oop("Document")),
        Triple::new(d.clone(), a, node(&format!("{PROV}Entity"))),
        Triple::new(d.clone(), oop("path"), nt(&record.path)),
        Triple::new(d.clone(), oop("sha256"), nt(&record.sha256)),
        Triple::new(d.clone(), oop("format"), nt(&record.format)),
        Triple::new(d.clone(), oop("chunkCount"), int(chunks)),
        Triple::new(
            d.clone(),
            oop("readAt"),
            Term::Literal(Literal::new_typed_literal(
                &record.read_at,
                node(&format!("{XSD}dateTime")),
            )),
        ),
    ];
    for old in &record.replaced {
        t.push(Triple::new(d.clone(), oop("replacedSha256"), nt(old)));
    }
    write(graph, &t, &[])?;
    Ok(Begin::New {
        record,
        replaced,
        removed_facts,
    })
}

/// Remove a document from the store: its sources, rejected facts, chunk
/// records and node, then every default-graph triple left with no source.
/// Returns how many facts went.
pub fn remove(graph: &Arc<GraphStore>, record: &DocumentRecord) -> anyhow::Result<usize> {
    let _w = lock();
    remove_locked(graph, record)
}

fn remove_locked(graph: &Arc<GraphStore>, record: &DocumentRecord) -> anyhow::Result<usize> {
    let d = &record.iri;
    let derived = format!("?n <{PROV}wasDerivedFrom> <{d}>");
    let removed = remove_sources(graph, &derived)?;
    update(
        graph,
        &format!(
            "DELETE {{ GRAPH <{SOURCES_GRAPH}> {{ ?c ?p ?o }} }} WHERE {{ GRAPH <{SOURCES_GRAPH}> {{ ?c <{OOP}chunkOf> <{d}> ; ?p ?o }} }} ;
             DELETE {{ GRAPH <{SOURCES_GRAPH}> {{ <{d}> ?p ?o }} }} WHERE {{ GRAPH <{SOURCES_GRAPH}> {{ <{d}> ?p ?o }} }}"
        ),
    )?;
    Ok(removed)
}

/// Remove the fact and rejected-fact nodes `selector` binds to `?n`, and
/// then every triple they asserted that no remaining source asserts. Returns
/// how many fact nodes went.
fn remove_sources(graph: &Arc<GraphStore>, selector: &str) -> anyhow::Result<usize> {
    let q = format!(
        "SELECT ?n ?a WHERE {{ GRAPH <{SOURCES_GRAPH}> {{ {selector} . ?n a <{OOP}FactSource> . OPTIONAL {{ ?n <{OOP}asserts> ?a }} }} }}"
    );
    let found = rows(graph, &q)?;
    let facts: BTreeSet<String> = found.iter().filter_map(|r| iri_of(r.get("n"))).collect();
    let candidates: BTreeSet<String> = found.iter().filter_map(|r| text_of(r.get("a"))).collect();
    update(
        graph,
        &format!(
            "DELETE {{ GRAPH <{SOURCES_GRAPH}> {{ ?n ?p ?o }} }} WHERE {{ GRAPH <{SOURCES_GRAPH}> {{ {selector} . ?n ?p ?o }} }}"
        ),
    )?;
    update(
        graph,
        &format!(
            "DELETE {{ GRAPH <{SOURCES_GRAPH}> {{ ?m ?p ?o }} }} WHERE {{ GRAPH <{SOURCES_GRAPH}> {{ ?m a <{OOP}Merge> ; ?p ?o . FILTER NOT EXISTS {{ ?x <{OOP}settledBy> ?m }} }} }}"
        ),
    )?;
    let candidates: Vec<String> = candidates.into_iter().collect();
    for batch in candidates.chunks(200) {
        let values: String = batch
            .iter()
            .map(|a| format!("{} ", Literal::new_simple_literal(a)))
            .collect();
        let q = format!(
            "SELECT DISTINCT ?a WHERE {{ GRAPH <{SOURCES_GRAPH}> {{ ?n <{OOP}asserts> ?a }} VALUES ?a {{ {values} }} }}"
        );
        let still: BTreeSet<String> = rows(graph, &q)?
            .iter()
            .filter_map(|r| text_of(r.get("a")))
            .collect();
        let orphans: Vec<&String> = batch.iter().filter(|a| !still.contains(*a)).collect();
        if !orphans.is_empty() {
            let data: String = orphans.iter().map(|a| format!("{a} .\n")).collect();
            update(graph, &format!("DELETE DATA {{ {data} }}"))?;
        }
    }
    Ok(facts.len())
}

/// A fact as a report shows it.
#[derive(Clone, Debug, Serialize)]
pub struct FactView {
    pub chunk_id: String,
    pub subject: String,
    pub predicate: String,
    pub object: String,
    pub triple: [String; 3],
    pub quote: String,
    pub document: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    pub start: usize,
    pub end: usize,
    /// The merges it rests on, when it was settled under other terms.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub settled: Vec<Merge>,
}

/// A rejected fact as a report shows it.
#[derive(Clone, Debug, Serialize)]
pub struct RejectedView {
    pub chunk_id: String,
    pub document: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    pub reason: String,
    pub fact: Value,
}

/// What adding one chunk's facts did.
#[derive(Clone, Debug, Default, Serialize)]
pub struct ChunkOutcome {
    pub accepted: Vec<FactView>,
    pub rejected: Vec<RejectedView>,
}

/// Run the gates on `facts`, read from chunk `chunk` of the document
/// `record`, and store what passes with its source and what fails with its
/// reason. Facts added for the same chunk before are replaced, so adding a
/// chunk twice does not count its facts twice.
///
/// Names are resolved against the store's entities and each other: a name
/// that differs from one already in use only by a trailing legal form goes
/// under that one's IRI. Nothing else is settled.
pub fn add_chunk(
    graph: &Arc<GraphStore>,
    vocab: &Vocabulary,
    base: &str,
    record: &DocumentRecord,
    chunk: &Chunk,
    facts: &[Value],
) -> anyhow::Result<ChunkOutcome> {
    let _w = lock();
    let mut terms = Terms::from_store(graph)?;
    let normalised = normalise(&chunk.text);
    for raw in facts {
        if let Ok(acc) = gates::check(raw, &normalised, vocab, base) {
            terms.add(&acc);
        }
    }
    let resolver = Resolver::build(base, &terms, &Gated::default());
    add_locked(graph, vocab, base, record, chunk, facts, &resolver)
}

/// [`add_chunk`] with the names and predicates settled as `resolver` says.
pub fn add_chunk_settled(
    graph: &Arc<GraphStore>,
    vocab: &Vocabulary,
    base: &str,
    record: &DocumentRecord,
    chunk: &Chunk,
    facts: &[Value],
    resolver: &Resolver,
) -> anyhow::Result<ChunkOutcome> {
    let _w = lock();
    add_locked(graph, vocab, base, record, chunk, facts, resolver)
}

fn merge_iri(m: &Merge) -> String {
    format!(
        "{NODE}merge/{}",
        short_hash(&[
            &m.kind,
            &m.term_iri,
            &m.canonical_iri,
            &m.inverse.to_string(),
            &m.basis,
            &m.term,
            &m.canonical
        ])
    )
}

fn push_merge(sources: &mut Vec<Triple>, m: &Merge) -> NamedNode {
    let n = node(&merge_iri(m));
    let mut t = |p: NamedNode, o: Term| sources.push(Triple::new(n.clone(), p, o));
    t(node(&format!("{RDF}type")), Term::NamedNode(oop("Merge")));
    t(oop("kind"), nt(&m.kind));
    t(oop("term"), nt(&m.term));
    t(oop("termIri"), Term::NamedNode(node(&m.term_iri)));
    t(oop("canonical"), Term::NamedNode(node(&m.canonical_iri)));
    t(oop("canonicalText"), nt(&m.canonical));
    t(oop("inverse"), boolean(m.inverse));
    t(oop("basis"), nt(&m.basis));
    n
}

fn boolean(b: bool) -> Term {
    Term::Literal(Literal::new_typed_literal(
        b.to_string(),
        node(&format!("{XSD}boolean")),
    ))
}

#[allow(clippy::too_many_arguments)]
fn add_locked(
    graph: &Arc<GraphStore>,
    vocab: &Vocabulary,
    base: &str,
    record: &DocumentRecord,
    chunk: &Chunk,
    facts: &[Value],
    resolver: &Resolver,
) -> anyhow::Result<ChunkOutcome> {
    let id = chunk_id(&record.sha256, chunk.index);
    let selector = format!("?n <{OOP}chunkId> {}", Literal::new_simple_literal(&id));
    remove_sources(graph, &selector)?;
    update(
        graph,
        &format!(
            "DELETE {{ GRAPH <{SOURCES_GRAPH}> {{ ?n ?p ?o }} }} WHERE {{ GRAPH <{SOURCES_GRAPH}> {{ {selector} . ?n a <{OOP}RejectedFact> ; ?p ?o }} }}"
        ),
    )?;
    let normalised = normalise(&chunk.text);
    let doc = node(&record.iri);
    let a = node(&format!("{RDF}type"));
    let mut sources: Vec<Triple> = Vec::new();
    let mut defaults: Vec<Triple> = Vec::new();
    let mut outcome = ChunkOutcome::default();
    for raw in facts {
        match gates::check(raw, &normalised, vocab, base) {
            Ok(mut acc) => {
                let merges = resolver.apply(&mut acc);
                let mut view = fact_view(&acc, &id, record, chunk);
                let n = node(&format!(
                    "{NODE}fact/{}",
                    short_hash(&[&record.sha256, &id, &view.triple.join(" "), &acc.fact.quote])
                ));
                push_source(&mut sources, &n, &a, &doc, &id, chunk, &acc, &view);
                for m in &merges {
                    let merge = push_merge(&mut sources, m);
                    sources.push(Triple::new(n.clone(), oop("settledBy"), merge));
                }
                defaults.extend(acc.asserts.iter().cloned());
                view.settled = merges;
                outcome.accepted.push(view);
            }
            Err(Rejected { reason, fact }) => {
                let n = node(&format!(
                    "{NODE}rejected/{}",
                    short_hash(&[&record.sha256, &id, &fact.to_string()])
                ));
                sources.push(Triple::new(n.clone(), a.clone(), oop("RejectedFact")));
                sources.push(Triple::new(
                    n.clone(),
                    node(&format!("{PROV}wasDerivedFrom")),
                    doc.clone(),
                ));
                sources.push(Triple::new(n.clone(), oop("chunkId"), nt(&id)));
                sources.push(Triple::new(n.clone(), oop("reason"), nt(&reason)));
                sources.push(Triple::new(n.clone(), oop("fact"), nt(&fact.to_string())));
                if let Some(p) = chunk.page {
                    sources.push(Triple::new(n.clone(), oop("page"), int(p as usize)));
                }
                outcome.rejected.push(RejectedView {
                    chunk_id: id.clone(),
                    document: record.path.clone(),
                    page: chunk.page,
                    reason,
                    fact,
                });
            }
        }
    }
    let c = node(&chunk_iri(&record.sha256, chunk.index));
    update(
        graph,
        &format!(
            "DELETE {{ GRAPH <{SOURCES_GRAPH}> {{ {c} ?p ?o }} }} WHERE {{ GRAPH <{SOURCES_GRAPH}> {{ {c} ?p ?o }} }}"
        ),
    )?;
    sources.push(Triple::new(c.clone(), oop("chunkOf"), doc.clone()));
    sources.push(Triple::new(c.clone(), oop("index"), int(chunk.index)));
    sources.push(Triple::new(c.clone(), oop("chunkId"), nt(&id)));
    sources.push(Triple::new(c, oop("status"), nt("added")));
    write(graph, &sources, &defaults)?;
    Ok(outcome)
}

#[allow(clippy::too_many_arguments)]
fn push_source(
    sources: &mut Vec<Triple>,
    n: &NamedNode,
    a: &NamedNode,
    doc: &NamedNode,
    id: &str,
    chunk: &Chunk,
    acc: &Accepted,
    view: &FactView,
) {
    let f = &acc.fact;
    let mut t = |p: NamedNode, o: Term| sources.push(Triple::new(n.clone(), p, o));
    t(a.clone(), Term::NamedNode(oop("FactSource")));
    t(
        node(&format!("{RDF}subject")),
        Term::NamedNode(acc.subject.clone()),
    );
    t(
        node(&format!("{RDF}predicate")),
        Term::NamedNode(acc.predicate.clone()),
    );
    t(node(&format!("{RDF}object")), acc.object.clone());
    t(oop("quote"), nt(&view.quote));
    t(
        node(&format!("{PROV}wasDerivedFrom")),
        Term::NamedNode(doc.clone()),
    );
    t(oop("chunkId"), nt(id));
    if let Some(p) = chunk.page {
        t(oop("page"), int(p as usize));
    }
    t(oop("start"), int(view.start));
    t(oop("end"), int(view.end));
    t(oop("subjectText"), nt(&f.subject));
    t(oop("predicateText"), nt(&f.predicate));
    t(oop("objectText"), nt(&f.object));
    t(oop("singleValued"), boolean(f.single_valued));
    if acc.inverse {
        t(oop("inverse"), boolean(true));
    }
    for asserted in &acc.asserts {
        t(oop("asserts"), nt(&asserted.to_string()));
    }
    for m in &acc.mints {
        t(oop("mints"), Term::NamedNode(m.clone()));
    }
}

fn fact_view(acc: &Accepted, id: &str, record: &DocumentRecord, chunk: &Chunk) -> FactView {
    let strip = |t: &Term| match t {
        Term::NamedNode(n) => n.as_str().to_string(),
        Term::Literal(l) => l.value().to_string(),
        other => other.to_string(),
    };
    FactView {
        chunk_id: id.to_string(),
        subject: acc.fact.subject.clone(),
        predicate: acc.fact.predicate.clone(),
        object: acc.fact.object.clone(),
        triple: [
            acc.subject.as_str().to_string(),
            acc.predicate.as_str().to_string(),
            strip(&acc.object),
        ],
        // The sentence as the document has it, not as the extractor copied
        // it: the gate matched the two under normalisation, and the span it
        // found is the source.
        quote: chunk
            .text
            .chars()
            .skip(acc.quote_span.0)
            .take(acc.quote_span.1 - acc.quote_span.0)
            .collect(),
        document: record.path.clone(),
        page: chunk.page,
        start: chunk.start + acc.quote_span.0,
        end: chunk.start + acc.quote_span.1,
        settled: Vec::new(),
    }
}

/// Record that the extractor failed on a chunk, so the report lists it and a
/// later read tries it again.
pub fn mark_failed(
    graph: &Arc<GraphStore>,
    record: &DocumentRecord,
    index: usize,
    reason: &str,
) -> anyhow::Result<()> {
    let _w = lock();
    let c = node(&chunk_iri(&record.sha256, index));
    update(
        graph,
        &format!(
            "DELETE {{ GRAPH <{SOURCES_GRAPH}> {{ {c} ?p ?o }} }} WHERE {{ GRAPH <{SOURCES_GRAPH}> {{ {c} ?p ?o }} }}"
        ),
    )?;
    let t = vec![
        Triple::new(c.clone(), oop("chunkOf"), node(&record.iri)),
        Triple::new(c.clone(), oop("index"), int(index)),
        Triple::new(
            c.clone(),
            oop("chunkId"),
            nt(&chunk_id(&record.sha256, index)),
        ),
        Triple::new(c.clone(), oop("status"), nt("failed")),
        Triple::new(c, oop("failure"), nt(reason)),
    ];
    write(graph, &t, &[])
}

/// One value of a contradiction, with where it was read.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct ConflictValue {
    pub value: String,
    pub document: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    pub quote: String,
}

/// One subject with two or more different values, from different quotes, for
/// a property that takes one.
#[derive(Clone, Debug, Serialize)]
pub struct Conflict {
    pub subject: String,
    pub predicate: String,
    /// Why the property takes one value: the ontology declares it
    /// `owl:FunctionalProperty`, or the extractor said so.
    pub basis: String,
    pub values: Vec<ConflictValue>,
    /// The merges the facts compared rest on, when any were settled under
    /// other terms.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rests_on: Vec<Merge>,
}

pub const BASIS_ONTOLOGY: &str = "owl:FunctionalProperty in the ontology";
pub const BASIS_EXTRACTOR: &str = "single_valued from the extractor";

/// A stored fact as its source node records it, turned the way it is
/// stored: for a fact stored as an inverse, the texts of its subject and
/// object are swapped back to match.
#[derive(Clone, Debug)]
pub struct StoredFact {
    pub node: String,
    pub subject: String,
    pub predicate: String,
    pub object: Term,
    pub subject_text: String,
    /// The predicate as the document worded it.
    pub predicate_text: String,
    pub object_text: String,
    pub quote: String,
    pub document: String,
    pub page: Option<u32>,
    pub single_valued: bool,
    pub inverse: bool,
}

/// The source node `?n`'s fact as `?s ?p ?o`, for inside the sources graph.
fn fact_of_node() -> String {
    format!("?n <{RDF}subject> ?s ; <{RDF}predicate> ?p ; <{RDF}object> ?o .")
}

/// Every stored fact's source, for the facts the store still holds.
pub fn stored_facts(graph: &Arc<GraphStore>) -> anyhow::Result<Vec<StoredFact>> {
    let q = format!(
        "SELECT ?n ?s ?p ?o ?quote ?path ?page ?sv ?st ?pt ?ot ?inv WHERE {{ GRAPH <{SOURCES_GRAPH}> {{
            ?n a <{OOP}FactSource> ; <{RDF}subject> ?s ; <{RDF}predicate> ?p ; <{RDF}object> ?o ;
               <{OOP}quote> ?quote ; <{PROV}wasDerivedFrom> ?d ; <{OOP}singleValued> ?sv ;
               <{OOP}subjectText> ?st ; <{OOP}predicateText> ?pt ; <{OOP}objectText> ?ot .
            ?d <{OOP}path> ?path .
            OPTIONAL {{ ?n <{OOP}page> ?page }} OPTIONAL {{ ?n <{OOP}inverse> ?inv }} }}
          FILTER EXISTS {{ ?s ?p ?o }} }}"
    );
    let mut out = Vec::new();
    for r in rows(graph, &q)? {
        let (Some(n), Some(subject), Some(predicate), Some(object)) = (
            iri_of(r.get("n")),
            iri_of(r.get("s")),
            iri_of(r.get("p")),
            r.get("o").cloned(),
        ) else {
            continue;
        };
        let inverse = text_of(r.get("inv")).as_deref() == Some("true");
        let (st, ot) = (
            text_of(r.get("st")).unwrap_or_default(),
            text_of(r.get("ot")).unwrap_or_default(),
        );
        let (subject_text, object_text) = if inverse { (ot, st) } else { (st, ot) };
        out.push(StoredFact {
            node: n,
            subject,
            predicate,
            object,
            subject_text,
            predicate_text: text_of(r.get("pt")).unwrap_or_default(),
            object_text,
            quote: text_of(r.get("quote")).unwrap_or_default(),
            document: text_of(r.get("path")).unwrap_or_default(),
            page: text_of(r.get("page")).and_then(|p| p.parse().ok()),
            single_valued: text_of(r.get("sv")).as_deref() == Some("true"),
            inverse,
        });
    }
    Ok(out)
}

/// The merges each fact source rests on, by the source's IRI.
pub fn merges_by_source(graph: &Arc<GraphStore>) -> anyhow::Result<BTreeMap<String, Vec<Merge>>> {
    let q = format!(
        "SELECT ?n ?kind ?term ?ti ?c ?ct ?inv ?basis WHERE {{ GRAPH <{SOURCES_GRAPH}> {{
            ?n <{OOP}settledBy> ?m . ?m <{OOP}kind> ?kind ; <{OOP}term> ?term ; <{OOP}termIri> ?ti ;
               <{OOP}canonical> ?c ; <{OOP}canonicalText> ?ct ; <{OOP}inverse> ?inv ; <{OOP}basis> ?basis }} }}"
    );
    let mut out: BTreeMap<String, Vec<Merge>> = BTreeMap::new();
    for r in rows(graph, &q)? {
        let Some(n) = iri_of(r.get("n")) else {
            continue;
        };
        let m = Merge {
            kind: text_of(r.get("kind")).unwrap_or_default(),
            term: text_of(r.get("term")).unwrap_or_default(),
            canonical: text_of(r.get("ct")).unwrap_or_default(),
            inverse: text_of(r.get("inv")).as_deref() == Some("true"),
            basis: text_of(r.get("basis")).unwrap_or_default(),
            term_iri: iri_of(r.get("ti")).unwrap_or_default(),
            canonical_iri: iri_of(r.get("c")).unwrap_or_default(),
        };
        let ms = out.entry(n).or_default();
        if !ms.contains(&m) {
            ms.push(m);
        }
    }
    for ms in out.values_mut() {
        ms.sort();
    }
    Ok(out)
}

/// A merge the store's facts rest on, with how many facts, from which
/// documents.
#[derive(Clone, Debug, Serialize)]
pub struct SettledView {
    #[serde(flatten)]
    pub merge: Merge,
    pub facts: usize,
    #[serde(skip)]
    pub documents: BTreeSet<String>,
}

/// Every merge the store's facts rest on, in order.
pub fn settled(graph: &Arc<GraphStore>) -> anyhow::Result<Vec<SettledView>> {
    let by_source = merges_by_source(graph)?;
    let documents: BTreeMap<String, String> = stored_facts(graph)?
        .into_iter()
        .map(|f| (f.node, f.document))
        .collect();
    let mut out: BTreeMap<Merge, SettledView> = BTreeMap::new();
    for (n, ms) in by_source {
        for m in ms {
            let v = out.entry(m.clone()).or_insert_with(|| SettledView {
                merge: m,
                facts: 0,
                documents: BTreeSet::new(),
            });
            v.facts += 1;
            if let Some(d) = documents.get(&n) {
                v.documents.insert(d.clone());
            }
        }
    }
    Ok(out.into_values().collect())
}

/// The labels of the predicates the store's facts use, in order.
pub fn predicate_labels(graph: &Arc<GraphStore>) -> anyhow::Result<BTreeMap<String, Vec<String>>> {
    let q = format!(
        "SELECT DISTINCT ?p ?l WHERE {{ GRAPH <{SOURCES_GRAPH}> {{ ?n a <{OOP}FactSource> ; <{RDF}predicate> ?p }} ?p <{RDFS_LABEL}> ?l }}"
    );
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for r in rows(graph, &q)? {
        if let (Some(p), Some(l)) = (iri_of(r.get("p")), text_of(r.get("l"))) {
            out.entry(p).or_default().push(l);
        }
    }
    for ls in out.values_mut() {
        ls.sort();
        ls.dedup();
    }
    Ok(out)
}

/// The types of the entities the store's facts name, by label where the
/// type has one.
pub fn entity_types(graph: &Arc<GraphStore>) -> anyhow::Result<BTreeMap<String, BTreeSet<String>>> {
    let q = format!(
        "SELECT DISTINCT ?e ?t ?tl WHERE {{
            {{ GRAPH <{SOURCES_GRAPH}> {{ ?n a <{OOP}FactSource> ; <{RDF}subject> ?e }} }}
            UNION {{ GRAPH <{SOURCES_GRAPH}> {{ ?n a <{OOP}FactSource> ; <{RDF}object> ?e }} FILTER(isIRI(?e)) }}
            ?e a ?t . FILTER(!STRSTARTS(STR(?t), \"{OOP}\"))
            OPTIONAL {{ ?t <{RDFS_LABEL}> ?tl }} }}"
    );
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for r in rows(graph, &q)? {
        if let (Some(e), Some(t)) = (iri_of(r.get("e")), iri_of(r.get("t"))) {
            let shown =
                text_of(r.get("tl")).unwrap_or_else(|| super::names::local_name(&t).to_string());
            out.entry(e).or_default().insert(shown);
        }
    }
    Ok(out)
}

/// The predicates the facts from `only` use, or all of the store's, each with
/// how many facts use it and the kind of object they take.
pub fn predicates_in_use(
    graph: &Arc<GraphStore>,
    only: Option<&BTreeSet<String>>,
) -> anyhow::Result<Vec<Value>> {
    let labels = predicate_labels(graph)?;
    let mut counts: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for f in stored_facts(graph)? {
        if only.is_some_and(|o| !o.contains(&f.document)) {
            continue;
        }
        let c = counts.entry(f.predicate.clone()).or_default();
        if f.object.is_named_node() {
            c.0 += 1;
        } else {
            c.1 += 1;
        }
    }
    let mut out: Vec<(usize, String, Value)> = counts
        .into_iter()
        .map(|(p, (e, v))| {
            let label = labels
                .get(&p)
                .and_then(|l| l.first().cloned())
                .unwrap_or_else(|| super::names::local_name(&p).to_string());
            let kind = match (e > 0, v > 0) {
                (true, false) => "entity",
                (false, true) => "value",
                _ => "entity or value",
            };
            (
                e + v,
                label.clone(),
                serde_json::json!({"predicate": label, "iri": p, "facts": e + v, "object_kind": kind}),
            )
        })
        .collect();
    out.sort_by(|a, b| (b.0, &a.1).cmp(&(a.0, &b.1)));
    Ok(out.into_iter().map(|(_, _, v)| v).collect())
}

/// The contradictions the store holds: one subject, one single-valued
/// predicate, and two or more different objects from different quotes.
///
/// A direct check, not OWL: declaring the property functional and reasoning
/// would make two people one person rather than report that two documents
/// disagree. Single-valued comes from `owl:FunctionalProperty` in the store,
/// or else from the extractor's `single_valued` on any of the facts. Facts
/// settled under the same terms are compared as one, and the contradiction
/// names the merges it rests on.
pub fn conflicts(graph: &Arc<GraphStore>) -> anyhow::Result<Vec<Conflict>> {
    let functional: BTreeSet<String> = rows(
        graph,
        &format!("SELECT ?p WHERE {{ ?p a <{OWL}FunctionalProperty> }}"),
    )?
    .iter()
    .filter_map(|r| iri_of(r.get("p")))
    .collect();
    let merges = merges_by_source(graph)?;
    let key_of = |o: &Term| match o {
        Term::NamedNode(n) => Some(format!("<{}>", n.as_str())),
        Term::Literal(l) => Some(format!("\"{}", normalise_label(l.value()))),
        _ => None,
    };
    let mut groups: BTreeMap<(String, String), Vec<(String, StoredFact)>> = BTreeMap::new();
    for f in stored_facts(graph)? {
        let Some(key) = key_of(&f.object) else {
            continue;
        };
        groups
            .entry((f.subject.clone(), f.predicate.clone()))
            .or_default()
            .push((key, f));
    }
    let mut out = Vec::new();
    for ((subject, predicate), mut group) in groups {
        let basis = if functional.contains(&predicate) {
            BASIS_ONTOLOGY
        } else if group.iter().any(|(_, s)| s.single_valued) {
            BASIS_EXTRACTOR
        } else {
            continue;
        };
        let differ = group.iter().any(|(xk, x)| {
            group
                .iter()
                .any(|(yk, y)| xk != yk && normalise(&x.quote).text != normalise(&y.quote).text)
        });
        if !differ {
            continue;
        }
        group.sort_by(|(xk, x), (yk, y)| {
            (xk, &x.document, x.page, &x.quote).cmp(&(yk, &y.document, y.page, &y.quote))
        });
        let mut values: Vec<ConflictValue> = Vec::new();
        let mut rests_on: Vec<Merge> = Vec::new();
        for (_, s) in &group {
            let v = ConflictValue {
                value: s.object_text.clone(),
                document: s.document.clone(),
                page: s.page,
                quote: s.quote.clone(),
            };
            if !values.contains(&v) {
                values.push(v);
            }
            for m in merges.get(&s.node).into_iter().flatten() {
                if !rests_on.contains(m) {
                    rests_on.push(m.clone());
                }
            }
        }
        rests_on.sort();
        // The subject and the predicate by the names they are settled
        // under, or else as the first source words them.
        let first = &group[0].1;
        let subject_text = rests_on
            .iter()
            .find(|m| m.kind == super::settle::ENTITY && m.canonical_iri == subject)
            .map(|m| m.canonical.clone())
            .unwrap_or_else(|| first.subject_text.clone());
        let predicate_text = rests_on
            .iter()
            .find(|m| m.kind == super::settle::RELATION && m.canonical_iri == predicate)
            .map(|m| m.canonical.clone())
            .unwrap_or_else(|| first.predicate_text.clone());
        out.push(Conflict {
            subject: subject_text,
            predicate: predicate_text,
            basis: basis.to_string(),
            values,
            rests_on,
        });
    }
    Ok(out)
}

/// Every rejected fact the store holds.
pub fn rejected(graph: &Arc<GraphStore>) -> anyhow::Result<Vec<RejectedView>> {
    let q = format!(
        "SELECT ?id ?path ?page ?reason ?fact WHERE {{ GRAPH <{SOURCES_GRAPH}> {{
            ?n a <{OOP}RejectedFact> ; <{OOP}chunkId> ?id ; <{OOP}reason> ?reason ; <{OOP}fact> ?fact ;
               <{PROV}wasDerivedFrom> ?d . ?d <{OOP}path> ?path . OPTIONAL {{ ?n <{OOP}page> ?page }} }} }}
         ORDER BY ?path ?id ?reason ?fact"
    );
    Ok(rows(graph, &q)?
        .iter()
        .map(|r| RejectedView {
            chunk_id: text_of(r.get("id")).unwrap_or_default(),
            document: text_of(r.get("path")).unwrap_or_default(),
            page: text_of(r.get("page")).and_then(|p| p.parse().ok()),
            reason: text_of(r.get("reason")).unwrap_or_default(),
            fact: text_of(r.get("fact"))
                .and_then(|f| serde_json::from_str(&f).ok())
                .unwrap_or(Value::Null),
        })
        .collect())
}

/// How many accepted facts the store holds.
pub fn kept(graph: &Arc<GraphStore>) -> anyhow::Result<usize> {
    let q = format!(
        "SELECT (COUNT(?n) AS ?c) WHERE {{ GRAPH <{SOURCES_GRAPH}> {{ ?n a <{OOP}FactSource> . {} }}
          FILTER EXISTS {{ ?s ?p ?o }} }}",
        fact_of_node()
    );
    Ok(rows(graph, &q)?
        .first()
        .and_then(|r| text_of(r.get("c")))
        .and_then(|c| c.parse().ok())
        .unwrap_or(0))
}

/// How many accepted facts the store holds from each document, by the
/// document's IRI.
pub fn kept_by_document(graph: &Arc<GraphStore>) -> anyhow::Result<BTreeMap<String, usize>> {
    facts_by_document(graph, "FILTER EXISTS")
}

/// How many accepted facts from each document a later change took out of the
/// store, by the document's IRI. A document none were taken from is absent.
pub fn removed_by_document(graph: &Arc<GraphStore>) -> anyhow::Result<BTreeMap<String, usize>> {
    facts_by_document(graph, "FILTER NOT EXISTS")
}

fn facts_by_document(
    graph: &Arc<GraphStore>,
    filter: &str,
) -> anyhow::Result<BTreeMap<String, usize>> {
    let q = format!(
        "SELECT ?d (COUNT(?n) AS ?c) WHERE {{ GRAPH <{SOURCES_GRAPH}> {{ ?n a <{OOP}FactSource> ; <{PROV}wasDerivedFrom> ?d . {} }}
          {filter} {{ ?s ?p ?o }} }} GROUP BY ?d",
        fact_of_node()
    );
    Ok(rows(graph, &q)?
        .iter()
        .filter_map(|r| {
            Some((
                iri_of(r.get("d"))?,
                text_of(r.get("c")).and_then(|c| c.parse().ok())?,
            ))
        })
        .collect())
}

/// The sources of the facts about `iri`, as subject or object, that the store
/// still holds, for a check that names it.
pub fn sources_naming(graph: &Arc<GraphStore>, iri: &str) -> anyhow::Result<Vec<ConflictValue>> {
    let q = format!(
        "SELECT DISTINCT ?ot ?path ?page ?quote WHERE {{ GRAPH <{SOURCES_GRAPH}> {{
            ?n a <{OOP}FactSource> ; <{OOP}quote> ?quote ; <{OOP}objectText> ?ot ; <{PROV}wasDerivedFrom> ?d .
            {}
            {{ ?n <{RDF}subject> <{iri}> }} UNION {{ ?n <{RDF}object> <{iri}> }}
            ?d <{OOP}path> ?path . OPTIONAL {{ ?n <{OOP}page> ?page }} }}
          FILTER EXISTS {{ ?s ?p ?o }} }} ORDER BY ?path ?page ?quote",
        fact_of_node()
    );
    Ok(rows(graph, &q)?
        .iter()
        .map(|r| ConflictValue {
            value: text_of(r.get("ot")).unwrap_or_default(),
            document: text_of(r.get("path")).unwrap_or_default(),
            page: text_of(r.get("page")).and_then(|p| p.parse().ok()),
            quote: text_of(r.get("quote")).unwrap_or_default(),
        })
        .collect())
}
