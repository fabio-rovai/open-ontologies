// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Edge constraints in the OWL 2 DL tableau: self restrictions, reflexive,
//! irreflexive and asymmetric properties, disjoint object properties and
//! negative object property assertions.
//!
//! The calculus is the SROIQ one of Horrocks, Kutz and Sattler (*The Even
//! More Irresistible SROIQ*, KR 2006), restricted to these constructs.
//! `∃r.Self` puts an `r` loop on its node and `¬∃r.Self` clashes with one.
//! `Reflexive(r)` and `Irreflexive(r)` are those two on every element.
//! `Asymmetric(r)` is `Disjoint(r, r⁻)`, and two disjoint roles clash on one
//! pair of nodes. A negative assertion `¬r(a, b)` is `a : ∀r.¬{b}`.
//!
//! Every expected answer was produced by HermiT 1.4.3.456 (OWL API 4.5.29)
//! over the same Turtle through `benchmark/reasoner/JavaReasoner.java`.

use open_ontologies::classify_el::classify;
use open_ontologies::dl_refute::RefuteOutcome;
use open_ontologies::graph::GraphStore;
use open_ontologies::reason::Reasoner;
use open_ontologies::tableaux::{DlReasoner, ModelOutcome};
use std::collections::BTreeSet;
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// The budgets are process-wide settings, so the tests take turns.
static LOCK: Mutex<()> = Mutex::new(());

const PREFIXES: &str = r#"
@prefix : <http://example.org/> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
"#;

/// Steps per tableau, far above what any case here needs.
const BUDGET: usize = 200_000;

fn store(body: &str) -> Arc<GraphStore> {
    let store = Arc::new(GraphStore::new());
    store
        .load_turtle(&format!("{PREFIXES}{body}"), None)
        .unwrap();
    store
}

/// The whole `owl-dl` run of `body`, clocks off, under `BUDGET` steps per
/// tableau, given up after 60 s.
fn owl_dl(body: &str) -> serde_json::Value {
    let _guard: MutexGuard<'static, ()> = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    open_ontologies::runtime::set_tableaux_test_timeout_ms(0);
    open_ontologies::runtime::set_classify_timeout_ms(0);
    open_ontologies::runtime::set_tableaux_max_steps(BUDGET);
    let store = store(body);
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(Reasoner::run(&store, "owl-dl", false).unwrap());
    });
    let out = rx.recv_timeout(Duration::from_secs(60));
    open_ontologies::runtime::set_tableaux_max_steps(0);
    serde_json::from_str(&out.expect("the run was still going after 60 s")).unwrap()
}

/// A run that decided everything and read everything.
fn complete(v: &serde_json::Value) {
    assert_eq!(v["search_finished"], true, "{}", v["budget_exhausted_in"]);
    assert_eq!(v["complete"], true, "{}", v["constructs_not_modelled"]);
}

fn local(s: &str) -> String {
    s.trim_start_matches('<')
        .trim_end_matches('>')
        .trim_start_matches("http://example.org/")
        .to_string()
}

fn unsat(v: &serde_json::Value) -> BTreeSet<String> {
    v["unsatisfiable_classes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| local(s.as_str().unwrap()))
        .collect()
}

fn set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| s.to_string()).collect()
}

/// Complete and consistent, with exactly `expected` unsatisfiable.
fn classes(body: &str, expected: &[&str]) {
    let v = owl_dl(body);
    complete(&v);
    assert_eq!(v["consistent"], true, "{v}");
    assert_eq!(unsat(&v), set(expected), "{v}");
}

/// Complete and inconsistent.
fn inconsistent(body: &str) {
    let v = owl_dl(body);
    complete(&v);
    assert_eq!(v["consistent"], false, "{v}");
}

// ── 1. Self restrictions ──────────────────────────────────────────────

