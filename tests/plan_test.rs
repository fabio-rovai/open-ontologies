// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

use open_ontologies::graph::GraphStore;
use open_ontologies::plan::Planner;
use open_ontologies::monitor::Monitor;
use open_ontologies::state::StateDb;
use std::sync::Arc;
use tempfile::NamedTempFile;

fn setup() -> (StateDb, Arc<GraphStore>) {
    let tmp = NamedTempFile::new().unwrap();
    let path = tmp.path().to_path_buf();
    std::mem::forget(tmp);
    let db = StateDb::open(&path).unwrap();
    let graph = Arc::new(GraphStore::new());
    (db, graph)
}

#[test]
fn test_plan_additions_only() {
    let (db, graph) = setup();

    let new_turtle = r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
        @prefix ex: <http://example.org/> .
        ex:Dog a owl:Class ; rdfs:label "Dog" .
        ex:Cat a owl:Class ; rdfs:label "Cat" .
    "#;

    let planner = Planner::new(db, graph);
    let plan = planner.plan(new_turtle).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&plan).unwrap();

    assert!(parsed["added_classes"].as_array().unwrap().len() >= 2);
    assert_eq!(parsed["removed_classes"].as_array().unwrap().len(), 0);
    assert_eq!(parsed["risk_score"].as_str().unwrap(), "low");
}

#[test]
fn test_plan_detects_removals() {
    let (db, graph) = setup();

    graph.load_turtle(r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:Dog a owl:Class .
        ex:Cat a owl:Class .
        ex:Bird a owl:Class .
    "#, None).unwrap();

    let new_turtle = r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:Dog a owl:Class .
        ex:Cat a owl:Class .
    "#;

    let planner = Planner::new(db, graph);
    let plan = planner.plan(new_turtle).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&plan).unwrap();

    let removed = parsed["removed_classes"].as_array().unwrap();
    assert!(removed.iter().any(|v| v.as_str().unwrap().contains("Bird")));
    assert!(parsed["risk_score"].as_str().unwrap() != "low");
}

#[test]
fn test_plan_detects_property_changes() {
    let (db, graph) = setup();

    graph.load_turtle(r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:hasName a owl:DatatypeProperty .
        ex:hasAge a owl:DatatypeProperty .
    "#, None).unwrap();

    let new_turtle = r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:hasName a owl:DatatypeProperty .
        ex:hasEmail a owl:DatatypeProperty .
    "#;

    let planner = Planner::new(db, graph);
    let plan = planner.plan(new_turtle).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&plan).unwrap();

    assert!(parsed["removed_properties"].as_array().unwrap().iter().any(|v| v.as_str().unwrap().contains("hasAge")));
    assert!(parsed["added_properties"].as_array().unwrap().iter().any(|v| v.as_str().unwrap().contains("hasEmail")));
}

#[test]
fn test_plan_blast_radius_counts_triples() {
    let (db, graph) = setup();

    graph.load_turtle(r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
        @prefix ex: <http://example.org/> .
        ex:Animal a owl:Class .
        ex:Dog a owl:Class ; rdfs:subClassOf ex:Animal .
        ex:Cat a owl:Class ; rdfs:subClassOf ex:Animal .
        ex:Poodle a owl:Class ; rdfs:subClassOf ex:Dog .
    "#, None).unwrap();

    // Remove Animal — everything depends on it
    let new_turtle = r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
        @prefix ex: <http://example.org/> .
        ex:Dog a owl:Class .
        ex:Cat a owl:Class .
        ex:Poodle a owl:Class ; rdfs:subClassOf ex:Dog .
    "#;

    let planner = Planner::new(db, graph);
    let plan = planner.plan(new_turtle).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&plan).unwrap();

    assert!(parsed["blast_radius"]["triples_affected"].as_u64().unwrap() > 0);
    assert_eq!(parsed["risk_score"].as_str().unwrap(), "high");
}

