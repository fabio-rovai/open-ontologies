// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The SHIQ completion rules that make a "satisfiable" answer trustworthy.
//!
//! Each test not named `control_` is an ontology in which the tableau used to
//! build a clash-free completion graph for a class that has no model, and so
//! reported the class satisfiable, a subsumption false or an ABox consistent,
//! with the run marked `complete: true`. The pairwise blocking case is the one
//! exception, below.
//! Each wrong answer came from a rule of Horrocks, Sattler and Tobies,
//! "Practical reasoning for very expressive description logics" (2000), and
//! "Reasoning with individuals for the description logic SHIQ" (CADE 2000),
//! that was missing or weaker than the calculus states:
//!
//! - the ∀+ rule: `∀r.C` with `Trans(s)` and `s ⊑ r` has to put `∀s.C` on every
//!   `s`-neighbour, or the constraint stops after one `s` step;
//! - the ≤-rule has to look at a bound again whenever the graph changes, not
//!   only the first time it is checked;
//! - the ≥-rule has to create successors that are pairwise distinct (`≠`), and
//!   the ≤-rule may only merge two nodes that are not distinct, and clashes when
//!   more than `n` distinct neighbours carry the filler;
//! - the choose rule has to put `C` or `¬C` on every `r`-neighbour of a node
//!   carrying `≤n r.C`, or a neighbour that carries neither is never counted;
//! - a ≤ merge has to keep an edge between the two nodes it merges, as a loop
//!   on the survivor, or a `∀` through that edge never reaches the merged
//!   element.
//!
//! One more came from reading the role axioms rather than from a rule: a role
//! has one inverse in every model, so every inverse a role is declared to have,
//! itself included when it is symmetric, is the same role. The parser kept one
//! inverse per role and dropped the others, a symmetric role's symmetry among
//! them.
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

