// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Whether the `owl-dl` path knows that its input is an OWL 2 DL ontology.
//!
//! The tableau reads any graph it is given. Over a graph outside OWL 2 DL (a
//! cardinality on a transitive property, a cyclic property chain, a blank
//! node in `owl:sameAs`) it still printed `complete: true` and a consistency
//! verdict, and nothing said the verdict was not an OWL 2 DL answer.
//! `src/owl2_dl.rs` now judges the graph against the conditions the W3C
//! specifications place on an OWL 2 DL ontology, and this file pins three
//! things about it.
//!
//! 1. For each restriction it checks, a minimal ontology that breaks it is
//!    reported with exactly the violations named, and a minimal control that
//!    keeps to it is reported inside OWL 2 DL. Each case carries, in a
//!    comment, what the OWL API 5.5.1 `OWL2DLProfile` says about the same
//!    Turtle (run through `benchmark/reasoner/Owl2DlProfileCheck.java`).
//!    Where the two differ, the comment names the section of the
//!    specification the verdict here follows.
//! 2. The `owl-dl` result carries the verdict in an `owl2_dl` section, and
//!    over a graph outside OWL 2 DL it no longer reads as an OWL 2 DL answer:
//!    `complete` is false and a `consistent: true` is withheld. Over a graph
//!    inside OWL 2 DL those fields are what they were. Over a graph outside it
//!    only for want of declarations or of `rdf:type owl:Restriction`, the
//!    tableau reads the graph with the missing typing triples read from use,
//!    the answer is its answer, and the triples never reach the store.
//! 3. Over every RDF file the repository ships, the in-or-out verdict agrees
//!    with the OWL API's, except for the files named in
//!    [`DELIBERATE_DISAGREEMENTS`], each with the reason, and every reading
//!    with inferred declarations is inside OWL 2 DL.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

use open_ontologies::graph::GraphStore;
use open_ontologies::owl2_dl::{self, Kind, Report};
use open_ontologies::reason::Reasoner;

const PREFIXES: &str = r#"
@prefix : <http://example.org/t#> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
<http://example.org/t> a owl:Ontology .
"#;

fn store(body: &str) -> Arc<GraphStore> {
    let g = Arc::new(GraphStore::new());
    g.load_turtle(&format!("{PREFIXES}{body}"), None)
        .expect("the case must parse");
    g
}

fn report(body: &str) -> Report {
    owl2_dl::check_graph(&store(body)).expect("check")
}

fn t(local: &str) -> String {
    format!("<http://example.org/t#{local}>")
}

const OWL: &str = "http://www.w3.org/2002/07/owl#";

fn owl(local: &str) -> String {
    format!("<{OWL}{local}>")
}

/// What a report says, as (kind, entities) with blank node labels hidden,
/// because the store chooses them.
fn found(r: &Report) -> BTreeSet<(Kind, Vec<String>)> {
    r.violations
        .iter()
        .map(|v| {
            let ents = v
                .entities
                .iter()
                .map(|e| {
                    if e.starts_with("_:") {
                        "_:".to_string()
                    } else {
                        e.clone()
                    }
                })
                .collect();
            (v.kind, ents)
        })
        .collect()
}

#[track_caller]
fn assert_violations(body: &str, expected: &[(Kind, Vec<String>)]) {
    let r = report(body);
    let want: BTreeSet<(Kind, Vec<String>)> = expected.iter().cloned().collect();
    let got = found(&r);
    assert_eq!(
        got,
        want,
        "violations differ from the ones named; the report was:\n{}",
        r.violations
            .iter()
            .map(|v| format!("  {} {:?}: {}", v.kind.id(), v.entities, v.detail))
            .collect::<Vec<_>>()
            .join("\n")
    );
    assert!(!r.in_owl2_dl());
}

#[track_caller]
fn assert_in_dl(body: &str) {
    let r = report(body);
    assert!(
        r.in_owl2_dl(),
        "the control is inside OWL 2 DL, but the report says:\n{}",
        r.violations
            .iter()
            .map(|v| format!("  {} {:?}: {}", v.kind.id(), v.entities, v.detail))
            .collect::<Vec<_>>()
            .join("\n")
    );
}

// ── Section 11.2, Restriction on Simple Roles ───────────────────────────

/// OWL API: NOT_OWL2_DL, UseOfNonSimplePropertyInCardinalityRestriction.
const CARDINALITY_ON_TRANSITIVE: &str = r#"
:r a owl:ObjectProperty , owl:TransitiveProperty .
:C a owl:Class .
:C rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ;
                     owl:maxCardinality "1"^^xsd:nonNegativeInteger ] .
"#;

/// OWL API: IN_OWL2_DL.
const CARDINALITY_ON_PLAIN: &str = r#"
:r a owl:ObjectProperty .
:C a owl:Class .
:C rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ;
                     owl:maxCardinality "1"^^xsd:nonNegativeInteger ] .
"#;

/// A property with a transitive sub-property is not simple (Section 11.1).
/// OWL API: NOT_OWL2_DL, UseOfNonSimplePropertyInCardinalityRestriction.
const CARDINALITY_ON_SUPER_OF_TRANSITIVE: &str = r#"
:t a owl:ObjectProperty , owl:TransitiveProperty .
:s a owl:ObjectProperty .
:t rdfs:subPropertyOf :s .
:C a owl:Class .
:C rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :s ;
                     owl:minCardinality "2"^^xsd:nonNegativeInteger ] .
"#;

/// The other direction is allowed: a sub-property of a transitive property
/// is still simple. OWL API: IN_OWL2_DL.
const CARDINALITY_ON_SUB_OF_TRANSITIVE: &str = r#"
:t a owl:ObjectProperty , owl:TransitiveProperty .
:s a owl:ObjectProperty .
:s rdfs:subPropertyOf :t .
:C a owl:Class .
:C rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :s ;
                     owl:minCardinality "2"^^xsd:nonNegativeInteger ] .
"#;

/// `INV(s)` is transitive when `s` is, so its inverse is not simple.
/// OWL API: NOT_OWL2_DL, UseOfNonSimplePropertyInInverseFunctionalObjectPropertyAxiom.
const INVERSE_FUNCTIONAL_ON_INVERSE_OF_TRANSITIVE: &str = r#"
:r a owl:ObjectProperty , owl:InverseFunctionalProperty .
:s a owl:ObjectProperty , owl:TransitiveProperty .
:r owl:inverseOf :s .
"#;

/// The super-property of a chain is composite, so not simple.
/// OWL API: NOT_OWL2_DL, UseOfNonSimplePropertyInFunctionalPropertyAxiom.
const FUNCTIONAL_ON_CHAIN_SUPER: &str = r#"
:r a owl:ObjectProperty , owl:FunctionalProperty .
:s a owl:ObjectProperty .
:r owl:propertyChainAxiom ( :r :s ) .
"#;

/// OWL API: IN_OWL2_DL.
const FUNCTIONAL_ON_CHAIN_MEMBER: &str = r#"
:r a owl:ObjectProperty , owl:FunctionalProperty .
:s a owl:ObjectProperty .
:u a owl:ObjectProperty .
:u owl:propertyChainAxiom ( :r :s ) .
"#;

/// OWL API: NOT_OWL2_DL, UseOfNonSimplePropertyInObjectHasSelf.
const HAS_SELF_ON_TRANSITIVE: &str = r#"
:r a owl:ObjectProperty , owl:TransitiveProperty .
:C a owl:Class .
:C rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:hasSelf true ] .
"#;

