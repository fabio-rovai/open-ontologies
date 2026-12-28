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
fn test_plan_blast_radius_counts_a_triple_once() {
    let (db, graph) = setup();

    // Six triples, and the proposal drops every term in them.
    graph.load_turtle(r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
        @prefix ex: <http://example.org/> .
        ex:Animal a owl:Class .
        ex:Dog a owl:Class ; rdfs:subClassOf ex:Animal .
        ex:Poodle a owl:Class ; rdfs:subClassOf ex:Dog .
        ex:Cat a owl:Class .
    "#, None).unwrap();

    let planner = Planner::new(db, graph);
    let plan = planner.plan(r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:Plant a owl:Class .
    "#).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&plan).unwrap();

    assert_eq!(parsed["blast_radius"]["triples_affected"], 6, "{plan}");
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

// ── #464: a lock covers the locked term's own statements ─────────────────

const RDFS_SUBCLASS: &str = "http://www.w3.org/2000/01/rdf-schema#subClassOf";
const RDFS_COMMENT: &str = "http://www.w3.org/2000/01/rdf-schema#comment";

/// The issue's case. `ex:A` keeps its name, gets a different parent and a
/// different definition. `ex:B`, unlocked, changes its definition too. `ex:P`
/// and `ex:Q` are declared in both versions so that A's statements are the
/// only locked change and nothing is removed.
const LOCK_V1: &str = r#"
    @prefix owl: <http://www.w3.org/2002/07/owl#> .
    @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
    @prefix ex: <urn:case#> .
    ex:P a owl:Class . ex:Q a owl:Class .
    ex:A a owl:Class ; rdfs:subClassOf ex:P ; rdfs:comment "A is a kind of P." .
    ex:B a owl:Class ; rdfs:comment "B, first wording." .
"#;

const LOCK_V2: &str = r#"
    @prefix owl: <http://www.w3.org/2002/07/owl#> .
    @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
    @prefix ex: <urn:case#> .
    ex:P a owl:Class . ex:Q a owl:Class .
    ex:A a owl:Class ; rdfs:subClassOf ex:Q ; rdfs:comment "A is a kind of Q." .
    ex:B a owl:Class ; rdfs:comment "B, second wording." .
"#;

fn statement(s: &str, p: &str, o: &str) -> String {
    format!("<{s}> <{p}> {o}")
}

/// The strings of a JSON array, sorted, to compare with an expected list
/// written in sorted order.
fn strings(v: &serde_json::Value) -> Vec<String> {
    let mut out: Vec<String> = v
        .as_array()
        .unwrap_or_else(|| panic!("not an array: {v}"))
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect();
    out.sort();
    out
}

/// #464: `plan` reported nothing when a locked IRI kept its name and changed
/// its parent and its comment: `locked_violations` empty, risk `low`. A lock
/// now covers the statements the locked IRI is the subject of, reported under
/// `locked_changes` (`locked_violations` still means removal), and the risk
/// is no longer `low`. An unlocked term's change is not reported.
#[test]
fn plan_reports_a_change_to_a_locked_terms_statements() {
    let (db, graph) = setup();
    graph.load_turtle(LOCK_V1, None).unwrap();
    let planner = Planner::new(db, graph);
    planner.lock_iri("urn:case#A", "production");

    let plan: serde_json::Value = serde_json::from_str(&planner.plan(LOCK_V2).unwrap()).unwrap();

    assert_eq!(plan["locked_violations"], serde_json::json!([]), "nothing was removed: {plan}");
    let changes = plan["locked_changes"]
        .as_array()
        .unwrap_or_else(|| panic!("plan has no locked_changes array: {plan}"));
    assert_eq!(changes.len(), 1, "only the locked IRI is reported: {plan}");
    let a = &changes[0];
    assert_eq!(a["iri"], "urn:case#A", "{plan}");
    assert_eq!(a["reason"], "production", "{plan}");
    assert_eq!(
        strings(&a["removed"]),
        vec![
            statement("urn:case#A", RDFS_COMMENT, "\"A is a kind of P.\""),
            statement("urn:case#A", RDFS_SUBCLASS, "<urn:case#P>"),
        ],
        "{plan}"
    );
    assert_eq!(
        strings(&a["added"]),
        vec![
            statement("urn:case#A", RDFS_COMMENT, "\"A is a kind of Q.\""),
            statement("urn:case#A", RDFS_SUBCLASS, "<urn:case#Q>"),
        ],
        "{plan}"
    );
    assert!(
        !plan.to_string().contains("B, second wording"),
        "an unlocked term's change is not a locked change: {plan}"
    );
    assert_ne!(plan["risk_score"], "low", "a locked change is not low risk: {plan}");
    assert!(
        plan["risk_reasons"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r.as_str().unwrap().contains("locked")),
        "risk_reasons names the lock: {plan}"
    );
}

/// #464: `apply` refuses a plan that changes a locked term's statements, in
/// every mode but `force`, names the IRI and the statements, and leaves the
/// store as it was. `force` applies it and says which lock it overrode.
#[test]
fn apply_refuses_a_plan_that_changes_a_locked_terms_statements() {
    let (db, graph) = setup();
    graph.load_turtle(LOCK_V1, None).unwrap();
    let planner = Planner::new(db, graph.clone());
    planner.lock_iri("urn:case#A", "production");
    let parent_is = |p: &str| {
        graph
            .sparql_select(&format!("ASK {{ <urn:case#A> <{RDFS_SUBCLASS}> <urn:case#{p}> }}"))
            .unwrap()
            .contains("true")
    };

    for mode in ["safe", "migrate"] {
        planner.plan(LOCK_V2).unwrap();
        let out: serde_json::Value =
            serde_json::from_str(&planner.apply(mode).unwrap()).unwrap();
        assert_eq!(out["ok"], false, "{mode} applied a change to a locked term: {out}");
        assert_eq!(out["exit_code"], 1, "{out}");
        assert_eq!(out["locked_changes"][0]["iri"], "urn:case#A", "{out}");
        let message = out["message"].as_str().unwrap();
        assert!(message.contains("urn:case#A"), "the refusal names the IRI: {message}");
        assert!(message.contains("<urn:case#P>"), "and the statement it removes: {message}");
        assert!(message.contains("<urn:case#Q>"), "and the statement it adds: {message}");
        assert!(parent_is("P") && !parent_is("Q"), "{mode} refused and still wrote the change");
    }

    planner.plan(LOCK_V2).unwrap();
    let out: serde_json::Value = serde_json::from_str(&planner.apply("force").unwrap()).unwrap();
    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["overrode_locked_changes"][0]["iri"], "urn:case#A", "{out}");
    assert!(out.get("overrode_locks").is_none(), "nothing locked was removed: {out}");
    assert!(parent_is("Q") && !parent_is("P"), "force did not apply the plan");
}

/// Removing a locked IRI is reported exactly as before #464: under
/// `locked_violations`, and not a second time under `locked_changes`.
#[test]
fn removing_a_locked_iri_is_still_a_locked_violation_only() {
    let (db, graph) = setup();
    graph.load_turtle(LOCK_V1, None).unwrap();
    let planner = Planner::new(db, graph);
    planner.lock_iri("urn:case#A", "production");
    let without_a = r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
        @prefix ex: <urn:case#> .
        ex:P a owl:Class . ex:Q a owl:Class .
        ex:B a owl:Class ; rdfs:comment "B, first wording." .
    "#;
    let plan: serde_json::Value = serde_json::from_str(&planner.plan(without_a).unwrap()).unwrap();
    assert_eq!(plan["locked_violations"][0]["iri"], "urn:case#A", "{plan}");
    assert_eq!(plan["locked_violations"].as_array().unwrap().len(), 1, "{plan}");
    assert_eq!(plan["locked_changes"], serde_json::json!([]), "{plan}");
    let out: serde_json::Value = serde_json::from_str(&planner.apply("safe").unwrap()).unwrap();
    assert_eq!(out["ok"], false, "{out}");
    assert_eq!(out["locked_violations"][0]["iri"], "urn:case#A", "{out}");
}

/// A restriction hanging off a locked class is a blank node, and blank-node
/// labels are store-local. The statement is compared by the structure the
/// blank node heads, so re-stating the same restriction is no change and
/// changing its filler is one.
#[test]
fn a_locked_terms_blank_node_objects_compare_by_structure() {
    let doc = |filler: &str| {
        format!(
            r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
        @prefix ex: <urn:case#> .
        ex:P a owl:Class . ex:Q a owl:Class . ex:r a owl:ObjectProperty .
        ex:A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty ex:r ; owl:someValuesFrom ex:{filler} ] .
    "#
        )
    };
    let (db, graph) = setup();
    graph.load_turtle(&doc("P"), None).unwrap();
    let planner = Planner::new(db, graph);
    planner.lock_iri("urn:case#A", "production");

    let same: serde_json::Value = serde_json::from_str(&planner.plan(&doc("P")).unwrap()).unwrap();
    assert_eq!(same["locked_changes"], serde_json::json!([]), "same restriction, new labels: {same}");
    assert_eq!(same["risk_score"], "low", "{same}");

    let changed: serde_json::Value =
        serde_json::from_str(&planner.plan(&doc("Q")).unwrap()).unwrap();
    let a = &changed["locked_changes"][0];
    assert_eq!(a["iri"], "urn:case#A", "{changed}");
    let removed = strings(&a["removed"]);
    let added = strings(&a["added"]);
    assert_eq!((removed.len(), added.len()), (1, 1), "{changed}");
    assert!(removed[0].contains("someValuesFrom> <urn:case#P>"), "{changed}");
    assert!(added[0].contains("someValuesFrom> <urn:case#Q>"), "{changed}");
    assert!(!removed[0].contains("_:"), "no store-local label leaks into a statement: {changed}");
}
