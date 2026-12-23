// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Wrong answers the HermiT differential (`tools/dl_differential.py`) found on
//! the SHIQ tableau, each kept as the ontology it was minimised to.
//!
//! Every case here came back from `reason --profile owl-dl` with a wrong
//! "consistent", "satisfiable" or "not subsumed" and `complete: true`. The
//! name is the case's name in the differential: `shiq-1-N` and `owl2-1-N` are
//! the generated ontologies of `--gen-shiq` and `--gen-owl2` with seed 1, and
//! `WebOnt-description-logic-901` is the W3C test of that name, reduced to a
//! consistency question by adding an individual in the premise's left-hand side
//! and not in its right-hand side, with the namespace shortened to `g:`. Each
//! doc comment gives the axioms in Functional Syntax, why HermiT's answer
//! holds, and the completion rule whose absence gave the wrong one.
//!
//! Every expected answer was produced by HermiT 1.4.3.456 (OWL API 4.5.29),
//! run on 2026-12-23 over the same Turtle through
//! `benchmark/reasoner/JavaReasoner.java`.

use open_ontologies::graph::GraphStore;
use open_ontologies::reason::Reasoner;
use std::sync::Arc;

const PREFIXES: &str = r#"
@prefix g: <http://oo-dl-differential.invalid/gen#> .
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
    let v: serde_json::Value = serde_json::from_str(&result).unwrap();
    // The wrong answers all came with `complete: true`, so the right ones
    // have to as well: an answer withdrawn to `complete: false` is not a fix.
    assert_eq!(v["complete"], true, "the run should be complete: {v}");
    assert_eq!(v["search_finished"], true, "{v}");
    v
}

fn g(name: &str) -> String {
    format!("<http://oo-dl-differential.invalid/gen#{name}>")
}

fn assert_inconsistent(body: &str) {
    let v = owl_dl(body);
    assert_eq!(
        v["consistent"], false,
        "HermiT: inconsistent; engine: consistent {}",
        v["consistent"]
    );
}

fn assert_unsatisfiable(body: &str, class: &str) {
    let v = owl_dl(body);
    let unsat = v["unsatisfiable_classes"].as_array().unwrap();
    assert!(
        unsat.iter().any(|c| c.as_str() == Some(&g(class))),
        "HermiT: g:{class} unsatisfiable; engine: unsatisfiable {unsat:?}"
    );
}

fn assert_subsumed(body: &str, sub: &str, sup: &str) {
    let v = owl_dl(body);
    let sups: Vec<&str> = v["classification"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["class"].as_str() == Some(&g(sub)))
        .flat_map(|c| c["superclasses"].as_array().unwrap().iter())
        .filter_map(|s| s.as_str())
        .collect();
    assert!(
        sups.contains(&g(sup).as_str()),
        "HermiT: g:{sub} ⊑ g:{sup}; engine: g:{sub} has superclasses {sups:?}"
    );
}

/// `shiq-1-1107`:
///
/// ```text
/// SubClassOf(ObjectExactCardinality(1 g:r0) g:C0)
/// SubClassOf(ObjectMinCardinality(2 g:r0 ObjectSomeValuesFrom(ObjectInverseOf(g:r0) g:C1)) ObjectMaxCardinality(0 g:r0))
/// DisjointClasses(g:C0 owl:Thing)
/// ClassAssertion(g:C1 g:a2)
/// ObjectPropertyAssertion(g:r0 g:a2 g:a2)
/// ```
///
/// HermiT: inconsistent, because `C0` is empty, so `a2` cannot have exactly one `r0`
/// successor and has at least two. Each has `a2 : C1` as an `r0⁻` neighbour, so `a2` is
/// in `≥2 r0.∃r0⁻.C1` and then in `≤0 r0`, against `a2 r0 a2`. The rule that was
/// missing: the choose rule puts every neighbour of a qualified ≤ bound on one side of
/// its filler.
#[test]
fn shiq_1_1107() {
    assert_inconsistent(
        r#"
        <http://oo-dl-differential.invalid/gen/ontology> a owl:Ontology .
        g:C0 a owl:Class .
        g:C1 a owl:Class .
        g:r0 a owl:ObjectProperty .
        g:a2 a owl:NamedIndividual .
        [ a owl:Restriction ; owl:onProperty g:r0 ; owl:cardinality "1"^^xsd:nonNegativeInteger ] rdfs:subClassOf g:C0 .
        [ a owl:Restriction ; owl:onProperty g:r0 ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onClass [ a owl:Restriction ; owl:onProperty [ owl:inverseOf g:r0 ] ; owl:someValuesFrom g:C1 ] ] rdfs:subClassOf [ a owl:Restriction ; owl:onProperty g:r0 ; owl:maxCardinality "0"^^xsd:nonNegativeInteger ] .
        g:C0 owl:disjointWith owl:Thing .
        g:a2 a g:C1 .
        g:a2 g:r0 g:a2 .
        "#,
    );
}