/// OWL API: NOT_OWL2_DL, UseOfNonSimplePropertyInIrreflexivePropertyAxiom.
const IRREFLEXIVE_ON_TRANSITIVE: &str = r#"
:r a owl:ObjectProperty , owl:TransitiveProperty , owl:IrreflexiveProperty .
"#;

/// OWL API: NOT_OWL2_DL, UseOfNonSimplePropertyInAsymmetricObjectPropertyAxiom.
const ASYMMETRIC_ON_TRANSITIVE_VIA_INVERSE: &str = r#"
:r a owl:ObjectProperty , owl:AsymmetricProperty .
:s a owl:ObjectProperty , owl:TransitiveProperty .
:s rdfs:subPropertyOf [ owl:inverseOf :r ] .
"#;

/// OWL API: NOT_OWL2_DL, UseOfNonSimplePropertyInDisjointPropertiesAxiom.
const DISJOINT_WITH_TRANSITIVE: &str = r#"
:r a owl:ObjectProperty , owl:TransitiveProperty .
:s a owl:ObjectProperty .
:r owl:propertyDisjointWith :s .
"#;

/// Every axiom above, on properties that are all simple. OWL API: IN_OWL2_DL.
const SIMPLE_ROLE_AXIOMS_ON_SIMPLE_PROPERTIES: &str = r#"
:r a owl:ObjectProperty , owl:IrreflexiveProperty , owl:AsymmetricProperty ,
     owl:InverseFunctionalProperty , owl:FunctionalProperty .
:s a owl:ObjectProperty .
:r owl:propertyDisjointWith :s .
:C a owl:Class .
:C rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :s ; owl:hasSelf true ] .
:C rdfs:subClassOf [ a owl:Restriction ; owl:onProperty [ owl:inverseOf :s ] ;
                     owl:qualifiedCardinality "1"^^xsd:nonNegativeInteger ; owl:onClass :C ] .
"#;

#[test]
fn a_number_restriction_on_a_transitive_property_is_outside_owl2_dl() {
    assert_violations(
        CARDINALITY_ON_TRANSITIVE,
        &[(Kind::SimpleRoles, vec![t("r")])],
    );
    assert_in_dl(CARDINALITY_ON_PLAIN);
}

#[test]
fn a_property_is_not_simple_when_a_sub_property_is_transitive() {
    assert_violations(
        CARDINALITY_ON_SUPER_OF_TRANSITIVE,
        &[(Kind::SimpleRoles, vec![t("s")])],
    );
    assert_in_dl(CARDINALITY_ON_SUB_OF_TRANSITIVE);
}

#[test]
fn simplicity_is_judged_through_inverses_and_chains() {
    assert_violations(
        INVERSE_FUNCTIONAL_ON_INVERSE_OF_TRANSITIVE,
        &[(Kind::SimpleRoles, vec![t("r")])],
    );
    assert_violations(
        FUNCTIONAL_ON_CHAIN_SUPER,
        &[(Kind::SimpleRoles, vec![t("r")])],
    );
    assert_in_dl(FUNCTIONAL_ON_CHAIN_MEMBER);
}

#[test]
fn every_axiom_that_needs_a_simple_property_is_checked() {
    assert_violations(HAS_SELF_ON_TRANSITIVE, &[(Kind::SimpleRoles, vec![t("r")])]);
    assert_violations(
        IRREFLEXIVE_ON_TRANSITIVE,
        &[(Kind::SimpleRoles, vec![t("r")])],
    );
    assert_violations(
        ASYMMETRIC_ON_TRANSITIVE_VIA_INVERSE,
        &[(Kind::SimpleRoles, vec![t("r")])],
    );
    assert_violations(
        DISJOINT_WITH_TRANSITIVE,
        &[(Kind::SimpleRoles, vec![t("r")])],
    );
    assert_in_dl(SIMPLE_ROLE_AXIOMS_ON_SIMPLE_PROPERTIES);
}

// ── Section 11.2, Restriction on the Property Hierarchy ─────────────────

/// `s ∘ t ⊑ r` needs `s < r`, and `r ⊑ s` needs `r < s`: no strict order has
/// both. OWL API: NOT_OWL2_DL, UseOfPropertyInChainCausesCycle.
const CHAIN_AND_SUB_PROPERTY_CYCLE: &str = r#"
:r a owl:ObjectProperty .
:s a owl:ObjectProperty .
:t a owl:ObjectProperty .
:r rdfs:subPropertyOf :s .
:r owl:propertyChainAxiom ( :s :t ) .
"#;

/// Two chains that each put the other's super-property below their own.
/// OWL API: NOT_OWL2_DL, UseOfPropertyInChainCausesCycle twice.
const MUTUAL_CHAINS: &str = r#"
:f a owl:ObjectProperty .
:b a owl:ObjectProperty .
:u a owl:ObjectProperty .
:c a owl:ObjectProperty .
:u owl:propertyChainAxiom ( :f :b ) .
:b owl:propertyChainAxiom ( :c :u ) .
"#;

/// The super-property may be first or last in its chain, never both when the
/// chain is longer than two. OWL API: NOT_OWL2_DL, UseOfPropertyInChainCausesCycle
/// twice.
const SUPER_PROPERTY_AT_BOTH_ENDS: &str = r#"
:r a owl:ObjectProperty .
:s a owl:ObjectProperty .
:r owl:propertyChainAxiom ( :r :s :r ) .
"#;

/// Allowed forms: the super-property first, and `r ∘ r ⊑ r`.
/// OWL API: IN_OWL2_DL.
const REGULAR_CHAINS: &str = r#"
:r a owl:ObjectProperty .
:s a owl:ObjectProperty .
:t a owl:ObjectProperty .
:r owl:propertyChainAxiom ( :r :s ) .
:t owl:propertyChainAxiom ( :t :t ) .
:r owl:propertyChainAxiom ( :s :t ) .
"#;

/// Mixed cycle alternating chains and `SubObjectPropertyOf` edges:
/// `nS < hX → mX < lS → nS` (SABRINA T2 counterexample, issue #620).
/// OWL API: NOT_OWL2_DL, UseOfPropertyInChainCausesCycle.
const MIXED_CHAIN_AND_SUB_PROPERTY_CYCLE: &str = r#"
:nA a owl:ObjectProperty .
:nB a owl:ObjectProperty .
:hX a owl:ObjectProperty .
:mX a owl:ObjectProperty .
:lS a owl:ObjectProperty .
:nS a owl:ObjectProperty .
:lS owl:propertyChainAxiom ( :nA :nB ) .
:hX owl:propertyChainAxiom ( :nA :nS ) .
:hX rdfs:subPropertyOf :mX .
:lS owl:propertyChainAxiom ( :mX :nB ) .
:lS rdfs:subPropertyOf :nS .
"#;

/// Mixed cycle through `owl:inverseOf` (SABRINA T3b counterexample, issue #620):
/// `nS < hX ↔ mX⁻` and `mX < lS ↔ nS⁻`.
/// OWL API: NOT_OWL2_DL, UseOfPropertyInChainCausesCycle.
const MIXED_CHAIN_AND_INVERSE_CYCLE: &str = r#"
:nA a owl:ObjectProperty .
:nB a owl:ObjectProperty .
:hX a owl:ObjectProperty .
:mX a owl:ObjectProperty .
:lS a owl:ObjectProperty .
:nS a owl:ObjectProperty .
:lS owl:propertyChainAxiom ( [ owl:inverseOf :nB ] [ owl:inverseOf :nA ] ) .
:hX owl:propertyChainAxiom ( [ owl:inverseOf :nS ] [ owl:inverseOf :nA ] ) .
:hX owl:inverseOf :mX .
:lS owl:propertyChainAxiom ( [ owl:inverseOf :nB ] [ owl:inverseOf :mX ] ) .
:lS owl:inverseOf :nS .
"#;