fn assert_abox_consistent(body: &str, hermit: bool) {
    let v = owl_dl(body);
    assert_eq!(
        v["consistent"], hermit,
        "HermiT: consistent {hermit}; engine: consistent {} with complete: {}",
        v["consistent"], v["complete"]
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

// ── ≥-rule: successors are distinct ─────────────────────────────────────

/// `r` functional, `s ⊑ r`, `X ⊑ ≥2 s`. The two `s`-successors are two
/// `r`-successors, which `≤1 r` forbids. They used to be merged into one,
/// leaving X with a single `s`-successor under `≥2 s`. HermiT: X
/// unsatisfiable.
#[test]
fn min_successors_stay_distinct_under_a_bound_on_a_super_role() {
    assert_only_x_unsatisfiable(
        r#"
        ex:r a owl:ObjectProperty, owl:FunctionalProperty .
        ex:s a owl:ObjectProperty ; rdfs:subPropertyOf ex:r .
        ex:X a owl:Class ; rdfs:subClassOf
          [ a owl:Restriction ; owl:onProperty ex:s ; owl:minCardinality "2"^^xsd:nonNegativeInteger ] .
        "#,
    );
}

/// `X ⊑ ≥2 r.A ⊓ ∀r.B ⊓ ≤1 r.B`. The `∀` makes both `A`-successors `B`, so the
/// `≤1 r.B` bound sees two of them, and they may not be merged. HermiT: X
/// unsatisfiable.
#[test]
fn min_successors_stay_distinct_after_a_forall_gives_them_the_bounded_filler() {
    assert_only_x_unsatisfiable(
        r#"
        ex:r a owl:ObjectProperty .
        ex:A a owl:Class . ex:B a owl:Class .
        ex:X a owl:Class ; rdfs:subClassOf
          [ a owl:Restriction ; owl:onProperty ex:r ;
            owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onClass ex:A ] ,
          [ a owl:Restriction ; owl:onProperty ex:r ; owl:allValuesFrom ex:B ] ,
          [ a owl:Restriction ; owl:onProperty ex:r ;
            owl:maxQualifiedCardinality "1"^^xsd:nonNegativeInteger ; owl:onClass ex:B ] .
        "#,
    );
}

/// `r` functional, `s ⊑ r`, `X ⊑ ∃s.A ⊓ ∃s.B ⊓ ≥2 s`. The two existentials
/// make two `s`-successors that are NOT known to be distinct, so they do not
/// satisfy `≥2 s` on their own: counting them as two, which the ≥-rule did,
/// lets the functional bound merge them and leaves one. HermiT: X
/// unsatisfiable.
#[test]
fn min_counts_distinct_successors_not_merely_existing_ones() {
    assert_only_x_unsatisfiable(
        r#"
        ex:r a owl:ObjectProperty, owl:FunctionalProperty .
        ex:s a owl:ObjectProperty ; rdfs:subPropertyOf ex:r .
        ex:A a owl:Class . ex:B a owl:Class .
        ex:X a owl:Class ; rdfs:subClassOf
          [ a owl:Restriction ; owl:onProperty ex:s ; owl:someValuesFrom ex:A ] ,
          [ a owl:Restriction ; owl:onProperty ex:s ; owl:someValuesFrom ex:B ] ,
          [ a owl:Restriction ; owl:onProperty ex:s ; owl:minCardinality "2"^^xsd:nonNegativeInteger ] .
        "#,
    );
}

/// `X ⊑ ≥2 r.D ⊓ ∃r.A ⊓ ≤2 r ⊓ ∀r.(¬D ⊔ E) ⊓ ≤1 r.E`. The two `D`-successors
/// are distinct, and `≤2 r` merges the `A`-successor into one of them. The
/// survivor has to stay distinct from the other `D`-successor, because it now
/// IS the first one: both get `E` from the `∀`, and `≤1 r.E` may not merge
/// them. HermiT: X unsatisfiable.
#[test]
fn a_merged_node_stays_distinct_from_what_the_node_it_absorbed_was_distinct_from() {
    assert_only_x_unsatisfiable(
        r#"
        ex:r a owl:ObjectProperty .
        ex:A a owl:Class . ex:D a owl:Class . ex:E a owl:Class .
        ex:X a owl:Class ; rdfs:subClassOf
          [ a owl:Restriction ; owl:onProperty ex:r ;
            owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onClass ex:D ] ,
          [ a owl:Restriction ; owl:onProperty ex:r ; owl:someValuesFrom ex:A ] ,
          [ a owl:Restriction ; owl:onProperty ex:r ; owl:maxCardinality "2"^^xsd:nonNegativeInteger ] ,
          [ a owl:Restriction ; owl:onProperty ex:r ; owl:allValuesFrom
            [ a owl:Class ; owl:unionOf ( [ a owl:Class ; owl:complementOf ex:D ] ex:E ) ] ] ,
          [ a owl:Restriction ; owl:onProperty ex:r ;
            owl:maxQualifiedCardinality "1"^^xsd:nonNegativeInteger ; owl:onClass ex:E ] .
        "#,
    );
}

/// Control: the same with `≤2 r.E`. HermiT: all satisfiable.
#[test]
fn control_a_merged_node_within_the_bound() {
    assert_all_satisfiable(
        r#"
        ex:r a owl:ObjectProperty .
        ex:A a owl:Class . ex:D a owl:Class . ex:E a owl:Class .
        ex:X a owl:Class ; rdfs:subClassOf
          [ a owl:Restriction ; owl:onProperty ex:r ;
            owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onClass ex:D ] ,
          [ a owl:Restriction ; owl:onProperty ex:r ; owl:someValuesFrom ex:A ] ,
          [ a owl:Restriction ; owl:onProperty ex:r ; owl:maxCardinality "2"^^xsd:nonNegativeInteger ] ,
          [ a owl:Restriction ; owl:onProperty ex:r ; owl:allValuesFrom
            [ a owl:Class ; owl:unionOf ( [ a owl:Class ; owl:complementOf ex:D ] ex:E ) ] ] ,
          [ a owl:Restriction ; owl:onProperty ex:r ;
            owl:maxQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onClass ex:E ] .
        "#,
    );
}

/// Control: `≥2 s` under `≤2 r`. HermiT: all satisfiable.
#[test]
fn control_distinct_successors_within_the_bound() {
    assert_all_satisfiable(
        r#"
        ex:r a owl:ObjectProperty .
        ex:s a owl:ObjectProperty ; rdfs:subPropertyOf ex:r .
        ex:X a owl:Class ; rdfs:subClassOf
          [ a owl:Restriction ; owl:onProperty ex:s ; owl:minCardinality "2"^^xsd:nonNegativeInteger ] ,
          [ a owl:Restriction ; owl:onProperty ex:r ; owl:maxCardinality "2"^^xsd:nonNegativeInteger ] .
        "#,
    );
}

/// Control: `≥2 r.A ⊓ ∀r.B ⊓ ≤2 r.B`. HermiT: all satisfiable.
#[test]
fn control_a_forall_within_the_bound() {
    assert_all_satisfiable(
        r#"
        ex:r a owl:ObjectProperty .
        ex:A a owl:Class . ex:B a owl:Class .
        ex:X a owl:Class ; rdfs:subClassOf
          [ a owl:Restriction ; owl:onProperty ex:r ;
            owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onClass ex:A ] ,
          [ a owl:Restriction ; owl:onProperty ex:r ; owl:allValuesFrom ex:B ] ,
          [ a owl:Restriction ; owl:onProperty ex:r ;
            owl:maxQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onClass ex:B ] .
        "#,
    );
}

/// Control: two existing `s`-successors in disjoint classes, `≥2 s` and
/// `≤2 r`. The bound leaves room for exactly the two the existentials make, so
/// the ≥-rule must not insist on two MORE that are distinct from them and from
/// each other. HermiT: all satisfiable.
#[test]
fn control_existing_successors_can_meet_a_min_bound() {
    assert_all_satisfiable(
        r#"
        ex:r a owl:ObjectProperty .
        ex:s a owl:ObjectProperty ; rdfs:subPropertyOf ex:r .
        ex:A a owl:Class . ex:B a owl:Class .
        ex:A owl:disjointWith ex:B .
        ex:X a owl:Class ; rdfs:subClassOf
          [ a owl:Restriction ; owl:onProperty ex:s ; owl:someValuesFrom ex:A ] ,
          [ a owl:Restriction ; owl:onProperty ex:s ; owl:someValuesFrom ex:B ] ,
          [ a owl:Restriction ; owl:onProperty ex:s ; owl:minCardinality "2"^^xsd:nonNegativeInteger ] ,
          [ a owl:Restriction ; owl:onProperty ex:r ; owl:maxCardinality "2"^^xsd:nonNegativeInteger ] .
        "#,
    );
}

// ── choose rule ─────────────────────────────────────────────────────────

/// `X ⊑ ≥3 r ⊓ ≤1 r.A ⊓ ≤1 r.¬A`. Every `r`-successor is in `A` or in `¬A`, so
/// three of them break one bound or the other. None of the three carried
/// either label, so neither bound counted any. HermiT: X unsatisfiable.
#[test]
fn choose_puts_every_neighbour_on_one_side_of_a_qualified_bound() {
    assert_only_x_unsatisfiable(
        r#"
        ex:r a owl:ObjectProperty .
        ex:A a owl:Class .
        ex:X a owl:Class ; rdfs:subClassOf
          [ a owl:Restriction ; owl:onProperty ex:r ; owl:minCardinality "3"^^xsd:nonNegativeInteger ] ,
          [ a owl:Restriction ; owl:onProperty ex:r ;
            owl:maxQualifiedCardinality "1"^^xsd:nonNegativeInteger ; owl:onClass ex:A ] ,
          [ a owl:Restriction ; owl:onProperty ex:r ;
            owl:maxQualifiedCardinality "1"^^xsd:nonNegativeInteger ;
            owl:onClass [ a owl:Class ; owl:complementOf ex:A ] ] .
        "#,
    );
}

/// Control: `≥2 r ⊓ ≤1 r.A ⊓ ≤1 r.¬A`: one of each. HermiT: all satisfiable.
#[test]
fn control_choose_leaves_room_for_one_on_each_side() {
    assert_all_satisfiable(
        r#"
        ex:r a owl:ObjectProperty .
        ex:A a owl:Class .
        ex:X a owl:Class ; rdfs:subClassOf
          [ a owl:Restriction ; owl:onProperty ex:r ; owl:minCardinality "2"^^xsd:nonNegativeInteger ] ,
          [ a owl:Restriction ; owl:onProperty ex:r ;
            owl:maxQualifiedCardinality "1"^^xsd:nonNegativeInteger ; owl:onClass ex:A ] ,
          [ a owl:Restriction ; owl:onProperty ex:r ;
            owl:maxQualifiedCardinality "1"^^xsd:nonNegativeInteger ;
            owl:onClass [ a owl:Class ; owl:complementOf ex:A ] ] .
        "#,
    );
}

/// Control: `≥3 r ⊓ ≤2 r.A ⊓ ≤1 r.¬A`: two and one. HermiT: all satisfiable.
#[test]
fn control_choose_with_a_split_that_fits() {
    assert_all_satisfiable(
        r#"
        ex:r a owl:ObjectProperty .
        ex:A a owl:Class .
        ex:X a owl:Class ; rdfs:subClassOf
          [ a owl:Restriction ; owl:onProperty ex:r ; owl:minCardinality "3"^^xsd:nonNegativeInteger ] ,
          [ a owl:Restriction ; owl:onProperty ex:r ;
            owl:maxQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onClass ex:A ] ,
          [ a owl:Restriction ; owl:onProperty ex:r ;
            owl:maxQualifiedCardinality "1"^^xsd:nonNegativeInteger ;
            owl:onClass [ a owl:Class ; owl:complementOf ex:A ] ] .
        "#,
    );
}

/// The neighbour a bound has to choose for can be the node's parent. `t` is the
/// inverse of `s`, and `X ⊑ ∃s.(≥3 t ⊓ ≤1 t.A ⊓ ≤1 t.¬A)`: the `s`-successor's
/// three `t`-neighbours are the `X` node and two successors of its own. HermiT:
/// X unsatisfiable.
#[test]
fn choose_reaches_the_parent_through_an_inverse_role() {
    assert_only_x_unsatisfiable(
        r#"
        ex:s a owl:ObjectProperty .
        ex:t a owl:ObjectProperty ; owl:inverseOf ex:s .
        ex:A a owl:Class .
        ex:X a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty ex:s ;
          owl:someValuesFrom [ a owl:Class ; owl:intersectionOf (
            [ a owl:Restriction ; owl:onProperty ex:t ; owl:minCardinality "3"^^xsd:nonNegativeInteger ]
            [ a owl:Restriction ; owl:onProperty ex:t ;
              owl:maxQualifiedCardinality "1"^^xsd:nonNegativeInteger ; owl:onClass ex:A ]
            [ a owl:Restriction ; owl:onProperty ex:t ;
              owl:maxQualifiedCardinality "1"^^xsd:nonNegativeInteger ;
              owl:onClass [ a owl:Class ; owl:complementOf ex:A ] ] ) ] ] .
        "#,
    );
}

/// Control: the same with `≥2 t`, so the parent and one successor can take one
/// side each. HermiT: all satisfiable.
#[test]
fn control_choose_through_an_inverse_role_within_the_bound() {
    assert_all_satisfiable(
        r#"
        ex:s a owl:ObjectProperty .
        ex:t a owl:ObjectProperty ; owl:inverseOf ex:s .
        ex:A a owl:Class .
        ex:X a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty ex:s ;
          owl:someValuesFrom [ a owl:Class ; owl:intersectionOf (
            [ a owl:Restriction ; owl:onProperty ex:t ; owl:minCardinality "2"^^xsd:nonNegativeInteger ]
            [ a owl:Restriction ; owl:onProperty ex:t ;
              owl:maxQualifiedCardinality "1"^^xsd:nonNegativeInteger ; owl:onClass ex:A ]
            [ a owl:Restriction ; owl:onProperty ex:t ;
              owl:maxQualifiedCardinality "1"^^xsd:nonNegativeInteger ;
              owl:onClass [ a owl:Class ; owl:complementOf ex:A ] ] ) ] ] .
        "#,
    );
}