/// `shiq-1-1269`:
///
/// ```text
/// SubObjectPropertyOf(g:r0 g:r1)
/// FunctionalObjectProperty(g:r1)
/// SubClassOf(g:C0 ObjectExactCardinality(2 g:r0))
/// ```
///
/// HermiT: `g:C0` unsatisfiable, because `=2 r0` needs two distinct `r0` successors,
/// both `r1` successors by `r0 ⊑ r1`, and `r1` is functional. The rule that was
/// missing: the ≥-rule makes its successors pairwise distinct.
#[test]
fn shiq_1_1269() {
    assert_unsatisfiable(
        r#"
        <http://oo-dl-differential.invalid/gen/ontology> a owl:Ontology .
        g:C0 a owl:Class .
        g:r0 a owl:ObjectProperty .
        g:r1 a owl:ObjectProperty .
        g:r0 rdfs:subPropertyOf g:r1 .
        g:r1 a owl:FunctionalProperty .
        g:C0 rdfs:subClassOf [ a owl:Restriction ; owl:onProperty g:r0 ; owl:cardinality "2"^^xsd:nonNegativeInteger ] .
        "#,
        "C0",
    );
}

/// `shiq-1-1392`:
///
/// ```text
/// SubObjectPropertyOf(g:r1 g:r2)
/// FunctionalObjectProperty(g:r2)
/// SubClassOf(g:C0 ObjectSomeValuesFrom(g:r1 g:C3))
/// SubClassOf(ObjectAllValuesFrom(g:r1 g:C3) g:C2)
/// ```
///
/// HermiT: `g:C0 ⊑ g:C2`, because the one `r1` successor `C0` asks for is in `C3`, and
/// functionality of the super-role `r2` keeps it the only one, so `C0` is in `∀r1.C3`
/// and so in `C2`. The rule that was missing: the ≤-rule looks at a bound again
/// whenever the graph changes.
#[test]
fn shiq_1_1392() {
    assert_subsumed(
        r#"
        <http://oo-dl-differential.invalid/gen/ontology> a owl:Ontology .
        g:C0 a owl:Class .
        g:C2 a owl:Class .
        g:C3 a owl:Class .
        g:r1 a owl:ObjectProperty .
        g:r2 a owl:ObjectProperty .
        g:r1 rdfs:subPropertyOf g:r2 .
        g:r2 a owl:FunctionalProperty .
        g:C0 rdfs:subClassOf [ a owl:Restriction ; owl:onProperty g:r1 ; owl:someValuesFrom g:C3 ] .
        [ a owl:Restriction ; owl:onProperty g:r1 ; owl:allValuesFrom g:C3 ] rdfs:subClassOf g:C2 .
        "#,
        "C0",
        "C2",
    );
}

/// `shiq-1-1473`:
///
/// ```text
/// InverseObjectProperties(g:r0 g:r1)
/// SubClassOf(g:C3 ObjectExactCardinality(1 g:r0))
/// SubClassOf(g:C3 ObjectMaxCardinality(0 g:r0 ObjectSomeValuesFrom(g:r1 owl:Thing)))
/// ```
///
/// HermiT: `g:C3` unsatisfiable, because the one `r0` successor of `C3` has `C3` as an
/// `r1` neighbour, since `r1 = r0⁻`, so it is in `∃r1.⊤`, which `≤0 r0.∃r1.⊤` forbids.
/// The rule that was missing: the choose rule puts every neighbour of a qualified ≤
/// bound on one side of its filler.
#[test]
fn shiq_1_1473() {
    assert_unsatisfiable(
        r#"
        <http://oo-dl-differential.invalid/gen/ontology> a owl:Ontology .
        g:C3 a owl:Class .
        g:r0 a owl:ObjectProperty .
        g:r1 a owl:ObjectProperty .
        g:r0 owl:inverseOf g:r1 .
        g:C3 rdfs:subClassOf [ a owl:Restriction ; owl:onProperty g:r0 ; owl:cardinality "1"^^xsd:nonNegativeInteger ] .
        g:C3 rdfs:subClassOf [ a owl:Restriction ; owl:onProperty g:r0 ; owl:maxQualifiedCardinality "0"^^xsd:nonNegativeInteger ; owl:onClass [ a owl:Restriction ; owl:onProperty g:r1 ; owl:someValuesFrom owl:Thing ] ] .
        "#,
        "C3",
    );
}