/// Mixed cycle through 1-way `owl:inverseOf` sub-properties (SABRINA T3
/// counterexample, issue #620): `nS < hX → mX⁻` and `mX < lS → nS⁻`.
/// OWL API: NOT_OWL2_DL, UseOfPropertyInChainCausesCycle.
const MIXED_CHAIN_AND_ONEWAY_INVERSE_CYCLE: &str = r#"
:nA a owl:ObjectProperty .
:nB a owl:ObjectProperty .
:hX a owl:ObjectProperty .
:mX a owl:ObjectProperty .
:lS a owl:ObjectProperty .
:nS a owl:ObjectProperty .
:lS owl:propertyChainAxiom ( [ owl:inverseOf :nB ] [ owl:inverseOf :nA ] ) .
:hX owl:propertyChainAxiom ( [ owl:inverseOf :nS ] [ owl:inverseOf :nA ] ) .
[ owl:inverseOf :hX ] rdfs:subPropertyOf :mX .
:lS owl:propertyChainAxiom ( [ owl:inverseOf :nB ] [ owl:inverseOf :mX ] ) .
[ owl:inverseOf :lS ] rdfs:subPropertyOf :nS .
"#;

/// Acyclic control with chains and 1-way inverse sub-properties
/// (`p, q < h → m⁻ < l → n⁻`, `r < l`, SABRINA T1).
/// OWL API: IN_OWL2_DL.
const ACYCLIC_CHAINS_WITH_ONEWAY_INVERSES: &str = r#"
:p a owl:ObjectProperty .
:q a owl:ObjectProperty .
:r a owl:ObjectProperty .
:h a owl:ObjectProperty .
:m a owl:ObjectProperty .
:l a owl:ObjectProperty .
:n a owl:ObjectProperty .
:h owl:propertyChainAxiom ( [ owl:inverseOf :q ] [ owl:inverseOf :p ] ) .
[ owl:inverseOf :h ] rdfs:subPropertyOf :m .
:l owl:propertyChainAxiom ( [ owl:inverseOf :r ] [ owl:inverseOf :m ] ) .
[ owl:inverseOf :l ] rdfs:subPropertyOf :n .
"#;

/// Acyclic control with chains and two-way `owl:inverseOf` links
/// (`p, q < h ↔ m⁻ < l ↔ n⁻`, `r < l`, SABRINA T1b).
/// OWL API: IN_OWL2_DL.
const ACYCLIC_CHAINS_WITH_INVERSES: &str = r#"
:p a owl:ObjectProperty .
:q a owl:ObjectProperty .
:r a owl:ObjectProperty .
:h a owl:ObjectProperty .
:m a owl:ObjectProperty .
:l a owl:ObjectProperty .
:n a owl:ObjectProperty .
:h owl:propertyChainAxiom ( [ owl:inverseOf :q ] [ owl:inverseOf :p ] ) .
:h owl:inverseOf :m .
:l owl:propertyChainAxiom ( [ owl:inverseOf :r ] [ owl:inverseOf :m ] ) .
:l owl:inverseOf :n .
"#;

#[test]
fn a_property_hierarchy_with_no_regular_order_is_outside_owl2_dl() {
    assert_violations(
        CHAIN_AND_SUB_PROPERTY_CYCLE,
        &[(Kind::PropertyHierarchy, vec![t("r"), t("s"), t("t")])],
    );
    assert_violations(
        SUPER_PROPERTY_AT_BOTH_ENDS,
        &[(Kind::PropertyHierarchy, vec![t("r"), t("s")])],
    );
    let r = report(MUTUAL_CHAINS);
    assert!(
        !r.violations.is_empty()
            && r.violations
                .iter()
                .all(|v| v.kind == Kind::PropertyHierarchy),
        "{:?}",
        r.violations
    );
    for body in [
        MIXED_CHAIN_AND_SUB_PROPERTY_CYCLE,
        MIXED_CHAIN_AND_ONEWAY_INVERSE_CYCLE,
        MIXED_CHAIN_AND_INVERSE_CYCLE,
    ] {
        let mixed = report(body);
        assert!(
            !mixed.in_owl2_dl()
                && !mixed.violations.is_empty()
                && mixed
                    .violations
                    .iter()
                    .all(|v| v.kind == Kind::PropertyHierarchy),
            "{:?}",
            mixed.violations
        );
    }
    assert_in_dl(REGULAR_CHAINS);
    assert_in_dl(ACYCLIC_CHAINS_WITH_ONEWAY_INVERSES);
    assert_in_dl(ACYCLIC_CHAINS_WITH_INVERSES);
}

// ── Section 11.2, Restrictions on the Usage of Anonymous Individuals ────

/// OWL API: IN_OWL2_DL. Section 11.2 forbids an anonymous individual in
/// SameIndividual; the OWL API's profile does not check it.
const ANONYMOUS_IN_SAME_AS: &str = r#"
:x a owl:NamedIndividual .
:x owl:sameAs _:y .
"#;

/// OWL API: IN_OWL2_DL. Section 11.2 forbids an anonymous individual in
/// ObjectHasValue; the OWL API's profile does not check it.
const ANONYMOUS_IN_HAS_VALUE: &str = r#"
:p a owl:ObjectProperty .
:C a owl:Class .
:C rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:hasValue _:v ] .
"#;

/// The anonymous individual graph must be a forest. OWL API: IN_OWL2_DL; the
/// OWL API does not build that graph.
const ANONYMOUS_CYCLE: &str = r#"
:p a owl:ObjectProperty .
_:a :p _:b .
_:b :p _:c .
_:c :p _:a .
"#;

/// At most one assertion between two anonymous individuals, the Section
/// 11.2 example. OWL API: IN_OWL2_DL.
const ANONYMOUS_PAIR_TWICE: &str = r#"
:hasChild a owl:ObjectProperty .
:hasDaughter a owl:ObjectProperty .
_:b1 :hasChild _:b2 .
_:b1 :hasDaughter _:b2 .
"#;

/// The tree Section 11.2 gives as allowed. OWL API: IN_OWL2_DL.
const ANONYMOUS_TREE: &str = r#"
:hasChild a owl:ObjectProperty .
:Francis a owl:NamedIndividual .
:Meg a owl:NamedIndividual .
:Chris a owl:NamedIndividual .
:Stewie a owl:NamedIndividual .
:Francis :hasChild _:a1 .
_:a1 :hasChild :Meg .
_:a1 :hasChild :Chris .
_:a1 :hasChild :Stewie .
"#;

#[test]
fn anonymous_individuals_are_kept_out_of_the_places_section_11_2_forbids() {
    assert_violations(
        ANONYMOUS_IN_SAME_AS,
        &[(Kind::AnonymousIndividuals, vec!["_:".into()])],
    );
    assert_violations(
        ANONYMOUS_IN_HAS_VALUE,
        &[(Kind::AnonymousIndividuals, vec!["_:".into()])],
    );
}

