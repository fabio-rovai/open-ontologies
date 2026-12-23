// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! OWL 2 vocabulary the SHIQ tableau read wrongly, found by the HermiT
//! differential (`tools/dl_differential.py`) on the W3C OWL 2 tests and the
//! repository's own fixtures. Each test not named `control_` gave a wrong
//! "consistent", "satisfiable" or "not subsumed" with `complete: true`.
//!
//! Every expected answer was produced by HermiT 1.4.3.456 (OWL API 4.5.29),
//! run on 2026-12-23 over the same Turtle through
//! `benchmark/reasoner/JavaReasoner.java`.

use open_ontologies::graph::GraphStore;
use open_ontologies::reason::Reasoner;
use std::sync::Arc;

const PREFIXES: &str = r#"
@prefix ex: <http://example.org/> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
"#;

fn owl_dl(body: &str) -> serde_json::Value {
    open_ontologies::runtime::set_tableaux_test_timeout_ms(0);
    open_ontologies::runtime::set_classify_timeout_ms(0);
    let store = Arc::new(GraphStore::new());
    store
        .load_turtle(&format!("{PREFIXES}{body}"), None)
        .unwrap();
    let result = Reasoner::run(&store, "owl-dl", false).unwrap();
    serde_json::from_str(&result).unwrap()
}

/// HermiT's consistency answer, given with `complete: true` and nothing left
/// unmodelled, since the wrong answers all came that way.
fn assert_consistent(body: &str, hermit: bool) {
    let v = owl_dl(body);
    assert_eq!(
        v["consistent"], hermit,
        "HermiT: consistent {hermit}; engine: consistent {} with complete {} and \
         constructs_not_modelled {}",
        v["consistent"], v["complete"], v["constructs_not_modelled"]
    );
    assert_eq!(v["complete"], true, "{v}");
}

// ── owl:Nothing on an individual ─────────────────────────────────────────

/// `ex:ghost a owl:Nothing`, the repository's
/// `tests/fixtures/clash-coverage/cls-nothing2.ttl`. `owl:Nothing` is kept
/// out of the named classes, so it counted as no type, and an individual with
/// no other type was not an individual at all. HermiT: inconsistent.
#[test]
fn an_individual_typed_nothing_is_a_contradiction() {
    assert_consistent("ex:ghost a owl:Nothing .", false);
}

/// The same with the individual declared, so it was an individual but its
/// one type was dropped. HermiT: inconsistent.
#[test]
fn a_declared_individual_typed_nothing_is_a_contradiction() {
    assert_consistent("ex:ghost a owl:NamedIndividual, owl:Nothing .", false);
}

/// An anonymous individual typed `owl:Nothing`, the W3C test
/// `WebOnt-Nothing-001`. HermiT: inconsistent.
#[test]
fn an_anonymous_individual_typed_nothing_is_a_contradiction() {
    assert_consistent("[] a owl:Nothing .", false);
}

/// Control: `owl:Thing` as an individual's type. HermiT: consistent.
#[test]
fn control_an_individual_typed_thing() {
    assert_consistent("ex:x a owl:NamedIndividual, owl:Thing .", true);
}

/// Control: `owl:Nothing` as a superclass, with no individual in the class.
/// The class is empty and the ontology consistent. HermiT: consistent, `ex:A`
/// unsatisfiable.
#[test]
fn control_nothing_as_a_superclass() {
    let v = owl_dl(
        r#"
        ex:A a owl:Class ; rdfs:subClassOf owl:Nothing .
        ex:x a owl:NamedIndividual .
        "#,
    );
    assert_eq!(v["consistent"], true, "{v}");
    assert_eq!(v["unsatisfiable_classes"], serde_json::json!(["<http://example.org/A>"]), "{v}");
    assert_eq!(v["complete"], true, "{v}");
}

// ── a named operand of a class constructor ──────────────────────────────