// ── ≤-rule merge: an edge between the merged nodes ─────────────────────────

/// `S` functional, `z S a`, `z S b`, so `a` and `b` are one element. Then
/// `a T b` is `a T a`, and `∀T⁻.D` on `a` puts `D` on `a` itself, beside `¬D`.
/// HermiT: inconsistent.
#[test]
fn a_merge_keeps_the_inverse_of_an_edge_between_the_merged_nodes_as_a_loop() {
    assert_abox_consistent(
        r#"
        ex:S a owl:ObjectProperty, owl:FunctionalProperty .
        ex:T a owl:ObjectProperty .
        ex:D a owl:Class .
        ex:z a owl:NamedIndividual ; ex:S ex:a, ex:b .
        ex:a a owl:NamedIndividual, [ a owl:Class ; owl:complementOf ex:D ],
          [ a owl:Restriction ; owl:onProperty [ owl:inverseOf ex:T ] ; owl:allValuesFrom ex:D ] .
        ex:b a owl:NamedIndividual .
        ex:a ex:T ex:b .
        "#,
        false,
    );
}

/// The edge the other way round, `b T a`, with `∀T.D` on `a`. HermiT:
/// inconsistent.
#[test]
fn a_merge_keeps_an_edge_from_the_removed_node_to_the_kept_one_as_a_loop() {
    assert_abox_consistent(
        r#"
        ex:S a owl:ObjectProperty, owl:FunctionalProperty .
        ex:T a owl:ObjectProperty .
        ex:D a owl:Class .
        ex:z a owl:NamedIndividual ; ex:S ex:a, ex:b .
        ex:a a owl:NamedIndividual, [ a owl:Class ; owl:complementOf ex:D ],
          [ a owl:Restriction ; owl:onProperty ex:T ; owl:allValuesFrom ex:D ] .
        ex:b a owl:NamedIndividual .
        ex:b ex:T ex:a .
        "#,
        false,
    );
}