#[test]
fn anonymous_individuals_must_form_a_forest_with_one_assertion_per_pair() {
    assert_violations(
        ANONYMOUS_CYCLE,
        &[(
            Kind::AnonymousIndividuals,
            vec!["_:".into(), "_:".into(), "_:".into()],
        )],
    );
    assert_violations(
        ANONYMOUS_PAIR_TWICE,
        &[(Kind::AnonymousIndividuals, vec!["_:".into(), "_:".into()])],
    );
    assert_in_dl(ANONYMOUS_TREE);
}

// ── Section 11.2, Restriction on owl:topDataProperty ────────────────────

/// OWL API: IN_OWL2_DL. Section 11.2 allows owl:topDataProperty only as the
/// super-property of a SubDataPropertyOf axiom.
const TOP_DATA_PROPERTY_IN_RESTRICTION: &str = r#"
:C a owl:Class .
:C rdfs:subClassOf [ a owl:Restriction ; owl:onProperty owl:topDataProperty ;
                     owl:someValuesFrom xsd:string ] .
"#;

/// OWL API: IN_OWL2_DL.
const TOP_DATA_PROPERTY_AS_SUPER: &str = r#"
:d a owl:DatatypeProperty .
:d rdfs:subPropertyOf owl:topDataProperty .
"#;

#[test]
fn owl_top_data_property_appears_only_as_a_super_property() {
    assert_violations(
        TOP_DATA_PROPERTY_IN_RESTRICTION,
        &[(Kind::TopDataProperty, vec![owl("topDataProperty")])],
    );
    assert_in_dl(TOP_DATA_PROPERTY_AS_SUPER);
}

// ── Section 11.2, Restrictions on Datatypes ─────────────────────────────

/// xsd:date is not in the OWL 2 datatype map (Section 4).
/// OWL API: NOT_OWL2_DL, UseOfUndeclaredDatatype.
const DATATYPE_NOT_IN_THE_MAP: &str = r#"
:d a owl:DatatypeProperty ; rdfs:range xsd:date .
"#;

/// OWL API: IN_OWL2_DL. Section 11.2 requires every datatype to be
/// rdfs:Literal, in the datatype map, or defined by a DatatypeDefinition;
/// the OWL API accepts a declaration alone.
const DATATYPE_DECLARED_NOT_DEFINED: &str = r#"
:dt a rdfs:Datatype .
:d a owl:DatatypeProperty ; rdfs:range :dt .
"#;

/// OWL API: NOT_OWL2_DL, CycleInDatatypeDefinition twice.
const DATATYPE_DEFINITION_CYCLE: &str = r#"
:a a rdfs:Datatype .
:b a rdfs:Datatype .
:a owl:equivalentClass [ a rdfs:Datatype ; owl:datatypeComplementOf :b ] .
:b owl:equivalentClass [ a rdfs:Datatype ; owl:datatypeComplementOf :a ] .
"#;

/// Section 9.4: a datatype a DatatypeDefinition defines has no lexical
/// space, so no literal can carry it. OWL API: NOT_OWL2_DL,
/// UseOfDefinedDatatypeInLiteral.
const DEFINED_DATATYPE_IN_A_LITERAL: &str = r#"
:age a rdfs:Datatype .
:age owl:equivalentClass [ a rdfs:Datatype ; owl:onDatatype xsd:integer ;
                           owl:withRestrictions ( [ xsd:minInclusive "0"^^xsd:integer ] ) ] .
:d a owl:DatatypeProperty .
:x a owl:NamedIndividual ; :d "3"^^:age .
"#;

/// OWL API: IN_OWL2_DL.
const DATATYPES_IN_THE_MAP_AND_DEFINED: &str = r#"
:age a rdfs:Datatype .
:age owl:equivalentClass [ a rdfs:Datatype ; owl:onDatatype xsd:integer ;
                           owl:withRestrictions ( [ xsd:minInclusive "0"^^xsd:integer ] ) ] .
:d a owl:DatatypeProperty ; rdfs:range :age .
:e a owl:DatatypeProperty ; rdfs:range xsd:dateTime .
:x a owl:NamedIndividual ; :e "2020-01-01T00:00:00Z"^^xsd:dateTime .
"#;

#[test]
fn every_datatype_is_in_the_map_or_defined_and_definitions_are_acyclic() {
    assert_violations(
        DATATYPE_NOT_IN_THE_MAP,
        &[(
            Kind::Datatypes,
            vec!["<http://www.w3.org/2001/XMLSchema#date>".into()],
        )],
    );
    assert_violations(
        DATATYPE_DECLARED_NOT_DEFINED,
        &[(Kind::Datatypes, vec![t("dt")])],
    );
    let r = report(DATATYPE_DEFINITION_CYCLE);
    assert!(
        !r.violations.is_empty() && r.violations.iter().all(|v| v.kind == Kind::Datatypes),
        "{:?}",
        r.violations
    );
    assert!(r
        .violations
        .iter()
        .any(|v| v.owl_api == Some("CycleInDatatypeDefinition")));
    assert_violations(
        DEFINED_DATATYPE_IN_A_LITERAL,
        &[(Kind::Datatypes, vec![t("age")])],
    );
    assert_in_dl(DATATYPES_IN_THE_MAP_AND_DEFINED);
}

// ── Section 5.8.1, Typing Constraints of OWL 2 DL ───────────────────────

/// OWL API: NOT_OWL2_DL, UseOfUndeclaredClass.
const UNDECLARED_CLASS: &str = r#"
:x a :C .
"#;

/// OWL API: NOT_OWL2_DL, UseOfUndeclaredObjectProperty.
const UNDECLARED_OBJECT_PROPERTY: &str = r#"
:C a owl:Class .
:C rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom :C ] .
"#;

/// OWL API: IN_OWL2_DL.
const DECLARED: &str = r#"
:C a owl:Class .
:p a owl:ObjectProperty .
:x a :C .
:C rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom :C ] .
"#;

/// OWL API: NOT_OWL2_DL, IllegalPunning twice.
const OBJECT_AND_DATA_PROPERTY: &str = r#"
:p a owl:ObjectProperty , owl:DatatypeProperty .
"#;

/// OWL API: NOT_OWL2_DL, DatatypeIRIAlsoUsedAsClassIRI. Rust also reports
/// the datatype as undefined, which is the Section 11.2 rule above.
const CLASS_AND_DATATYPE: &str = r#"
:C a owl:Class , rdfs:Datatype .
"#;

/// Punning a class as an individual is allowed. OWL API: IN_OWL2_DL.
const CLASS_AND_INDIVIDUAL: &str = r#"
:C a owl:Class , owl:NamedIndividual .
:p a owl:ObjectProperty .
:C :p :C .
"#;

#[test]
fn every_entity_used_is_declared_as_what_it_is_used_as() {
    assert_violations(UNDECLARED_CLASS, &[(Kind::Undeclared, vec![t("C")])]);
    assert_violations(
        UNDECLARED_OBJECT_PROPERTY,
        &[(Kind::Undeclared, vec![t("p")])],
    );
    assert_in_dl(DECLARED);
}

#[test]
fn no_iri_is_two_kinds_of_property_or_a_class_and_a_datatype() {
    assert_violations(
        OBJECT_AND_DATA_PROPERTY,
        &[(Kind::TypingConflict, vec![t("p")])],
    );
    assert_violations(
        CLASS_AND_DATATYPE,
        &[
            (Kind::TypingConflict, vec![t("C")]),
            (Kind::Datatypes, vec![t("C")]),
        ],
    );
    assert_in_dl(CLASS_AND_INDIVIDUAL);
}

// ── Sections 2.4 and 5.1 to 5.6, the reserved vocabulary ────────────────