/// `shiq-1-1556`:
///
/// ```text
/// ObjectPropertyDomain(g:r1 g:C1)
/// SubClassOf(g:C0 ObjectMinCardinality(1 ObjectInverseOf(g:r1)))
/// SubClassOf(ObjectMaxCardinality(0 g:r1) ObjectMaxCardinality(0 ObjectInverseOf(g:r1) ObjectUnionOf(owl:Thing ObjectMaxCardinality(0 g:r1))))
/// ```
///
/// HermiT: `g:C0 ⊑ g:C1`, because a `C0` element outside `C1` has no `r1` successor, by
/// the domain of `r1`, so it is in `≤0 r1` and then in `≤0 r1⁻`, against the `r1`
/// predecessor `C0` asks for. The rule that was missing: the choose rule puts every
/// neighbour of a qualified ≤ bound on one side of its filler.
#[test]
fn shiq_1_1556() {
    assert_subsumed(
        r#"
        <http://oo-dl-differential.invalid/gen/ontology> a owl:Ontology .
        g:C0 a owl:Class .
        g:C1 a owl:Class .
        g:r1 a owl:ObjectProperty .
        g:r1 rdfs:domain g:C1 .
        g:C0 rdfs:subClassOf [ a owl:Restriction ; owl:onProperty [ owl:inverseOf g:r1 ] ; owl:minCardinality "1"^^xsd:nonNegativeInteger ] .
        [ a owl:Restriction ; owl:onProperty g:r1 ; owl:maxCardinality "0"^^xsd:nonNegativeInteger ] rdfs:subClassOf [ a owl:Restriction ; owl:onProperty [ owl:inverseOf g:r1 ] ; owl:maxQualifiedCardinality "0"^^xsd:nonNegativeInteger ; owl:onClass [ a owl:Class ; owl:unionOf ( owl:Thing [ a owl:Restriction ; owl:onProperty g:r1 ; owl:maxCardinality "0"^^xsd:nonNegativeInteger ] ) ] ] .
        "#,
        "C0",
        "C1",
    );
}

/// `shiq-1-1598`:
///
/// ```text
/// InverseFunctionalObjectProperty(g:r0)
/// SubClassOf(ObjectUnionOf(ObjectMaxCardinality(0 ObjectInverseOf(g:r0) g:C0) ObjectAllValuesFrom(ObjectInverseOf(g:r0) g:C0)) ObjectSomeValuesFrom(ObjectInverseOf(g:r0) ObjectComplementOf(g:C4)))
/// ClassAssertion(ObjectAllValuesFrom(ObjectInverseOf(g:r0) g:C4) g:a0)
/// ```
///
/// HermiT: inconsistent, because `r0` is inverse functional, so every element has at
/// most one `r0⁻` neighbour and is in `∀r0⁻.¬C0 ⊔ ∀r0⁻.C0`, the left-hand side
/// (`≤0 r0⁻.C0` is `∀r0⁻.¬C0`). The axiom then gives `a0` an `r0⁻` neighbour in `¬C4`,
/// against `a0 : ∀r0⁻.C4`. The rule that was missing: the ≤-rule looks at a bound again
/// whenever the graph changes.
#[test]
fn shiq_1_1598() {
    assert_inconsistent(
        r#"
        <http://oo-dl-differential.invalid/gen/ontology> a owl:Ontology .
        g:C0 a owl:Class .
        g:C4 a owl:Class .
        g:r0 a owl:ObjectProperty .
        g:a0 a owl:NamedIndividual .
        g:r0 a owl:InverseFunctionalProperty .
        [ a owl:Class ; owl:unionOf ( [ a owl:Restriction ; owl:onProperty [ owl:inverseOf g:r0 ] ; owl:maxQualifiedCardinality "0"^^xsd:nonNegativeInteger ; owl:onClass g:C0 ] [ a owl:Restriction ; owl:onProperty [ owl:inverseOf g:r0 ] ; owl:allValuesFrom g:C0 ] ) ] rdfs:subClassOf [ a owl:Restriction ; owl:onProperty [ owl:inverseOf g:r0 ] ; owl:someValuesFrom [ a owl:Class ; owl:complementOf g:C4 ] ] .
        g:a0 a [ a owl:Restriction ; owl:onProperty [ owl:inverseOf g:r0 ] ; owl:allValuesFrom g:C4 ] .
        "#,
    );
}

/// `shiq-1-1792`:
///
/// ```text
/// SubObjectPropertyOf(g:r0 g:r2)
/// InverseObjectProperties(g:r2 g:r0)
/// FunctionalObjectProperty(g:r0)
/// SubClassOf(g:C3 ObjectMinCardinality(2 g:r2))
/// ClassAssertion(g:C3 g:a0)
/// ```
///
/// HermiT: inconsistent, because `r0 ⊑ r2` with `r2 = r0⁻` makes `r0` symmetric and so
/// equal to `r2`, and `r0` is functional, so `a0` cannot have the two distinct `r2`
/// successors `C3` asks for. The rule that was missing: the ≥-rule makes its successors
/// pairwise distinct.
#[test]
fn shiq_1_1792() {
    assert_inconsistent(
        r#"
        <http://oo-dl-differential.invalid/gen/ontology> a owl:Ontology .
        g:C3 a owl:Class .
        g:r0 a owl:ObjectProperty .
        g:r2 a owl:ObjectProperty .
        g:a0 a owl:NamedIndividual .
        g:r0 rdfs:subPropertyOf g:r2 .
        g:r2 owl:inverseOf g:r0 .
        g:r0 a owl:FunctionalProperty .
        g:C3 rdfs:subClassOf [ a owl:Restriction ; owl:onProperty g:r2 ; owl:minCardinality "2"^^xsd:nonNegativeInteger ] .
        g:a0 a g:C3 .
        "#,
    );
}