/// `a T b` with `∀T.D ⊓ ¬D` on `b`, so no `∀` fires before the merge and the
/// `T` loop is the only way `D` reaches the merged element. HermiT:
/// inconsistent.
#[test]
fn a_merge_keeps_an_edge_into_the_node_carrying_the_forall_as_a_loop() {
    assert_abox_consistent(
        r#"
        ex:S a owl:ObjectProperty, owl:FunctionalProperty .
        ex:T a owl:ObjectProperty .
        ex:D a owl:Class .
        ex:z a owl:NamedIndividual ; ex:S ex:a, ex:b .
        ex:a a owl:NamedIndividual .
        ex:b a owl:NamedIndividual, [ a owl:Class ; owl:complementOf ex:D ],
          [ a owl:Restriction ; owl:onProperty ex:T ; owl:allValuesFrom ex:D ] .
        ex:a ex:T ex:b .
        "#,
        false,
    );
}

/// The same with `a` typed as well, which gives `a` the lower node id, so `a`
/// is kept and the loop that matters comes from the kept node's own edge to
/// the removed one. HermiT: inconsistent.
#[test]
fn a_merge_keeps_an_edge_from_the_kept_node_to_the_removed_one_as_a_loop() {
    assert_abox_consistent(
        r#"
        ex:S a owl:ObjectProperty, owl:FunctionalProperty .
        ex:T a owl:ObjectProperty .
        ex:D a owl:Class .
        ex:A a owl:Class .
        ex:z a owl:NamedIndividual ; ex:S ex:a, ex:b .
        ex:a a owl:NamedIndividual, ex:A .
        ex:b a owl:NamedIndividual, [ a owl:Class ; owl:complementOf ex:D ],
          [ a owl:Restriction ; owl:onProperty ex:T ; owl:allValuesFrom ex:D ] .
        ex:a ex:T ex:b .
        "#,
        false,
    );
}

