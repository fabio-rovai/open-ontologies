// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! What the documents report says about a fact that `apply` took out of the
//! store (#603).
//!
//! Neither way `apply` writes a change touches the sources graph, so the
//! record of where a removed fact came from stays. The report must still
//! describe the store: it counts the fact as removed and not kept, finds no
//! contradiction in it, and cites its sentence for nothing. The record is kept
//! so that a later change that puts the fact back finds its sentence again.
//! Every organisation and person here is invented.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use open_ontologies::documents::names::terms_namespace;
use open_ontologies::documents::resolve::ChunkCache;
use open_ontologies::documents::session;
use open_ontologies::documents::store;
use open_ontologies::documents::vocab::Vocabulary;
use open_ontologies::documents::{DEFAULT_BASE, store_report};
use open_ontologies::graph::GraphStore;
use open_ontologies::plan::Planner;
use open_ontologies::state::StateDb;
use serde_json::{Value, json};

const BRINDLE: &str = "http://example.org/data/brindle-works-ltd";
const ADA: &str = "http://example.org/data/ada-quill";
const BRAM: &str = "http://example.org/data/bram-oake";
const CHIEF: &str = "http://example.org/data/terms#chiefExecutive";
const ADA_SAYS: &str = "Ada Quill is the chief executive of Brindle Works Ltd.";
const BRAM_SAYS: &str = "Brindle Works Ltd named Bram Oake chief executive.";

/// A proposal with a blank node, which `apply` writes by reloading the store.
const RESTRICTION: &str = "<http://example.org/X> <http://www.w3.org/2000/01/rdf-schema#subClassOf> \
     [ a <http://www.w3.org/2002/07/owl#Restriction> ; \
     <http://www.w3.org/2002/07/owl#onProperty> <http://example.org/p> ; \
     <http://www.w3.org/2002/07/owl#minCardinality> 1 ] .\n";

struct Store {
    _dir: tempfile::TempDir,
    db: StateDb,
    graph: Arc<GraphStore>,
}

fn chief_executive(person: &str, quote: &str) -> Value {
    json!({"subject": "Brindle Works Ltd", "subject_type": "Company", "predicate": "chief executive",
           "object": person, "object_kind": "entity", "object_type": "Person",
           "single_valued": true, "quote": quote})
}

fn read(graph: &Arc<GraphStore>, path: &Path, fact: Value) {
    let opened = session::open(graph, &ChunkCache::new(), path).unwrap();
    let vocab = Vocabulary::load(graph, &terms_namespace(DEFAULT_BASE)).unwrap();
    store::add_chunk(
        graph,
        &vocab,
        DEFAULT_BASE,
        &opened.record,
        &opened.extracted.chunks[0],
        &[fact],
    )
    .unwrap();
}

/// Two documents that name two chief executives of one company.
fn two_documents() -> Store {
    let dir = tempfile::tempdir().unwrap();
    let write = |name: &str, text: &str| -> PathBuf {
        let p = dir.path().join(name);
        std::fs::write(&p, text).unwrap();
        p
    };
    let minutes = write("minutes.txt", ADA_SAYS);
    let release = write("release.txt", BRAM_SAYS);
    let graph = Arc::new(GraphStore::new());
    read(&graph, &minutes, chief_executive("Ada Quill", ADA_SAYS));
    read(&graph, &release, chief_executive("Bram Oake", BRAM_SAYS));
    let db = StateDb::open(&dir.path().join("state.db")).unwrap();
    Store {
        _dir: dir,
        db,
        graph,
    }
}

fn line(s: &str, p: &str, o: &str) -> String {
    format!("<{s}> <{p}> <{o}> .")
}

/// Plan and apply the store's default graph without `drop` and with `add`,
/// and return the strategy `apply` used.
fn apply(s: &Store, drop: &str, add: &str) -> String {
    let current = s.graph.serialize_selected(&[], "ntriples").unwrap();
    let mut proposal: String = current
        .lines()
        .filter(|l| l.trim() != drop)
        .map(|l| format!("{l}\n"))
        .collect();
    proposal.push_str(add);
    Planner::new(s.db.clone(), s.graph.clone())
        .plan(&proposal)
        .unwrap();
    let applied: Value = serde_json::from_str(
        &Planner::new(s.db.clone(), s.graph.clone())
            .apply("safe")
            .unwrap(),
    )
    .unwrap();
    applied["strategy"].as_str().unwrap().to_string()
}

