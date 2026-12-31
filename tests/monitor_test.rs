// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

use open_ontologies::graph::GraphStore;
use open_ontologies::monitor::{Monitor, Watcher, WatcherAction};
use open_ontologies::ontology::OntologyService;
use open_ontologies::state::StateDb;
use std::sync::Arc;
use tempfile::NamedTempFile;

#[test]
fn test_monitor_no_watchers_passes() {
    let tmp = NamedTempFile::new().unwrap();
    let db = StateDb::open(tmp.path()).unwrap();
    let graph = Arc::new(GraphStore::new());
    let monitor = Monitor::new(db, graph);

    let result = monitor.run_watchers();
    assert_eq!(result.status, "ok");
    assert!(result.alerts.is_empty());
}

#[test]
fn test_monitor_sparql_watcher_triggers() {
    let tmp = NamedTempFile::new().unwrap();
    let db = StateDb::open(tmp.path()).unwrap();
    let graph = Arc::new(GraphStore::new());

    // Load some data without labels
    graph.load_turtle(r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:Dog a owl:Class .
    "#, None).unwrap();

    let monitor = Monitor::new(db.clone(), graph);

    // Add a watcher that checks for classes without labels
    monitor.add_watcher(Watcher {
        id: "no_labels".into(),
        check_type: "sparql".into(),
        threshold: 0.0,
        severity: "error".into(),
        action: WatcherAction::Notify,
        query: Some("SELECT (COUNT(?c) AS ?count) WHERE { ?c a <http://www.w3.org/2002/07/owl#Class> . FILTER NOT EXISTS { ?c <http://www.w3.org/2000/01/rdf-schema#label> ?l } }".into()),
        message: Some("Classes without labels".into()),
        webhook_url: None,
        webhook_headers: None,
    });

    let result = monitor.run_watchers();
    assert_eq!(result.status, "alert");
    assert_eq!(result.alerts.len(), 1);
    assert_eq!(result.alerts[0].watcher, "no_labels");
}

#[test]
fn test_monitor_block_flag() {
    let tmp = NamedTempFile::new().unwrap();
    let db = StateDb::open(tmp.path()).unwrap();
    let graph = Arc::new(GraphStore::new());

    graph.load_turtle(r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:Dog a owl:Class .
    "#, None).unwrap();

    let monitor = Monitor::new(db.clone(), graph);

    monitor.add_watcher(Watcher {
        id: "no_labels".into(),
        check_type: "sparql".into(),
        threshold: 0.0,
        severity: "error".into(),
        action: WatcherAction::BlockNextApply,
        query: Some("SELECT (COUNT(?c) AS ?count) WHERE { ?c a <http://www.w3.org/2002/07/owl#Class> . FILTER NOT EXISTS { ?c <http://www.w3.org/2000/01/rdf-schema#label> ?l } }".into()),
        message: Some("Classes without labels".into()),
        webhook_url: None,
        webhook_headers: None,
    });

    let result = monitor.run_watchers();
    assert_eq!(result.status, "blocked");
    assert!(monitor.is_blocked());
}

#[test]
fn test_monitor_watcher_below_threshold_passes() {
    let tmp = NamedTempFile::new().unwrap();
    let db = StateDb::open(tmp.path()).unwrap();
    let graph = Arc::new(GraphStore::new());

    graph.load_turtle(r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:Dog a owl:Class .
    "#, None).unwrap();

    let monitor = Monitor::new(db.clone(), graph);

    monitor.add_watcher(Watcher {
        id: "class_count".into(),
        check_type: "sparql".into(),
        threshold: 10.0,  // threshold is 10, only 1 class loaded
        severity: "warning".into(),
        action: WatcherAction::Notify,
        query: Some("SELECT (COUNT(?c) AS ?count) WHERE { ?c a <http://www.w3.org/2002/07/owl#Class> }".into()),
        message: Some("Too many classes".into()),
        webhook_url: None,
        webhook_headers: None,
    });

    let result = monitor.run_watchers();
    assert_eq!(result.status, "ok");
    assert!(result.alerts.is_empty());
    assert_eq!(result.passed.len(), 1);
}

#[test]
fn test_monitor_auto_rollback_restores_version() {
    let tmp = NamedTempFile::new().unwrap();
    let db = StateDb::open(tmp.path()).unwrap();
    let graph = Arc::new(GraphStore::new());

    // Load a clean ontology and save a version
    graph.load_turtle(r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
        @prefix ex: <http://example.org/> .
        ex:Dog a owl:Class ; rdfs:label "Dog" .
    "#, None).unwrap();
    OntologyService::save_version(&db, &graph, "clean").unwrap();
    let clean_count = graph.triple_count();

    // Now corrupt it — add unlabelled classes
    graph.load_turtle(r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:Broken1 a owl:Class .
        ex:Broken2 a owl:Class .
        ex:Broken3 a owl:Class .
    "#, None).unwrap();
    assert!(graph.triple_count() > clean_count);

    // Set up auto_rollback watcher: triggers if >0 unlabelled classes
    let monitor = Monitor::new(db.clone(), graph.clone());
    monitor.add_watcher(Watcher {
        id: "unlabelled_rollback".into(),
        check_type: "sparql".into(),
        threshold: 0.0,
        severity: "error".into(),
        action: WatcherAction::AutoRollback,
        query: Some("SELECT (COUNT(?c) AS ?count) WHERE { ?c a <http://www.w3.org/2002/07/owl#Class> . FILTER NOT EXISTS { ?c <http://www.w3.org/2000/01/rdf-schema#label> ?l } }".into()),
        message: Some("Unlabelled classes detected".into()),
        webhook_url: None,
        webhook_headers: None,
    });

    let result = monitor.run_watchers();
    assert_eq!(result.status, "auto_rolled_back");
    assert_eq!(result.alerts.len(), 1);
    // Graph should be restored to the clean version
    assert_eq!(graph.triple_count(), clean_count);
}

#[test]
fn test_monitor_auto_rollback_no_version_still_alerts() {
    let tmp = NamedTempFile::new().unwrap();
    let db = StateDb::open(tmp.path()).unwrap();
    let graph = Arc::new(GraphStore::new());

    // Load data without saving any version first
    graph.load_turtle(r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:Dog a owl:Class .
    "#, None).unwrap();

    let monitor = Monitor::new(db.clone(), graph.clone());
    monitor.add_watcher(Watcher {
        id: "rollback_no_version".into(),
        check_type: "sparql".into(),
        threshold: 0.0,
        severity: "error".into(),
        action: WatcherAction::AutoRollback,
        query: Some("SELECT (COUNT(?c) AS ?count) WHERE { ?c a <http://www.w3.org/2002/07/owl#Class> }".into()),
        message: Some("Should not crash when no versions exist".into()),
        webhook_url: None,
        webhook_headers: None,
    });

    // Should still produce an alert even though rollback can't happen (no saved versions)
    let result = monitor.run_watchers();
    assert_eq!(result.alerts.len(), 1);
    assert_eq!(result.alerts[0].watcher, "rollback_no_version");
}

fn sparql_watcher(id: &str, check_type: &str, query: Option<&str>) -> Watcher {
    Watcher {
        id: id.into(),
        check_type: check_type.into(),
        threshold: 0.0,
        severity: "error".into(),
        action: WatcherAction::BlockNextApply,
        query: query.map(String::from),
        message: None,
        webhook_url: None,
        webhook_headers: None,
    }
}

#[test]
fn a_watcher_that_cannot_run_has_not_passed() {
    let cases = [
        ("syntax", "sparql", Some("SELCT (COUNT(?s) AS ?count) WHERE { ?s ?p ?o }")),
        ("other_name", "sparql", Some("SELECT (COUNT(?s) AS ?n) WHERE { ?s ?p ?o }")),
        ("other_name_no_rows", "sparql", Some("SELECT ?n WHERE { ?n a <urn:none> }")),
        ("not_a_number", "sparql", Some("SELECT (\"many\" AS ?count) WHERE {}")),
        ("nan", "sparql", Some("SELECT (\"NaN\" AS ?count) WHERE {}")),
        ("unbound", "sparql", Some("SELECT (1/0 AS ?count) WHERE {}")),
        ("ask", "sparql", Some("ASK { ?s ?p ?o }")),
        ("no_query", "sparql", None),
        ("check_type", "shacl", Some("SELECT (COUNT(?s) AS ?count) WHERE { ?s ?p ?o }")),
    ];
    for (id, check_type, query) in cases {
        let tmp = NamedTempFile::new().unwrap();
        let monitor = Monitor::new(StateDb::open(tmp.path()).unwrap(), Arc::new(GraphStore::new()));
        let mut watcher = sparql_watcher(id, check_type, query);
        watcher.action = WatcherAction::Notify;
        monitor.add_watcher(watcher);

        let result = monitor.run_watchers();
        assert_eq!(result.status, "error", "{id}");
        assert!(result.passed.is_empty(), "{id}");
        assert_eq!(result.errors.len(), 1, "{id}");
        assert_eq!(result.errors[0].watcher, id);
        assert!(!monitor.is_blocked(), "{id}");
    }
}

#[test]
fn a_blocking_watcher_that_cannot_run_blocks_the_next_apply() {
    let tmp = NamedTempFile::new().unwrap();
    let db = StateDb::open(tmp.path()).unwrap();
    let graph = Arc::new(GraphStore::new());
    let planner = open_ontologies::plan::Planner::new(db.clone(), graph.clone());
    planner.plan("<urn:a> <urn:b> <urn:c> .").unwrap();
    let monitor = Monitor::new(db, graph.clone());
    monitor.add_watcher(sparql_watcher("guard", "sparql", Some("SELCT")));

    let result = monitor.run_watchers();
    assert_eq!(result.status, "blocked");
    assert_eq!(result.errors.len(), 1, "the reason is still reported");
    assert!(result.alerts.is_empty() && result.passed.is_empty());
    let refused: serde_json::Value =
        serde_json::from_str(&planner.apply("safe").unwrap()).unwrap();
    assert_eq!(refused["blocked"], true, "{refused}");
    assert_eq!(graph.triple_count(), 0);

    // Replacing the watcher and clearing the block lets apply through again.
    monitor.add_watcher(sparql_watcher("guard", "sparql", Some("SELECT (COUNT(*) AS ?count) WHERE { ?s a <urn:none> }")));
    monitor.clear_blocked();
    assert_eq!(monitor.run_watchers().status, "ok");
    planner.apply("safe").unwrap();
    assert_eq!(graph.triple_count(), 1);
}

#[test]
fn a_watcher_that_cannot_run_does_not_hide_the_others() {
    let tmp = NamedTempFile::new().unwrap();
    let graph = Arc::new(GraphStore::new());
    graph.load_turtle("<urn:a> <urn:b> <urn:c> .", None).unwrap();
    let monitor = Monitor::new(StateDb::open(tmp.path()).unwrap(), graph);
    let mut broken = sparql_watcher("broken", "sparql", Some("SELCT"));
    broken.action = WatcherAction::Notify;
    monitor.add_watcher(broken);
    monitor.add_watcher(sparql_watcher("grouped", "sparql", Some("SELECT (COUNT(?s) AS ?count) WHERE { ?s a <urn:none> } GROUP BY ?s")));

    let result = monitor.run_watchers();
    assert_eq!(result.status, "error");
    assert_eq!(result.passed, ["grouped"], "a group that matches nothing counts as 0");

    monitor.add_watcher(sparql_watcher("triples", "sparql", Some("SELECT (COUNT(*) AS ?count) WHERE { ?s ?p ?o }")));
    let result = monitor.run_watchers();
    assert_eq!(result.status, "blocked");
    assert_eq!(result.alerts.len(), 1);
    assert_eq!(result.errors.len(), 1);
}

#[tokio::test]
async fn onto_monitor_refuses_watchers_it_cannot_read() {
    use open_ontologies::inputs::OntoMonitorInput;
    use open_ontologies::server::OpenOntologiesServer;
    use rmcp::handler::server::wrapper::Parameters;

    let tmp = NamedTempFile::new().unwrap();
    let server = OpenOntologiesServer::new_with_graph(
        StateDb::open(tmp.path()).unwrap(),
        Arc::new(GraphStore::new()),
    );
    let input = OntoMonitorInput { watchers: Some(r#"{"id": "not_in_an_array"}"#.into()) };
    let out: serde_json::Value =
        serde_json::from_str(&server.onto_monitor(Parameters(input)).await).unwrap();
    assert!(out["error"].as_str().is_some_and(|e| e.contains("watchers")), "{out}");
}
