// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Studio's graph view draws an ontology written in plain RDFS (#440).
//!
//! The GRAPH tab asked for `?c a owl:Class` and for properties typed
//! `owl:ObjectProperty` or `owl:DatatypeProperty`, so a vocabulary that
//! declares `rdfs:Class` and `rdf:Property` loaded, counted its triples in the
//! footer, and drew nothing ("No classes in the store."); the instance search
//! found nobody either. The queries live in `studio/src/lib/graph-queries.json`
//! and the component imports that file, so this test runs the exact strings
//! the Studio sends, through the engine, over the issue's repro. CI only
//! type-checks the Studio, so this is the check that runs there.

use open_ontologies::graph::GraphStore;
use serde_json::Value;

const QUERIES: &str = include_str!("../studio/src/lib/graph-queries.json");

const RDFS_ONTOLOGY: &str = r#"
@prefix ex: <http://example.org/> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

ex:Vehicle a rdfs:Class .
ex:Car a rdfs:Class ; rdfs:subClassOf ex:Vehicle .
ex:Person a rdfs:Class .
ex:drives a rdf:Property ; rdfs:domain ex:Person ; rdfs:range ex:Car .
ex:alice a ex:Person ; ex:drives ex:car1 .
ex:car1 a ex:Car .

ex:Celsius a rdfs:Datatype, rdfs:Class .
ex:note a owl:AnnotationProperty, rdf:Property .
"#;

const EX: &str = "http://example.org/";

fn query(name: &str) -> String {
    let all: Value = serde_json::from_str(QUERIES).expect("graph-queries.json parses");
    all[name].as_str().unwrap_or_else(|| panic!("graph-queries.json has no {name:?}")).to_string()
}

/// Each row as `variable -> N-Triples term`, the shape `/api/query` returns.
fn rows(q: &str) -> Vec<serde_json::Map<String, Value>> {
    let g = GraphStore::new();
    g.load_turtle(RDFS_ONTOLOGY, None).expect("repro parses");
    let out: Value = serde_json::from_str(&g.sparql_select(q).expect("query runs")).unwrap();
    out["results"]
        .as_array()
        .expect("results is an array of rows")
        .iter()
        .map(|r| r.as_object().unwrap().clone())
        .collect()
}

fn ex(local: &str) -> String {
    format!("<{EX}{local}>")
}

fn column(rows: &[serde_json::Map<String, Value>], var: &str) -> Vec<String> {
    let mut v: Vec<String> =
        rows.iter().filter_map(|r| r.get(var)?.as_str().map(str::to_string)).collect();
    v.sort();
    v.dedup();
    v
}

#[test]
fn rdfs_classes_are_classes() {
    assert_eq!(
        column(&rows(&query("classes")), "c"),
        vec![ex("Car"), ex("Person"), ex("Vehicle")],
        "every rdfs:Class, and not the datatype also typed rdfs:Class"
    );
}

#[test]
fn rdfs_subclass_edges_are_drawn() {
    let sub = rows(&query("sub"));
    assert!(
        sub.iter().any(|r| r["s"] == ex("Car") && r["o"] == ex("Vehicle")),
        "{sub:?}"
    );
}

#[test]
fn an_rdf_property_is_a_property_and_an_annotation_property_is_not() {
    let props = rows(&query("props"));
    assert_eq!(column(&props, "p"), vec![ex("drives")], "{props:?}");
    assert_eq!(
        column(&props, "t"),
        vec!["<http://www.w3.org/1999/02/22-rdf-syntax-ns#Property>".to_string()]
    );
    let dr = rows(&query("domRange"));
    assert!(dr.iter().any(|r| r["p"] == ex("drives") && r["k"] == "\"d\"" && r["c"] == ex("Person")), "{dr:?}");
    assert!(dr.iter().any(|r| r["p"] == ex("drives") && r["k"] == "\"r\"" && r["c"] == ex("Car")), "{dr:?}");
}

#[test]
fn the_instance_search_finds_individuals_of_rdfs_classes() {
    for (term, expected) in [("car1", ex("car1")), ("alice", ex("alice"))] {
        let q = query("instanceSearch").replace("{{TERM}}", term);
        assert_eq!(column(&rows(&q), "n"), vec![expected], "search {term:?}");
    }
}
