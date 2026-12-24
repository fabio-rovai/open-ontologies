// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! **Every tool says whether it reads, adds or can overwrite.**
//!
//! The lists in `src/toolfilter.rs` are kept by hand next to a router that grows
//! on its own. These tests fail on the commit that adds a tool and files it
//! under nothing, and they hold the labels against the operator's groups in the
//! same file, so the two cannot drift apart unnoticed.

use std::collections::BTreeSet;
use std::sync::Arc;

use open_ontologies::civex::{ActionFrame, certify_action};
use open_ontologies::graph::GraphStore;
use open_ontologies::plan::Planner;
use open_ontologies::server::OpenOntologiesServer;
use open_ontologies::state::StateDb;
use open_ontologies::toolfilter::{
    ADDITIVE_TOOLS, DESTRUCTIVE_TOOLS, OPEN_WORLD_TOOLS, READ_ONLY_TOOLS, annotations_for,
    expand_group,
};

/// Every tool name in `src/server.rs`, the feature-gated ones included. The
/// router of a default build has already dropped those.
fn registered() -> BTreeSet<String> {
    let src = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/server.rs"),
    )
    .unwrap();
    src.split("#[tool(name = \"")
        .skip(1)
        .map(|rest| rest[..rest.find('"').expect("unterminated tool name")].to_string())
        .collect()
}

#[test]
fn every_registered_tool_is_in_exactly_one_list() {
    let mut labelled = BTreeSet::new();
    for name in [READ_ONLY_TOOLS, ADDITIVE_TOOLS, DESTRUCTIVE_TOOLS].concat() {
        assert!(labelled.insert(name.to_string()), "{name} is listed twice");
    }
    let registered = registered();
    let missing: Vec<_> = registered.difference(&labelled).collect();
    let stale: Vec<_> = labelled.difference(&registered).collect();
    assert!(
        missing.is_empty(),
        "no safety label for {missing:?}. Add each to one list in src/toolfilter.rs"
    );
    assert!(stale.is_empty(), "labelled and not registered: {stale:?}");
}

#[test]
fn the_labels_agree_with_the_operator_groups() {
    for tool in expand_group("read_only") {
        assert!(
            READ_ONLY_TOOLS.contains(tool),
            "{tool} is in the read_only group"
        );
    }

    // The mutating group holds two checks that report on the store and leave it
    // alone. They keep their group, which decides what a deployment exposes.
    let checks_only = ["onto_shacl", "onto_vocab_check"];
    for tool in [expand_group("mutating"), expand_group("governance")].concat() {
        assert_eq!(
            READ_ONLY_TOOLS.contains(&tool),
            checks_only.contains(&tool),
            "{tool} is in a group that writes"
        );
    }

    for tool in expand_group("remote") {
        assert!(
            OPEN_WORLD_TOOLS.contains(tool),
            "{tool} is in the remote group"
        );
    }
}

#[test]
fn the_server_sends_the_labels() {
    let tmp = tempfile::tempdir().unwrap();
    let db = StateDb::open(&tmp.path().join("state.db")).unwrap();
    let server = OpenOntologiesServer::new_with_options(db, Arc::new(GraphStore::new()), None);
    let tools = server.list_tool_definitions();
    assert!(!tools.is_empty());
    for tool in &tools {
        assert_eq!(
            tool.annotations,
            annotations_for(&tool.name),
            "{}",
            tool.name
        );
        assert!(tool.annotations.is_some(), "{} has no label", tool.name);
    }

    // As a client sees them.
    let sent = |name: &str| {
        let tool = tools.iter().find(|t| t.name == name).unwrap();
        serde_json::to_value(tool).unwrap()["annotations"].clone()
    };
    assert_eq!(sent("onto_stats")["readOnlyHint"], true);
    assert_eq!(sent("onto_version")["destructiveHint"], false);
    assert_eq!(sent("onto_clear")["destructiveHint"], true);
    assert_eq!(sent("onto_pull")["openWorldHint"], true);
}

/// Saving a plan past the retention limit deletes the oldest one, and a caller
/// may still hold its id. So every tool that saves a plan is destructive.
#[test]
fn a_tool_that_trims_saved_plans_is_destructive() {
    let tmp = tempfile::tempdir().unwrap();
    let db = StateDb::open(&tmp.path().join("state.db")).unwrap();
    let graph = Arc::new(GraphStore::new());
    let ttl = "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n<http://example.org/A> a owl:Class .";
    let first_plan_is_kept = || {
        db.conn()
            .query_row("SELECT EXISTS(SELECT 1 FROM plans WHERE seq = 1)", [], |r| {
                r.get::<_, bool>(0)
            })
            .unwrap()
    };

    let planner = Planner::new(db.clone(), graph.clone());
    for _ in 0..100 {
        planner.plan(ttl).unwrap();
    }
    assert!(first_plan_is_kept());

    // `onto_certify_action` never mentions plans in its result, and saves one.
    let frame: ActionFrame = serde_json::from_value(serde_json::json!({
        "tool": "onto_apply",
        "target_iris": ["http://example.org/A"],
        "proposed_delta_ttl": ttl,
        "utility_metric": "triple_count_delta",
        "cost_threshold": 100,
        "utility_threshold": 0.0,
        "risk_threshold": 100,
        "reversible": true,
    }))
    .unwrap();
    certify_action(&db, &graph, &frame).unwrap();
    assert!(!first_plan_is_kept());

    for tool in ["onto_plan", "onto_certify_action"] {
        assert!(DESTRUCTIVE_TOOLS.contains(&tool), "{tool} saves a plan");
    }
}
