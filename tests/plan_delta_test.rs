// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! `plan` must see the ABox, and `apply` must write a delta rather than
//! clearing the store.
//!
//! The secondary findings on #91. `plan()` only ever queried `?c a owl:Class`
//! and `?p a owl:{Object,Datatype}Property`, so instance data was invisible to
//! it — while `apply()` did `graph.clear()` + `load_turtle(new_turtle)`, which
//! deleted that same invisible instance data wholesale. A plan that cannot
//! mention what an apply destroys is not a plan.

use open_ontologies::graph::{GraphStore, SOURCES_GRAPH};
use open_ontologies::plan::Planner;
use open_ontologies::reason::{INFERRED_GRAPH, InferenceTarget, Reasoner};
use open_ontologies::state::StateDb;
use std::sync::Arc;

fn setup() -> (tempfile::TempDir, StateDb, Arc<GraphStore>) {
    let tmp = tempfile::tempdir().unwrap();
    let db = StateDb::open(&tmp.path().join("state.db")).unwrap();
    (tmp, db, Arc::new(GraphStore::new()))
}

fn json(s: &str) -> serde_json::Value {
    serde_json::from_str(s).unwrap()
}

fn strs(v: &serde_json::Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect()
}

const WITH_TWO_INDIVIDUALS: &str = r#"
    @prefix owl: <http://www.w3.org/2002/07/owl#> .
    @prefix ex: <http://example.org/> .
    ex:Persona a owl:Class .
    ex:ana a ex:Persona .
    ex:beto a ex:Persona .
"#;

#[test]
fn plan_reports_added_individuals() {
    let (_t, db, graph) = setup();
    graph
        .load_turtle(
            r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:Persona a owl:Class .
        ex:ana a ex:Persona .
    "#,
            None,
        )
        .unwrap();

    let plan = json(&Planner::new(db, graph).plan(WITH_TWO_INDIVIDUALS).unwrap());
    let added = strs(&plan["added_individuals"]);
    assert_eq!(added, vec!["http://example.org/beto".to_string()]);
    assert!(strs(&plan["removed_individuals"]).is_empty());
}

#[test]
fn plan_reports_individuals_an_apply_would_destroy() {
    let (_t, db, graph) = setup();
    graph.load_turtle(WITH_TWO_INDIVIDUALS, None).unwrap();

    // Proposed Turtle carries the TBox but drops the instance data — exactly
    // the case where the old plan output said "no changes" and apply then
    // deleted both individuals.
    let tbox_only = r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:Persona a owl:Class .
    "#;

    let plan = json(&Planner::new(db, graph).plan(tbox_only).unwrap());
    let mut removed = strs(&plan["removed_individuals"]);
    removed.sort();
    assert_eq!(
        removed,
        vec![
            "http://example.org/ana".to_string(),
            "http://example.org/beto".to_string()
        ]
    );
    assert_ne!(
        plan["risk_score"].as_str().unwrap(),
        "low",
        "dropping instance data is not a low-risk change: {plan}"
    );
}

#[test]
fn plan_reports_the_triple_level_delta() {
    let (_t, db, graph) = setup();
    graph
        .load_turtle(
            r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:Persona a owl:Class .
        ex:ana a ex:Persona .
    "#,
            None,
        )
        .unwrap();

    let plan = json(&Planner::new(db, graph).plan(WITH_TWO_INDIVIDUALS).unwrap());
    assert_eq!(plan["triple_delta"]["insertions"], 1);
    assert_eq!(plan["triple_delta"]["deletions"], 0);
}

#[test]
fn apply_writes_a_delta_instead_of_clearing_the_store() {
    let (_t, db, graph) = setup();
    graph
        .load_turtle(
            r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:Persona a owl:Class .
        ex:ana a ex:Persona .
    "#,
            None,
        )
        .unwrap();

    Planner::new(db.clone(), graph.clone())
        .plan(WITH_TWO_INDIVIDUALS)
        .unwrap();
    let applied = json(
        &Planner::new(db.clone(), graph.clone())
            .apply("safe")
            .unwrap(),
    );

    assert_eq!(applied["strategy"], "delta");
    assert_eq!(applied["triples_inserted"], 1);
    assert_eq!(applied["triples_deleted"], 0);

    // And the store really is the proposed state.
    let ask = "ASK { <http://example.org/beto> a <http://example.org/Persona> }";
    assert!(graph.sparql_select(ask).unwrap().contains("true"));
    assert_eq!(graph.triple_count(), 3);
}

