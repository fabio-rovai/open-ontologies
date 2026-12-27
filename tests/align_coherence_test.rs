// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! `align` holds back a row that, with the other rows it would write, makes
//! an entity of either ontology fall under two classes declared disjoint.

use open_ontologies::align::{AlignOptions, AlignmentEngine};
use open_ontologies::graph::GraphStore;
use open_ontologies::state::StateDb;
use serde_json::Value;
use std::sync::Arc;

fn engine(graph: Arc<GraphStore>) -> AlignmentEngine {
    let dir = tempfile::tempdir().unwrap();
    let db = StateDb::open(&dir.path().join("state.db")).unwrap();
    std::mem::forget(dir);
    AlignmentEngine::new(db, graph)
}

/// The threshold is low so that every exact label is a row to be written:
/// these tests are about which written rows conflict, not about scoring.
fn options(repair: bool, dry_run: bool) -> AlignOptions {
    AlignOptions {
        high_threshold: 0.3,
        low_threshold: 0.2,
        dry_run,
        coherence_repair: repair,
        ..AlignOptions::default()
    }
}

fn run_with(source: &str, target: &str, opts: &AlignOptions) -> Value {
    let out = engine(Arc::new(GraphStore::new()))
        .align_with_options(source, Some(target), opts)
        .unwrap();
    serde_json::from_str(&out).unwrap()
}

fn run(source: &str, target: &str) -> Value {
    run_with(source, target, &options(true, true))
}

fn row<'a>(r: &'a Value, s: &str, t: &str) -> &'a Value {
    r["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["source_iri"] == s && c["target_iri"] == t)
        .unwrap_or_else(|| panic!("no row {s} -> {t} in {r}"))
}