/// `shiq-1-1949`:
///
/// ```text
/// FunctionalObjectProperty(g:r1)
/// SubClassOf(ObjectComplementOf(g:C1) g:C2)
/// SubClassOf(ObjectAllValuesFrom(g:r1 g:C0) g:C0)
/// SubClassOf(g:C1 ObjectSomeValuesFrom(ObjectInverseOf(g:r1) g:C2))
/// DisjointClasses(g:C0 ObjectMaxCardinality(0 g:r1 g:C2))
/// ```
///
/// HermiT: `g:C0 ⊑ g:C2`, because a `C0` element `x` outside `C2` is in `C1`, so it has
/// an `r1` predecessor `z`. `r1` is functional, so `x` is the only `r1` successor of
/// `z`, `z` is in `∀r1.C0` and so in `C0`, and the `∃r1.C2` of `C0` then puts `x` in
/// `C2`. The rule that was missing: the ≤-rule looks at a bound again whenever the
/// graph changes.
#[test]
fn shiq_1_1949() {
    assert_subsumed(
        r#"
        <http://oo-dl-differential.invalid/gen/ontology> a owl:Ontology .
        g:C0 a owl:Class .
        g:C1 a owl:Class .
        g:C2 a owl:Class .
        g:r1 a owl:ObjectProperty .
        g:r1 a owl:FunctionalProperty .
        [ a owl:Class ; owl:complementOf g:C1 ] rdfs:subClassOf g:C2 .
        [ a owl:Restriction ; owl:onProperty g:r1 ; owl:allValuesFrom g:C0 ] rdfs:subClassOf g:C0 .
        g:C1 rdfs:subClassOf [ a owl:Restriction ; owl:onProperty [ owl:inverseOf g:r1 ] ; owl:someValuesFrom g:C2 ] .
        g:C0 owl:disjointWith [ a owl:Restriction ; owl:onProperty g:r1 ; owl:maxQualifiedCardinality "0"^^xsd:nonNegativeInteger ; owl:onClass g:C2 ] .
        "#,
        "C0",
        "C2",
    );
}

/// `shiq-1-334`:
///
/// ```text
/// SubClassOf(g:C0 g:C2)
/// DisjointClasses(g:C2 ObjectMinCardinality(2 g:r1 g:C2))
/// SubClassOf(g:C1 ObjectExactCardinality(2 g:r1 ObjectIntersectionOf(g:C0 g:C1)))
/// ```
///
/// HermiT: `g:C1` unsatisfiable, because each of the two distinct `r1` successors that
/// `=2 r1.(C0 ⊓ C1)` asks for is in `C1` itself, so it has two distinct `r1` successors
/// in `C0`, hence in `C2`, and is in `≥2 r1.C2`; `C0 ⊑ C2` also puts it in `C2`, which
/// is disjoint with that. The rule that was missing: the ≥-rule makes its successors
/// pairwise distinct.
#[test]
fn shiq_1_334() {
    assert_unsatisfiable(
        r#"
        <http://oo-dl-differential.invalid/gen/ontology> a owl:Ontology .
        g:C0 a owl:Class .
        g:C1 a owl:Class .
        g:C2 a owl:Class .
        g:r1 a owl:ObjectProperty .
        g:C0 rdfs:subClassOf g:C2 .
        g:C2 owl:disjointWith [ a owl:Restriction ; owl:onProperty g:r1 ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onClass g:C2 ] .
        g:C1 rdfs:subClassOf [ a owl:Restriction ; owl:onProperty g:r1 ; owl:qualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onClass [ a owl:Class ; owl:intersectionOf ( g:C0 g:C1 ) ] ] .
        "#,
        "C1",
    );
}