/// `:Mortal owl:complementOf :Immortal` and `:leo a :Mortal , :Immortal`, the
/// repository's `tests/fixtures/clash-coverage/cls-com.ttl`. The OWL API reads
/// the first as `Mortal ≡ ¬Immortal`, and so did this parser, but `:Immortal`
/// is declared nowhere, so it was not a class and `:leo`'s type `:Immortal`
/// was dropped. HermiT: inconsistent.
#[test]
fn an_undeclared_complement_operand_is_a_class() {
    assert_consistent(
        r#"
        ex:Mortal owl:complementOf ex:Immortal .
        ex:leo a ex:Mortal , ex:Immortal .
        "#,
        false,
    );
}

/// The same for a member of a named union: `:x a :B` with `:B` declared
/// nowhere but in `:A owl:unionOf ( :B :C )`, and `:A` disjoint with `:E`.
/// HermiT: inconsistent.
#[test]
fn an_undeclared_union_member_is_a_class() {
    assert_consistent(
        r#"
        ex:A owl:unionOf ( ex:B ex:C ) .
        ex:A owl:disjointWith ex:E .
        ex:x a ex:B , ex:E .
        "#,
        false,
    );
}

/// Control: `:leo` in `:Mortal` only. HermiT: consistent.
#[test]
fn control_an_individual_on_one_side_of_a_complement() {
    assert_consistent(
        r#"
        ex:Mortal owl:complementOf ex:Immortal .
        ex:leo a ex:Mortal .
        "#,
        true,
    );
}

// ── the empty properties ────────────────────────────────────────────────

/// HermiT's unsatisfiable classes, in a consistent ontology, with
/// `complete: true`.
fn assert_unsatisfiable(body: &str, hermit: &[&str]) {
    let v = owl_dl(body);
    assert_eq!(v["consistent"], true, "HermiT: consistent; engine: {v}");
    let mut got: Vec<String> = v["unsatisfiable_classes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap().to_string())
        .collect();
    got.sort();
    let want: Vec<String> = hermit.iter().map(|c| format!("<http://example.org/{c}>")).collect();
    assert_eq!(got, want, "HermiT: unsatisfiable {hermit:?}; engine: {v}");
    assert_eq!(v["complete"], true, "{v}");
}

/// `ClassAssertion(ObjectSomeValuesFrom(owl:bottomObjectProperty owl:Thing)
/// ex:i)`, the W3C test `New-Feature-BottomObjectProperty-001`. No pair is in
/// `owl:bottomObjectProperty`, so `∃⊥.⊤` is empty. It was read as an
/// ordinary role and given a successor. HermiT: inconsistent.
#[test]
fn an_existential_on_the_bottom_object_property_is_a_contradiction() {
    assert_consistent(
        r#"
        ex:i a owl:NamedIndividual , [ a owl:Restriction ;
            owl:onProperty owl:bottomObjectProperty ; owl:someValuesFrom owl:Thing ] .
        "#,
        false,
    );
}

/// `ClassAssertion(DataSomeValuesFrom(owl:bottomDataProperty rdfs:Literal)
/// ex:i)`, the W3C test `New-Feature-BottomDataProperty-001`. HermiT:
/// inconsistent.
#[test]
fn an_existential_on_the_bottom_data_property_is_a_contradiction() {
    assert_consistent(
        r#"
        ex:i a owl:NamedIndividual , [ a owl:Restriction ;
            owl:onProperty owl:bottomDataProperty ; owl:someValuesFrom rdfs:Literal ] .
        "#,
        false,
    );
}

/// `ex:a owl:bottomObjectProperty ex:b`, with nothing declared. HermiT:
/// inconsistent.
#[test]
fn an_assertion_on_the_bottom_object_property_is_a_contradiction() {
    assert_consistent("ex:a owl:bottomObjectProperty ex:b .", false);
}

/// `ex:a owl:bottomDataProperty "x"`, with nothing declared. HermiT:
/// inconsistent.
#[test]
fn a_value_on_the_bottom_data_property_is_a_contradiction() {
    assert_consistent(r#"ex:a owl:bottomDataProperty "x" ."#, false);
}

/// A sub-property of `owl:bottomObjectProperty` is empty too, so an
/// assertion on it is a contradiction. HermiT: inconsistent.
#[test]
fn an_assertion_on_a_sub_property_of_the_bottom_object_property_is_a_contradiction() {
    assert_consistent(
        r#"
        ex:p a owl:ObjectProperty ; rdfs:subPropertyOf owl:bottomObjectProperty .
        ex:a a owl:NamedIndividual ; ex:p ex:b .
        ex:b a owl:NamedIndividual .
        "#,
        false,
    );
}

/// The same for a sub-property of `owl:bottomDataProperty`. HermiT:
/// inconsistent.
#[test]
fn a_value_on_a_sub_property_of_the_bottom_data_property_is_a_contradiction() {
    assert_consistent(
        r#"
        ex:d a owl:DatatypeProperty ; rdfs:subPropertyOf owl:bottomDataProperty .
        ex:a a owl:NamedIndividual ; ex:d "1" .
        "#,
        false,
    );
}

/// `A ⊑ ∃⊥.B` and `D ⊑ ≥1 ⊥` make `A` and `D` empty, while `C ⊑ ∀⊥.⊥`
/// and `E ⊑ ≤0 ⊥` hold of everything. HermiT: `A` and `D` unsatisfiable.
#[test]
fn restrictions_on_the_bottom_object_property() {
    assert_unsatisfiable(
        r#"
        ex:A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ;
            owl:onProperty owl:bottomObjectProperty ; owl:someValuesFrom ex:B ] .
        ex:B a owl:Class .
        ex:C a owl:Class ; rdfs:subClassOf [ a owl:Restriction ;
            owl:onProperty owl:bottomObjectProperty ; owl:allValuesFrom owl:Nothing ] .
        ex:D a owl:Class ; rdfs:subClassOf [ a owl:Restriction ;
            owl:onProperty owl:bottomObjectProperty ;
            owl:minCardinality "1"^^xsd:nonNegativeInteger ] .
        ex:E a owl:Class ; rdfs:subClassOf [ a owl:Restriction ;
            owl:onProperty owl:bottomObjectProperty ;
            owl:maxCardinality "0"^^xsd:nonNegativeInteger ] .
        "#,
        &["A", "D"],
    );
}

/// `A ⊑ ≥20000 ⊥` is `A ⊑ ⊥` whatever the number, which is more successors
/// than the tableau's node bound. HermiT: `A` unsatisfiable.
#[test]
fn a_large_minimum_on_the_bottom_object_property_is_empty() {
    assert_unsatisfiable(
        r#"
        ex:A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ;
            owl:onProperty owl:bottomObjectProperty ;
            owl:minCardinality "20000"^^xsd:nonNegativeInteger ] .
        "#,
        &["A"],
    );
}