/// OWL API: NOT_OWL2_DL, UseOfReservedVocabularyForObjectPropertyIRI.
const RESERVED_AS_OBJECT_PROPERTY: &str = r#"
rdfs:member a owl:ObjectProperty .
"#;

/// OWL API: NOT_OWL2_DL, UseOfReservedVocabularyForClassIRI.
const RESERVED_AS_CLASS: &str = r#"
:C a owl:Class .
:C rdfs:subClassOf rdfs:Resource .
"#;

/// A misspelt mapping predicate, the shape of the defect in the shipped
/// `saref.ttl`. OWL API: IN_OWL2_DL; its parser leaves the triple unparsed
/// and the profile never sees it. Section 2.4 keeps the owl: namespace for
/// the built-in vocabulary, and owl:subPropertyOf is none of it.
const MISSPELT_RESERVED_PREDICATE: &str = r#"
:p a owl:ObjectProperty .
:q a owl:ObjectProperty .
:p owl:subPropertyOf :q .
"#;

/// OWL API: IN_OWL2_DL.
const BUILT_IN_VOCABULARY: &str = r#"
:C a owl:Class .
:C rdfs:subClassOf owl:Thing .
:p a owl:ObjectProperty .
:q a owl:ObjectProperty .
:p rdfs:subPropertyOf :q .
:C rdfs:label "C" ; rdfs:comment "a class" ; owl:deprecated true .
"#;

#[test]
fn reserved_iris_are_used_only_as_the_vocabulary_they_are() {
    assert_violations(
        RESERVED_AS_OBJECT_PROPERTY,
        &[(
            Kind::ReservedVocabulary,
            vec!["<http://www.w3.org/2000/01/rdf-schema#member>".into()],
        )],
    );
    assert_violations(
        RESERVED_AS_CLASS,
        &[(
            Kind::ReservedVocabulary,
            vec!["<http://www.w3.org/2000/01/rdf-schema#Resource>".into()],
        )],
    );
    assert_violations(
        MISSPELT_RESERVED_PREDICATE,
        &[(Kind::ReservedVocabulary, vec![owl("subPropertyOf")])],
    );
    assert_in_dl(BUILT_IN_VOCABULARY);
}

// ── Mapping to RDF Graphs, Section 3 ────────────────────────────────────

/// OWL API: IN_OWL2_DL (it reads one of the two properties). Table 13 reads
/// a restriction with exactly one owl:onProperty.
const RESTRICTION_ON_TWO_PROPERTIES: &str = r#"
:p a owl:ObjectProperty .
:q a owl:ObjectProperty .
:C a owl:Class .
:D a owl:Class .
:C rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p , :q ; owl:someValuesFrom :D ] .
"#;

/// OWL API: IN_OWL2_DL. Table 3 reads a list only when it ends in rdf:nil.
const UNTERMINATED_LIST: &str = r#"
:C a owl:Class .
:D a owl:Class .
:E a owl:Class .
:C owl:equivalentClass [ a owl:Class ; owl:intersectionOf _:l1 ] .
_:l1 rdf:first :D ; rdf:rest _:l2 .
_:l2 rdf:first :E .
"#;

/// OWL API: NOT_OWL2_DL, InsufficientOperands.
const INTERSECTION_OF_ONE: &str = r#"
:C a owl:Class .
:D a owl:Class .
:C owl:equivalentClass [ a owl:Class ; owl:intersectionOf ( :D ) ] .
"#;

/// OWL API: NOT_OWL2_DL, UseOfReservedVocabularyForAnnotationPropertyIRI and
/// UseOfUndeclaredClass: it cannot read the restriction either, and reports
/// what is left of it.
const CARDINALITY_NOT_A_NUMBER: &str = r#"
:p a owl:ObjectProperty .
:C a owl:Class .
:C rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minCardinality "two" ] .
"#;

/// OWL API: IN_OWL2_DL (it reads the restriction without the type). Table
/// 13 reads a restriction only from a node typed owl:Restriction, and the
/// tableau reads this node as a named class.
const UNTYPED_RESTRICTION: &str = r#"
:p a owl:ObjectProperty .
:C a owl:Class .
:D a owl:Class .
:C rdfs:subClassOf [ owl:onProperty :p ; owl:someValuesFrom :D ] .
"#;

/// Table 13 writes `_:x rdf:type owl:Class` here too, but both the OWL API
/// and the tableau read the union without it, so it is read as typed and
/// the leniency is listed in `not_checked`. OWL API: IN_OWL2_DL.
const UNTYPED_UNION: &str = r#"
:C a owl:Class .
:D a owl:Class .
:E a owl:Class .
:C rdfs:subClassOf [ owl:unionOf ( :D :E ) ] .
"#;

/// A data property restricted to an IRI: Table 13 reads DataHasValue only
/// with a literal. OWL API: NOT_OWL2_DL, IllegalPunning twice and
/// UseOfUndeclaredObjectProperty (it reads ObjectHasValue on :d).
const DATA_HAS_VALUE_ON_AN_IRI: &str = r#"
:d a owl:DatatypeProperty .
:C a owl:Class .
:i a owl:NamedIndividual .
:C rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :d ; owl:hasValue :i ] .
"#;

/// OWL API: IN_OWL2_DL.
const WELL_FORMED_EXPRESSIONS: &str = r#"
:p a owl:ObjectProperty .
:C a owl:Class .
:D a owl:Class .
:E a owl:Class .
:C rdfs:subClassOf [ a owl:Class ; owl:unionOf ( :D :E ) ] .
:C rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ;
                     owl:minCardinality "2"^^xsd:nonNegativeInteger ] .
:C owl:equivalentClass [ a owl:Class ; owl:intersectionOf ( :D :E ) ] .
"#;

#[test]
fn a_graph_the_reverse_mapping_cannot_read_is_outside_owl2_dl() {
    for (name, body) in [
        (
            "restriction on two properties",
            RESTRICTION_ON_TWO_PROPERTIES,
        ),
        ("unterminated list", UNTERMINATED_LIST),
        ("intersection of one class", INTERSECTION_OF_ONE),
        ("cardinality that is not a number", CARDINALITY_NOT_A_NUMBER),
        ("restriction with no rdf:type", UNTYPED_RESTRICTION),
        (
            "data property restricted to an IRI",
            DATA_HAS_VALUE_ON_AN_IRI,
        ),
    ] {
        let r = report(body);
        assert!(
            r.violations.len() == 1 && r.violations[0].kind == Kind::RdfMapping,
            "{name}: expected one mapping defect, got {:?}",
            r.violations
        );
        assert_eq!(
            r.violations[0].kind.section(),
            "OWL 2 Mapping to RDF Graphs §3",
            "{name}"
        );
    }
    assert_in_dl(WELL_FORMED_EXPRESSIONS);
    assert_in_dl(UNTYPED_UNION);
    assert!(
        owl2_dl::NOT_CHECKED
            .iter()
            .any(|n| n.contains("read as if it had it")),
        "an untyped Boolean expression read as typed is named as a limit"
    );
}

// ── The `owl-dl` result ─────────────────────────────────────────────────

fn owl_dl(body: &str) -> serde_json::Value {
    open_ontologies::runtime::set_tableaux_test_timeout_ms(0);
    open_ontologies::runtime::set_classify_timeout_ms(0);
    let out = Reasoner::run(&store(body), "owl-dl", false).expect("owl-dl run");
    serde_json::from_str(&out).expect("JSON")
}