/// `shiq-1-363`:
///
/// ```text
/// SubObjectPropertyOf(g:r0 g:r1)
/// ObjectPropertyDomain(g:r0 g:C2)
/// SubClassOf(g:C1 ObjectSomeValuesFrom(ObjectInverseOf(g:r0) ObjectMaxCardinality(0 g:r1 ObjectMaxCardinality(0 g:r0))))
/// ```
///
/// HermiT: `g:C1 ⊑ g:C2`, because the `r0⁻` successor `y` of `C1` reaches `C1` by `r0`,
/// so by `r1`, and is in `≤0 r1.≤0 r0`, so `C1` is not in `≤0 r0`: it has an `r0`
/// successor and is in the domain `C2`. The rule that was missing: the choose rule puts
/// every neighbour of a qualified ≤ bound on one side of its filler.
#[test]
fn shiq_1_363() {
    assert_subsumed(
        r#"
        <http://oo-dl-differential.invalid/gen/ontology> a owl:Ontology .
        g:C1 a owl:Class .
        g:C2 a owl:Class .
        g:r0 a owl:ObjectProperty .
        g:r1 a owl:ObjectProperty .
        g:r0 rdfs:subPropertyOf g:r1 .
        g:r0 rdfs:domain g:C2 .
        g:C1 rdfs:subClassOf [ a owl:Restriction ; owl:onProperty [ owl:inverseOf g:r0 ] ; owl:someValuesFrom [ a owl:Restriction ; owl:onProperty g:r1 ; owl:maxQualifiedCardinality "0"^^xsd:nonNegativeInteger ; owl:onClass [ a owl:Restriction ; owl:onProperty g:r0 ; owl:maxCardinality "0"^^xsd:nonNegativeInteger ] ] ] .
        "#,
        "C1",
        "C2",
    );
}

/// `shiq-1-399`:
///
/// ```text
/// FunctionalObjectProperty(g:r0)
/// SubClassOf(ObjectAllValuesFrom(g:r0 g:C2) g:C0)
/// SubClassOf(g:C3 ObjectSomeValuesFrom(g:r0 g:C2))
/// ```
///
/// HermiT: `g:C3 ⊑ g:C0`, because the functional `r0` leaves `C3` one successor, which
/// is in `C2`, so `C3` is in `∀r0.C2` and so in `C0`. The rule that was missing: the
/// ≤-rule looks at a bound again whenever the graph changes.
#[test]
fn shiq_1_399() {
    assert_subsumed(
        r#"
        <http://oo-dl-differential.invalid/gen/ontology> a owl:Ontology .
        g:C0 a owl:Class .
        g:C2 a owl:Class .
        g:C3 a owl:Class .
        g:r0 a owl:ObjectProperty .
        g:r0 a owl:FunctionalProperty .
        [ a owl:Restriction ; owl:onProperty g:r0 ; owl:allValuesFrom g:C2 ] rdfs:subClassOf g:C0 .
        g:C3 rdfs:subClassOf [ a owl:Restriction ; owl:onProperty g:r0 ; owl:someValuesFrom g:C2 ] .
        "#,
        "C3",
        "C0",
    );
}

/// `shiq-1-594`:
///
/// ```text
/// SubObjectPropertyOf(g:r0 g:r2)
/// FunctionalObjectProperty(g:r2)
/// ObjectPropertyRange(g:r1 g:C0)
/// DisjointClasses(g:C1 ObjectMaxCardinality(1 g:r0))
/// SubClassOf(g:C2 g:C1)
/// SubClassOf(g:C0 g:C2)
/// ObjectPropertyAssertion(g:r1 g:a1 g:a1)
/// ```
///
/// HermiT: inconsistent, because `a1 r1 a1` puts `a1` in `C0` by the range, so in `C1`,
/// which needs two distinct `r0` successors, but `r0 ⊑ r2` with `r2` functional allows
/// one. The rule that was missing: the ≥-rule makes its successors pairwise distinct.
#[test]
fn shiq_1_594() {
    assert_inconsistent(
        r#"
        <http://oo-dl-differential.invalid/gen/ontology> a owl:Ontology .
        g:C0 a owl:Class .
        g:C1 a owl:Class .
        g:C2 a owl:Class .
        g:r0 a owl:ObjectProperty .
        g:r1 a owl:ObjectProperty .
        g:r2 a owl:ObjectProperty .
        g:a1 a owl:NamedIndividual .
        g:r0 rdfs:subPropertyOf g:r2 .
        g:r2 a owl:FunctionalProperty .
        g:r1 rdfs:range g:C0 .
        g:C1 owl:disjointWith [ a owl:Restriction ; owl:onProperty g:r0 ; owl:maxCardinality "1"^^xsd:nonNegativeInteger ] .
        g:C2 rdfs:subClassOf g:C1 .
        g:C0 rdfs:subClassOf g:C2 .
        g:a1 g:r1 g:a1 .
        "#,
    );
}