/// HermiT: `A` unsatisfiable. An `A` is its own `r`-successor, so `∀r.B`
/// puts it in `B`, and `A ⊑ ¬B`.
#[test]
fn a_loop_meets_the_universal_on_its_own_node() {
    classes(
        r#"
        :r a owl:ObjectProperty . :B a owl:Class .
        :A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:hasSelf true ] ,
            [ a owl:Restriction ; owl:onProperty :r ; owl:allValuesFrom :B ] , [ owl:complementOf :B ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. An `s` loop is an `r` loop when `s ⊑ r`.
#[test]
fn the_loop_is_an_edge_of_every_super_role() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty ; rdfs:subPropertyOf :r .
        :B a owl:Class . :A a owl:Class ; owl:disjointWith :B ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :s ; owl:hasSelf true ] ,
            [ a owl:Restriction ; owl:onProperty :r ; owl:allValuesFrom :B ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. A loop on `r` is a loop on `r⁻`.
#[test]
fn the_loop_is_also_an_inverse_loop() {
    classes(
        r#"
        :r a owl:ObjectProperty . :B a owl:Class .
        :A a owl:Class ; owl:disjointWith :B ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:hasSelf true ] ,
            [ a owl:Restriction ; owl:onProperty [ owl:inverseOf :r ] ; owl:allValuesFrom :B ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. The loop's target is the node, so `r`'s range
/// binds it.
#[test]
fn the_range_binds_the_loop() {
    classes(
        r#"
        :B a owl:Class . :r a owl:ObjectProperty ; rdfs:range :B .
        :A a owl:Class ; owl:disjointWith :B ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:hasSelf true ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable, `B` satisfiable. An `A` is one of its own
/// `r`-successors and has at most one, so its `B`-successor is itself.
#[test]
fn a_node_is_its_own_only_neighbour() {
    classes(
        r#"
        :r a owl:ObjectProperty . :B a owl:Class .
        :A a owl:Class ; owl:disjointWith :B ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:hasSelf true ] ,
            [ a owl:Restriction ; owl:onProperty :r ; owl:maxCardinality "1"^^xsd:nonNegativeInteger ] ,
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom :B ] .
        "#,
        &["A"],
    );
}

/// HermiT: `B` unsatisfiable, `A` satisfiable. A `B` has an `r⁻`-successor
/// `x` in `A`, so `x r` the `B`. `x` is also its own `r`-successor and has at
/// most one, so the `B` is `x` and is an `A`. The merge folds a node into
/// its own parent, which is the case most likely to break.
#[test]
fn a_node_merges_into_its_parent() {
    classes(
        r#"
        :r a owl:ObjectProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:hasSelf true ] ,
            [ a owl:Restriction ; owl:onProperty :r ; owl:maxCardinality "1"^^xsd:nonNegativeInteger ] .
        :B a owl:Class ; rdfs:subClassOf [ owl:complementOf :A ] ,
            [ a owl:Restriction ; owl:onProperty [ owl:inverseOf :r ] ; owl:someValuesFrom :A ] .
        "#,
        &["B"],
    );
}

/// HermiT: everything satisfiable. The `B`-successor is another node.
#[test]
fn a_loop_beside_a_distinct_successor_is_satisfiable() {
    classes(
        r#"
        :r a owl:ObjectProperty . :B a owl:Class .
        :A a owl:Class ; owl:disjointWith :B ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:hasSelf true ] ,
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom :B ] .
        "#,
        &[],
    );
}

/// HermiT: `C` satisfiable. The chain of `C`s blocks, and a blocked node is
/// replaced by its blocker only in the unravelled model, which has no loop.
#[test]
fn no_loop_along_a_chain_that_blocks_is_satisfiable() {
    classes(
        r#"
        :r a owl:ObjectProperty .
        :C a owl:Class ;
            rdfs:subClassOf [ owl:complementOf [ a owl:Restriction ; owl:onProperty :r ; owl:hasSelf true ] ] ,
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom :C ] .
        "#,
        &[],
    );
}