#[test]
fn an_ontology_inside_owl2_dl_gets_the_answer_it_always_got_plus_the_verdict() {
    let r = owl_dl(DECLARED);
    assert_eq!(r["consistent"], true);
    assert_eq!(r["complete"], true);
    let v = &r["owl2_dl"];
    assert_eq!(v["in_owl2_dl"], true);
    assert_eq!(v["answer_holds_for"], "this_ontology");
    assert_eq!(v["violation_count"], 0);
    assert_eq!(v["violations"], serde_json::json!([]));
    assert_eq!(v["only_missing_declarations"], false);
    assert!(
        v["not_checked"].as_array().is_some_and(|a| !a.is_empty()),
        "the limits are printed beside the verdict"
    );
}

#[test]
fn an_ontology_outside_owl2_dl_does_not_get_an_owl2_dl_answer() {
    let r = owl_dl(CARDINALITY_ON_TRANSITIVE);
    assert_eq!(
        r["complete"], false,
        "the tableau is no decision procedure for this graph"
    );
    assert_eq!(
        r["consistent"],
        serde_json::Value::Null,
        "a consistent: true is withheld"
    );
    let v = &r["owl2_dl"];
    assert_eq!(v["in_owl2_dl"], false);
    assert_eq!(v["answer_holds_for"], "only_the_fragment_the_tableau_read");
    assert_eq!(v["violation_count"], 1);
    assert_eq!(v["violations_by_kind"]["restriction_on_simple_roles"], 1);
    let x = &v["violations"][0];
    assert_eq!(x["kind"], "restriction_on_simple_roles");
    assert_eq!(x["restriction"], "Restriction on Simple Roles");
    assert_eq!(
        x["section"],
        "OWL 2 Structural Specification §11.2 (simple: §11.1)"
    );
    assert_eq!(x["construct"], "ObjectMaxCardinality");
    assert_eq!(x["entities"], serde_json::json!([t("r")]));
    assert_eq!(
        x["owl_api"],
        "UseOfNonSimplePropertyInCardinalityRestriction"
    );
    assert!(v["means"]
        .as_str()
        .unwrap()
        .contains("NOT an OWL 2 DL answer"));
}

const RDF_TYPE: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>";
const RDFS_SUBCLASS: &str = "<http://www.w3.org/2000/01/rdf-schema#subClassOf>";

/// The `inferred_declarations` of an `owl2_dl` section, as N-Triples with
/// blank node labels hidden.
fn inferred(v: &serde_json::Value) -> BTreeSet<String> {
    v["inferred_declarations"]
        .as_array()
        .expect("inferred_declarations is an array")
        .iter()
        .map(|d| {
            let triple = d["triple"].as_str().expect("triple");
            assert!(
                d["because"].as_str().is_some_and(|b| !b.is_empty()),
                "{triple} says what it is read from"
            );
            triple
                .split(' ')
                .map(|t| if t.starts_with("_:") { "_:" } else { t })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect()
}

fn typing(subject: &str, class: &str) -> String {
    format!("{subject} {RDF_TYPE} {} .", owl(class))
}

/// The case that rules out reading an undeclared entity the tableau's way.
/// Declared, this ontology is inconsistent: `:a` is a `:C`, so its `:p`
/// successor must be in owl:Nothing. As given, the tableau made no edge for
/// `:a :p :b` and answered consistent. Read from use, `:p` is an object
/// property (the property of an owl:allValuesFrom with a class filler), and
/// the answer is the declared graph's.
///
/// OWL API 5.5.1: NOT_OWL2_DL, UseOfUndeclaredObjectProperty,
/// UseOfUndeclaredAnnotationProperty and IllegalPunning twice. Its parser
/// reads `:a :p :b` as an annotation assertion, so `:p` is an object property
/// and an annotation property at once, which OWL 2 DL forbids. HermiT 1.4.3.456
/// over that reading says consistent, and over THE_SAME_DECLARED inconsistent.
const UNDECLARED_PROPERTY_IN_AN_ASSERTION: &str = r#"
:C a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom owl:Nothing ] .
:a a :C .
:a :p :b .
"#;

/// OWL API: IN_OWL2_DL. HermiT: inconsistent.
const THE_SAME_DECLARED: &str = r#"
:p a owl:ObjectProperty .
:C a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom owl:Nothing ] .
:a a :C .
:a :p :b .
"#;

/// A property whose kind only a related property fixes: `:s` is the
/// predicate of no assertion, and `rdfs:subPropertyOf :p` makes it an object
/// property once `:p` is one. OWL API: NOT_OWL2_DL, undeclared entities only.
const KIND_FIXED_THROUGH_A_SUPER_PROPERTY: &str = r#"
:C a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom owl:Nothing ] .
:s rdfs:subPropertyOf :p .
:a a :C .
:a :p :b .
"#;

#[test]
fn a_missing_declaration_is_read_from_use_and_the_answer_is_kept() {
    let declared = owl_dl(THE_SAME_DECLARED);
    assert_eq!(declared["consistent"], false);
    assert_eq!(declared["owl2_dl"]["in_owl2_dl"], true);

    let undeclared = owl_dl(UNDECLARED_PROPERTY_IN_AN_ASSERTION);
    assert_eq!(
        undeclared["consistent"], false,
        "read with :p an object property, the clash is found"
    );
    assert_eq!(undeclared["complete"], declared["complete"]);
    let v = &undeclared["owl2_dl"];
    assert_eq!(
        v["in_owl2_dl"], false,
        "the graph as given is still outside OWL 2 DL"
    );
    assert_eq!(
        v["answer_holds_for"],
        "this_ontology_with_inferred_declarations"
    );
    assert_eq!(v["only_missing_declarations"], true);
    assert_eq!(v["violations"][0]["entities"], serde_json::json!([t("p")]));
    assert_eq!(
        inferred(v),
        BTreeSet::from([
            typing(&t("p"), "ObjectProperty"),
            typing(&t("a"), "NamedIndividual")
        ])
    );
    assert_eq!(v["not_inferred"], serde_json::json!([]));
    assert!(v["means"].as_str().unwrap().contains("not in the store"));

    let r = owl_dl(KIND_FIXED_THROUGH_A_SUPER_PROPERTY);
    assert_eq!(r["consistent"], false);
    let v = &r["owl2_dl"];
    assert_eq!(
        v["answer_holds_for"],
        "this_ontology_with_inferred_declarations"
    );
    assert!(
        inferred(v).contains(&typing(&t("s"), "ObjectProperty")),
        "{v}"
    );
}

/// Without its rdf:type the tableau reads the restriction as a named class,
/// so it misses the clash the typed graph has. OWL API: IN_OWL2_DL for both;
/// its parser reads the node as a restriction. HermiT: inconsistent for both.
const UNTYPED_RESTRICTION_WITH_A_CLASH: &str = r#"
:p a owl:ObjectProperty .
:C a owl:Class ; rdfs:subClassOf [ owl:onProperty :p ; owl:allValuesFrom owl:Nothing ] .
:a a owl:NamedIndividual , :C .
:b a owl:NamedIndividual .
:a :p :b .
"#;

/// OWL API: IN_OWL2_DL. HermiT: inconsistent.
const TYPED_RESTRICTION_WITH_A_CLASH: &str = r#"
:p a owl:ObjectProperty .
:C a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom owl:Nothing ] .
:a a owl:NamedIndividual , :C .
:b a owl:NamedIndividual .
:a :p :b .
"#;