/// `shiq-1-761`:
///
/// ```text
/// FunctionalObjectProperty(g:r0)
/// DisjointClasses(g:C2 ObjectSomeValuesFrom(g:r0 g:C1))
/// ClassAssertion(ObjectIntersectionOf(g:C2 g:C1) g:a1)
/// ObjectPropertyAssertion(g:r0 g:a1 g:a0)
/// ObjectPropertyAssertion(g:r0 g:a2 g:a0)
/// ObjectPropertyAssertion(g:r0 g:a2 g:a1)
/// ```
///
/// HermiT: inconsistent, because `a2 r0 a0` and `a2 r0 a1` with `r0` functional make
/// `a0 = a1`, so `a1 r0 a0` becomes the loop `a1 r0 a1`, and `a1 : C2 ⊓ C1` is then in
/// `∃r0.C1`, which is disjoint with `C2`. The rule that was missing: a ≤ merge keeps
/// the edge between the two merged nodes as a loop.
#[test]
fn shiq_1_761() {
    assert_inconsistent(
        r#"
        <http://oo-dl-differential.invalid/gen/ontology> a owl:Ontology .
        g:C1 a owl:Class .
        g:C2 a owl:Class .
        g:r0 a owl:ObjectProperty .
        g:a0 a owl:NamedIndividual .
        g:a1 a owl:NamedIndividual .
        g:a2 a owl:NamedIndividual .
        g:r0 a owl:FunctionalProperty .
        g:C2 owl:disjointWith [ a owl:Restriction ; owl:onProperty g:r0 ; owl:someValuesFrom g:C1 ] .
        g:a1 a [ a owl:Class ; owl:intersectionOf ( g:C2 g:C1 ) ] .
        g:a1 g:r0 g:a0 .
        g:a2 g:r0 g:a0 .
        g:a2 g:r0 g:a1 .
        "#,
    );
}

/// `owl2-1-1357`:
///
/// ```text
/// FunctionalObjectProperty(g:r0)
/// ObjectPropertyDomain(g:r0 ObjectSomeValuesFrom(g:r0 g:C2))
/// SubClassOf(g:C4 ObjectComplementOf(ObjectAllValuesFrom(g:r0 g:C0)))
/// SubClassOf(g:C2 ObjectSomeValuesFrom(g:r0 g:C0))
/// SubClassOf(ObjectMaxCardinality(0 g:r0 g:C4) g:C3)
/// ```
///
/// HermiT: `g:C0 ⊑ g:C3`, because an element outside `C3` has an `r0` successor in
/// `C4`. The domain of `r0` gives it one in `C2`, and `r0` is functional, so the two
/// are one element in `C2 ⊓ C4`, which needs an `r0` successor in `C0` and one outside
/// it, again one element. So every class is under `C3`, `C0` among them. The rule that
/// was missing: the ≤-rule looks at a bound again whenever the graph changes.
#[test]
fn owl2_1_1357() {
    assert_subsumed(
        r#"
        <http://oo-dl-differential.invalid/gen/ontology> a owl:Ontology .
        g:C0 a owl:Class .
        g:C2 a owl:Class .
        g:C3 a owl:Class .
        g:C4 a owl:Class .
        g:r0 a owl:ObjectProperty .
        g:r0 a owl:FunctionalProperty .
        g:r0 rdfs:domain [ a owl:Restriction ; owl:onProperty g:r0 ; owl:someValuesFrom g:C2 ] .
        g:C4 rdfs:subClassOf [ a owl:Class ; owl:complementOf [ a owl:Restriction ; owl:onProperty g:r0 ; owl:allValuesFrom g:C0 ] ] .
        g:C2 rdfs:subClassOf [ a owl:Restriction ; owl:onProperty g:r0 ; owl:someValuesFrom g:C0 ] .
        [ a owl:Restriction ; owl:onProperty g:r0 ; owl:maxQualifiedCardinality "0"^^xsd:nonNegativeInteger ; owl:onClass g:C4 ] rdfs:subClassOf g:C3 .
        "#,
        "C0",
        "C3",
    );
}

/// `owl2-1-1455`:
///
/// ```text
/// InverseFunctionalObjectProperty(g:r0)
/// SubClassOf(g:C1 ObjectSomeValuesFrom(ObjectInverseOf(g:r0) ObjectUnionOf(g:C4 g:C3)))
/// DisjointClasses(g:C2 ObjectMaxCardinality(0 g:r0 g:C1))
/// SubClassOf(g:C1 ObjectMaxCardinality(0 ObjectInverseOf(g:r0) g:C4))
/// ```
///
/// HermiT: `g:C2 ⊑ g:C3`, because the `r0` successor of a `C2` element `x` is in `C1`.
/// `r0` is inverse functional, so `x` is its only `r0⁻` neighbour and is the one
/// `∃r0⁻.(C4 ⊔ C3)` asks for, and `≤0 r0⁻.C4` keeps `x` out of `C4`, so `x` is in `C3`.
/// The rule that was missing: the ≤-rule looks at a bound again whenever the graph
/// changes.
#[test]
fn owl2_1_1455() {
    assert_subsumed(
        r#"
        <http://oo-dl-differential.invalid/gen/ontology> a owl:Ontology .
        g:C1 a owl:Class .
        g:C2 a owl:Class .
        g:C3 a owl:Class .
        g:C4 a owl:Class .
        g:r0 a owl:ObjectProperty .
        g:r0 a owl:InverseFunctionalProperty .
        g:C1 rdfs:subClassOf [ a owl:Restriction ; owl:onProperty [ owl:inverseOf g:r0 ] ; owl:someValuesFrom [ a owl:Class ; owl:unionOf ( g:C4 g:C3 ) ] ] .
        g:C2 owl:disjointWith [ a owl:Restriction ; owl:onProperty g:r0 ; owl:maxQualifiedCardinality "0"^^xsd:nonNegativeInteger ; owl:onClass g:C1 ] .
        g:C1 rdfs:subClassOf [ a owl:Restriction ; owl:onProperty [ owl:inverseOf g:r0 ] ; owl:maxQualifiedCardinality "0"^^xsd:nonNegativeInteger ; owl:onClass g:C4 ] .
        "#,
        "C2",
        "C3",
    );
}