fn held(r: &Value) -> Vec<&Value> {
    r["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c.get("coherence_conflict").is_some())
        .collect()
}

const S: &str = "http://coh-src.example/";
const T: &str = "http://coh-tgt.example/";

fn ttl(body: &str) -> String {
    format!(
        r#"@prefix owl: <http://www.w3.org/2002/07/owl#> .
           @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
           @prefix s: <{S}> .
           @prefix t: <{T}> .
           {body}"#
    )
}

/// s:Room is under s:Location. On the target side Room is a Space and
/// Location a Zone, and the two are disjoint. Written together, the Room and
/// Location rows put t:Room under both.
fn room_and_location() -> (String, String) {
    (
        ttl(r#"s:Location a owl:Class ; rdfs:label "Location" .
               s:Room a owl:Class ; rdfs:label "Room" ; rdfs:subClassOf s:Location ."#),
        ttl(r#"t:Space a owl:Class ; rdfs:label "Space" .
               t:Zone a owl:Class ; rdfs:label "Zone" ; owl:disjointWith t:Space .
               t:Location a owl:Class ; rdfs:label "Location" ; rdfs:subClassOf t:Zone .
               t:Room a owl:Class ; rdfs:label "Room" ; rdfs:subClassOf t:Space ."#),
    )
}

#[test]
fn two_rows_that_together_make_a_class_unsatisfiable_keep_one() {
    let (source, target) = room_and_location();
    let r = run(&source, &target);
    let room = row(&r, &format!("{S}Room"), &format!("{T}Room"));
    let location = row(&r, &format!("{S}Location"), &format!("{T}Location"));
    let held = held(&r);
    assert_eq!(held.len(), 1, "exactly one of the two rows is held: {r}");
    assert_eq!(r["incoherent_count"], 1, "{r}");
    assert_eq!(r["coherence_repair"], true, "{r}");
    let conflict = &held[0]["coherence_conflict"];
    assert_eq!(
        conflict["falls_under"],
        serde_json::json!([format!("{T}Space"), format!("{T}Zone")]),
        "{conflict}"
    );
    assert_eq!(held[0]["requires_review"], true);
    // The row kept is still written, and the held row names it.
    let kept = if held[0] == room { location } else { room };
    assert_eq!(kept["requires_review"], false, "{kept}");
    assert_eq!(
        conflict["with"],
        serde_json::json!([{"source_iri": kept["source_iri"], "target_iri": kept["target_iri"]}]),
        "{conflict}"
    );
    assert!(
        r["borderline"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c == held[0])
    );
}

#[test]
fn with_the_repair_off_both_rows_are_written() {
    let (source, target) = room_and_location();
    let r = run_with(&source, &target, &options(false, true));
    assert!(held(&r).is_empty(), "{r}");
    assert_eq!(r["incoherent_count"], 0);
    assert_eq!(r["coherence_repair"], false);
    for name in ["Room", "Location"] {
        let c = row(&r, &format!("{S}{name}"), &format!("{T}{name}"));
        assert_eq!(c["requires_review"], false, "{c}");
    }
}

#[test]
fn a_held_row_is_not_written_to_the_store() {
    let (source, target) = room_and_location();
    let graph = Arc::new(GraphStore::new());
    graph.load_turtle(&target, None).unwrap();
    // No target: the loaded store is the target, and rows go into it.
    let out = engine(graph.clone())
        .align_with_options(&source, None, &options(true, false))
        .unwrap();
    let r: Value = serde_json::from_str(&out).unwrap();
    let held = held(&r);
    assert_eq!(held.len(), 1, "{r}");
    let ask = |s: &Value, t: &Value| {
        let q = format!(
            "ASK {{ <{}> <http://www.w3.org/2002/07/owl#equivalentClass> <{}> }}",
            s.as_str().unwrap(),
            t.as_str().unwrap()
        );
        graph.sparql_select(&q).unwrap().contains("true")
    };
    assert!(
        !ask(&held[0]["source_iri"], &held[0]["target_iri"]),
        "the held row was written"
    );
    assert_eq!(r["applied_count"], 1, "{r}");
}

#[test]
fn an_individual_made_to_fall_under_two_disjoint_classes_is_held() {
    // The source's lux is a country; the target's is a unit, and units are
    // not countries. Rows for Country and for lux would make t:lux both.
    let source = ttl(r#"s:Country a owl:Class ; rdfs:label "Country" .
                        s:lux a owl:NamedIndividual , s:Country ; rdfs:label "LUX" ."#);
    let target = ttl(r#"t:Country a owl:Class ; rdfs:label "Country" .
                        t:Unit a owl:Class ; rdfs:label "Unit" ; owl:disjointWith t:Country .
                        t:lux a owl:NamedIndividual , t:Unit ; rdfs:label "LUX" ."#);
    let r = run(&source, &target);
    let lux = row(&r, &format!("{S}lux"), &format!("{T}lux"));
    assert_eq!(lux["entity_kind"], "individual", "{lux}");
    let held = held(&r);
    assert_eq!(held.len(), 1, "{r}");
    assert_eq!(
        held[0]["coherence_conflict"]["falls_under"],
        serde_json::json!([format!("{T}Country"), format!("{T}Unit")]),
    );
}

#[test]
fn disjointness_stated_by_all_disjoint_classes_is_read() {
    let (source, _) = room_and_location();
    let target = ttl(r#"t:Space a owl:Class ; rdfs:label "Space" .
                        t:Zone a owl:Class ; rdfs:label "Zone" .
                        t:Other a owl:Class ; rdfs:label "Other" .
                        [] a owl:AllDisjointClasses ; owl:members ( t:Space t:Zone t:Other ) .
                        t:Location a owl:Class ; rdfs:label "Location" ; rdfs:subClassOf t:Zone .
                        t:Room a owl:Class ; rdfs:label "Room" ; rdfs:subClassOf t:Space ."#);
    let r = run(&source, &target);
    assert_eq!(held(&r).len(), 1, "{r}");
}

#[test]
fn a_conflict_the_ontologies_have_without_any_row_holds_nothing() {
    // s:Odd is under two disjoint classes in the source itself. The Left row
    // gives no entity a conflict it did not already have, so it is kept.
    let source = ttl(
        r#"s:Left a owl:Class ; rdfs:label "Left" ; owl:disjointWith s:Right .
                        s:Right a owl:Class ; rdfs:label "Right" .
                        s:Odd a owl:Class ; rdfs:label "Odd" ;
                              rdfs:subClassOf s:Left , s:Right ."#,
    );
    let target = ttl(r#"t:Left a owl:Class ; rdfs:label "Left" ."#);
    let r = run(&source, &target);
    assert!(held(&r).is_empty(), "{r}");
    let left = row(&r, &format!("{S}Left"), &format!("{T}Left"));
    assert_eq!(left["requires_review"], false, "{left}");
}

#[test]
fn a_row_that_carries_a_conflict_to_the_other_ontology_is_held() {
    // s:Odd cannot have members. The Odd row would make t:Odd, which can,
    // the same, so it is held although it is the only row.
    let source = ttl(
        r#"s:Left a owl:Class ; rdfs:label "Left" ; owl:disjointWith s:Right .
                        s:Right a owl:Class ; rdfs:label "Right" .
                        s:Odd a owl:Class ; rdfs:label "Odd" ;
                              rdfs:subClassOf s:Left , s:Right ."#,
    );
    let target = ttl(r#"t:Odd a owl:Class ; rdfs:label "Odd" ."#);
    let r = run(&source, &target);
    let held = held(&r);
    assert_eq!(held.len(), 1, "{r}");
    assert_eq!(held[0]["source_iri"], format!("{S}Odd"));
    assert_eq!(held[0]["coherence_conflict"]["entity"], format!("{T}Odd"));
    assert_eq!(held[0]["coherence_conflict"]["with"], serde_json::json!([]));
}

#[test]
fn rows_with_nothing_declared_disjoint_are_untouched() {
    let (source, target) = room_and_location();
    let target = target.replace("owl:disjointWith t:Space", "");
    let on = run(&source, &target);
    let off = run_with(&source, &target, &options(false, true));
    assert_eq!(on["incoherent_count"], 0);
    assert_eq!(on["candidates"], off["candidates"]);
}
