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
use super::vocab::{OOP, OWL, Vocabulary, iri_of, rows, text_of};
use crate::graph::{GraphStore, SOURCES_GRAPH};

const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const PROV: &str = "http://www.w3.org/ns/prov#";
const XSD: &str = "http://www.w3.org/2001/XMLSchema#";
const NODE: &str = "https://open-ontologies.org/provenance/";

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
pub fn add_chunk(
    graph: &Arc<GraphStore>,
    vocab: &Vocabulary,
    base: &str,
    record: &DocumentRecord,
    chunk: &Chunk,
    facts: &[Value],
) -> anyhow::Result<ChunkOutcome> {
    let _w = lock();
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
            Ok(acc) => {
                let view = fact_view(&acc, &id, record, chunk);
                let n = node(&format!(
                    "{NODE}fact/{}",
                    short_hash(&[&record.sha256, &id, &view.triple.join(" "), &acc.fact.quote])
                ));
                push_source(&mut sources, &n, &a, &doc, &id, chunk, &acc, &view);
                defaults.extend(acc.asserts.iter().cloned());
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
    t(
        oop("singleValued"),
        Term::Literal(Literal::new_typed_literal(
            f.single_valued.to_string(),
            node(&format!("{XSD}boolean")),
        )),
    );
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
}

pub const BASIS_ONTOLOGY: &str = "owl:FunctionalProperty in the ontology";
pub const BASIS_EXTRACTOR: &str = "single_valued from the extractor";

struct Source {
    subject: String,
    predicate: String,
    /// The value a conflict compares: the IRI of an entity, the normalised
    /// text of a value.
    key: String,
    subject_text: String,
    predicate_text: String,
    object_text: String,
    quote: String,
    document: String,
    page: Option<u32>,
    single_valued: bool,
}

fn sources(graph: &Arc<GraphStore>) -> anyhow::Result<Vec<Source>> {
    let q = format!(
        "SELECT ?s ?p ?o ?quote ?path ?page ?sv ?st ?pt ?ot WHERE {{ GRAPH <{SOURCES_GRAPH}> {{
            ?n a <{OOP}FactSource> ; <{RDF}subject> ?s ; <{RDF}predicate> ?p ; <{RDF}object> ?o ;
               <{OOP}quote> ?quote ; <{PROV}wasDerivedFrom> ?d ; <{OOP}singleValued> ?sv ;
               <{OOP}subjectText> ?st ; <{OOP}predicateText> ?pt ; <{OOP}objectText> ?ot .
            ?d <{OOP}path> ?path .
            OPTIONAL {{ ?n <{OOP}page> ?page }} }} }}"
    );
    let mut out = Vec::new();
    for r in rows(graph, &q)? {
        let (Some(subject), Some(predicate)) = (iri_of(r.get("s")), iri_of(r.get("p"))) else {
            continue;
        };
        let key = match r.get("o") {
            Some(Term::NamedNode(n)) => format!("<{}>", n.as_str()),
            Some(Term::Literal(l)) => format!("\"{}", normalise_label(l.value())),
            _ => continue,
        };
        out.push(Source {
            subject,
            predicate,
            key,
            subject_text: text_of(r.get("st")).unwrap_or_default(),
            predicate_text: text_of(r.get("pt")).unwrap_or_default(),
            object_text: text_of(r.get("ot")).unwrap_or_default(),
            quote: text_of(r.get("quote")).unwrap_or_default(),
            document: text_of(r.get("path")).unwrap_or_default(),
            page: text_of(r.get("page")).and_then(|p| p.parse().ok()),
            single_valued: text_of(r.get("sv")).as_deref() == Some("true"),
        });
    }
    Ok(out)
}

/// The contradictions the store holds: one subject, one single-valued
/// predicate, and two or more different objects from different quotes.
///
/// A direct check, not OWL: declaring the property functional and reasoning
/// would make two people one person rather than report that two documents
/// disagree. Single-valued comes from `owl:FunctionalProperty` in the store,
/// or else from the extractor's `single_valued` on any of the facts.
pub fn conflicts(graph: &Arc<GraphStore>) -> anyhow::Result<Vec<Conflict>> {
    let functional: BTreeSet<String> = rows(
        graph,
        &format!("SELECT ?p WHERE {{ ?p a <{OWL}FunctionalProperty> }}"),
    )?
    .iter()
    .filter_map(|r| iri_of(r.get("p")))
    .collect();
    let mut groups: BTreeMap<(String, String), Vec<Source>> = BTreeMap::new();
    for s in sources(graph)? {
        groups
            .entry((s.subject.clone(), s.predicate.clone()))
            .or_default()
            .push(s);
    }
    let mut out = Vec::new();
    for ((_, predicate), group) in groups {
        let basis = if functional.contains(&predicate) {
            BASIS_ONTOLOGY
        } else if group.iter().any(|s| s.single_valued) {
            BASIS_EXTRACTOR
        } else {
            continue;
        };
        let differ = group.iter().any(|x| {
            group
                .iter()
                .any(|y| x.key != y.key && normalise(&x.quote).text != normalise(&y.quote).text)
        });
        if !differ {
            continue;
        }
        let mut values: Vec<ConflictValue> = Vec::new();
        let mut ordered: Vec<&Source> = group.iter().collect();
        ordered.sort_by(|x, y| {
            (&x.key, &x.document, x.page, &x.quote).cmp(&(&y.key, &y.document, y.page, &y.quote))
        });
        for s in ordered {
            let v = ConflictValue {
                value: s.object_text.clone(),
                document: s.document.clone(),
                page: s.page,
                quote: s.quote.clone(),
            };
            if !values.contains(&v) {
                values.push(v);
            }
        }
        out.push(Conflict {
            subject: group[0].subject_text.clone(),
            predicate: group[0].predicate_text.clone(),
            basis: basis.to_string(),
            values,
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
        "SELECT (COUNT(?n) AS ?c) WHERE {{ GRAPH <{SOURCES_GRAPH}> {{ ?n a <{OOP}FactSource> }} }}"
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
    let q = format!(
        "SELECT ?d (COUNT(?n) AS ?c) WHERE {{ GRAPH <{SOURCES_GRAPH}> {{ ?n a <{OOP}FactSource> ; <{PROV}wasDerivedFrom> ?d }} }} GROUP BY ?d"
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

/// The sources of the facts about `iri`, as subject or object, for a check
/// that names it.
pub fn sources_naming(graph: &Arc<GraphStore>, iri: &str) -> anyhow::Result<Vec<ConflictValue>> {
    let q = format!(
        "SELECT DISTINCT ?ot ?path ?page ?quote WHERE {{ GRAPH <{SOURCES_GRAPH}> {{
            ?n a <{OOP}FactSource> ; <{OOP}quote> ?quote ; <{OOP}objectText> ?ot ; <{PROV}wasDerivedFrom> ?d .
            {{ ?n <{RDF}subject> <{iri}> }} UNION {{ ?n <{RDF}object> <{iri}> }}
            ?d <{OOP}path> ?path . OPTIONAL {{ ?n <{OOP}page> ?page }} }} }} ORDER BY ?path ?page ?quote"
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
