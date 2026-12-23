// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! A Graphiti memory, exported by `integrations/graphiti`, read by the temporal
//! layer and by SHACL at an instant.
//!
//! `employment.trig` is the exporter's output for a small memory, and the
//! Python test `test_export_is_the_fixture_the_rust_test_loads` pins its bytes,
//! so the two halves of the bridge are tested against the same file.
//! `employment.ttl` is the ontology Graphiti's entity and edge types were
//! generated from. In the memory, Alice moved from Acme to Globex on 1 March
//! 2025 and Graphiti closed her Acme edge at that instant; Bob joined Globex on
//! 1 September 2024, recorded on 20 November, and Graphiti did not close his
//! Acme edge, so from then on it holds two employers for him at once.
//!
//! What these tests pin is the reason the bridge exists. Graphiti's own record
//! cannot be checked against the ontology, and checked as one graph it is
//! wrong in the other direction: every version at once gives Alice two
//! employers she never had at the same time. Read one instant at a time, the
//! check finds Bob and only Bob, from the day the second employer starts, and
//! the recorded axis says from when the memory held the contradiction.

use open_ontologies::graph::GraphStore;
use open_ontologies::shacl::ShaclValidator;
use open_ontologies::temporal::{ScopeRequest, Temporal};
use oxigraph::io::RdfFormat;
use std::collections::BTreeSet;
use std::sync::Arc;

const ONTOLOGY: &str = include_str!("../integrations/graphiti/tests/fixtures/employment.ttl");
const MEMORY: &str = include_str!("../integrations/graphiti/tests/fixtures/employment.trig");

/// `worksFor` is functional in the ontology, and its range is Organisation.
/// The README's walkthrough runs this file.
const ONE_EMPLOYER: &str = include_str!("../integrations/graphiti/tests/fixtures/one-employer.ttl");

fn store() -> Arc<GraphStore> {
    let g = Arc::new(GraphStore::new());
    g.load_content(ONTOLOGY, RdfFormat::Turtle)
        .expect("the ontology parses");
    g.load_content(MEMORY, RdfFormat::TriG)
        .expect("the exporter's TriG parses");
    g
}

fn json(s: &str) -> serde_json::Value {
    serde_json::from_str(s).expect("tool output is JSON")
}

/// The local part of every graph a snapshot puts in scope.
fn in_scope(valid_at: Option<&str>, as_of: Option<&str>) -> BTreeSet<String> {
    let snap = json(&Temporal::new(store()).snapshot(valid_at, as_of).unwrap());
    snap["in_scope"]
        .as_array()
        .unwrap_or_else(|| panic!("snapshot has no in_scope array: {snap}"))
        .iter()
        .map(|row| {
            let g = row["graph"].as_str().expect("graph name is a string");
            g.rsplit(['/', ':']).next().unwrap_or(g).to_string()
        })
        .collect()
}

fn set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| s.to_string()).collect()
}

fn shacl(scope: ScopeRequest) -> serde_json::Value {
    json(&ShaclValidator::validate_scoped(&store(), ONE_EMPLOYER, &scope).unwrap())
}

fn at(valid_at: &str, as_of: Option<&str>) -> ScopeRequest {
    ScopeRequest::Snapshot {
        valid_at: Some(valid_at.to_string()),
        as_of: as_of.map(str::to_string),
    }
}

/// The focus nodes of every violation, by their local part.
fn violators(report: &serde_json::Value) -> BTreeSet<String> {
    report["violations"]
        .as_array()
        .unwrap_or_else(|| panic!("report has no violations array: {report}"))
        .iter()
        .map(|v| {
            let f = v["focus_node"].as_str().expect("focus_node is a string");
            f.rsplit('/').next().unwrap_or(f).to_string()
        })
        .collect()
}

#[test]
fn a_snapshot_holds_the_edges_true_at_that_instant_and_the_timeless_nodes() {
    assert_eq!(
        in_scope(Some("2024-06-01"), None),
        set(&[
            "alice-acme",
            "alice-bob",
            "alice-shelter",
            "bob-acme",
            "nodes"
        ]),
    );
    assert_eq!(
        in_scope(Some("2025-06-01"), None),
        set(&[
            "alice-bob",
            "alice-globex",
            "alice-shelter",
            "bob-acme",
            "bob-globex",
            "bob-vendor-x",
            "nodes",
        ]),
    );
}

#[test]
fn graphiti_closing_an_edge_at_its_successor_s_start_is_a_handover_not_an_overlap() {
    // invalid_at of the Acme edge is valid_at of the Globex one. Half-open
    // periods meet, so at that instant Alice works for Globex alone.
    let scope = in_scope(Some("2025-03-01"), None);
    assert!(scope.contains("alice-globex"), "{scope:?}");
    assert!(!scope.contains("alice-acme"), "{scope:?}");
    let c = json(&Temporal::new(store()).conflicts().unwrap());
    assert_eq!(c["contradiction_count"], 0, "{c}");
}

#[test]
fn the_recorded_axis_reads_created_at() {
    // Bob's Globex edge was recorded on 20 November 2024: before that, the
    // memory did not hold it for any period.
    assert!(!in_scope(Some("2025-06-01"), Some("2024-11-01")).contains("bob-globex"));
    assert!(in_scope(Some("2025-06-01"), Some("2024-12-01")).contains("bob-globex"));
}

#[test]
fn expired_at_does_not_make_the_store_forget_a_closed_fact() {
    // Graphiti expired the Acme edge on 3 March 2025 and still holds it: Alice
    // worked for Acme in 2024, and the memory still says so today.
    assert!(in_scope(Some("2024-06-01"), Some("2026-01-01")).contains("alice-acme"));
}

#[test]
fn shacl_over_the_whole_memory_is_refused_rather_than_answered() {
    let e = ShaclValidator::validate_scoped(&store(), ONE_EMPLOYER, &ScopeRequest::Unscoped)
        .expect_err("a store with versions has no single answer without an instant");
    assert!(!e.to_string().is_empty());
}

#[test]
fn every_version_at_once_accuses_alice_of_a_state_she_was_never_in() {
    let report = shacl(ScopeRequest::AllVersions);
    assert_eq!(report["conforms"], false, "{report}");
    assert_eq!(violators(&report), set(&["alice", "bob"]), "{report}");
}

#[test]
fn at_one_instant_only_bob_has_two_employers() {
    let before = shacl(at("2024-06-01", None));
    assert_eq!(before["conforms"], true, "{before}");
    let after = shacl(at("2025-06-01", None));
    assert_eq!(after["conforms"], false, "{after}");
    assert_eq!(violators(&after), set(&["bob"]), "{after}");
}

#[test]
fn the_recorded_axis_says_from_when_the_memory_held_the_contradiction() {
    // True of the world from 1 September 2024, held by the memory from
    // 20 November: asked as of October, the memory was still consistent.
    assert_eq!(
        shacl(at("2024-10-01", Some("2024-11-01")))["conforms"],
        true
    );
    let held = shacl(at("2024-10-01", Some("2024-12-01")));
    assert_eq!(held["conforms"], false, "{held}");
    assert_eq!(violators(&held), set(&["bob"]), "{held}");
}
