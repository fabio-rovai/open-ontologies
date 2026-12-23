// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The triple count `onto_version` records describes the content it stores
//! (#530).
//!
//! `save_version` used to serialise the store and then count it, two separate
//! reads. A write that landed between them left a version whose count in
//! `onto_history` described a different graph from the one `onto_rollback`
//! restores: seen once as a version listed with 2,000 triples that restored
//! none. `save_version_with_hook` runs a write at exactly that point, so the
//! interleaving is reproduced every time rather than waited for.

use open_ontologies::graph::GraphStore;
use open_ontologies::ontology::OntologyService;
use open_ontologies::state::StateDb;
use oxigraph::io::RdfFormat;
use std::fmt::Write;
use std::sync::Arc;

fn db() -> StateDb {
    StateDb::open(std::path::Path::new(":memory:")).unwrap()
}

fn turtle(n: usize) -> String {
    let mut ttl = String::from("@prefix ex: <http://example.org/> .\n");
    for i in 0..n {
        writeln!(ttl, "ex:s{i} ex:p ex:o{i} .").unwrap();
    }
    ttl
}

/// What `onto_history` lists for `label`.
fn listed_count(db: &StateDb, label: &str) -> i64 {
    let history: serde_json::Value =
        serde_json::from_str(&OntologyService::list_versions(db).unwrap()).unwrap();
    history["versions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["label"] == label)
        .unwrap_or_else(|| panic!("{label} is not in the history: {history}"))["triple_count"]
        .as_i64()
        .unwrap()
}

/// What `onto_rollback` reports as restored for `label`.
fn restored_count(db: &StateDb, store: &Arc<GraphStore>, label: &str) -> i64 {
    let rollback: serde_json::Value =
        serde_json::from_str(&OntologyService::rollback_version(db, store, label).unwrap())
            .unwrap();
    rollback["triples_restored"].as_i64().unwrap()
}

/// The case from the issue: a version taken of an empty store while a load
/// of 2,000 triples lands.
#[test]
fn a_load_during_the_version_does_not_change_its_count() {
    let db = db();
    let store = Arc::new(GraphStore::new());
    let writer = Arc::clone(&store);

    let saved: serde_json::Value = serde_json::from_str(
        &OntologyService::save_version_with_hook(&db, &store, "before-load", || {
            assert_eq!(writer.load_turtle(&turtle(2000), None).unwrap(), 2000);
        })
        .unwrap(),
    )
    .unwrap();
    assert_eq!(store.triple_count(), 2000, "the load itself went through");

    let listed = listed_count(&db, "before-load");
    let restored = restored_count(&db, &store, "before-load");
    assert_eq!(
        (saved["triple_count"].as_i64().unwrap(), listed, restored),
        (0, 0, 0),
        "(onto_version, onto_history, onto_rollback) for a version of the empty store"
    );
    assert_eq!(store.triple_count(), 0, "rolling back to it empties the store");
}

/// The other direction: a version of 2,000 triples while the store is
/// cleared.
#[test]
fn a_clear_during_the_version_does_not_change_its_count() {
    let db = db();
    let store = Arc::new(GraphStore::new());
    store.load_turtle(&turtle(2000), None).unwrap();
    let writer = Arc::clone(&store);

    OntologyService::save_version_with_hook(&db, &store, "before-clear", || {
        writer.clear().unwrap();
    })
    .unwrap();
    assert_eq!(store.triple_count(), 0, "the clear itself went through");

    let listed = listed_count(&db, "before-clear");
    let restored = restored_count(&db, &store, "before-clear");
    assert_eq!(
        (listed, restored),
        (2000, 2000),
        "(onto_history, onto_rollback) for a version of 2,000 triples"
    );
    assert_eq!(store.triple_count(), 2000);
}

/// With nothing written during the version, the count is the number it has
/// always been, `GraphStore::triple_count`, on a store that holds a named
/// graph, inferred triples in the inference graph and derivation records in
/// the ledger, and rolling back restores that many.
#[test]
fn an_unchanged_store_is_counted_as_before() {
    let db = db();
    let store = Arc::new(GraphStore::new());
    store
        .load_content(
            "@prefix ex: <http://example.org/> .\n\
             @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n\
             ex:Dog rdfs:subClassOf ex:Animal .\n\
             ex:rex a ex:Dog .\n\
             ex:g { ex:Cat rdfs:subClassOf ex:Animal . ex:tom a ex:Cat . }\n",
            RdfFormat::TriG,
        )
        .unwrap();
    open_ontologies::reason::Reasoner::run_with_target(
        &store,
        "rdfs",
        true,
        open_ontologies::reason::InferenceTarget::Inferred,
    )
    .unwrap();
    let live = store.triple_count();
    let inferred = store
        .sparql_select_union(&format!(
            "SELECT ?s WHERE {{ GRAPH <{}> {{ ?s ?p ?o }} }}",
            open_ontologies::reason::INFERRED_GRAPH
        ))
        .unwrap();
    assert!(inferred.contains("rex"), "the reasoner wrote to the inference graph: {inferred}");

    OntologyService::save_version(&db, &store, "v1").unwrap();
    assert_eq!(listed_count(&db, "v1"), live as i64);
    assert_eq!(restored_count(&db, &store, "v1"), live as i64);
    assert_eq!(store.triple_count(), live);
}