/// A loop already on one of the two nodes, `b T b`, with `∀T.D ⊓ ¬D` on `a`.
/// HermiT: inconsistent.
#[test]
fn a_merge_keeps_a_loop_on_the_removed_node() {
    assert_abox_consistent(
        r#"
        ex:S a owl:ObjectProperty, owl:FunctionalProperty .
        ex:T a owl:ObjectProperty .
        ex:D a owl:Class .
        ex:z a owl:NamedIndividual ; ex:S ex:a, ex:b .
        ex:a a owl:NamedIndividual, [ a owl:Class ; owl:complementOf ex:D ],
          [ a owl:Restriction ; owl:onProperty ex:T ; owl:allValuesFrom ex:D ] .
        ex:b a owl:NamedIndividual .
        ex:b ex:T ex:b .
        "#,
        false,
    );
}

/// Control, and the test of the loop's dependency set: `z : ≤2 S` over `a`,
/// `b` and `c`, with `a T b` and `a T c`. Merging `a` with `b` or with `c`
/// clashes through the loop; merging `b` with `c` does not. The loop exists
/// only under the merge's choice, so its clash may not end the search.
/// HermiT: consistent.
#[test]
fn control_a_loop_clash_depends_on_the_merge_that_made_it() {
    assert_abox_consistent(
        r#"
        ex:S a owl:ObjectProperty .
        ex:T a owl:ObjectProperty .
        ex:D a owl:Class .
        ex:z a owl:NamedIndividual ; ex:S ex:a, ex:b, ex:c ;
          a [ a owl:Restriction ; owl:onProperty ex:S ;
              owl:maxCardinality "2"^^xsd:nonNegativeInteger ] .
        ex:a a owl:NamedIndividual, [ a owl:Class ; owl:complementOf ex:D ],
          [ a owl:Restriction ; owl:onProperty [ owl:inverseOf ex:T ] ; owl:allValuesFrom ex:D ] .
        ex:b a owl:NamedIndividual .
        ex:c a owl:NamedIndividual .
        ex:a ex:T ex:b .
        ex:a ex:T ex:c .
        "#,
        true,
    );
}