#[test]
fn apply_deletes_individuals_absent_from_the_proposed_turtle() {
    let (_t, db, graph) = setup();
    graph.load_turtle(WITH_TWO_INDIVIDUALS, None).unwrap();

    let tbox_only = r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:Persona a owl:Class .
    "#;
    Planner::new(db.clone(), graph.clone()).plan(tbox_only).unwrap();
    let applied = json(&Planner::new(db.clone(), graph.clone()).apply("safe").unwrap());

    assert_eq!(applied["triples_deleted"], 2);
    assert_eq!(graph.triple_count(), 1);
}

#[test]
fn apply_falls_back_to_reload_when_blank_nodes_are_involved() {
    let (_t, db, graph) = setup();
    graph
        .load_turtle(
            r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:Persona a owl:Class .
    "#,
            None,
        )
        .unwrap();

    // An anonymous restriction: blank-node labels are store-local, so a
    // triple-set difference over them is meaningless and DELETE DATA /
    // INSERT DATA cannot carry them at all.
    let with_restriction = r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
        @prefix ex: <http://example.org/> .
        ex:Persona a owl:Class .
        ex:Padre a owl:Class ; rdfs:subClassOf [
            a owl:Restriction ;
            owl:onProperty ex:tieneHijo ;
            owl:minCardinality 1
        ] .
    "#;

    Planner::new(db.clone(), graph.clone()).plan(with_restriction).unwrap();
    let applied = json(&Planner::new(db.clone(), graph.clone()).apply("safe").unwrap());

    assert_eq!(applied["strategy"], "reload");
    assert_eq!(applied["ok"], true);
    let ask = "ASK { <http://example.org/Padre> a <http://www.w3.org/2002/07/owl#Class> }";
    assert!(graph.sparql_select(ask).unwrap().contains("true"));
}

/// Where each fact read from a document came from is in the sources graph. The
/// proposed Turtle can't carry it, so a reload must leave it alone, as a delta does.
#[test]
fn a_reload_keeps_the_sources_graph() {
    let store = format!(
        r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:Persona a owl:Class .
        ex:Old a owl:Class .
        <http://example.org/graph/other> {{ ex:Other a owl:Class . }}
        <{SOURCES_GRAPH}> {{ ex:fact1 ex:quote "Ada leads Brindle" . }}
    "#
    );
    let with_restriction = r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
        @prefix ex: <http://example.org/> .
        ex:Persona a owl:Class ; rdfs:subClassOf [
            a owl:Restriction ;
            owl:onProperty ex:tieneHijo ;
            owl:minCardinality 1
        ] .
    "#;
    for mode in ["safe", "migrate"] {
        let (_t, db, graph) = setup();
        graph.load_content(&store, oxigraph::io::RdfFormat::TriG).unwrap();

        Planner::new(db.clone(), graph.clone())
            .plan(with_restriction)
            .unwrap();
        let applied = json(
            &Planner::new(db.clone(), graph.clone())
                .apply(mode)
                .unwrap(),
        );

        assert_eq!(applied["strategy"], "reload", "{mode}: {applied}");
        let source = format!(
            "GRAPH <{SOURCES_GRAPH}> {{ <http://example.org/fact1> ?p \"Ada leads Brindle\" }}"
        );
        assert!(asks(&graph, &source), "{mode}: the source is gone");
        for gone in [
            "<http://example.org/Old> a <http://www.w3.org/2002/07/owl#Class>",
            "GRAPH <http://example.org/graph/other> { ?s ?p ?o }",
        ] {
            assert!(!asks(&graph, gone), "{mode}: still there: {gone}");
        }
    }
}

fn plan_and_apply(
    db: &StateDb,
    graph: &Arc<GraphStore>,
    proposed: &str,
) -> (serde_json::Value, serde_json::Value) {
    let plan = json(
        &Planner::new(db.clone(), graph.clone())
            .plan(proposed)
            .unwrap(),
    );
    let applied = json(
        &Planner::new(db.clone(), graph.clone())
            .apply("safe")
            .unwrap(),
    );
    (plan, applied)
}