/// HermiT: `A` satisfiable. A loop on every node of a cyclic TBox.
#[test]
fn a_loop_on_a_cyclic_tbox_is_satisfiable() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:hasSelf true ] ,
            [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :A ] .
        "#,
        &[],
    );
}

/// `owl:hasSelf false` is outside OWL 2 DL (Mapping Table 13), so the
/// report withholds `consistent: true` and still lists the restriction.
#[test]
fn a_self_restriction_that_is_not_true_stays_outside_dl() {
    let v = owl_dl(
        r#"
        :r a owl:ObjectProperty .
        :A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:hasSelf false ] .
        "#,
    );
    assert_eq!(v["owl2_dl"]["in_owl2_dl"], false, "{v}");
    assert!(v["consistent"].is_null(), "{v}");
}

/// The EL classifier has no rule for a loop. It reads `∃r.Self` as a name,
/// one per role, which loses entailments and never invents one, and it
/// still says it did not model the restriction. HermiT: `A ⊑ B`.
#[test]
fn the_el_classifier_reads_a_self_restriction_as_a_name() {
    let r = classify(&store(
        r#"
        :r a owl:ObjectProperty .
        :A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:hasSelf true ] .
        :B a owl:Class ; owl:equivalentClass [ a owl:Restriction ; owl:onProperty :r ; owl:hasSelf true ] .
        "#,
    ))
    .unwrap();
    let got: BTreeSet<(String, String)> = r
        .subsumptions
        .iter()
        .map(|(a, b)| (local(a), local(b)))
        .collect();
    assert!(
        got.contains(&("A".into(), "B".into())),
        "{:?}",
        r.subsumptions
    );
    assert!(
        !r.complete,
        "EL does not model a self restriction: {:?}",
        r.incompleteness
    );
}

// ── 2. Reflexive and irreflexive properties ───────────────────────────