/// `WebOnt-description-logic-901`:
///
/// ```text
/// SubObjectPropertyOf(g:p g:r)
/// ObjectPropertyRange(g:p g:A)
/// SubObjectPropertyOf(g:q g:r)
/// ObjectPropertyRange(g:q g:B)
/// DisjointClasses(g:A g:B)
/// ClassAssertion(ObjectIntersectionOf(ObjectMinCardinality(2 g:p) ObjectMinCardinality(3 g:q) ObjectComplementOf(ObjectMinCardinality(5 g:r))) g:x0)
/// ```
///
/// HermiT: inconsistent, because `p ⊑ r` and `q ⊑ r` with the disjoint ranges `A` and
/// `B` make the two `p` successors and the three `q` successors five distinct `r`
/// successors, against `¬≥5 r`. The rule that was missing: the ≥-rule makes its
/// successors pairwise distinct.
#[test]
fn webont_description_logic_901() {
    assert_inconsistent(
        r#"
        <http://oo-dl-differential.invalid/gen/ontology> a owl:Ontology .
        g:A a owl:Class .
        g:B a owl:Class .
        g:r a owl:ObjectProperty .
        g:p a owl:ObjectProperty ; rdfs:subPropertyOf g:r ; rdfs:range g:A .
        g:q a owl:ObjectProperty ; rdfs:subPropertyOf g:r ; rdfs:range g:B .
        g:A owl:disjointWith g:B .
        g:x0 a [ a owl:Class ; owl:intersectionOf (
            [ a owl:Restriction ; owl:onProperty g:p ; owl:minCardinality "2"^^xsd:nonNegativeInteger ]
            [ a owl:Restriction ; owl:onProperty g:q ; owl:minCardinality "3"^^xsd:nonNegativeInteger ]
            [ a owl:Class ; owl:complementOf
              [ a owl:Restriction ; owl:onProperty g:r ; owl:minCardinality "5"^^xsd:nonNegativeInteger ] ] ) ] .
        "#,
    );
}

/// `shiq-1-1189`:
///
/// ```text
/// InverseObjectProperties(g:r0 g:r1)
/// SymmetricObjectProperty(g:r0)
/// ObjectPropertyDomain(g:r1 ObjectMaxCardinality(0 g:r0))
/// SubClassOf(g:C2 ObjectSomeValuesFrom(g:r1 g:C0))
/// SubClassOf(g:C1 g:C2)
/// ```
///
/// HermiT: `g:C1` unsatisfiable, because `r1 = r0⁻` and `r0` symmetric make `r1 = r0`,
/// so the `r1` successor of `C2` is an `r0` successor, and the domain of `r1` puts `C2`
/// in `≤0 r0`. `C1 ⊑ C2` takes `C1` with it. The rule that was missing: every inverse a
/// role is declared to have is the same role, a symmetric role included.
#[test]
fn shiq_1_1189() {
    assert_unsatisfiable(
        r#"
        <http://oo-dl-differential.invalid/gen/ontology> a owl:Ontology .
        g:C0 a owl:Class .
        g:C1 a owl:Class .
        g:C2 a owl:Class .
        g:r0 a owl:ObjectProperty .
        g:r1 a owl:ObjectProperty .
        g:r0 owl:inverseOf g:r1 .
        g:r0 a owl:SymmetricProperty .
        g:r1 rdfs:domain [ a owl:Restriction ; owl:onProperty g:r0 ; owl:maxCardinality "0"^^xsd:nonNegativeInteger ] .
        g:C2 rdfs:subClassOf [ a owl:Restriction ; owl:onProperty g:r1 ; owl:someValuesFrom g:C0 ] .
        g:C1 rdfs:subClassOf g:C2 .
        "#,
        "C1",
    );
}

