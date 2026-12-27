// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! `align` reads properties and individuals as well as classes.
//!
//! A class is compared with classes, a property with properties and an
//! individual with individuals. Code lists often label each value with its
//! code and put the name in a short comment, so a short comment that names
//! only one entity on its side is read as a name of a property or an
//! individual too.

use open_ontologies::align::AlignmentEngine;
use open_ontologies::graph::GraphStore;
use open_ontologies::state::StateDb;
use serde_json::Value;
use std::sync::Arc;

fn engine() -> AlignmentEngine {
    let dir = tempfile::tempdir().unwrap();
    let db = StateDb::open(&dir.path().join("state.db")).unwrap();
    std::mem::forget(dir);
    AlignmentEngine::new(db, Arc::new(GraphStore::new()))
}

fn run(source: &str, target: &str) -> Value {
    serde_json::from_str(
        &engine()
            .align_with_thresholds(source, Some(target), 0.95, 0.5, true)
            .unwrap(),
    )
    .unwrap()
}

fn row<'a>(r: &'a Value, s: &str, t: &str) -> Option<&'a Value> {
    r["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["source_iri"] == s && c["target_iri"] == t)
}

const PREFIXES: &str = r#"
    @prefix owl: <http://www.w3.org/2002/07/owl#> .
    @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
    @prefix s: <http://kinds-src.example/> .
    @prefix t: <http://kinds-tgt.example/> .
"#;

fn src(body: &str) -> String {
    format!("{PREFIXES}{body}")
}