#[test]
fn test_apply_safe_mode() {
    let (db, graph) = setup();

    graph.load_turtle(r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:Dog a owl:Class .
    "#, None).unwrap();

    let new_turtle = r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:Dog a owl:Class .
        ex:Cat a owl:Class .
    "#;

    let planner = Planner::new(db.clone(), graph.clone());
    let _ = planner.plan(new_turtle).unwrap();
    let result = planner.apply("safe").unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

    assert!(parsed["ok"].as_bool().unwrap());
    // Cat should now be in the store
    let stats = graph.get_stats().unwrap();
    assert!(stats.contains("\"classes\":2") || stats.contains("\"classes\": 2"));
}

#[test]
fn test_apply_blocked_by_monitor() {
    let (db, graph) = setup();
    let monitor = Monitor::new(db.clone(), graph.clone());
    monitor.set_blocked(true);

    let planner = Planner::new(db, graph);
    let result = planner.apply("safe");
    assert!(result.is_err() || {
        let r = result.unwrap();
        r.contains("blocked")
    });
}

#[test]
fn test_migrate_generates_bridges() {
    let (db, graph) = setup();

    graph.load_turtle(r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:authoredBy a owl:ObjectProperty .
    "#, None).unwrap();

    let new_turtle = r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:writtenBy a owl:ObjectProperty .
    "#;

    let planner = Planner::new(db, graph.clone());
    let _ = planner.plan(new_turtle).unwrap();
    let result = planner.apply("migrate").unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

    assert!(parsed["migration_triples"].as_u64().unwrap() > 0);

    // Check that equivalentProperty bridge was created
    let query = "ASK { <http://example.org/authoredBy> <http://www.w3.org/2002/07/owl#equivalentProperty> <http://example.org/writtenBy> }";
    let ask_result = graph.sparql_select(query).unwrap();
    assert!(ask_result.contains("true"));
}

#[test]
fn test_lock_prevents_plan() {
    let (db, graph) = setup();

    graph.load_turtle(r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:Person a owl:Class .
    "#, None).unwrap();

    let planner = Planner::new(db, graph);
    planner.lock_iri("http://example.org/Person", "production");

    // Try to remove Person — should be rejected
    let new_turtle = r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:Dog a owl:Class .
    "#;

    let plan = planner.plan(new_turtle).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&plan).unwrap();
    assert!(!parsed["locked_violations"].as_array().unwrap().is_empty());
}

/// #455: `plan` reported a locked IRI in `locked_violations`, and `apply safe`
/// removed it anyway. A lock that reports a removal and then allows it is a
/// gate that cannot fail, so apply now refuses in every mode but `force`, and
/// `force` names the locks it overrode.
#[test]
fn apply_refuses_a_plan_that_removes_a_locked_iri() {
    let (db, graph) = setup();
    graph
        .load_turtle(
            r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:A a owl:Class . ex:B a owl:Class .
    "#,
            None,
        )
        .unwrap();
    let planner = Planner::new(db, graph.clone());
    planner.lock_iri("http://example.org/A", "production");
    let v2 = r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:B a owl:Class .
    "#;
    let a_is_there = || {
        graph
            .sparql_select(
                "ASK { <http://example.org/A> a <http://www.w3.org/2002/07/owl#Class> }",
            )
            .unwrap()
            .contains("true")
    };

    for mode in ["safe", "migrate"] {
        planner.plan(v2).unwrap();
        let out: serde_json::Value =
            serde_json::from_str(&planner.apply(mode).unwrap()).unwrap();
        assert_eq!(out["ok"], false, "{mode} applied a plan that removes a lock: {out}");
        assert_eq!(out["locked_violations"][0]["iri"], "http://example.org/A", "{out}");
        assert_eq!(out["locked_violations"][0]["reason"], "production", "{out}");
        assert_eq!(out["exit_code"], 1, "a refused apply is a failure: {out}");
        assert!(a_is_there(), "{mode} refused and still removed the locked class");
    }

    // `force` is the stated override, and it says what it overrode.
    planner.plan(v2).unwrap();
    let out: serde_json::Value =
        serde_json::from_str(&planner.apply("force").unwrap()).unwrap();
    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["overrode_locks"][0]["iri"], "http://example.org/A", "{out}");
    assert!(!a_is_there(), "force did not apply the plan");
}

/// A plan that removes nothing locked applies as it always did.
#[test]
fn apply_is_unchanged_when_no_lock_is_touched() {
    let (db, graph) = setup();
    graph
        .load_turtle(
            "@prefix owl: <http://www.w3.org/2002/07/owl#> . @prefix ex: <http://example.org/> . \
             ex:A a owl:Class . ex:B a owl:Class .",
            None,
        )
        .unwrap();
    let planner = Planner::new(db, graph);
    planner.lock_iri("http://example.org/B", "production");
    planner
        .plan("@prefix owl: <http://www.w3.org/2002/07/owl#> . @prefix ex: <http://example.org/> . ex:B a owl:Class .")
        .unwrap();
    let out: serde_json::Value = serde_json::from_str(&planner.apply("safe").unwrap()).unwrap();
    assert_eq!(out["ok"], true, "{out}");
    assert!(out.get("overrode_locks").is_none(), "{out}");
    assert!(out.get("exit_code").is_none(), "{out}");
}
