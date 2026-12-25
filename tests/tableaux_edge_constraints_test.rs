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
    // The parser reads it now; what does not model it is this classifier.
    assert!(
        r.incompleteness
            .iter()
            .any(|l| l.starts_with("owl:hasSelf") && l.ends_with("not modelled by the EL classifier")),
        "{:?}",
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

// ── 3. Disjoint and asymmetric properties ─────────────────────────────

/// HermiT: inconsistent.
#[test]
fn one_pair_in_two_disjoint_roles_is_inconsistent() {
    inconsistent(
        r#"
        :r a owl:ObjectProperty ; owl:propertyDisjointWith :s . :s a owl:ObjectProperty .
        :a a owl:NamedIndividual ; :r :b ; :s :b . :b a owl:NamedIndividual .
        "#,
    );
}

/// HermiT: `A` unsatisfiable. A `t` edge is an `r` edge and an `s` edge.
#[test]
fn a_shared_sub_role_breaks_disjointness() {
    classes(
        r#"
        :r a owl:ObjectProperty ; owl:propertyDisjointWith :s . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; rdfs:subPropertyOf :r , :s .
        :A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :t ; owl:someValuesFrom owl:Thing ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` satisfiable. The two successors are different nodes.
#[test]
fn disjoint_roles_to_different_successors_are_satisfiable() {
    classes(
        r#"
        :r a owl:ObjectProperty ; owl:propertyDisjointWith :s . :s a owl:ObjectProperty . :B a owl:Class .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom :B ] ,
            [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable. `r` and `s` are below a functional `t`, so
/// the two successors are merged into one pair in both roles.
#[test]
fn a_merge_puts_one_pair_in_two_disjoint_roles() {
    classes(
        r#"
        :t a owl:ObjectProperty , owl:FunctionalProperty .
        :r a owl:ObjectProperty ; rdfs:subPropertyOf :t ; owl:propertyDisjointWith :s .
        :s a owl:ObjectProperty ; rdfs:subPropertyOf :t .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom owl:Thing ] ,
            [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom owl:Thing ] .
        "#,
        &["A"],
    );
}

/// HermiT: inconsistent.
#[test]
fn all_disjoint_properties_is_read_pairwise() {
    inconsistent(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty . :t a owl:ObjectProperty .
        [] a owl:AllDisjointProperties ; owl:members ( :r :s :t ) .
        :a a owl:NamedIndividual ; :s :b ; :t :b . :b a owl:NamedIndividual .
        "#,
    );
}

/// HermiT: inconsistent. A list member `[ owl:inverseOf :s ]` is the inverse
/// of `s`, and `:b :s :a` puts `(a, b)` in it beside `:a :r :b`.
#[test]
fn an_inverse_in_a_disjointness_list_is_read_as_the_inverse() {
    inconsistent(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        [] a owl:AllDisjointProperties ; owl:members ( :r [ owl:inverseOf :s ] ) .
        :a a owl:NamedIndividual ; :r :b . :b a owl:NamedIndividual ; :s :a .
        "#,
    );
}

/// HermiT: inconsistent.
#[test]
fn an_asymmetric_role_both_ways_is_inconsistent() {
    inconsistent(
        r#"
        :r a owl:ObjectProperty , owl:AsymmetricProperty .
        :a a owl:NamedIndividual ; :r :b . :b a owl:NamedIndividual ; :r :a .
        "#,
    );
}

/// HermiT: inconsistent. An asymmetric role is irreflexive.
#[test]
fn an_asymmetric_loop_is_inconsistent() {
    inconsistent(
        r#"
        :r a owl:ObjectProperty , owl:AsymmetricProperty .
        :a a owl:NamedIndividual ; :r :a .
        "#,
    );
}

/// HermiT: inconsistent. `:r` is typed by its characteristic and nothing
/// else, which the OWL API reports as an undeclared object property, so the
/// answer is outside DL. The assertions on `:r` are edges all the same.
#[test]
fn an_asymmetric_role_typed_only_by_its_characteristic_keeps_its_edges() {
    let body = r#"
        :r a owl:AsymmetricProperty .
        :a a owl:NamedIndividual ; :r :b . :b a owl:NamedIndividual ; :r :a .
        "#;
    let v = owl_dl(body);
    assert_eq!(v["consistent"], false, "{v}");
    // The reasoner itself, without the declarations the report reads from use.
    let abox = DlReasoner::from_graph(&store(body)).unwrap().check_abox();
    assert!(
        !abox.undecided && !abox.consistent,
        "consistent {} undecided {}",
        abox.consistent,
        abox.undecided
    );
}

/// HermiT: `A` unsatisfiable. `r` and `r⁻` are below a functional `q`, so an
/// `A`'s `r`-successor and its `r⁻`-successor are one node, related to the
/// `A` by `r` both ways.
#[test]
fn an_inverse_edge_breaks_asymmetry() {
    classes(
        r#"
        :r a owl:ObjectProperty , owl:AsymmetricProperty ; rdfs:subPropertyOf :q .
        [ owl:inverseOf :r ] rdfs:subPropertyOf :q .
        :q a owl:ObjectProperty , owl:FunctionalProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom owl:Thing ] ,
            [ a owl:Restriction ; owl:onProperty [ owl:inverseOf :r ] ; owl:someValuesFrom owl:Thing ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` satisfiable.
#[test]
fn an_asymmetric_two_step_chain_is_satisfiable() {
    classes(
        r#"
        :r a owl:ObjectProperty , owl:AsymmetricProperty .
        :A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ;
            owl:someValuesFrom [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom :A ] ] .
        "#,
        &[],
    );
}

/// The pair `(r, r⁻)` is made when the TBox is processed, so the parser's
/// inverses stay the ontology's own. An inverse minted in the parser for
/// `Asymmetric(r)` made the EL report say this ontology used inverse roles.
#[test]
fn an_asymmetric_role_adds_no_inverse_to_the_el_report() {
    let r = classify(&store(
        r#"
        :r a owl:ObjectProperty , owl:AsymmetricProperty .
        :A a owl:Class ; rdfs:subClassOf :B . :B a owl:Class .
        "#,
    ))
    .unwrap();
    assert!(
        !r.incompleteness
            .iter()
            .any(|s| s.contains("inverse or symmetric roles")),
        "{:?}",
        r.incompleteness
    );
    assert!(
        r.incompleteness
            .iter()
            .any(|s| s.contains("owl:AsymmetricProperty")),
        "{:?}",
        r.incompleteness
    );
}

/// Disjointness between data properties is a statement about data values,
/// which are not nodes here, so it stays listed. Datatypes are a later stage.
#[test]
fn disjoint_data_properties_stay_listed() {
    let v = owl_dl(
        r#"
        :p a owl:DatatypeProperty ; owl:propertyDisjointWith :q . :q a owl:DatatypeProperty .
        "#,
    );
    assert_eq!(v["complete"], false, "{v}");
    let listed: Vec<String> = v["constructs_not_modelled"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["construct"].as_str().unwrap().to_string())
        .collect();
    assert!(
        listed.contains(&"owl:propertyDisjointWith on data properties".to_string()),
        "{listed:?}"
    );
}

/// `owl:topObjectProperty` is not simple, so a disjointness that names it is
/// outside OWL 2 DL. The OWL API reports
/// `UseOfNonSimplePropertyInDisjointPropertiesAxiom` and HermiT refuses the
/// ontology. The ontology has a model, in which `A` is empty, so the report
/// withholds `consistent: true`.
#[test]
fn disjointness_with_the_top_property_is_outside_dl() {
    let v = owl_dl(
        r#"
        :s a owl:ObjectProperty . owl:topObjectProperty owl:propertyDisjointWith :s .
        :A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom owl:Thing ] .
        "#,
    );
    assert_eq!(v["owl2_dl"]["in_owl2_dl"], false, "{v}");
    assert!(v["consistent"].is_null(), "{v}");
}

/// `owl:topObjectProperty` is not simple, so making it asymmetric is outside
/// OWL 2 DL. The OWL API reports
/// `UseOfNonSimplePropertyInAsymmetricObjectPropertyAxiom` and HermiT refuses
/// the ontology. The top property relates every pair both ways, so the axiom
/// has no model, and the report keeps that `false`.
#[test]
fn an_asymmetric_top_property_is_outside_dl() {
    let v = owl_dl(
        r#"
        owl:topObjectProperty a owl:AsymmetricProperty .
        "#,
    );
    assert_eq!(v["owl2_dl"]["in_owl2_dl"], false, "{v}");
    assert_eq!(v["consistent"], false, "{v}");
}

// ── 4. Negative object property assertions ────────────────────────────

const NPA: &str = r#"
[] a owl:NegativePropertyAssertion ; owl:sourceIndividual :a ;
   owl:assertionProperty :r ; owl:targetIndividual :b .
:a a owl:NamedIndividual . :b a owl:NamedIndividual .
"#;

/// HermiT: inconsistent.
#[test]
fn a_negative_assertion_meets_the_asserted_edge() {
    inconsistent(&format!("{NPA} :r a owl:ObjectProperty . :a :r :b ."));
}

/// HermiT: inconsistent. Two `r` steps are one when `r` is transitive.
#[test]
fn a_negative_assertion_meets_a_transitive_chain() {
    inconsistent(&format!(
        "{NPA} :r a owl:ObjectProperty , owl:TransitiveProperty . :c a owl:NamedIndividual . :a :r :c . :c :r :b ."
    ));
}

/// HermiT: inconsistent.
#[test]
fn a_negative_assertion_meets_a_sub_role_edge() {
    inconsistent(&format!(
        "{NPA} :r a owl:ObjectProperty . :s a owl:ObjectProperty ; rdfs:subPropertyOf :r . :a :s :b ."
    ));
}

/// HermiT: inconsistent. `c` is `b`.
#[test]
fn a_negative_assertion_meets_an_edge_through_same_as() {
    inconsistent(&format!(
        "{NPA} :r a owl:ObjectProperty . :c a owl:NamedIndividual ; owl:sameAs :b . :a :r :c ."
    ));
}

/// HermiT: inconsistent. `b r⁻ a` is `a r b`.
#[test]
fn a_negative_assertion_on_an_inverse_meets_the_edge() {
    inconsistent(
        r#"
        :r a owl:ObjectProperty . :a a owl:NamedIndividual ; :r :b . :b a owl:NamedIndividual .
        [] a owl:NegativePropertyAssertion ; owl:sourceIndividual :b ;
           owl:assertionProperty [ owl:inverseOf :r ] ; owl:targetIndividual :a .
        "#,
    );
}

/// HermiT: inconsistent. `A`'s `hasValue` puts the edge in.
#[test]
fn a_negative_assertion_meets_an_edge_the_tbox_makes() {
    inconsistent(&format!(
        "{NPA} :r a owl:ObjectProperty . :A a owl:Class ; rdfs:subClassOf \
         [ a owl:Restriction ; owl:onProperty :r ; owl:hasValue :b ] . :a a :A ."
    ));
}

/// HermiT: consistent. The assertion's own node is not an individual.
#[test]
fn a_negative_assertion_alone_is_consistent() {
    let body = format!("{NPA} :r a owl:ObjectProperty .");
    let v = owl_dl(&body);
    complete(&v);
    assert_eq!(v["consistent"], true, "{v}");
    let reasoner = open_ontologies::tableaux::DlReasoner::from_graph(&store(&body)).unwrap();
    assert_eq!(reasoner.check_abox().individuals_checked, 2);
}

/// HermiT: inconsistent. `:a` is named only as the assertion's source, which
/// makes it an individual, and every individual is `r`-related to `b`.
#[test]
fn a_negative_assertion_on_an_undeclared_source_is_read() {
    inconsistent(
        r#"
        :r a owl:ObjectProperty . :b a owl:NamedIndividual .
        owl:Thing rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:hasValue :b ] .
        [] a owl:NegativePropertyAssertion ; owl:sourceIndividual :a ;
           owl:assertionProperty :r ; owl:targetIndividual :b .
        "#,
    );
}

