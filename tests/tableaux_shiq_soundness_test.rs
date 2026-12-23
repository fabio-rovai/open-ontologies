// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The SHIQ completion rules that make a "satisfiable" answer trustworthy.
//!
//! Each test not named `control_` is an ontology in which the tableau used to
//! build a clash-free completion graph for a class that has no model, and so
//! reported the class satisfiable, or a subsumption false, with the run marked
//! `complete: true`. The pairwise blocking case is the one exception, below.
//! Each wrong answer came from a rule of Horrocks, Sattler and Tobies,
//! "Practical reasoning for very expressive description logics" (2000), and
//! "Reasoning with individuals for the description logic SHIQ" (CADE 2000),
//! that was missing or weaker than the calculus states:
//!
//! - the ∀+ rule: `∀r.C` with `Trans(s)` and `s ⊑ r` has to put `∀s.C` on every
//!   `s`-neighbour, or the constraint stops after one `s` step;
//! - the ≤-rule has to look at a bound again whenever the graph changes, not
//!   only the first time it is checked.
//!
//! The pairwise blocking case pins the blocking condition SHIQ needs once inverse
//! roles and number restrictions occur together. The answer was right before
//! these fixes, but only because, without the ∀+ rule, the two nodes it must
//! not block never had equal labels.
//!
//! Every expected answer was produced by HermiT 1.4.3.456 (OWL API 4.5.29),
//! run on 2026-12-23 over the same Turtle through
//! `benchmark/reasoner/JavaReasoner.java`. The controls are the same shapes
//! with one axiom relaxed, and HermiT finds each of them satisfiable; they are
//! here so that a fix that simply makes everything unsatisfiable fails.

use open_ontologies::graph::GraphStore;
use open_ontologies::reason::Reasoner;
use open_ontologies::tableaux::DlReasoner;
use std::sync::Arc;

const PREFIXES: &str = r#"
@prefix ex: <http://example.org/> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
"#;

/// Timeouts off, so an assertion measures the calculus and not the clock.
fn disable_reasoner_timeouts() {
    open_ontologies::runtime::set_tableaux_test_timeout_ms(0);
    open_ontologies::runtime::set_classify_timeout_ms(0);
}

fn store(body: &str) -> Arc<GraphStore> {
    let store = Arc::new(GraphStore::new());
    store
        .load_turtle(&format!("{PREFIXES}{body}"), None)
        .unwrap();
    store
}

fn owl_dl(body: &str) -> serde_json::Value {
    disable_reasoner_timeouts();
    let result = Reasoner::run(&store(body), "owl-dl", false).unwrap();
    serde_json::from_str(&result).unwrap()
}