#[test]
fn an_untyped_restriction_is_read_as_a_restriction_and_the_answer_is_kept() {
    assert_eq!(owl_dl(TYPED_RESTRICTION_WITH_A_CLASH)["consistent"], false);
    let r = owl_dl(UNTYPED_RESTRICTION_WITH_A_CLASH);
    assert_eq!(
        r["consistent"], false,
        "read as a restriction, the clash is found"
    );
    let v = &r["owl2_dl"];
    assert_eq!(v["violations"][0]["kind"], "mapping_to_rdf_graphs");
    assert_eq!(
        v["violations"][0]["construct"],
        owl2_dl::UNTYPED_RESTRICTION
    );
    assert_eq!(
        v["answer_holds_for"],
        "this_ontology_with_inferred_declarations"
    );
    assert_eq!(inferred(v), BTreeSet::from([typing("_:", "Restriction")]));
}

/// `:q` has an IRI as its object once and a literal once, so its use says it
/// is both an object and a data property. OWL API: NOT_OWL2_DL,
/// UseOfUndeclaredAnnotationProperty (it reads both triples as annotations).
const PROPERTY_WITH_AN_IRI_AND_A_LITERAL_OBJECT: &str = r#"
:C a owl:Class .
:a a :C .
:a :q :b .
:a :q "b" .
"#;

/// `:r` is the predicate of no assertion: rdfs:domain says it is a property,
/// not which kind. OWL API: NOT_OWL2_DL, UseOfUndeclaredAnnotationProperty.
const PROPERTY_WITH_ONLY_A_DOMAIN: &str = r#"
:C a owl:Class .
:r rdfs:domain :C .
"#;

#[test]
fn an_entity_whose_use_gives_two_kinds_or_none_gets_no_reading() {
    for (name, body, entity, reason) in [
        (
            "two kinds",
            PROPERTY_WITH_AN_IRI_AND_A_LITERAL_OBJECT,
            t("q"),
            "both an object property and a data property",
        ),
        (
            "no kind",
            PROPERTY_WITH_ONLY_A_DOMAIN,
            t("r"),
            "does not say which kind of property",
        ),
    ] {
        let r = owl_dl(body);
        assert_eq!(
            r["consistent"],
            serde_json::Value::Null,
            "{name}: the answer is withheld"
        );
        assert_eq!(r["complete"], false, "{name}");
        let v = &r["owl2_dl"];
        assert_eq!(
            v["answer_holds_for"], "only_the_fragment_the_tableau_read",
            "{name}"
        );
        assert_eq!(v["inferred_declarations"], serde_json::json!([]), "{name}");
        let why: Vec<&str> = v["not_inferred"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|w| w.as_str())
            .collect();
        assert!(
            why.iter()
                .any(|w| w.contains(entity.as_str()) && w.contains(reason)),
            "{name}: not_inferred names {entity} and says why: {why:?}"
        );
        assert!(
            v["means"].as_str().unwrap().contains("not_inferred"),
            "{name}"
        );
    }
}

/// Read with the restriction typed, `:A` is a subclass of `:D`. Read as
/// given, the tableau sees a named class where the restriction is, and finds
/// no such subsumption.
const SUBSUMPTION_ONLY_WITH_THE_TYPE: &str = r#"
:p a owl:ObjectProperty .
:A a owl:Class .
:B a owl:Class .
:D a owl:Class .
:A rdfs:subClassOf [ owl:onProperty :p ; owl:someValuesFrom :B ] .
:D owl:equivalentClass [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom :B ] .
"#;

fn owl_dl_on(g: &Arc<GraphStore>, materialize: bool) -> serde_json::Value {
    open_ontologies::runtime::set_tableaux_test_timeout_ms(0);
    open_ontologies::runtime::set_classify_timeout_ms(0);
    serde_json::from_str(&Reasoner::run(g, "owl-dl", materialize).expect("owl-dl run"))
        .expect("JSON")
}

#[test]
fn the_inferred_declarations_never_reach_the_store() {
    for body in [
        UNDECLARED_PROPERTY_IN_AN_ASSERTION,
        UNTYPED_RESTRICTION_WITH_A_CLASH,
        SUBSUMPTION_ONLY_WITH_THE_TYPE,
    ] {
        for materialize in [false, true] {
            let g = store(body);
            let before: BTreeSet<(String, String, String)> =
                g.all_triples().unwrap().into_iter().collect();
            let count = g.triple_count();
            let r = owl_dl_on(&g, materialize);
            let v = &r["owl2_dl"];
            assert_eq!(
                v["answer_holds_for"], "this_ontology_with_inferred_declarations",
                "{body}"
            );
            let after: BTreeSet<(String, String, String)> =
                g.all_triples().unwrap().into_iter().collect();
            assert!(
                after.is_superset(&before),
                "{body}: the run removed triples"
            );
            for (s, p, o) in after.difference(&before) {
                assert!(
                    materialize && p == RDFS_SUBCLASS,
                    "{body}: the run wrote {s} {p} {o}"
                );
            }
            let typing_after: BTreeSet<String> = after
                .iter()
                .filter(|(_, p, _)| p == RDF_TYPE)
                .map(|(s, p, o)| format!("{s} {p} {o} ."))
                .collect();
            for d in v["inferred_declarations"].as_array().unwrap() {
                assert!(
                    !typing_after.contains(d["triple"].as_str().unwrap()),
                    "{body}: {d} is in the store"
                );
            }
            assert_eq!(r["initial_triples"], count, "{body}");
            assert_eq!(r["final_triples"], g.triple_count(), "{body}");
            if !materialize {
                assert_eq!(after, before, "{body}");
                assert_eq!(r["inferred_count"], 0, "{body}");
            }
        }
    }
}

#[test]
fn a_materialising_run_writes_only_what_the_graph_as_given_entails() {
    let g = store(SUBSUMPTION_ONLY_WITH_THE_TYPE);
    let r = owl_dl_on(&g, true);
    let reported = r["classification"].as_array().unwrap().iter().any(|row| {
        row["class"] == t("A")
            && row["superclasses"]
                .as_array()
                .unwrap()
                .contains(&serde_json::json!(t("D")))
    });
    assert!(
        reported,
        "the answer, read with the type, has :A under :D: {}",
        r["classification"]
    );
    let written = g
        .all_triples()
        .unwrap()
        .contains(&(t("A"), RDFS_SUBCLASS.to_string(), t("D")));
    assert!(
        !written,
        "the subsumption exists only because of the inferred type, so it is not written"
    );
    assert!(
        r["owl2_dl"]["materialised"]["held_back"]
            .as_u64()
            .is_some_and(|n| n >= 1),
        "{}",
        r["owl2_dl"]
    );
    assert_eq!(r["inferred_count"], r["owl2_dl"]["materialised"]["written"]);
}

/// The graph is CARDINALITY_ON_TRANSITIVE plus a clash. OWL API: NOT_OWL2_DL,
/// UseOfNonSimplePropertyInCardinalityRestriction.
#[test]
fn a_clash_the_tableau_found_is_still_reported_outside_owl2_dl() {
    let body = format!(
        "{CARDINALITY_ON_TRANSITIVE}
         :A a owl:Class . :B a owl:Class . :A owl:disjointWith :B .
         :x a owl:NamedIndividual , :A , :B ."
    );
    let r = owl_dl(&body);
    assert_eq!(r["consistent"], false);
    assert_eq!(r["complete"], false);
    assert_eq!(r["owl2_dl"]["in_owl2_dl"], false);
}

// ── Every shipped RDF file, against the OWL API ─────────────────────────