/// `shiq-1-1608`:
///
/// ```text
/// InverseObjectProperties(g:r1 g:r0)
/// SymmetricObjectProperty(g:r1)
/// SubClassOf(g:C1 ObjectSomeValuesFrom(g:r1 ObjectAllValuesFrom(g:r1 g:C0)))
/// ```
///
/// HermiT: `g:C1 ⊑ g:C0`, because `r1` is symmetric, so the `r1` successor of a `C1`
/// element has that element as an `r1` successor, and its `∀r1.C0` puts the element in
/// `C0`. Declaring `r1 owl:inverseOf r0` used to replace the symmetry, so the edge back
/// was never made. The rule that was missing: every inverse a role is declared to have
/// is the same role, a symmetric role included.
#[test]
fn shiq_1_1608() {
    assert_subsumed(
        r#"
        <http://oo-dl-differential.invalid/gen/ontology> a owl:Ontology .
        g:C0 a owl:Class .
        g:C1 a owl:Class .
        g:r0 a owl:ObjectProperty .
        g:r1 a owl:ObjectProperty .
        g:r1 owl:inverseOf g:r0 .
        g:r1 a owl:SymmetricProperty .
        g:C1 rdfs:subClassOf [ a owl:Restriction ; owl:onProperty g:r1 ; owl:someValuesFrom [ a owl:Restriction ; owl:onProperty g:r1 ; owl:allValuesFrom g:C0 ] ] .
        "#,
        "C1",
        "C0",
    );
}

/// `owl2-1-1343`:
///
/// ```text
/// InverseObjectProperties(g:r1 g:r0)
/// SymmetricObjectProperty(g:r0)
/// SubClassOf(g:C2 ObjectSomeValuesFrom(g:r0 ObjectAllValuesFrom(g:r0 g:C0)))
/// ```
///
/// HermiT: `g:C2 ⊑ g:C0`, because the same shape as `shiq-1-1608`, with the symmetry
/// declared on the other role of the pair. The rule that was missing: every inverse a
/// role is declared to have is the same role, a symmetric role included.
#[test]
fn owl2_1_1343() {
    assert_subsumed(
        r#"
        <http://oo-dl-differential.invalid/gen/ontology> a owl:Ontology .
        g:C0 a owl:Class .
        g:C2 a owl:Class .
        g:r0 a owl:ObjectProperty .
        g:r1 a owl:ObjectProperty .
        g:r1 owl:inverseOf g:r0 .
        g:r0 a owl:SymmetricProperty .
        g:C2 rdfs:subClassOf [ a owl:Restriction ; owl:onProperty g:r0 ; owl:someValuesFrom [ a owl:Restriction ; owl:onProperty g:r0 ; owl:allValuesFrom g:C0 ] ] .
        "#,
        "C2",
        "C0",
    );
}

/// `owl2-1-1455` as generated: the case above came from it, minimised
/// against an engine that read `owl:topObjectProperty` as an ordinary role,
/// and the whole ontology stayed wrong after that case was fixed. Minimised
/// again, its bound on `r0⁻` sits under the universal property:
///
/// ```text
/// InverseFunctionalObjectProperty(g:r0)
/// SubClassOf(g:C1 ObjectSomeValuesFrom(ObjectInverseOf(g:r0) ObjectUnionOf(g:C4 g:C3)))
/// DisjointClasses(g:C2 ObjectMaxCardinality(0 g:r0 g:C1))
/// SubClassOf(g:C1 ObjectAllValuesFrom(owl:topObjectProperty ObjectMaxCardinality(0 ObjectInverseOf(g:r0) g:C4)))
/// ```
///
/// HermiT: `g:C2 ⊑ g:C3`, for the reason above, once `≤0 r0⁻.C4` holds of the
/// `r0` successor in `C1`, which `∀U` puts on every element. The rule that was
/// missing: a universal restriction on the universal property reaches every
/// element.
#[test]
fn owl2_1_1455_as_generated() {
    assert_subsumed(
        r#"
        <http://oo-dl-differential.invalid/gen/ontology> a owl:Ontology .
        g:C1 a owl:Class .
        g:C2 a owl:Class .
        g:C3 a owl:Class .
        g:C4 a owl:Class .
        g:r0 a owl:ObjectProperty .
        g:r0 a owl:InverseFunctionalProperty .
        g:C1 rdfs:subClassOf [ a owl:Restriction ; owl:onProperty [ owl:inverseOf g:r0 ] ; owl:someValuesFrom [ a owl:Class ; owl:unionOf ( g:C4 g:C3 ) ] ] .
        g:C2 owl:disjointWith [ a owl:Restriction ; owl:onProperty g:r0 ; owl:maxQualifiedCardinality "0"^^xsd:nonNegativeInteger ; owl:onClass g:C1 ] .
        g:C1 rdfs:subClassOf [ a owl:Restriction ; owl:onProperty owl:topObjectProperty ; owl:allValuesFrom [ a owl:Restriction ; owl:onProperty [ owl:inverseOf g:r0 ] ; owl:maxQualifiedCardinality "0"^^xsd:nonNegativeInteger ; owl:onClass g:C4 ] ] .
        "#,
        "C2",
        "C3",
    );
}