/// Control: the first case with `S` not functional, so nothing merges.
/// HermiT: consistent.
#[test]
fn control_no_merge_no_loop() {
    assert_abox_consistent(
        r#"
        ex:S a owl:ObjectProperty .
        ex:T a owl:ObjectProperty .
        ex:D a owl:Class .
        ex:z a owl:NamedIndividual ; ex:S ex:a, ex:b .
        ex:a a owl:NamedIndividual, [ a owl:Class ; owl:complementOf ex:D ],
          [ a owl:Restriction ; owl:onProperty [ owl:inverseOf ex:T ] ; owl:allValuesFrom ex:D ] .
        ex:b a owl:NamedIndividual .
        ex:a ex:T ex:b .
        "#,
        true,
    );
}

// ── one inverse per role ───────────────────────────────────────────────────

/// `Sym(r)`, `s owl:inverseOf r`, `X ⊑ C ⊓ ∃r.∀r.¬C`. The `r` successor has
/// X as an `r` successor by symmetry, so it puts `¬C` on X. The declared
/// inverse used to replace the symmetry in the one-inverse-per-role map, so
/// the edge back was never made. HermiT: X unsatisfiable.
#[test]
fn a_symmetric_role_stays_symmetric_beside_a_declared_inverse() {
    assert_only_x_unsatisfiable(
        r#"
        ex:r a owl:ObjectProperty, owl:SymmetricProperty .
        ex:s a owl:ObjectProperty ; owl:inverseOf ex:r .
        ex:C a owl:Class .
        ex:X a owl:Class ; rdfs:subClassOf ex:C ,
          [ a owl:Restriction ; owl:onProperty ex:r ; owl:someValuesFrom
            [ a owl:Restriction ; owl:onProperty ex:r ;
              owl:allValuesFrom [ a owl:Class ; owl:complementOf ex:C ] ] ] .
        "#,
    );
}

/// The same with the inverse declared from the symmetric role's side,
/// `r owl:inverseOf s`, and the `∀` on the other role: `s` is `r⁻`, which is
/// `r`. HermiT: X unsatisfiable.
#[test]
fn a_symmetric_role_is_the_same_role_as_its_declared_inverse() {
    assert_only_x_unsatisfiable(
        r#"
        ex:r a owl:ObjectProperty, owl:SymmetricProperty ; owl:inverseOf ex:s .
        ex:s a owl:ObjectProperty .
        ex:C a owl:Class .
        ex:X a owl:Class ;
          rdfs:subClassOf [ a owl:Restriction ; owl:onProperty ex:r ; owl:someValuesFrom ex:C ] ,
            [ a owl:Restriction ; owl:onProperty ex:s ;
              owl:allValuesFrom [ a owl:Class ; owl:complementOf ex:C ] ] .
        "#,
    );
}

/// `X` and `Y` unsatisfiable and nothing else, with the run complete.
fn assert_only_x_and_y_unsatisfiable(body: &str) {
    let v = owl_dl(body);
    let got = unsatisfiable(&v);
    assert_eq!(
        got,
        vec![
            "<http://example.org/X>".to_string(),
            "<http://example.org/Y>".to_string()
        ],
        "HermiT: X and Y unsatisfiable and nothing else; engine: unsatisfiable {got:?} with \
         complete: {}",
        v["complete"]
    );
    assert_complete(&v);
}