/// The files the OWL API 5.5.1 `OWL2DLProfile` reports inside OWL 2 DL, out of
/// every file `git ls-files '*.ttl' '*.owl' '*.rdf' '*.nt'` listed (347 when
/// this was written; `benchmark/reasoner/Owl2DlProfileCheck.java`, imports not
/// fetched). Every other file it reports outside OWL 2 DL or cannot load.
const OWL_API_IN_OWL2_DL: &[&str] = &[
    "benchmark/generated/pizza-ai.ttl",
    "benchmark/gvr/iteration1.ttl",
    "benchmark/gvr/iteration2.ttl",
    "benchmark/mushroom/mushroom-ontology.ttl",
    "benchmark/oaei/data/anatomy/human.owl",
    "benchmark/oaei/data/anatomy/mouse.owl",
    "benchmark/ontoaxiom/data/ontoaxiom/ontologies/gufo.ttl",
    "benchmark/ontoaxiom/data/ontoaxiom/ontologies/movie.ttl",
    "benchmark/ontoaxiom/data/ontoaxiom/ontologies/saref.ttl",
    "benchmark/reasoner/regressions/nominals_blowup.ttl",
    "benchmark/reference/pizza-reference.owl",
    "case-studies/blast-furnace-ironmaking/blast-furnace-ontology.ttl",
    "docs/assets/claims/hqdm-side.ttl",
    "docs/assets/claims/ies-side.ttl",
    "docs/assets/hqdm/hqdm.owl",
    "tests/fixtures/clash-coverage/cls-nothing2.ttl",
    "tests/fixtures/clash-coverage/eq-diff1.clean.ttl",
    "tests/fixtures/clash-coverage/eq-diff1.ttl",
    "tests/fixtures/clash-coverage/eq-diff2.clean.ttl",
    "tests/fixtures/clash-coverage/eq-diff2.ttl",
    "tests/fixtures/clash-coverage/eq-diff3.clean.ttl",
    "tests/fixtures/clash-coverage/eq-diff3.ttl",
    "tests/fixtures/dl-justify/dl-only.ttl",
    "tests/fixtures/dl-justify/inconsistent-abox.ttl",
    "tests/fixtures/dl-justify/laconic-smaller.ttl",
    "tests/fixtures/dl-justify/root-two-derived.ttl",
    "tests/fixtures/dl-justify/script-label.ttl",
    "tests/fixtures/dl-justify/subsumption.ttl",
    "tests/fixtures/dl-justify/two-justifications.ttl",
    "tests/fixtures/dl-justify/two-roots.ttl",
    "tests/fixtures/horn-coverage/eq-sym.ttl",
    "tests/fixtures/horn-coverage/eq-trans.ttl",
    // Rust's N-Triples parser rejects this file, as it is meant to.
    "tests/fixtures/shaclcore/malformed.nt",
];

/// Files the OWL API calls OWL 2 DL and this check does not, with the
/// violation that decides it and the reason the specification gives.
const DELIBERATE_DISAGREEMENTS: &[(&str, Kind, &str, &str)] = &[
    (
        "benchmark/ontoaxiom/data/ontoaxiom/ontologies/gufo.ttl",
        Kind::Datatypes,
        "<http://www.w3.org/2001/XMLSchema#date>",
        "xsd:date is not in the OWL 2 datatype map (Structural Specification §4); the OWL API \
         accepts it because the file declares it",
    ),
    (
        "benchmark/ontoaxiom/data/ontoaxiom/ontologies/saref.ttl",
        Kind::ReservedVocabulary,
        "<http://www.w3.org/2002/07/owl#subPropertyOf>",
        "the file uses owl:subPropertyOf, which is not OWL vocabulary (rdfs:subPropertyOf is \
         meant); the OWL API reads it as an annotation",
    ),
];

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn shipped_rdf() -> Vec<String> {
    let out = Command::new("git")
        .args(["ls-files", "-z", "*.ttl", "*.owl", "*.rdf", "*.nt"])
        .current_dir(repo())
        .output()
        .expect("run git ls-files");
    assert!(out.status.success(), "git ls-files failed");
    let mut files: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .split('\0')
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect();
    files.sort();
    files
}

#[test]
fn every_shipped_rdf_file_gets_the_owl_api_verdict_or_a_named_reason() {
    let files = shipped_rdf();
    assert!(
        files.len() >= 300,
        "expected the whole corpus, found {} files",
        files.len()
    );
    let mut in_dl: Vec<String> = Vec::new();
    let mut out_of_dl = 0usize;
    let mut unreadable = 0usize;
    let mut with_reading = 0usize;
    let mut mismatches: Vec<String> = Vec::new();
    for rel in &files {
        let store = GraphStore::new();
        if store
            .load_file(&repo().join(rel).display().to_string())
            .is_err()
        {
            unreadable += 1;
            continue;
        }
        let triples = store.all_triples().expect("triples");
        let r = owl2_dl::check_triples(&triples);
        if let Some(extra) = &r.inferred {
            with_reading += 1;
            let mut read = triples.clone();
            read.extend(extra.iter().map(|d| d.triple()));
            let again = owl2_dl::check_triples(&read);
            if !again.in_owl2_dl() {
                mismatches.push(format!(
                    "{rel}: the reading with inferred declarations is outside OWL 2 DL: {:?}",
                    again.violations
                ));
            }
        }
        let api_in = OWL_API_IN_OWL2_DL.contains(&rel.as_str());
        let deliberate = DELIBERATE_DISAGREEMENTS.iter().find(|(f, ..)| f == rel);
        if r.in_owl2_dl() {
            in_dl.push(rel.clone());
        } else {
            out_of_dl += 1;
        }
        match (r.in_owl2_dl(), api_in, deliberate) {
            (true, true, None) | (false, false, None) => {}
            (false, true, Some((_, kind, entity, _))) => {
                if !r
                    .violations
                    .iter()
                    .any(|v| v.kind == *kind && v.entities.iter().any(|e| e == entity))
                {
                    mismatches.push(format!(
                        "{rel}: the named violation is gone: {:?}",
                        r.violations
                    ));
                }
                if r.violations.iter().any(|v| v.kind != *kind) {
                    mismatches.push(format!(
                        "{rel}: violations beyond the named one: {:?}",
                        r.violations
                    ));
                }
            }
            (mine, api, _) => mismatches.push(format!(
                "{rel}: this check says {}, the OWL API {}{}",
                if mine { "in OWL 2 DL" } else { "outside" },
                if api { "in OWL 2 DL" } else { "outside" },
                r.violations
                    .first()
                    .map(|v| format!(" (first violation: {})", v.detail))
                    .unwrap_or_default()
            )),
        }
    }
    eprintln!(
        "{} shipped RDF files: {} inside OWL 2 DL, {} outside ({} read with inferred declarations), \
         {} the store cannot load",
        files.len(),
        in_dl.len(),
        out_of_dl,
        with_reading,
        unreadable
    );
    assert!(
        mismatches.is_empty(),
        "verdicts that disagree with the OWL API and have no named reason. A new file needs its \
         OWL API verdict: run benchmark/reasoner/Owl2DlProfileCheck.java on it.\n{}",
        mismatches.join("\n")
    );
    assert!(
        in_dl.len() >= 20,
        "the corpus has OWL 2 DL ontologies in it: {in_dl:?}"
    );
    // 177 of the 253 files that lack only declarations when this was written.
    assert!(
        with_reading >= 150,
        "most files that lack only declarations get a reading: {with_reading}"
    );
}