fn unsatisfiable(v: &serde_json::Value) -> Vec<String> {
    let mut out: Vec<String> = v["unsatisfiable_classes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap().to_string())
        .collect();
    out.sort();
    out
}

/// The run decided everything and modelled every construct, so its answers
/// are claimed as proofs. Every ontology here is plain SHIQ.
fn assert_complete(v: &serde_json::Value) {
    assert_eq!(v["complete"], true, "the run should be complete: {v}");
    assert_eq!(v["search_finished"], true, "{v}");
}

fn assert_only_x_unsatisfiable(body: &str) {
    let v = owl_dl(body);
    let got = unsatisfiable(&v);
    assert_eq!(
        got,
        vec!["<http://example.org/X>".to_string()],
        "HermiT: X unsatisfiable and nothing else; engine: unsatisfiable {got:?} with \
         complete: {}",
        v["complete"]
    );
    assert_complete(&v);
}

fn assert_all_satisfiable(body: &str) {
    let v = owl_dl(body);
    let got = unsatisfiable(&v);
    assert!(
        got.is_empty(),
        "HermiT: every class satisfiable; engine: unsatisfiable {got:?} with complete: {}",
        v["complete"]
    );
    assert_complete(&v);
}

// ── ∀+ rule ─────────────────────────────────────────────────────────────

/// `Trans(s)`, `s ⊑ r`, `X ⊑ ∀r.C ⊓ ∃s.∃s.¬C`. The second `s` step reaches a
/// `¬C` node, which is an `s`-successor of X by transitivity and so an
/// `r`-successor, where `∀r.C` puts `C`. HermiT: X unsatisfiable.
#[test]
fn forall_follows_a_chain_of_a_transitive_sub_role() {
    assert_only_x_unsatisfiable(
        r#"
        ex:r a owl:ObjectProperty .
        ex:s a owl:ObjectProperty, owl:TransitiveProperty ; rdfs:subPropertyOf ex:r .
        ex:C a owl:Class .
        ex:X a owl:Class ;
          rdfs:subClassOf [ a owl:Restriction ; owl:onProperty ex:r ; owl:allValuesFrom ex:C ] ,
            [ a owl:Restriction ; owl:onProperty ex:s ; owl:someValuesFrom
              [ a owl:Restriction ; owl:onProperty ex:s ; owl:someValuesFrom
                [ a owl:Class ; owl:complementOf ex:C ] ] ] .
        "#,
    );
}

/// The same, with the `∀r.C` arriving through a disjunction, so the
/// `s`-successor already exists when it does. This is the ∀+ rule as the
/// ∀-rule applies it to existing neighbours. HermiT: X unsatisfiable.
#[test]
fn forall_plus_reaches_a_successor_that_existed_before_the_forall() {
    assert_only_x_unsatisfiable(
        r#"
        ex:r a owl:ObjectProperty .
        ex:s a owl:ObjectProperty, owl:TransitiveProperty ; rdfs:subPropertyOf ex:r .
        ex:C a owl:Class . ex:A a owl:Class . ex:B a owl:Class .
        ex:A rdfs:subClassOf [ a owl:Restriction ; owl:onProperty ex:r ; owl:allValuesFrom ex:C ] .
        ex:B rdfs:subClassOf [ a owl:Restriction ; owl:onProperty ex:r ; owl:allValuesFrom ex:C ] .
        ex:X a owl:Class ; rdfs:subClassOf
          [ a owl:Class ; owl:unionOf ( ex:A ex:B ) ] ,
          [ a owl:Restriction ; owl:onProperty ex:s ; owl:someValuesFrom
            [ a owl:Restriction ; owl:onProperty ex:s ; owl:someValuesFrom
              [ a owl:Class ; owl:complementOf ex:C ] ] ] .
        "#,
    );
}

/// The same, with the `s` chain arriving through a disjunction, so the
/// `∀r.C` has already been applied when the successor is created. This is the
/// ∀+ rule as successor creation applies it. HermiT: X unsatisfiable.
#[test]
fn forall_plus_reaches_a_successor_created_after_the_forall() {
    assert_only_x_unsatisfiable(
        r#"
        ex:r a owl:ObjectProperty .
        ex:s a owl:ObjectProperty, owl:TransitiveProperty ; rdfs:subPropertyOf ex:r .
        ex:C a owl:Class . ex:A a owl:Class . ex:B a owl:Class .
        ex:A rdfs:subClassOf [ a owl:Restriction ; owl:onProperty ex:s ; owl:someValuesFrom
            [ a owl:Restriction ; owl:onProperty ex:s ; owl:someValuesFrom
              [ a owl:Class ; owl:complementOf ex:C ] ] ] .
        ex:B rdfs:subClassOf [ a owl:Restriction ; owl:onProperty ex:s ; owl:someValuesFrom
            [ a owl:Restriction ; owl:onProperty ex:s ; owl:someValuesFrom
              [ a owl:Class ; owl:complementOf ex:C ] ] ] .
        ex:X a owl:Class ; rdfs:subClassOf
          [ a owl:Class ; owl:unionOf ( ex:A ex:B ) ] ,
          [ a owl:Restriction ; owl:onProperty ex:r ; owl:allValuesFrom ex:C ] .
        "#,
    );
}

const TRANSITIVE_SUBSUMPTION: &str = r#"
    ex:r a owl:ObjectProperty .
    ex:s a owl:ObjectProperty, owl:TransitiveProperty ; rdfs:subPropertyOf ex:r .
    ex:N a owl:Class .
    ex:Q a owl:Class ; owl:equivalentClass [ a owl:Restriction ; owl:onProperty ex:s ;
        owl:someValuesFrom [ a owl:Restriction ; owl:onProperty ex:s ; owl:someValuesFrom ex:N ] ] .
    ex:P a owl:Class ; owl:equivalentClass
        [ a owl:Restriction ; owl:onProperty ex:r ; owl:someValuesFrom ex:N ] .
"#;

/// The same rule seen as a lost subsumption. `Q ≡ ∃s.∃s.N` and `P ≡ ∃r.N`
/// with `Trans(s)` and `s ⊑ r`, so `Q ⊑ P`. HermiT: `Q -> P` is the only
/// entailed pair. Checked through classification and through the
/// `onto_dl_check` entry point, which used to answer `subsumed: false`.
#[test]
fn an_existential_through_a_transitive_sub_role_chain_is_subsumed() {
    let v = owl_dl(TRANSITIVE_SUBSUMPTION);
    let q_supers: Vec<&str> = v["classification"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["class"] == "<http://example.org/Q>")
        .map(|c| {
            c["superclasses"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| s.as_str().unwrap())
                .collect()
        })
        .unwrap_or_default();
    let check = DlReasoner::check_subsumption(
        &store(TRANSITIVE_SUBSUMPTION),
        "<http://example.org/Q>",
        "<http://example.org/P>",
    )
    .unwrap();
    let check: serde_json::Value = serde_json::from_str(&check).unwrap();
    assert!(
        q_supers.contains(&"<http://example.org/P>") && check["subsumed"] == true,
        "HermiT: Q ⊑ P; engine: Q's superclasses {q_supers:?} with complete: {}, and \
         onto_dl_check subsumed: {}",
        v["complete"],
        check["subsumed"]
    );
    assert_complete(&v);
}

/// Control: the same as the first test with `s` transitive but NOT a sub-role
/// of `r`, so the `s` chain never meets `∀r.C`. HermiT: all satisfiable.
#[test]
fn control_a_transitive_role_outside_the_hierarchy_is_left_alone() {
    assert_all_satisfiable(
        r#"
        ex:r a owl:ObjectProperty .
        ex:s a owl:ObjectProperty, owl:TransitiveProperty .
        ex:C a owl:Class .
        ex:X a owl:Class ;
          rdfs:subClassOf [ a owl:Restriction ; owl:onProperty ex:r ; owl:allValuesFrom ex:C ] ,
            [ a owl:Restriction ; owl:onProperty ex:s ; owl:someValuesFrom
              [ a owl:Restriction ; owl:onProperty ex:s ; owl:someValuesFrom
                [ a owl:Class ; owl:complementOf ex:C ] ] ] .
        "#,
    );
}

/// Control: `s ⊑ r` without transitivity. Two `s` steps are not one, so the
/// `¬C` node is not an `r`-successor of X. HermiT: all satisfiable.
#[test]
fn control_a_non_transitive_sub_role_stops_after_one_step() {
    assert_all_satisfiable(
        r#"
        ex:r a owl:ObjectProperty .
        ex:s a owl:ObjectProperty ; rdfs:subPropertyOf ex:r .
        ex:C a owl:Class .
        ex:X a owl:Class ;
          rdfs:subClassOf [ a owl:Restriction ; owl:onProperty ex:r ; owl:allValuesFrom ex:C ] ,
            [ a owl:Restriction ; owl:onProperty ex:s ; owl:someValuesFrom
              [ a owl:Restriction ; owl:onProperty ex:s ; owl:someValuesFrom
                [ a owl:Class ; owl:complementOf ex:C ] ] ] .
        "#,
    );
}

/// Pairwise blocking, after the example in Horrocks, Sattler and Tobies
/// (2000): `F ⊑ R`, `Trans(R)`, `D ⊑ C ⊓ ≤1 F ⊓ ∃F.¬C`, and
/// `X ⊑ ¬C ⊓ ∃F⁻.D ⊓ ∀R⁻.(∃F⁻.D)`. The ∀+ rule gives the second
/// `F⁻`-successor exactly the label of the first, so blocking on the node's
/// own label stops there and finds a model. Its parent's label differs from
/// the first one's parent, so pairwise blocking expands it, and its `∃F.¬C` is
/// forced onto its only `F`-neighbour, which carries `C`. Single-node blocking
/// in place of the pairwise condition makes this test fail. HermiT: X
/// unsatisfiable.
#[test]
fn pairwise_blocking_with_inverse_roles_and_a_functional_bound() {
    assert_only_x_unsatisfiable(
        r#"
        ex:F a owl:ObjectProperty ; rdfs:subPropertyOf ex:R .
        ex:R a owl:ObjectProperty, owl:TransitiveProperty .
        ex:C a owl:Class .
        ex:D a owl:Class ; rdfs:subClassOf ex:C ,
           [ a owl:Restriction ; owl:onProperty ex:F ; owl:maxCardinality "1"^^xsd:nonNegativeInteger ] ,
           [ a owl:Restriction ; owl:onProperty ex:F ;
             owl:someValuesFrom [ a owl:Class ; owl:complementOf ex:C ] ] .
        ex:X a owl:Class ; rdfs:subClassOf
           [ a owl:Class ; owl:complementOf ex:C ] ,
           [ a owl:Restriction ; owl:onProperty [ owl:inverseOf ex:F ] ; owl:someValuesFrom ex:D ] ,
           [ a owl:Restriction ; owl:onProperty [ owl:inverseOf ex:R ] ; owl:allValuesFrom
             [ a owl:Restriction ; owl:onProperty [ owl:inverseOf ex:F ] ; owl:someValuesFrom ex:D ] ] .
        "#,
    );
}

// ── ≤-rule: a bound is checked again ────────────────────────────────────

/// `r` functional, `X ⊑ ∃r.A ⊓ (∃r.B ⊔ ∃r.D)`, `B` and `D` each disjoint from
/// `A`. The `≤1 r` bound was checked once, while X had one successor, marked
/// done, and never looked at again after the disjunction added a second. The
/// two have to be merged, and the merge clashes. HermiT: X unsatisfiable.
#[test]
fn a_max_bound_is_checked_again_after_a_later_successor() {
    assert_only_x_unsatisfiable(
        r#"
        ex:r a owl:ObjectProperty, owl:FunctionalProperty .
        ex:A a owl:Class . ex:B a owl:Class . ex:D a owl:Class .
        ex:B owl:disjointWith ex:A . ex:D owl:disjointWith ex:A .
        ex:X a owl:Class ;
          rdfs:subClassOf [ a owl:Restriction ; owl:onProperty ex:r ; owl:someValuesFrom ex:A ] ,
            [ a owl:Class ; owl:unionOf (
                [ a owl:Restriction ; owl:onProperty ex:r ; owl:someValuesFrom ex:B ]
                [ a owl:Restriction ; owl:onProperty ex:r ; owl:someValuesFrom ex:D ] ) ] .
        "#,
    );
}

/// Control: the same with `≤2 r` instead of functionality. HermiT: all
/// satisfiable.
#[test]
fn control_a_later_successor_within_the_bound_is_kept() {
    assert_all_satisfiable(
        r#"
        ex:r a owl:ObjectProperty .
        ex:A a owl:Class . ex:B a owl:Class . ex:D a owl:Class .
        ex:B owl:disjointWith ex:A . ex:D owl:disjointWith ex:A .
        ex:X a owl:Class ;
          rdfs:subClassOf [ a owl:Restriction ; owl:onProperty ex:r ; owl:someValuesFrom ex:A ] ,
            [ a owl:Restriction ; owl:onProperty ex:r ; owl:maxCardinality "2"^^xsd:nonNegativeInteger ] ,
            [ a owl:Class ; owl:unionOf (
                [ a owl:Restriction ; owl:onProperty ex:r ; owl:someValuesFrom ex:B ]
                [ a owl:Restriction ; owl:onProperty ex:r ; owl:someValuesFrom ex:D ] ) ] .
        "#,
    );
}