fn asks(graph: &GraphStore, pattern: &str) -> bool {
    graph
        .sparql_select(&format!("ASK {{ {pattern} }}"))
        .unwrap()
        .contains("true")
}

/// A TriG or N-Quads load puts triples in named graphs. The plan reads every
/// graph, so the delete has to reach every graph as well: `DELETE DATA` without
/// a `GRAPH` left them all in place under a result that said they were gone.
#[test]
fn apply_deletes_triples_held_in_named_graphs() {
    let (_t, db, graph) = setup();
    graph
        .load_content(
            r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:staff { ex:Persona a owl:Class . ex:ana a ex:Persona . ex:beto a ex:Persona . }
        ex:leavers { ex:beto a ex:Persona . }
    "#,
            oxigraph::io::RdfFormat::TriG,
        )
        .unwrap();

    let (plan, applied) = plan_and_apply(
        &db,
        &graph,
        r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:Persona a owl:Class .
        ex:ana a ex:Persona .
    "#,
    );

    // One triple, whichever graphs repeat it: the counts are of triples.
    assert_eq!(plan["triple_delta"]["deletions"], 1, "{plan}");
    assert_eq!(applied["strategy"], "delta", "{applied}");
    assert_eq!(applied["triples_deleted"], 1, "{applied}");
    let ana = "<http://example.org/ana> ?p ?o";
    let beto = "<http://example.org/beto> ?p ?o";
    assert!(
        !asks(&graph, &format!("GRAPH ?g {{ {beto} }}")),
        "beto outlived the apply"
    );
    assert!(
        asks(
            &graph,
            &format!("GRAPH <http://example.org/staff> {{ {ana} }}")
        ),
        "a triple the change keeps stays in its graph"
    );
    assert_eq!(graph.triple_count(), 2);
}

const CHAIN: &str = r#"
    @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
    @prefix ex: <http://example.org/> .
    ex:Puppy rdfs:subClassOf ex:Dog .
    ex:Dog rdfs:subClassOf ex:Animal .
"#;

const PUPPY_IS_AN_ANIMAL: &str = "<http://example.org/Puppy> \
    <http://www.w3.org/2000/01/rdf-schema#subClassOf> <http://example.org/Animal>";

/// [`CHAIN`], with its one conclusion kept in the inference graph.
fn reasoned_chain() -> (tempfile::TempDir, StateDb, Arc<GraphStore>) {
    let (t, db, graph) = setup();
    graph.load_turtle(CHAIN, None).unwrap();
    Reasoner::run_with_target(&graph, "rdfs", true, InferenceTarget::Inferred).unwrap();
    assert!(asks(
        &graph,
        &format!("GRAPH <{INFERRED_GRAPH}> {{ {PUPPY_IS_AN_ANIMAL} }}")
    ));
    (t, db, graph)
}

#[test]
fn apply_deletes_a_conclusion_whose_premise_it_removes() {
    let (_t, db, graph) = reasoned_chain();
    let (_, applied) = plan_and_apply(
        &db,
        &graph,
        r#"
        @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
        @prefix ex: <http://example.org/> .
        ex:Puppy rdfs:subClassOf ex:Dog .
    "#,
    );
    assert_eq!(applied["triples_deleted"], 2, "{applied}");
    assert_eq!(
        graph.triple_count(),
        1,
        "the premise and its conclusion are both gone"
    );
}

/// A triple held only in the inference graph was never stated, and `save`
/// leaves it out of a triple format. A proposal that states it has to insert
/// it, or the statement is missing from the saved file.
#[test]
fn apply_states_a_triple_the_store_had_only_inferred() {
    let (_t, db, graph) = reasoned_chain();
    let proposed = format!("{CHAIN}\n{PUPPY_IS_AN_ANIMAL} .");
    let (plan, applied) = plan_and_apply(&db, &graph, &proposed);
    assert_eq!(plan["triple_delta"]["insertions"], 1, "{plan}");
    assert_eq!(applied["triples_inserted"], 1, "{applied}");
    let saved = graph.serialize("ntriples").unwrap();
    assert!(saved.contains(PUPPY_IS_AN_ANIMAL), "{saved}");
}