/// A negative assertion about a data value needs datatypes, a later stage,
/// so it stays listed.
#[test]
fn a_negative_data_assertion_stays_listed() {
    let v = owl_dl(
        r#"
        :p a owl:DatatypeProperty . :a a owl:NamedIndividual .
        [] a owl:NegativePropertyAssertion ; owl:sourceIndividual :a ;
           owl:assertionProperty :p ; owl:targetValue "1" .
        "#,
    );
    assert_eq!(v["complete"], false, "{v}");
    let listed: Vec<String> = v["constructs_not_modelled"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["construct"].as_str().unwrap().to_string())
        .collect();
    assert!(
        listed.contains(&"owl:NegativePropertyAssertion on a data value".to_string()),
        "{listed:?}"
    );
}

// ── 5. What the reports say ───────────────────────────────────────────

const ALL_SIX: &str = r#"
:r a owl:ObjectProperty , owl:ReflexiveProperty . :s a owl:ObjectProperty , owl:IrreflexiveProperty .
:t a owl:ObjectProperty , owl:AsymmetricProperty ; owl:propertyDisjointWith :u . :u a owl:ObjectProperty .
:v a owl:ObjectProperty . :w a owl:ObjectProperty .
[] a owl:AllDisjointProperties ; owl:members ( :v :w ) .
:A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:hasSelf true ] .
:a a owl:NamedIndividual . :b a owl:NamedIndividual .
[] a owl:NegativePropertyAssertion ; owl:sourceIndividual :a ; owl:assertionProperty :t ; owl:targetIndividual :b .
"#;