#[test]
fn a_property_is_aligned_with_a_property() {
    let r = run(
        &src(r#"s:Part a owl:Class ; rdfs:label "Part" .
                s:hasPart a owl:ObjectProperty ; rdfs:label "has part" ; rdfs:domain s:Part ."#),
        &src(r#"t:Part a owl:Class ; rdfs:label "Part" .
                t:hasPart a owl:ObjectProperty ; rdfs:label "has part" ; rdfs:domain t:Part ."#),
    );
    let p = row(
        &r,
        "http://kinds-src.example/hasPart",
        "http://kinds-tgt.example/hasPart",
    )
    .expect("property row");
    assert_eq!(p["entity_kind"], "property");
    // A shared domain is the structural support the OWL claim needs.
    assert_eq!(p["relation"], "owl:equivalentProperty");
    assert_eq!(p["requires_review"], false);
    let c = row(
        &r,
        "http://kinds-src.example/Part",
        "http://kinds-tgt.example/Part",
    )
    .expect("class row");
    assert_eq!(c["entity_kind"], "class");
}

#[test]
fn a_property_is_never_paired_with_a_class() {
    let r = run(
        &src(r#"s:part a owl:ObjectProperty ; rdfs:label "part" ."#),
        &src(r#"t:Part a owl:Class ; rdfs:label "Part" ."#),
    );
    assert!(r["candidates"].as_array().unwrap().is_empty(), "{r}");
}

#[test]
fn an_individual_is_aligned_with_an_individual_and_a_shared_type_makes_it_same_as() {
    let r = run(
        &src(r#"s:City a owl:Class ; rdfs:label "City" .
                s:paris a owl:NamedIndividual , s:City ; rdfs:label "Paris" .
                s:lyon a s:City ; rdfs:label "Lyon" ."#),
        &src(r#"t:City a owl:Class ; rdfs:label "City" .
                t:Paris a owl:NamedIndividual , t:City ; rdfs:label "Paris" .
                t:Lyon a owl:NamedIndividual ; rdfs:label "Lyon" ."#),
    );
    let paris = row(
        &r,
        "http://kinds-src.example/paris",
        "http://kinds-tgt.example/Paris",
    )
    .expect("Paris row");
    assert_eq!(paris["entity_kind"], "individual");
    assert_eq!(paris["relation"], "owl:sameAs");
    // Typed by a declared class but never declared owl:NamedIndividual: still
    // an individual. With no shared type the name alone gives exactMatch.
    let lyon = row(
        &r,
        "http://kinds-src.example/lyon",
        "http://kinds-tgt.example/Lyon",
    )
    .expect("Lyon row");
    assert_eq!(lyon["entity_kind"], "individual");
    assert_eq!(lyon["relation"], "skos:exactMatch");
}

#[test]
fn a_short_comment_names_a_code_list_value() {
    let r = run(
        &src(
            r#"s:BRB a owl:NamedIndividual ; rdfs:label "BRB" ; rdfs:comment """
                  Barbados
                """ ."#,
        ),
        &src(r#"t:Country_BB_BARBADOS a owl:NamedIndividual ; rdfs:label "BARBADOS" ."#),
    );
    let c = row(
        &r,
        "http://kinds-src.example/BRB",
        "http://kinds-tgt.example/Country_BB_BARBADOS",
    )
    .expect("the comment name matches the label");
    assert_eq!(c["requires_review"], false);
}

#[test]
fn a_comment_carried_by_two_entities_names_neither() {
    let r = run(
        &src(
            r#"s:NKN1 a owl:NamedIndividual ; rdfs:label "NKN1" ; rdfs:comment "Not known" .
                s:NKN2 a owl:NamedIndividual ; rdfs:label "NKN2" ; rdfs:comment "Not known" ."#,
        ),
        &src(r#"t:notKnown a owl:NamedIndividual ; rdfs:label "Not known" ."#),
    );
    assert!(
        row(
            &r,
            "http://kinds-src.example/NKN1",
            "http://kinds-tgt.example/notKnown"
        )
        .is_none(),
        "{r}"
    );
    assert!(
        row(
            &r,
            "http://kinds-src.example/NKN2",
            "http://kinds-tgt.example/notKnown"
        )
        .is_none(),
        "{r}"
    );
}

#[test]
fn a_long_comment_is_not_a_name() {
    let r = run(
        &src(
            r#"s:v1 a owl:NamedIndividual ; rdfs:label "V1" ; rdfs:comment "The value used when nothing is known" ."#,
        ),
        &src(r#"t:v a owl:NamedIndividual ; rdfs:label "The value used when nothing is known" ."#),
    );
    assert!(
        row(
            &r,
            "http://kinds-src.example/v1",
            "http://kinds-tgt.example/v"
        )
        .is_none(),
        "{r}"
    );
}

#[test]
fn a_punned_pair_is_reported_once() {
    let r = run(
        &src(r#"s:Office a owl:Class , owl:NamedIndividual ; rdfs:label "Office" ."#),
        &src(r#"t:Office a owl:Class , owl:NamedIndividual ; rdfs:label "Office" ."#),
    );
    let rows: Vec<&Value> = r["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["source_iri"] == "http://kinds-src.example/Office")
        .collect();
    assert_eq!(rows.len(), 1, "{r}");
    assert_eq!(rows[0]["entity_kind"], "class");
}

#[test]
fn an_individual_can_match_a_punned_target() {
    let r = run(
        &src(r#"s:Office a owl:NamedIndividual ; rdfs:label "Office" ."#),
        &src(r#"t:Office a owl:Class , owl:NamedIndividual ; rdfs:label "Office" ."#),
    );
    let c = row(
        &r,
        "http://kinds-src.example/Office",
        "http://kinds-tgt.example/Office",
    )
    .expect("row");
    assert_eq!(c["entity_kind"], "individual");
}

/// Brick states `brick:Office isReplacedBy rec:Office`: one concept under two
/// IRIs. A source class that ties on both keeps both rows, and neither is
/// ambiguous.
#[test]
fn a_declared_copy_keeps_both_rows() {
    let r = run(
        &src(r#"s:Office a owl:Class ; rdfs:label "Office" ."#),
        &format!(
            "{PREFIXES}{}",
            r#"@prefix brick: <https://brickschema.org/schema/Brick#> .
               @prefix rec: <https://w3id.org/rec#> .
               brick:Office a owl:Class ; rdfs:label "Office" ; owl:deprecated true ; brick:isReplacedBy rec:Office .
               rec:Office a owl:Class ; rdfs:label "Office" ."#
        ),
    );
    for t in [
        "https://brickschema.org/schema/Brick#Office",
        "https://w3id.org/rec#Office",
    ] {
        let c = row(&r, "http://kinds-src.example/Office", t)
            .unwrap_or_else(|| panic!("row to {t}: {r}"));
        assert_eq!(c["ambiguous"], false, "{c}");
        assert_eq!(c["requires_review"], false, "{c}");
    }
}

/// Two classes in one source ontology declared equivalent both map to the
/// one target class.
#[test]
fn a_declared_equivalence_on_the_source_side_keeps_both_rows() {
    let r = run(
        &src(
            r#"s:Country a owl:Class ; rdfs:label "Country" ; owl:equivalentClass s:LocCountry .
                s:LocCountry a owl:Class ; rdfs:label "Country" ."#,
        ),
        &src(r#"t:Country a owl:Class ; rdfs:label "Country" ."#),
    );
    assert!(
        row(
            &r,
            "http://kinds-src.example/Country",
            "http://kinds-tgt.example/Country"
        )
        .is_some(),
        "{r}"
    );
    assert!(
        row(
            &r,
            "http://kinds-src.example/LocCountry",
            "http://kinds-tgt.example/Country"
        )
        .is_some(),
        "{r}"
    );
}

/// Two classes that share a name and nothing else stay rivals.
#[test]
fn a_shared_name_alone_is_still_a_tie() {
    let r = run(
        &src(r#"s:Door a owl:Class ; rdfs:label "Door" ."#),
        &src(r#"t:BuildingDoor a owl:Class ; rdfs:label "Door" .
                t:EnergyDoor a owl:Class ; rdfs:label "Door" ."#),
    );
    let rows: Vec<&Value> = r["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["source_iri"] == "http://kinds-src.example/Door")
        .collect();
    assert_eq!(rows.len(), 1, "{r}");
    assert_eq!(rows[0]["ambiguous"], true);
}
