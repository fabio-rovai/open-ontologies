// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The sources graph is out of the reasoner's way, and out of SHACL's.
//!
//! Facts read from documents are plain triples in the default graph, so
//! `query`, `reason` and `shacl` see them unchanged. Where each one came from
//! lives in `https://open-ontologies.org/graph/sources`. Before that graph
//! existed, every whole-store reader read every named graph: the owl-rl rules
//! and the owl-dl tableau through the store's triples, and SHACL through the
//! union. A source node written with `rdf:subject` then put the store outside
//! OWL 2 DL, so `consistent: true` was withheld, and a typed node in it was
//! validated as data. Each case below is run twice, once with the triples in
//! the sources graph, which must not be read, and once in another named graph,
//! which must, so the exclusion is shown to be of that graph alone.

use std::sync::Arc;

use open_ontologies::graph::{GraphStore, SOURCES_GRAPH};
use open_ontologies::reason::Reasoner;
use open_ontologies::shacl::ShaclValidator;
use oxigraph::io::RdfFormat;
use serde_json::Value;

const OTHER_GRAPH: &str = "https://example.org/graph/other";

/// A consistent ontology and fact in the default graph, and in `graph` a
/// source node and a typing that clashes with the default graph's.
fn store(graph: &str) -> Arc<GraphStore> {
    let trig = format!(
        r#"
@prefix : <https://example.org/co#> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix prov: <http://www.w3.org/ns/prov#> .
@prefix oop: <https://open-ontologies.org/provenance#> .
:Company a owl:Class . :Person a owl:Class . :Company owl:disjointWith :Person .
:chiefExecutive a owl:ObjectProperty .
:brindle a :Company ; :chiefExecutive :ada . :ada a :Person .
<{graph}> {{
  <https://open-ontologies.org/provenance/fact/1> a oop:FactSource ;
      rdf:subject :brindle ; rdf:predicate :chiefExecutive ; rdf:object :ada ;
      oop:quote "Ada Quill has led Brindle Works since 2019" ;
      prov:wasDerivedFrom <https://open-ontologies.org/provenance/document/1> .
  :ada a :Company .
}}
"#
    );
    let g = Arc::new(GraphStore::new());
    g.load_content(&trig, RdfFormat::TriG).unwrap();
    g
}

fn reason(g: &Arc<GraphStore>, profile: &str) -> Value {
    serde_json::from_str(&Reasoner::run(g, profile, false).unwrap()).unwrap()
}

#[test]
fn owl_rl_does_not_read_the_sources_graph() {
    let clean = reason(&store(SOURCES_GRAPH), "owl-rl");
    assert_ne!(clean["inconsistency"]["found"], true, "{clean}");
    assert_eq!(
        clean["initial_triples"], 7,
        "only the default graph is read: {clean}"
    );
    let other = reason(&store(OTHER_GRAPH), "owl-rl");
    assert_eq!(
        other["inconsistency"]["found"], true,
        "another named graph is still read: {other}"
    );
}

#[test]
fn owl_dl_does_not_read_the_sources_graph() {
    let clean = reason(&store(SOURCES_GRAPH), "owl-dl");
    assert_eq!(clean["consistent"], true, "{clean}");
    assert_eq!(
        clean["owl2_dl"]["in_owl2_dl"], true,
        "the source node's rdf:subject is not read: {clean}"
    );
    let other = reason(&store(OTHER_GRAPH), "owl-dl");
    assert_ne!(
        other["consistent"], true,
        "another named graph is still read: {other}"
    );
}

#[test]
fn shacl_does_not_validate_the_sources_graph() {
    let shapes = r#"
@prefix : <https://example.org/co#> .
@prefix sh: <http://www.w3.org/ns/shacl#> .
:CompanyShape a sh:NodeShape ; sh:targetClass :Company ;
  sh:property [ sh:path :chiefExecutive ; sh:minCount 1 ] .
"#;
    let run = |g: &Arc<GraphStore>| -> Value {
        serde_json::from_str(&ShaclValidator::validate(g, shapes).unwrap()).unwrap()
    };
    let clean = run(&store(SOURCES_GRAPH));
    assert_eq!(clean["conforms"], true, "{clean}");
    assert_eq!(clean["focus_nodes"], 1);
    let other = run(&store(OTHER_GRAPH));
    assert_eq!(
        other["conforms"], false,
        "another named graph is still validated: {other}"
    );
}

#[test]
fn the_sources_graph_is_still_there_for_a_query_that_names_it_and_for_a_dataset_save() {
    let g = store(SOURCES_GRAPH);
    let q = format!(
        "SELECT ?q WHERE {{ GRAPH <{SOURCES_GRAPH}> {{ ?s <https://open-ontologies.org/provenance#quote> ?q }} }}"
    );
    let rows: Value = serde_json::from_str(&g.sparql_select(&q).unwrap()).unwrap();
    assert_eq!(rows["results"].as_array().unwrap().len(), 1);
    let union: Value = serde_json::from_str(
        &g.sparql_select_union(
            "SELECT ?q WHERE { ?s <https://open-ontologies.org/provenance#quote> ?q }",
        )
        .unwrap(),
    )
    .unwrap();
    assert!(
        union["results"].as_array().unwrap().is_empty(),
        "the union a tool reads leaves it out"
    );
    assert!(
        g.serialize("trig").unwrap().contains(SOURCES_GRAPH),
        "a TriG save keeps it"
    );
    assert!(
        g.all_triples()
            .unwrap()
            .iter()
            .all(|(_, p, _)| !p.contains("provenance#quote")),
        "all_triples leaves it out"
    );
}

/// A triple format cannot say which graph a triple was in, so a Turtle save
/// that flattened the sources graph would publish each source record as a
/// statement about the world, and reloading it would put `rdf:subject` back
/// in the reasoner's way. It is left out, as the inferred graph is; another
/// named graph is still flattened in, as before.
#[test]
fn a_triple_format_save_leaves_the_sources_graph_out_and_a_dataset_save_keeps_it() {
    let quote = "Ada Quill has led Brindle Works since 2019";
    let sourced = store(SOURCES_GRAPH);
    let turtle = sourced.serialize("turtle").unwrap();
    assert!(!turtle.contains(quote), "{turtle}");
    assert!(turtle.contains("chiefExecutive"), "{turtle}");
    assert!(!sourced.serialize("ntriples").unwrap().contains(quote));
    assert!(sourced.serialize("trig").unwrap().contains(quote));
    assert!(sourced.serialize("nquads").unwrap().contains(quote));

    let other = store(OTHER_GRAPH);
    assert!(other.serialize("turtle").unwrap().contains(quote));

    // `serialize_selected` writes the default graph and the graphs named.
    let facts = other.serialize_selected(&[], "turtle").unwrap();
    assert!(
        !facts.contains(quote) && facts.contains("chiefExecutive"),
        "{facts}"
    );
    let both = sourced
        .serialize_selected(&[SOURCES_GRAPH], "trig")
        .unwrap();
    assert!(
        both.contains(quote) && both.contains(SOURCES_GRAPH),
        "{both}"
    );
    assert!(
        !other
            .serialize_selected(&[SOURCES_GRAPH], "trig")
            .unwrap()
            .contains(quote)
    );
}