/// `s owl:inverseOf r` and `t owl:inverseOf r`: `s` and `t` are both `r⁻`, so
/// they are one role, and neither `X ⊑ ∃s.C ⊓ ∀t.¬C` nor `Y ⊑ ∃t.C ⊓ ∀s.¬C`
/// has a model. Both directions are asked, since each needs one of `s ⊑ t` and
/// `t ⊑ s`. HermiT: X and Y unsatisfiable.
#[test]
fn two_roles_declared_inverse_to_one_role_are_the_same_role() {
    assert_only_x_and_y_unsatisfiable(
        r#"
        ex:r a owl:ObjectProperty .
        ex:s a owl:ObjectProperty ; owl:inverseOf ex:r .
        ex:t a owl:ObjectProperty ; owl:inverseOf ex:r .
        ex:C a owl:Class .
        ex:X a owl:Class ;
          rdfs:subClassOf [ a owl:Restriction ; owl:onProperty ex:s ; owl:someValuesFrom ex:C ] ,
            [ a owl:Restriction ; owl:onProperty ex:t ;
              owl:allValuesFrom [ a owl:Class ; owl:complementOf ex:C ] ] .
        ex:Y a owl:Class ;
          rdfs:subClassOf [ a owl:Restriction ; owl:onProperty ex:t ; owl:someValuesFrom ex:C ] ,
            [ a owl:Restriction ; owl:onProperty ex:s ;
              owl:allValuesFrom [ a owl:Class ; owl:complementOf ex:C ] ] .
        "#,
    );
}

/// `a owl:inverseOf [ owl:inverseOf r ]`: `a` is `(r⁻)⁻`, which is `r`. The
/// parser names `r⁻` for the blank node, and the pair `a`, `r⁻` then took the
/// place of the pair `r`, `r⁻`, so `a` and `r` were never one role. HermiT: X
/// and Y unsatisfiable.
#[test]
fn a_role_declared_inverse_to_an_inverse_is_the_role_itself() {
    assert_only_x_and_y_unsatisfiable(
        r#"
        ex:r a owl:ObjectProperty .
        ex:a a owl:ObjectProperty ; owl:inverseOf [ owl:inverseOf ex:r ] .
        ex:C a owl:Class .
        ex:X a owl:Class ;
          rdfs:subClassOf [ a owl:Restriction ; owl:onProperty ex:a ; owl:someValuesFrom ex:C ] ,
            [ a owl:Restriction ; owl:onProperty ex:r ;
              owl:allValuesFrom [ a owl:Class ; owl:complementOf ex:C ] ] .
        ex:Y a owl:Class ;
          rdfs:subClassOf [ a owl:Restriction ; owl:onProperty ex:r ; owl:someValuesFrom ex:C ] ,
            [ a owl:Restriction ; owl:onProperty ex:a ;
              owl:allValuesFrom [ a owl:Class ; owl:complementOf ex:C ] ] .
        "#,
    );
}

/// Control: an inverse pair with no symmetry declared. `X ⊑ C ⊓ ∃r.∀r.¬C` has
/// a model in which the `r` successor has no `r` successor of its own, so the
/// fix must not make every role with an inverse symmetric. HermiT: every class
/// satisfiable.
#[test]
fn control_a_declared_inverse_alone_does_not_make_a_role_symmetric() {
    assert_all_satisfiable(
        r#"
        ex:r a owl:ObjectProperty .
        ex:s a owl:ObjectProperty ; owl:inverseOf ex:r .
        ex:C a owl:Class .
        ex:X a owl:Class ; rdfs:subClassOf ex:C ,
          [ a owl:Restriction ; owl:onProperty ex:r ; owl:someValuesFrom
            [ a owl:Restriction ; owl:onProperty ex:r ;
              owl:allValuesFrom [ a owl:Class ; owl:complementOf ex:C ] ] ] .
        "#,
    );
}

/// Control: `s` and `t` each the inverse of a different role. They are not
/// one role, and `X ⊑ ∃s.C ⊓ ∀t.¬C` is satisfiable. HermiT: every class
/// satisfiable.
#[test]
fn control_inverses_of_two_different_roles_stay_apart() {
    assert_all_satisfiable(
        r#"
        ex:r a owl:ObjectProperty .
        ex:q a owl:ObjectProperty .
        ex:s a owl:ObjectProperty ; owl:inverseOf ex:r .
        ex:t a owl:ObjectProperty ; owl:inverseOf ex:q .
        ex:C a owl:Class .
        ex:X a owl:Class ;
          rdfs:subClassOf [ a owl:Restriction ; owl:onProperty ex:s ; owl:someValuesFrom ex:C ] ,
            [ a owl:Restriction ; owl:onProperty ex:t ;
              owl:allValuesFrom [ a owl:Class ; owl:complementOf ex:C ] ] .
        "#,
    );
}