const SIX: [&str; 7] = [
    "owl:hasSelf",
    "owl:ReflexiveProperty",
    "owl:IrreflexiveProperty",
    "owl:AsymmetricProperty",
    "owl:propertyDisjointWith",
    "owl:AllDisjointProperties",
    "owl:NegativePropertyAssertion",
];

/// HermiT: consistent. The tableau lists none of the six.
#[test]
fn the_tableau_lists_none_of_the_six() {
    let v = owl_dl(ALL_SIX);
    complete(&v);
    assert_eq!(v["consistent"], true, "{v}");
}

/// The EL classifier models none of them, so it lists every one.
#[test]
fn the_el_reading_still_lists_all_six() {
    let listed: Vec<String> =
        open_ontologies::tableaux::DlReasoner::unmodelled_constructs(&store(ALL_SIX))
            .into_iter()
            .map(|(c, _)| c)
            .collect();
    for c in SIX {
        assert!(
            listed.contains(&c.to_string()),
            "{c} missing from {listed:?}"
        );
    }
}

/// Outside OWL 2 DL and consistent: the report withholds `consistent: true`.
fn outside_dl(body: &str) {
    let v = owl_dl(body);
    assert_eq!(v["owl2_dl"]["in_owl2_dl"], false, "{v}");
    assert!(v["consistent"].is_null(), "{v}");
}