fn holds(s: &Store, triple: &str) -> bool {
    let q = format!("ASK {{ {} }}", triple.trim_end_matches(" ."));
    s.graph.sparql_select(&q).unwrap().contains("true")
}

fn facts_by_file(report: &Value, key: &str) -> Vec<(String, u64)> {
    report["documents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| {
            let name = Path::new(d["path"].as_str().unwrap())
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned();
            (name, d[key].as_u64().unwrap())
        })
        .collect()
}

fn pairs(v: &[(&str, u64)]) -> Vec<(String, u64)> {
    v.iter().map(|(n, c)| (n.to_string(), *c)).collect()
}

/// Bram Oake out by `apply`, through a delta and through a reload.
fn with_bram_removed(check: impl Fn(&Store)) {
    for (add, strategy) in [("", "delta"), (RESTRICTION, "reload")] {
        let s = two_documents();
        let bram = line(BRINDLE, CHIEF, BRAM);
        assert!(holds(&s, &bram));
        assert_eq!(apply(&s, &bram, add), strategy);
        assert!(
            !holds(&s, &bram),
            "{strategy}: the fact is still in the store"
        );
        check(&s);
    }
}

#[test]
fn before_apply_both_facts_are_kept_and_contradict() {
    let s = two_documents();
    let report = store_report(&s.graph).unwrap();
    assert_eq!(report["kept"], 2);
    assert_eq!(report["removed"], 0);
    assert_eq!(report["conflicts"].as_array().unwrap().len(), 1);
    assert_eq!(
        facts_by_file(&report, "facts"),
        pairs(&[("minutes.txt", 1), ("release.txt", 1)])
    );
}

#[test]
fn a_fact_apply_removed_is_counted_as_removed_and_not_kept() {
    with_bram_removed(|s| {
        let report = store_report(&s.graph).unwrap();
        assert_eq!(report["kept"], 1, "{report}");
        assert_eq!(store::kept(&s.graph).unwrap(), 1);
        assert_eq!(report["removed"], 1, "{report}");
        assert_eq!(
            facts_by_file(&report, "facts"),
            pairs(&[("minutes.txt", 1), ("release.txt", 0)])
        );
        assert_eq!(
            facts_by_file(&report, "removed"),
            pairs(&[("minutes.txt", 0), ("release.txt", 1)])
        );
        let summary = report["summary"].as_str().unwrap();
        assert!(
            summary.contains("Kept 1 fact, with the sentence it came from. 1 fact read from them is no longer in the store."),
            "{summary}"
        );
    });
}

#[test]
fn a_fact_apply_removed_is_in_no_contradiction() {
    with_bram_removed(|s| {
        assert!(store::conflicts(&s.graph).unwrap().is_empty());
        let report = store_report(&s.graph).unwrap();
        assert!(
            report["conflicts"].as_array().unwrap().is_empty(),
            "{report}"
        );
        let summary = report["summary"].as_str().unwrap();
        assert!(
            summary.ends_with("Found no contradictions.") && !summary.contains("Bram Oake"),
            "{summary}"
        );
    });
}

#[test]
fn a_fact_apply_removed_is_not_cited() {
    with_bram_removed(|s| {
        assert!(store::sources_naming(&s.graph, BRAM).unwrap().is_empty());
        let ada: Vec<String> = store::sources_naming(&s.graph, ADA)
            .unwrap()
            .into_iter()
            .map(|v| v.quote)
            .collect();
        assert_eq!(ada, [ADA_SAYS]);
    });
}

#[test]
fn a_fact_apply_removed_is_not_a_predicate_in_use() {
    with_bram_removed(|s| {
        let report = store_report(&s.graph).unwrap();
        let chief = &report["predicates"][0];
        assert_eq!(chief["iri"], CHIEF);
        assert_eq!(chief["facts"], 1, "{report}");
    });
}

#[test]
fn a_fact_put_back_is_kept_again_with_its_sentence() {
    let s = two_documents();
    let bram = line(BRINDLE, CHIEF, BRAM);
    apply(&s, &bram, "");
    apply(&s, "", &format!("{bram}\n"));
    assert!(holds(&s, &bram));
    let report = store_report(&s.graph).unwrap();
    assert_eq!(report["kept"], 2, "{report}");
    assert_eq!(report["removed"], 0, "{report}");
    assert_eq!(report["conflicts"].as_array().unwrap().len(), 1);
    let cited: Vec<String> = store::sources_naming(&s.graph, BRAM)
        .unwrap()
        .into_iter()
        .map(|v| v.quote)
        .collect();
    assert_eq!(cited, [BRAM_SAYS]);
}
