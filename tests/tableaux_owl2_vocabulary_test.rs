// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! OWL 2 vocabulary the SHIQ tableau read wrongly, found by the HermiT
//! differential (`tools/dl_differential.py`) on the W3C OWL 2 tests and the
//! repository's own fixtures, and by probes of the same constructs written
//! beside them. Each test not named `control_` came back with
//! `complete: true`, most of them with a wrong "consistent", "satisfiable"
//! or "not subsumed". The tests with `reported` in their names are cases the
//! engine does not settle, or that HermiT refuses as outside OWL 2 DL, and
//! they check that the answer is withheld; each says what HermiT does.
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
    assert_eq!(
        v["unsatisfiable_classes"],
        serde_json::json!(["<http://example.org/A>"]),
        "{v}"
    );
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
    let want: Vec<String> = hermit
        .iter()
        .map(|c| format!("<http://example.org/{c}>"))
        .collect();
    assert_eq!(got, want, "HermiT: unsatisfiable {hermit:?}; engine: {v}");
    assert_eq!(v["complete"], true, "{v}");
}

/// For a number restriction on `owl:topObjectProperty` or
/// `owl:bottomObjectProperty`. Section 11.1 of the OWL 2 Structural
/// Specification makes both properties composite, so such a restriction is
/// outside OWL 2 DL (the OWL API's OWL2DLProfile reports
/// UseOfNonSimplePropertyInCardinalityRestriction), and the `owl-dl` report
/// withholds its answer. The tableau's own reading is still pinned: run on
/// its own, it gives HermiT's unsatisfiable classes with `complete: true`.
fn assert_unsatisfiable_outside_owl2_dl(body: &str, hermit: &[&str]) {
    open_ontologies::runtime::set_tableaux_test_timeout_ms(0);
    open_ontologies::runtime::set_classify_timeout_ms(0);
    let store = Arc::new(GraphStore::new());
    store
        .load_turtle(&format!("{PREFIXES}{body}"), None)
        .unwrap();
    let raw = open_ontologies::tableaux::DlReasoner::run(&store, false).unwrap();
    let t: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(t["consistent"], true, "HermiT: consistent; tableau: {t}");
    let mut got: Vec<String> = t["unsatisfiable_classes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap().to_string())
        .collect();
    got.sort();
    let want: Vec<String> = hermit
        .iter()
        .map(|c| format!("<http://example.org/{c}>"))
        .collect();
    assert_eq!(got, want, "HermiT: unsatisfiable {hermit:?}; tableau: {t}");
    assert_eq!(t["complete"], true, "{t}");

    let v = owl_dl(body);
    assert_eq!(v["owl2_dl"]["in_owl2_dl"], false, "{v}");
    assert!(
        v["owl2_dl"]["violations"]
            .as_array()
            .unwrap()
            .iter()
            .all(|x| x["kind"] == "restriction_on_simple_roles"),
        "{v}"
    );
    assert_eq!(v["consistent"], serde_json::Value::Null, "{v}");
    assert_eq!(v["complete"], false, "{v}");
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
/// The two number restrictions put the ontology outside OWL 2 DL.
#[test]
fn restrictions_on_the_bottom_object_property() {
    assert_unsatisfiable_outside_owl2_dl(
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
/// than the tableau's node bound. HermiT: `A` unsatisfiable. The number
/// restriction puts the ontology outside OWL 2 DL.
#[test]
fn a_large_minimum_on_the_bottom_object_property_is_empty() {
    assert_unsatisfiable_outside_owl2_dl(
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

// ── the universal property ──────────────────────────────────────────────

/// HermiT's subsumptions between satisfiable named classes, in a consistent
/// ontology, given with `complete: true`.
fn assert_subsumptions(body: &str, hermit: &[&str]) {
    let v = owl_dl(body);
    assert_eq!(v["consistent"], true, "HermiT: consistent; engine: {v}");
    let name = |c: &serde_json::Value| {
        c.as_str()
            .unwrap()
            .trim_start_matches("<http://example.org/")
            .trim_end_matches('>')
            .to_string()
    };
    let mut got: Vec<String> = Vec::new();
    for entry in v["classification"].as_array().unwrap() {
        for sup in entry["superclasses"].as_array().unwrap() {
            let sup = name(sup);
            if !sup.ends_with("owl#Thing") {
                got.push(format!("{} -> {sup}", name(&entry["class"])));
            }
        }
    }
    got.sort();
    let want: Vec<String> = hermit.iter().map(|s| s.to_string()).collect();
    assert_eq!(got, want, "HermiT: {hermit:?}; engine: {v}");
    assert_eq!(v["complete"], true, "{v}");
}

/// `ClassAssertion(ObjectComplementOf(ObjectSomeValuesFrom(owl:topObjectProperty
/// owl:Thing)) ex:i)`, the W3C test `New-Feature-TopObjectProperty-001`.
/// `owl:topObjectProperty` relates every element to every element, `ex:i`
/// included, so `ex:i` has a successor whatever else is true. It was read as
/// an ordinary role, and `∀u.⊥` held of an individual with no edges. HermiT:
/// inconsistent.
#[test]
fn every_individual_has_a_successor_on_the_universal_property() {
    assert_consistent(
        r#"
        ex:i a owl:NamedIndividual , [ a owl:Class ; owl:complementOf [ a owl:Restriction ;
            owl:onProperty owl:topObjectProperty ; owl:someValuesFrom owl:Thing ] ] .
        "#,
        false,
    );
}

/// `∃u.C0 ⊑ C1`, the generated case `owl2-1-1035`: once anything is a `C0`,
/// every element is a `C1`, a `C0` among them. HermiT: `C0 ⊑ C1`.
#[test]
fn an_existential_on_the_universal_property_reaches_every_element() {
    assert_subsumptions(
        r#"
        ex:C0 a owl:Class . ex:C1 a owl:Class .
        [ a owl:Restriction ; owl:onProperty owl:topObjectProperty ; owl:someValuesFrom ex:C0 ]
            rdfs:subClassOf ex:C1 .
        "#,
        &["C0 -> C1"],
    );
}

/// `C1 ⊑ C2` and `C2 ⊑ ∀u.C0`, the generated case `owl2-1-13`: a `C2` puts
/// every element in `C0`, itself included. HermiT: `C1 ⊑ C0`, `C1 ⊑ C2`,
/// `C2 ⊑ C0`.
#[test]
fn a_universal_on_the_universal_property_reaches_every_element() {
    assert_subsumptions(
        r#"
        ex:C0 a owl:Class . ex:C1 a owl:Class . ex:C2 a owl:Class .
        ex:C1 rdfs:subClassOf ex:C2 .
        ex:C2 rdfs:subClassOf [ a owl:Restriction ;
            owl:onProperty owl:topObjectProperty ; owl:allValuesFrom ex:C0 ] .
        "#,
        &["C1 -> C0", "C1 -> C2", "C2 -> C0"],
    );
}

/// `∀u.D` on an `A` reaches the `r`-successor of the `r`-successor `A`
/// must have, which is an `E`, and `E` is disjoint with `D`. That node is
/// made after the `∀` has been met, so it is the rule for later nodes that
/// puts `D` there. HermiT: `A` unsatisfiable.
#[test]
fn a_universal_on_the_universal_property_reaches_a_later_successor() {
    assert_unsatisfiable(
        r#"
        ex:r a owl:ObjectProperty .
        ex:A a owl:Class . ex:C a owl:Class . ex:D a owl:Class . ex:E a owl:Class ;
            owl:disjointWith ex:D .
        ex:A rdfs:subClassOf [ a owl:Restriction ; owl:onProperty ex:r ; owl:someValuesFrom ex:C ] ,
            [ a owl:Restriction ; owl:onProperty owl:topObjectProperty ; owl:allValuesFrom ex:D ] .
        ex:C rdfs:subClassOf [ a owl:Restriction ; owl:onProperty ex:r ; owl:someValuesFrom ex:E ] .
        "#,
        &["A"],
    );
}

/// `∃u.C0 ⊑ C1` with `C0` disjoint with `C1`, the generated case
/// `owl2-1-97`: a `C0` would make itself a `C1`. HermiT: `C0`
/// unsatisfiable.
#[test]
fn a_class_that_puts_every_element_in_a_disjoint_class_is_empty() {
    assert_unsatisfiable(
        r#"
        ex:C0 a owl:Class ; owl:disjointWith ex:C1 . ex:C1 a owl:Class .
        [ a owl:Restriction ; owl:onProperty owl:topObjectProperty ; owl:someValuesFrom ex:C0 ]
            rdfs:subClassOf ex:C1 .
        "#,
        &["C0"],
    );
}

/// `∃u.C1 ⊑ C1`, `C3` disjoint with `C1` and an individual in `C3`, the
/// generated case `owl2-1-1651`. A `C1` would make every element a `C1`, the
/// individual included, so `C1` is empty. The class is satisfiable on its
/// own, so this needs the individuals in its test. HermiT: `C1`
/// unsatisfiable.
#[test]
fn the_universal_property_reaches_the_individuals() {
    assert_unsatisfiable(
        r#"
        ex:C1 a owl:Class . ex:C3 a owl:Class ; owl:disjointWith ex:C1 .
        ex:a2 a owl:NamedIndividual , ex:C3 .
        [ a owl:Restriction ; owl:onProperty owl:topObjectProperty ; owl:someValuesFrom ex:C1 ]
            rdfs:subClassOf ex:C1 .
        "#,
        &["C1"],
    );
}

/// `A ⊑ ∀u.B` and an individual outside `B`. HermiT: `A` unsatisfiable.
#[test]
fn an_individual_outside_a_universal_restriction_empties_the_class() {
    assert_unsatisfiable(
        r#"
        ex:A a owl:Class . ex:B a owl:Class .
        ex:A rdfs:subClassOf [ a owl:Restriction ;
            owl:onProperty owl:topObjectProperty ; owl:allValuesFrom ex:B ] .
        ex:x a owl:NamedIndividual , [ a owl:Class ; owl:complementOf ex:B ] .
        "#,
        &["A"],
    );
}

/// `A ⊑ ≤0 u.B` and an individual in `A`: nothing is a `B`. HermiT: `B`
/// unsatisfiable. The number restriction puts the ontology outside OWL 2 DL.
#[test]
fn a_zero_maximum_on_the_universal_property_empties_the_filler() {
    assert_unsatisfiable_outside_owl2_dl(
        r#"
        ex:A a owl:Class . ex:B a owl:Class .
        ex:A rdfs:subClassOf [ a owl:Restriction ; owl:onProperty owl:topObjectProperty ;
            owl:maxQualifiedCardinality "0"^^xsd:nonNegativeInteger ; owl:onClass ex:B ] .
        ex:a a owl:NamedIndividual , ex:A .
        "#,
        &["B"],
    );
}

/// `owl:topObjectProperty rdfs:domain A` puts every element in `A`, so `B ⊑
/// ¬A` is empty. No edge carries the universal property, so the domain was
/// never applied. HermiT: `B` unsatisfiable.
#[test]
fn the_domain_of_the_universal_property_holds_everywhere() {
    assert_unsatisfiable(
        r#"
        ex:A a owl:Class . ex:B a owl:Class .
        owl:topObjectProperty rdfs:domain ex:A .
        ex:B rdfs:subClassOf [ a owl:Class ; owl:complementOf ex:A ] .
        "#,
        &["B"],
    );
}

/// A super-property of `owl:topObjectProperty` is universal too: with
/// `u ⊑ r`, `∃r.A ⊑ B` gives `A ⊑ B`. HermiT: `A ⊑ B`.
#[test]
fn a_super_property_of_the_universal_property_is_universal() {
    assert_subsumptions(
        r#"
        ex:r a owl:ObjectProperty . owl:topObjectProperty rdfs:subPropertyOf ex:r .
        ex:A a owl:Class . ex:B a owl:Class .
        [ a owl:Restriction ; owl:onProperty ex:r ; owl:someValuesFrom ex:A ] rdfs:subClassOf ex:B .
        "#,
        &["A -> B"],
    );
}

/// Control: `A ⊑ ∃u.B` asks for a `B` somewhere, not for `A` to be one, so
/// `B ⊑ C` gives no `A ⊑ C`. With `D ⊑ ⊥`, `E ⊑ ∃u.D` is empty. HermiT:
/// `D` and `E` unsatisfiable, `B ⊑ C`.
#[test]
fn control_an_existential_on_the_universal_property_asks_for_an_element_elsewhere() {
    let body = r#"
        ex:A a owl:Class . ex:B a owl:Class . ex:C a owl:Class .
        ex:D a owl:Class ; rdfs:subClassOf owl:Nothing .
        ex:A rdfs:subClassOf [ a owl:Restriction ;
            owl:onProperty owl:topObjectProperty ; owl:someValuesFrom ex:B ] .
        ex:B rdfs:subClassOf ex:C .
        ex:E a owl:Class ; rdfs:subClassOf [ a owl:Restriction ;
            owl:onProperty owl:topObjectProperty ; owl:someValuesFrom ex:D ] .
        "#;
    assert_unsatisfiable(body, &["D", "E"]);
    assert_subsumptions(body, &["B -> C"]);
}

/// `A ⊑ ≤1 u.B` counts the `B`s in the whole domain, which this engine
/// does not do, so the run says so. HermiT refuses the ontology:
/// `owl:topObjectProperty` is not simple, so a number restriction on it is
/// outside OWL 2 DL.
#[test]
fn a_number_restriction_on_the_universal_property_is_reported() {
    let v = owl_dl(
        r#"
        ex:A a owl:Class . ex:B a owl:Class .
        ex:A rdfs:subClassOf [ a owl:Restriction ; owl:onProperty owl:topObjectProperty ;
            owl:maxQualifiedCardinality "1"^^xsd:nonNegativeInteger ; owl:onClass ex:B ] .
        "#,
    );
    assert_eq!(v["complete"], false, "{v}");
    assert_eq!(
        v["constructs_not_modelled"],
        serde_json::json!([{"construct": "number restriction on owl:topObjectProperty", "occurrences": 1}]),
        "{v}"
    );
}

/// A model certificate interprets `owl:topObjectProperty` as every pair of
/// elements, whatever edges the completion graph holds. Otherwise it would
/// certify a model in which the universal property is an ordinary relation.
/// `A ⊑ ∃r.B` and `A ⊑ ∀u.C`: HermiT finds `A` satisfiable.
#[test]
fn a_model_certificate_makes_the_universal_property_total() {
    let store = Arc::new(GraphStore::new());
    store
        .load_turtle(
            &format!(
                "{PREFIXES}{}",
                r#"
                ex:r a owl:ObjectProperty .
                ex:A a owl:Class . ex:B a owl:Class . ex:C a owl:Class .
                ex:A rdfs:subClassOf [ a owl:Restriction ; owl:onProperty ex:r ; owl:someValuesFrom ex:B ] ,
                    [ a owl:Restriction ; owl:onProperty owl:topObjectProperty ; owl:allValuesFrom ex:C ] .
                "#
            ),
            None,
        )
        .unwrap();
    let reasoner = open_ontologies::tableaux::DlReasoner::from_graph(&store).unwrap();
    let dir = std::env::temp_dir().join(format!("oo-universal-model-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let outcome = reasoner
        .certify_class_satisfiable("<http://example.org/A>", &dir)
        .unwrap();
    assert!(outcome.is_certified(), "{}", outcome.describe());
    let model = std::fs::read_to_string(dir.join("model.tsv")).unwrap();
    let domain: Vec<&str> = model
        .lines()
        .filter_map(|l| l.strip_prefix("domain\t"))
        .collect();
    assert!(domain.len() >= 2, "{model}");
    let universal = "<http://www.w3.org/2002/07/owl#topObjectProperty>";
    for x in &domain {
        for y in &domain {
            let edge = format!("edge\t{x}\t{universal}\t{y}");
            assert!(
                model.lines().any(|l| l == edge),
                "missing {edge} in\n{model}"
            );
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

// ── the top data property ───────────────────────────────────────────────

/// The run is not complete and names `owl:topDataProperty` once per use.
fn assert_top_data_reported(body: &str, uses: u64) {
    let v = owl_dl(body);
    assert_eq!(v["complete"], false, "{v}");
    let entry = v["constructs_not_modelled"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["construct"] == "owl:topDataProperty outside the super-property position")
        .cloned();
    assert_eq!(
        entry.map(|c| c["occurrences"].clone()),
        Some(serde_json::json!(uses)),
        "{v}"
    );
}

/// `A ⊑ ¬∃t.xsd:string` on `owl:topDataProperty`. The property relates every
/// individual to every literal, and read as an ordinary role this was a
/// satisfiable class with `complete: true`. HermiT refuses the ontology: OWL
/// 2 DL allows `owl:topDataProperty` only as the super-property of a
/// sub-property axiom. There is no answer to check, so the use is reported.
#[test]
fn a_restriction_on_the_top_data_property_is_reported() {
    assert_top_data_reported(
        r#"
        ex:A a owl:Class ; rdfs:subClassOf [ a owl:Class ; owl:complementOf [ a owl:Restriction ;
            owl:onProperty owl:topDataProperty ; owl:someValuesFrom xsd:string ] ] .
        "#,
        1,
    );
}

/// `ex:x owl:topDataProperty "v"`. HermiT refuses it for the same reason.
#[test]
fn a_value_on_the_top_data_property_is_reported() {
    assert_top_data_reported(
        r#"ex:x a owl:NamedIndividual ; owl:topDataProperty "v" ."#,
        1,
    );
}

/// `owl:topDataProperty rdfs:domain ex:C`. HermiT refuses it for the same
/// reason.
#[test]
fn the_domain_of_the_top_data_property_is_reported() {
    assert_top_data_reported(
        r#"
        owl:topDataProperty rdfs:domain ex:C . ex:C a owl:Class .
        ex:B a owl:Class ; rdfs:subClassOf [ a owl:Class ; owl:complementOf ex:C ] .
        "#,
        1,
    );
}

/// Control: `ex:d ⊑ owl:topDataProperty`, the one use OWL 2 DL allows, with
/// a declaration and a label on the property. HermiT: consistent.
#[test]
fn control_a_sub_property_of_the_top_data_property() {
    assert_consistent(
        r#"
        ex:d a owl:DatatypeProperty ; rdfs:subPropertyOf owl:topDataProperty .
        owl:topDataProperty a owl:DatatypeProperty ; rdfs:label "top" .
        ex:x a owl:NamedIndividual ; ex:d "v" .
        "#,
        true,
    );
}

// ── a data restriction on an undeclared property ────────────────────────

/// The occurrences of `construct` under `constructs_not_modelled`, or null.
fn occurrences(v: &serde_json::Value, construct: &str) -> serde_json::Value {
    v["constructs_not_modelled"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["construct"] == construct)
        .map(|c| c["occurrences"].clone())
        .unwrap_or(serde_json::Value::Null)
}

/// `A ⊑ ∃p.xsd:integer ⊓ ∀p.xsd:string` with `ex:p` declared nowhere. The
/// OWL API reads both as data restrictions, from their fillers, and HermiT
/// finds `A` unsatisfiable, since no value is an integer and a string.
/// Rewritten with stage D: the run used to count both under "datatype
/// restriction"; it reads them by value and finds `A` empty.
#[test]
fn a_data_restriction_on_an_undeclared_property_is_read() {
    let v = owl_dl(
        r#"
        ex:A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty ex:p ; owl:someValuesFrom xsd:integer ] ,
            [ a owl:Restriction ; owl:onProperty ex:p ; owl:allValuesFrom xsd:string ] .
        "#,
    );
    assert_eq!(v["complete"], true, "{v}");
    assert_eq!(occurrences(&v, "datatype restriction"), serde_json::Value::Null, "{v}");
    let unsat: Vec<&str> = v["unsatisfiable_classes"].as_array().unwrap().iter().filter_map(|c| c.as_str()).collect();
    assert_eq!(unsat, vec!["<http://example.org/A>"], "{v}");
}

/// The same with a datatype the ontology declares and never defines,
/// `ex:dt a rdfs:Datatype`, which is outside the datatype map. HermiT:
/// consistent, `A` satisfiable, which this reading cannot confirm, so it is
/// reported. Rewritten with stage D: the entry is the datatype's now, not
/// "datatype restriction".
#[test]
fn a_data_restriction_to_a_declared_datatype_is_reported() {
    let v = owl_dl(
        r#"
        ex:dt a rdfs:Datatype .
        ex:A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty ex:p ; owl:someValuesFrom ex:dt ] .
        "#,
    );
    assert_eq!(v["complete"], false, "{v}");
    assert_eq!(occurrences(&v, "datatype outside the OWL 2 datatype map"), serde_json::json!(1), "{v}");
    assert_eq!(occurrences(&v, "datatype restriction"), serde_json::Value::Null, "{v}");
    assert!(v["unsatisfiable_classes"].as_array().unwrap().is_empty(), "{v}");
}

// ── two literals as one value ───────────────────────────────────────────

// Whether two literals with different lexical forms are one value is a
// question about their datatypes. The four tests below used to pin the
// merge the functional bound made as reported; they pin HermiT's answers
// now.

/// The W3C test "Plus and Minus Zero are Distinct": a functional data
/// property with `"-0.0"^^xsd:float` and `"0.0"^^xsd:float` on one
/// individual. They are equal numbers but two values, so HermiT:
/// inconsistent. Rewritten with stage D: the merge used to be made and
/// reported; the two zeros are two values now, so the bound is not met.
#[test]
fn plus_and_minus_zero_on_a_functional_data_property_clash() {
    assert_consistent(
        r#"
        ex:numberOfChildren a owl:DatatypeProperty , owl:FunctionalProperty .
        ex:Meg a owl:NamedIndividual ;
            ex:numberOfChildren "-0.0"^^xsd:float , "0.0"^^xsd:float .
        "#,
        false,
    );
}

/// Two individuals made one by a functional object property, each with its
/// own value of a functional data property. HermiT: inconsistent.
/// Rewritten with stage D, as above: `1` and `2` are two values.
#[test]
fn values_brought_together_by_a_merge_of_individuals_clash() {
    assert_consistent(
        r#"
        ex:age a owl:DatatypeProperty , owl:FunctionalProperty .
        ex:f a owl:ObjectProperty , owl:FunctionalProperty .
        ex:c a owl:NamedIndividual ; ex:f ex:a , ex:b .
        ex:a a owl:NamedIndividual ; ex:age "1"^^xsd:integer .
        ex:b a owl:NamedIndividual ; ex:age "2"^^xsd:integer .
        "#,
        false,
    );
}

/// Values on a sub-property, two levels down, and on a functional data
/// property itself. HermiT: inconsistent. Rewritten with stage D, as above.
#[test]
fn values_on_a_sub_property_of_a_functional_data_property_clash() {
    assert_consistent(
        r#"
        ex:p a owl:DatatypeProperty , owl:FunctionalProperty .
        ex:q1 a owl:DatatypeProperty ; rdfs:subPropertyOf ex:q2 .
        ex:q2 a owl:DatatypeProperty ; rdfs:subPropertyOf ex:p .
        ex:s a owl:NamedIndividual ; ex:q1 "a" ; ex:p "b" .
        "#,
        false,
    );
}

/// `"1"^^xsd:integer` and `"01"^^xsd:integer` are one value. HermiT:
/// consistent. Rewritten with stage D: the engine used to report the merge,
/// unable to tell this case from the ones above; it compares values now.
#[test]
fn one_value_in_two_lexical_forms_is_one_value() {
    assert_consistent(
        r#"
        ex:n a owl:DatatypeProperty , owl:FunctionalProperty .
        ex:Meg a owl:NamedIndividual ; ex:n "1"^^xsd:integer , "01"^^xsd:integer .
        "#,
        true,
    );
}

/// Control: one value on a functional data property. HermiT: consistent.
#[test]
fn control_one_value_on_a_functional_data_property() {
    assert_consistent(
        r#"
        ex:n a owl:DatatypeProperty , owl:FunctionalProperty .
        ex:Meg a owl:NamedIndividual ; ex:n "0.0"^^xsd:float .
        "#,
        true,
    );
}

// ── the domain of a data property ───────────────────────────────────────

/// `p rdfs:domain A`, `A` disjoint from `B`, and a `B` with a value on `p`.
/// The value made no edge, so the domain never reached its subject.
/// HermiT: inconsistent.
#[test]
fn a_value_on_a_data_property_puts_its_domain_on_the_subject() {
    assert_consistent(
        r#"
        ex:p a owl:DatatypeProperty ; rdfs:domain ex:A .
        ex:A a owl:Class ; owl:disjointWith ex:B .
        ex:B a owl:Class .
        ex:s a owl:NamedIndividual , ex:B ; ex:p "x" .
        "#,
        false,
    );
}

/// The same with the value on a sub-property of `p`. HermiT: inconsistent.
#[test]
fn a_value_on_a_sub_property_puts_the_domain_on_the_subject() {
    assert_consistent(
        r#"
        ex:p a owl:DatatypeProperty ; rdfs:domain ex:A .
        ex:q a owl:DatatypeProperty ; rdfs:subPropertyOf ex:p .
        ex:A a owl:Class ; owl:disjointWith ex:B .
        ex:B a owl:Class .
        ex:s a owl:NamedIndividual , ex:B ; ex:q "x" .
        "#,
        false,
    );
}

/// Control: the same value with no disjointness. HermiT: consistent.
#[test]
fn control_a_value_on_a_data_property_with_a_domain() {
    assert_consistent(
        r#"
        ex:p a owl:DatatypeProperty ; rdfs:domain ex:A .
        ex:A a owl:Class .
        ex:B a owl:Class .
        ex:s a owl:NamedIndividual , ex:B ; ex:p "x" .
        "#,
        true,
    );
}

// ── a value against a data range ────────────────────────────────────────

/// `p rdfs:range xsd:integer` and the string `"abc"` on `p`. HermiT:
/// inconsistent. Rewritten with stage D: the range used to be skipped and
/// the value reported; the range is on the value's node now.
#[test]
fn a_string_on_an_integer_property_is_a_contradiction() {
    assert_consistent(
        r#"
        ex:p a owl:DatatypeProperty ; rdfs:range xsd:integer .
        ex:s a owl:NamedIndividual ; ex:p "abc" .
        "#,
        false,
    );
}

/// The same with the value on a sub-property of `p`. HermiT: inconsistent.
/// Rewritten with stage D, as above.
#[test]
fn a_string_on_a_sub_property_of_an_integer_property_is_a_contradiction() {
    assert_consistent(
        r#"
        ex:p a owl:DatatypeProperty ; rdfs:range xsd:integer .
        ex:q a owl:DatatypeProperty ; rdfs:subPropertyOf ex:p .
        ex:s a owl:NamedIndividual ; ex:q "abc" .
        "#,
        false,
    );
}

/// Control: values whose datatype is the range, a plain and a language-tagged
/// string under `rdf:PlainLiteral`, an integer under `xsd:integer`, and a
/// label beside them. HermiT: consistent.
#[test]
fn control_values_of_the_range_datatype() {
    assert_consistent(
        r#"
        ex:p a owl:DatatypeProperty ; rdfs:range rdf:PlainLiteral .
        ex:n a owl:DatatypeProperty ; rdfs:range xsd:integer .
        ex:s a owl:NamedIndividual ; ex:p "abc" , "abc"@en ; ex:n 5 ; rdfs:label "s" .
        "#,
        true,
    );
}

// ── a blank node with object property assertions (#581) ─────────────────
//
// A blank node that is the subject of an object property assertion is an
// anonymous individual (Structural Specification, Section 5.6.2): in the RDF
// mapping no class expression or axiom has a declared object property as its
// predicate. The parser read a blank subject as an individual only when a
// class typed it or it gave a data property a value, so its object edges
// were dropped, and every case below that HermiT finds inconsistent came back
// consistent with `complete: true`. HermiT 1.4.3.456 answered each case on
// 2026-12-26 over the same Turtle, through the scratch `HermitQuery.java`.

/// `[] ex:r ex:b` with `ex:r`'s domain `owl:Nothing`, the blank node typed
/// `owl:Thing` or not typed at all. HermiT: inconsistent, both.
#[test]
fn a_blank_node_on_a_property_with_an_empty_domain_is_a_contradiction() {
    for typed in ["a owl:Thing ;", ""] {
        assert_consistent(
            &format!(
                r#"
        ex:r a owl:ObjectProperty ; rdfs:domain owl:Nothing .
        ex:b a owl:NamedIndividual .
        [] {typed} ex:r ex:b .
        "#
            ),
            false,
        );
    }
}

/// One blank node on two properties whose domains are disjoint. HermiT:
/// inconsistent.
#[test]
fn a_blank_node_with_edges_into_disjoint_domains_is_a_contradiction() {
    assert_consistent(
        r#"
        ex:r a owl:ObjectProperty ; rdfs:domain ex:A .
        ex:s a owl:ObjectProperty ; rdfs:domain ex:B .
        ex:A a owl:Class ; owl:disjointWith ex:B .
        ex:B a owl:Class .
        ex:b a owl:NamedIndividual .
        ex:c a owl:NamedIndividual .
        [] ex:r ex:b ; ex:s ex:c .
        "#,
        false,
    );
}

/// The edge puts the property's range on its target, which is typed with a
/// disjoint class. HermiT: inconsistent.
#[test]
fn a_blank_node_edge_puts_the_range_on_its_target() {
    assert_consistent(
        r#"
        ex:r a owl:ObjectProperty ; rdfs:range ex:C .
        ex:C a owl:Class ; owl:disjointWith ex:D .
        ex:D a owl:Class .
        ex:b a owl:NamedIndividual , ex:D .
        [] ex:r ex:b .
        "#,
        false,
    );
}

/// A blank node that is the object of one assertion and the subject of
/// another: the node was built for the first, and its own edge was still
/// dropped. HermiT: inconsistent.
#[test]
fn an_edge_from_a_blank_node_that_is_also_an_object_is_read() {
    assert_consistent(
        r#"
        ex:r a owl:ObjectProperty .
        ex:s a owl:ObjectProperty ; rdfs:domain owl:Nothing .
        ex:a a owl:NamedIndividual .
        ex:c a owl:NamedIndividual .
        ex:a ex:r _:x .
        _:x ex:s ex:c .
        "#,
        false,
    );
}

/// Two values of a functional property on a blank node, the two different.
/// HermiT: inconsistent.
#[test]
fn a_blank_node_with_two_values_of_a_functional_property_merges_them() {
    assert_consistent(
        r#"
        ex:f a owl:ObjectProperty , owl:FunctionalProperty .
        ex:b a owl:NamedIndividual .
        ex:c a owl:NamedIndividual .
        ex:b owl:differentFrom ex:c .
        [] ex:f ex:b , ex:c .
        "#,
        false,
    );
}

/// `[] owl:bottomObjectProperty ex:b`. HermiT: inconsistent.
#[test]
fn a_blank_node_on_the_bottom_object_property_is_a_contradiction() {
    assert_consistent(
        r#"
        ex:b a owl:NamedIndividual .
        [] owl:bottomObjectProperty ex:b .
        "#,
        false,
    );
}

/// The domain makes the blank node an `ex:A`, `ex:A ≡ ∀ex:r.ex:B` sends
/// `ex:B` along the edge, and `ex:b` is typed with a class disjoint from it.
/// HermiT: inconsistent.
#[test]
fn a_blank_node_takes_a_universal_from_its_domain() {
    assert_consistent(
        r#"
        ex:r a owl:ObjectProperty ; rdfs:domain ex:A .
        ex:A a owl:Class ;
            owl:equivalentClass [ a owl:Restriction ; owl:onProperty ex:r ; owl:allValuesFrom ex:B ] .
        ex:B a owl:Class ; owl:disjointWith ex:D .
        ex:D a owl:Class .
        ex:b a owl:NamedIndividual , ex:D .
        [] ex:r ex:b .
        "#,
        false,
    );
}

/// Control: a blank node's edge that breaks nothing. HermiT: consistent,
/// no class unsatisfiable.
#[test]
fn control_a_blank_node_edge_that_fits() {
    let v = owl_dl(
        r#"
        ex:r a owl:ObjectProperty ; rdfs:domain ex:A .
        ex:A a owl:Class .
        ex:b a owl:NamedIndividual .
        [] ex:r ex:b .
        "#,
    );
    assert_eq!(v["consistent"], true, "{v}");
    assert_eq!(v["unsatisfiable_classes"], serde_json::json!([]), "{v}");
    assert_eq!(v["complete"], true, "{v}");
}

/// Control: a restriction is a blank node too, and stays a class expression,
/// beside a blank individual on the same property. HermiT: consistent,
/// `ex:C` unsatisfiable.
#[test]
fn control_a_restriction_stays_a_class_expression() {
    let v = owl_dl(
        r#"
        ex:r a owl:ObjectProperty .
        ex:C a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty ex:r ; owl:someValuesFrom owl:Nothing ] .
        ex:b a owl:NamedIndividual .
        [] ex:r ex:b .
        "#,
    );
    assert_eq!(v["consistent"], true, "{v}");
    assert_eq!(
        v["unsatisfiable_classes"],
        serde_json::json!(["<http://example.org/C>"]),
        "{v}"
    );
    assert_eq!(v["complete"], true, "{v}");
}