/// HermiT: `A` unsatisfiable. Every element is its own `r`-successor.
#[test]
fn a_reflexive_role_puts_the_node_under_its_own_universal() {
    classes(
        r#"
        :r a owl:ObjectProperty , owl:ReflexiveProperty . :B a owl:Class .
        :A a owl:Class ; owl:disjointWith :B ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:allValuesFrom :B ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. A reflexive functional role has one successor,
/// the element itself.
#[test]
fn a_reflexive_functional_role_has_only_the_loop() {
    classes(
        r#"
        :r a owl:ObjectProperty , owl:ReflexiveProperty , owl:FunctionalProperty . :B a owl:Class .
        :A a owl:Class ; owl:disjointWith :B ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom :B ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn an_irreflexive_role_has_no_loop() {
    classes(
        r#"
        :r a owl:ObjectProperty , owl:IrreflexiveProperty .
        :A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:hasSelf true ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. An `s` loop is an `r` loop when `s ⊑ r`.
#[test]
fn an_irreflexive_role_has_no_loop_through_a_sub_role() {
    classes(
        r#"
        :r a owl:ObjectProperty , owl:IrreflexiveProperty . :s a owl:ObjectProperty ; rdfs:subPropertyOf :r .
        :A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :s ; owl:hasSelf true ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` satisfiable. Each successor is a new node.
#[test]
fn an_irreflexive_chain_is_satisfiable() {
    classes(
        r#"
        :r a owl:ObjectProperty , owl:IrreflexiveProperty .
        :A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom :A ] .
        "#,
        &[],
    );
}

/// HermiT: inconsistent.
#[test]
fn an_asserted_loop_on_an_irreflexive_role_is_inconsistent() {
    inconsistent(
        r#"
        :r a owl:ObjectProperty , owl:IrreflexiveProperty .
        :a a owl:NamedIndividual ; :r :a .
        "#,
    );
}

/// HermiT: inconsistent. The domain is never empty.
#[test]
fn a_role_both_reflexive_and_irreflexive_is_inconsistent() {
    inconsistent(
        r#"
        :r a owl:ObjectProperty , owl:ReflexiveProperty , owl:IrreflexiveProperty .
        "#,
    );
}

/// HermiT: inconsistent. Every element is in the bottom property with itself.
#[test]
fn a_reflexive_bottom_property_is_inconsistent() {
    inconsistent(
        r#"
        owl:bottomObjectProperty a owl:ReflexiveProperty .
        "#,
    );
}

/// `owl:topObjectProperty` is not simple, so making it irreflexive is outside
/// OWL 2 DL. The OWL API reports
/// `UseOfNonSimplePropertyInIrreflexivePropertyAxiom` and HermiT refuses the
/// ontology, so there is no answer to check against. The top property relates
/// every element to itself, so the axiom has no model, and the report keeps
/// that `false`: it withholds only a `consistent: true` outside DL.
#[test]
fn an_irreflexive_top_property_is_outside_dl() {
    let v = owl_dl(
        r#"
        owl:topObjectProperty a owl:IrreflexiveProperty .
        "#,
    );
    assert_eq!(v["owl2_dl"]["in_owl2_dl"], false, "{v}");
    assert_eq!(v["consistent"], false, "{v}");
}

// ── Certificates ──────────────────────────────────────────────────────

const LOOPS: &str = r#"
:r a owl:ObjectProperty . :s a owl:ObjectProperty .
:A a owl:Class ;
    rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:hasSelf true ] ,
    [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :A ] .
"#;

fn files_in(dir: &std::path::Path) -> usize {
    std::fs::read_dir(dir).map(|d| d.count()).unwrap_or(0)
}

/// `lean/Dl` has no self restriction, so a model written for it would be
/// checked against weaker axioms than the ones answered for.
#[test]
fn no_model_certificate_is_written_for_a_self_restriction() {
    let dir = tempfile::tempdir().unwrap();
    let reasoner = DlReasoner::from_graph(&store(LOOPS)).unwrap();
    match reasoner.certify_tbox_consistent(dir.path()).unwrap() {
        ModelOutcome::Refused(why) => assert!(why.contains("self restriction"), "{why}"),
        other => panic!("expected a refusal, got {}", other.describe()),
    }
    assert_eq!(files_in(dir.path()), 0);
}

/// A refutation of a subset of the axioms refutes the whole set, so an
/// axiom with a self restriction is left out and the rest still certify.
/// HermiT: `A` unsatisfiable.
#[test]
fn a_refutation_leaves_out_the_self_restriction() {
    let dir = tempfile::tempdir().unwrap();
    let reasoner = DlReasoner::from_graph(&store(
        r#"
        :r a owl:ObjectProperty . :B a owl:Class .
        :A a owl:Class ; rdfs:subClassOf :B , [ owl:complementOf :B ] .
        :C a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:hasSelf true ] .
        "#,
    ))
    .unwrap();
    let outcome = reasoner
        .certify_class_unsatisfiable("<http://example.org/A>", dir.path())
        .unwrap();
    assert!(outcome.is_certified(), "{}", outcome.describe());
    let axioms = std::fs::read_to_string(dir.path().join("axioms.tsv")).unwrap();
    assert!(!axioms.contains("example.org/C"), "{axioms}");
}

/// When the refutation needs the self restriction, there is none, and the
/// reason says what was left out. HermiT: `A` unsatisfiable.
#[test]
fn a_refutation_that_needs_the_self_restriction_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let reasoner = DlReasoner::from_graph(&store(
        r#"
        :r a owl:ObjectProperty . :B a owl:Class .
        :A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:hasSelf true ] ,
            [ a owl:Restriction ; owl:onProperty :r ; owl:allValuesFrom :B ] , [ owl:complementOf :B ] .
        "#,
    ))
    .unwrap();
    match reasoner
        .certify_class_unsatisfiable("<http://example.org/A>", dir.path())
        .unwrap()
    {
        RefuteOutcome::NotFound(why) => assert!(why.contains("owl:hasSelf"), "{why}"),
        other => panic!("expected no refutation, got {}", other.describe()),
    }
}