/// A transitive role is not simple. The OWL API reports
/// `UseOfNonSimplePropertyInIrreflexivePropertyAxiom` and HermiT refuses the
/// ontology.
#[test]
fn a_transitive_irreflexive_role_is_outside_dl() {
    outside_dl(":r a owl:ObjectProperty , owl:TransitiveProperty , owl:IrreflexiveProperty .");
}

/// The OWL API reports `UseOfNonSimplePropertyInAsymmetricObjectPropertyAxiom`
/// and HermiT refuses the ontology.
#[test]
fn a_transitive_asymmetric_role_is_outside_dl() {
    outside_dl(":r a owl:ObjectProperty , owl:TransitiveProperty , owl:AsymmetricProperty .");
}

/// The OWL API reports `UseOfNonSimplePropertyInDisjointPropertiesAxiom` and
/// HermiT refuses the ontology.
#[test]
fn a_transitive_role_in_a_disjointness_is_outside_dl() {
    outside_dl(
        ":r a owl:ObjectProperty , owl:TransitiveProperty ; owl:propertyDisjointWith :s . \
         :s a owl:ObjectProperty .",
    );
}

/// The OWL API reports `UseOfNonSimplePropertyInObjectHasSelf` and HermiT
/// refuses the ontology.
#[test]
fn a_transitive_role_in_a_self_restriction_is_outside_dl() {
    outside_dl(
        ":r a owl:ObjectProperty , owl:TransitiveProperty . \
         :A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:hasSelf true ] .",
    );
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

/// Disjoint roles never reach the axioms `lean/Dl` checks, so a model would
/// be checked against a weaker set.
#[test]
fn no_model_certificate_is_written_for_disjoint_roles() {
    let dir = tempfile::tempdir().unwrap();
    let reasoner = DlReasoner::from_graph(&store(
        r#"
        :r a owl:ObjectProperty ; owl:propertyDisjointWith :s . :s a owl:ObjectProperty . :B a owl:Class .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom :B ] ,
            [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] .
        "#,
    ))
    .unwrap();
    match reasoner.certify_tbox_consistent(dir.path()).unwrap() {
        ModelOutcome::Refused(why) => assert!(why.contains("disjoint properties"), "{why}"),
        other => panic!("expected a refusal, got {}", other.describe()),
    }
    assert_eq!(files_in(dir.path()), 0);
}

/// A disjointness between data properties says nothing about the roles a
/// model has, and a model can leave both properties empty, so the model
/// certificate is written as for any other axiom this layer does not state,
/// which `unmodelled_constructs` reports. HermiT: consistent.
#[test]
fn a_disjointness_between_data_properties_leaves_the_model_certificate_alone() {
    let dir = tempfile::tempdir().unwrap();
    let reasoner = DlReasoner::from_graph(&store(
        r#"
        :p a owl:DatatypeProperty ; owl:propertyDisjointWith :q . :q a owl:DatatypeProperty .
        :A a owl:Class ; rdfs:subClassOf :B . :B a owl:Class .
        "#,
    ))
    .unwrap();
    let outcome = reasoner.certify_tbox_consistent(dir.path()).unwrap();
    assert!(outcome.is_certified(), "{}", outcome.describe());
}