/// The inverse of an empty role is empty: `A ⊑ ∃p⁻.B` with `p ⊑ ⊥`.
/// HermiT: `A` unsatisfiable.
#[test]
fn the_inverse_of_an_empty_role_is_empty() {
    assert_unsatisfiable(
        r#"
        ex:p a owl:ObjectProperty ; rdfs:subPropertyOf owl:bottomObjectProperty .
        ex:A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ;
            owl:onProperty [ owl:inverseOf ex:p ] ; owl:someValuesFrom ex:B ] .
        ex:B a owl:Class .
        "#,
        &["A"],
    );
}

/// Control: a role beside an empty one is not empty. `ex:p ⊑ ex:q`, an
/// `ex:p` edge, and `owl:bottomObjectProperty` named elsewhere. HermiT:
/// consistent, no class unsatisfiable.
#[test]
fn control_a_role_beside_the_bottom_object_property_is_not_empty() {
    assert_unsatisfiable(
        r#"
        ex:p a owl:ObjectProperty ; rdfs:subPropertyOf ex:q .
        ex:q a owl:ObjectProperty .
        ex:a a owl:NamedIndividual ; ex:p ex:b .
        ex:b a owl:NamedIndividual .
        ex:A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ;
            owl:onProperty owl:bottomObjectProperty ; owl:allValuesFrom owl:Nothing ] .
        "#,
        &[],
    );
}
