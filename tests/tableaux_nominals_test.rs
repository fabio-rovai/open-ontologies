// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Nominals: `owl:oneOf` over individuals and an object `owl:hasValue`.
//!
//! An enumeration `{a₁ … aₙ}` is read as `{a₁} ⊔ … ⊔ {aₙ}` and `hasValue a`
//! on `R` as `∃R.{a}`, where `{a}` is a nominal: a class with exactly one
//! element, the one `a` denotes. Every named individual is a nominal node,
//! and the tableau is the SHOIQ one of Horrocks and Sattler ("A Tableau
//! Decision Procedure for SHOIQ", JAR 39, 2007): the o-rule merges two nodes
//! carrying one nominal, the NN-rule guesses how many blockable inverse
//! predecessors a nominal node's `≤` bound allows and makes that many new
//! nominal nodes, and only blockable nodes block or are blocked. Before,
//! `owl:oneOf` was not read at all and `hasValue` was an atom named after
//! the individual, so every case below that needs `{a}` to be one element
//! was either missed or reported incomplete.
//!
//! Every expected answer was produced by HermiT 1.4.3.456 (OWL API 4.5.29),
//! run on 2026-12-23 over the same Turtle through
//! `benchmark/reasoner/JavaReasoner.java`.

use open_ontologies::classify_el::classify;
use open_ontologies::graph::GraphStore;
use open_ontologies::reason::Reasoner;
use open_ontologies::tableaux::DlReasoner;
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
    store.load_turtle(&format!("{PREFIXES}{body}"), None).unwrap();
    store
}

/// The whole `owl-dl` run of `body`, clocks off, under `BUDGET` steps per
/// tableau, given up after 60 s.
fn owl_dl(body: &str) -> serde_json::Value {
    owl_dl_within(body, BUDGET)
}

/// `owl_dl` under `budget` steps per tableau.
fn owl_dl_within(body: &str, budget: usize) -> serde_json::Value {
    let _guard: MutexGuard<'static, ()> = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    open_ontologies::runtime::set_tableaux_test_timeout_ms(0);
    open_ontologies::runtime::set_classify_timeout_ms(0);
    open_ontologies::runtime::set_tableaux_max_steps(budget);
    let store = store(body);
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(Reasoner::run(&store, "owl-dl", false).unwrap());
    });
    let out = rx.recv_timeout(Duration::from_secs(60));
    open_ontologies::runtime::set_tableaux_max_steps(0);
    serde_json::from_str(&out.expect("the run was still going after 60 s")).unwrap()
}

/// Pizza's whole `owl-dl` run, clocks off, under `budget` steps per tableau.
fn pizza_within(budget: usize) -> serde_json::Value {
    let _guard: MutexGuard<'static, ()> = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    open_ontologies::runtime::set_tableaux_test_timeout_ms(0);
    open_ontologies::runtime::set_classify_timeout_ms(0);
    open_ontologies::runtime::set_tableaux_max_steps(budget);
    let store = Arc::new(GraphStore::new());
    store.load_file("benchmark/reference/pizza-reference.owl").unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(Reasoner::run(&store, "owl-dl", false).unwrap());
    });
    let out = rx.recv_timeout(Duration::from_secs(120));
    open_ontologies::runtime::set_tableaux_max_steps(0);
    serde_json::from_str(&out.expect("the run was still going after 120 s")).unwrap()
}

fn local(s: &str) -> String {
    s.trim_start_matches('<').trim_end_matches('>').trim_start_matches("http://example.org/").to_string()
}

fn unsat(v: &serde_json::Value) -> BTreeSet<String> {
    v["unsatisfiable_classes"].as_array().unwrap().iter().map(|s| local(s.as_str().unwrap())).collect()
}

/// Named-class subsumptions between different classes, `owl:Thing` dropped.
fn pairs(v: &serde_json::Value) -> BTreeSet<(String, String)> {
    let mut out = BTreeSet::new();
    for row in v["classification"].as_array().unwrap() {
        let c = local(row["class"].as_str().unwrap());
        for s in row["superclasses"].as_array().unwrap() {
            let s = local(s.as_str().unwrap());
            if !s.ends_with("#Thing") && s != c {
                out.insert((c.clone(), s));
            }
        }
    }
    out
}

/// A run that decided everything and read everything.
fn complete(v: &serde_json::Value) {
    assert_eq!(v["search_finished"], true, "{}", v["budget_exhausted_in"]);
    assert_eq!(v["complete"], true, "{}", v["constructs_not_modelled"]);
}

fn set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| s.to_string()).collect()
}

fn pair_set(items: &[(&str, &str)]) -> BTreeSet<(String, String)> {
    items.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

const HAS_VALUE: &str = r#"
:r a owl:ObjectProperty . :a a owl:NamedIndividual .
:C a owl:Class ; owl:equivalentClass [ a owl:Restriction ; owl:onProperty :r ; owl:hasValue :a ] .
:D a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:hasValue :a ] .
"#;

/// HermiT: consistent, `D ⊑ C`. `D` has an `r`-edge to `a`, which is what
/// `C` is defined as.
#[test]
fn has_value_is_an_edge_to_the_individual() {
    let v = owl_dl(HAS_VALUE);
    complete(&v);
    assert_eq!(v["consistent"], true, "{v}");
    assert_eq!(unsat(&v), set(&[]));
    assert_eq!(pairs(&v), pair_set(&[("D", "C")]));
}

/// HermiT: consistent, `A` unsatisfiable. `A`'s `r`-successor is `a`, which
/// is not a `B`, and `A` puts every `r`-successor in `B`.
#[test]
fn has_value_meets_the_individual_s_own_type() {
    let v = owl_dl(
        r#"
        :r a owl:ObjectProperty . :B a owl:Class . :a a owl:NamedIndividual , [ owl:complementOf :B ] .
        :A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:hasValue :a ] ,
            [ a owl:Restriction ; owl:onProperty :r ; owl:allValuesFrom :B ] .
        "#,
    );
    complete(&v);
    assert_eq!(v["consistent"], true, "{v}");
    assert_eq!(unsat(&v), set(&["A"]));
}

/// HermiT: inconsistent. `{a} ⊑ ⊥` empties a class that holds `a`.
#[test]
fn an_empty_enumeration_of_an_individual_is_an_inconsistency() {
    let v = owl_dl(":a a owl:NamedIndividual . [ a owl:Class ; owl:oneOf ( :a ) ] rdfs:subClassOf owl:Nothing .");
    complete(&v);
    assert_eq!(v["consistent"], false, "{v}");
}

/// HermiT: consistent, `C` unsatisfiable, `D` satisfiable. With `⊤ ⊑ {a, b}`
/// the domain has at most two elements, so three different `r`-successors
/// cannot exist and two can (OWL makes no unique-name assumption, so `a`
/// and `b` may still differ).
#[test]
fn a_domain_of_two_individuals_bounds_every_count() {
    let v = owl_dl(
        r#"
        :r a owl:ObjectProperty . :a a owl:NamedIndividual . :b a owl:NamedIndividual .
        owl:Thing rdfs:subClassOf [ a owl:Class ; owl:oneOf ( :a :b ) ] .
        :C a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:minCardinality "3"^^xsd:nonNegativeInteger ] .
        :D a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:minCardinality "2"^^xsd:nonNegativeInteger ] .
        "#,
    );
    complete(&v);
    assert_eq!(v["consistent"], true, "{v}");
    assert_eq!(unsat(&v), set(&["C"]));
}

/// HermiT: consistent, `Country ⊑ P`. Every member of the enumeration is a
/// `P`, so the enumeration is.
#[test]
fn an_enumeration_is_under_what_all_its_members_are() {
    let v = owl_dl(
        r#"
        :P a owl:Class . :x a owl:NamedIndividual , :P . :y a owl:NamedIndividual , :P .
        :Country a owl:Class ; owl:equivalentClass [ a owl:Class ; owl:oneOf ( :x :y ) ] .
        "#,
    );
    complete(&v);
    assert_eq!(v["consistent"], true, "{v}");
    assert_eq!(pairs(&v), pair_set(&[("Country", "P")]));
}

/// HermiT: consistent, `A` unsatisfiable. The case the NN-rule exists for.
/// Every element has an `s`-successor and an `r`-edge to `o`, `s` is
/// inverse-functional and `o` has at most two `r`-predecessors. From an `A`,
/// which has no `s`-predecessor, the `s`-chain cannot loop back (that would
/// give some element two `s`-predecessors, or `A` one) and so has infinitely
/// many different elements, all `r`-predecessors of `o`. Without the NN-rule
/// a blocked chain stands for that infinite one and `o`'s bound counts only
/// the few predecessors the graph holds.
///
/// Inside 1,600 steps a tableau: `o` is its own `r`-predecessor, a nominal
/// one, so the NN-rule makes only the other of the two new. Making both new
/// left `o` to be merged into one of two interchangeable nodes, and took
/// between 1,600 and 3,200 steps.
#[test]
fn a_nominal_s_bound_on_its_predecessors_is_counted_through_the_nn_rule() {
    let v = owl_dl_within(&nn_case(2), 1_600);
    complete(&v);
    assert_eq!(v["consistent"], true, "{v}");
    assert_eq!(unsat(&v), set(&["A"]));
}

/// HermiT: consistent, `Country ⊑ P` and nothing else. The node under test
/// for `Country` is merged into `x`'s or `y`'s, and the classes on that node
/// are still the tested element's, so its model is read: only `P`, the one
/// class on it, is left to test, rather than every class.
#[test]
fn a_model_whose_tested_node_was_merged_into_an_individual_is_still_read() {
    let v = owl_dl(
        r#"
        :P a owl:Class . :Q1 a owl:Class . :Q2 a owl:Class . :Q3 a owl:Class .
        :x a owl:NamedIndividual , :P . :y a owl:NamedIndividual , :P .
        :Country a owl:Class ; owl:equivalentClass [ a owl:Class ; owl:oneOf ( :x :y ) ] .
        "#,
    );
    complete(&v);
    assert_eq!(pairs(&v), pair_set(&[("Country", "P")]));
    assert_eq!(v["agents"]["subsumption_agent"]["pairs_scheduled"], 1, "{}", v["agents"]);
}

/// The NN-rule case with `o`'s bound raised to `n`. HermiT: consistent and
/// `A` unsatisfiable for every `n`, since the `s`-chain from an `A` has
/// infinitely many different elements, all `r`-predecessors of `o`.
fn nn_case(n: u32) -> String {
    format!(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty , owl:InverseFunctionalProperty . :o a owl:NamedIndividual .
        owl:Thing rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom owl:Thing ] ,
            [ a owl:Restriction ; owl:onProperty :r ; owl:hasValue :o ] .
        [ a owl:Class ; owl:oneOf ( :o ) ] rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty [ owl:inverseOf :r ] ; owl:maxCardinality "{n}"^^xsd:nonNegativeInteger ] .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty [ owl:inverseOf :s ] ; owl:maxCardinality "0"^^xsd:nonNegativeInteger ] .
        "#
    )
}

/// With `≤3`, `≤4` or `≤6` the chain is blocked after a few
/// `r`-predecessors of `o`, which the bound allows, and without the NN-rule
/// the blocked graph was returned as a model of `A`, `complete: true`. The
/// NN-rule makes the predecessors nominal nodes, which are never blocked, and
/// the chain then has to fit into `n` of them every way there is, which with
/// these bounds does not finish inside the budget here. It must not come back
/// with a model.
#[test]
fn a_blocked_chain_into_a_nominal_is_never_answered_with_a_model() {
    for n in [3, 4, 6] {
        // Enough for the blocked graph to be reached many times over.
        let v = owl_dl_within(&nn_case(n), 20_000);
        let undetermined: BTreeSet<String> =
            v["undetermined_classes"].as_array().unwrap().iter().map(|s| local(s.as_str().unwrap())).collect();
        assert!(
            unsat(&v).contains("A") || undetermined.contains("A"),
            "n = {n}: HermiT says A is unsatisfiable, and it was reported satisfiable: {v}"
        );
    }
}

/// The NN-rule case with the bound's filler `∃q.D` met only in the model:
/// every `B` has a `q`-successor in `D ⊓ E`, so it is in `∃q.D` without
/// either `∃q.D` or its negation in its label. With `individual`, `i` is an
/// `A`.
fn hidden_filler_case(n: u32, individual: bool) -> String {
    let i = if individual { ":i a :A ." } else { "" };
    format!(
        r#"
        :r a owl:ObjectProperty . :q a owl:ObjectProperty .
        :s a owl:ObjectProperty , owl:InverseFunctionalProperty .
        :o a owl:NamedIndividual . :D a owl:Class . :E a owl:Class .
        :B a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] ,
            [ a owl:Restriction ; owl:onProperty :r ; owl:hasValue :o ] ,
            [ a owl:Restriction ; owl:onProperty :q ;
              owl:someValuesFrom [ a owl:Class ; owl:intersectionOf ( :D :E ) ] ] .
        :A a owl:Class ; rdfs:subClassOf :B ,
            [ a owl:Restriction ; owl:onProperty [ owl:inverseOf :s ] ;
              owl:maxCardinality "0"^^xsd:nonNegativeInteger ] .
        [ a owl:Class ; owl:oneOf ( :o ) ] rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty [ owl:inverseOf :r ] ;
              owl:maxQualifiedCardinality "{n}"^^xsd:nonNegativeInteger ;
              owl:onClass [ a owl:Restriction ; owl:onProperty :q ; owl:someValuesFrom :D ] ] .
        {i}
        "#
    )
}

/// HermiT: consistent, `A` unsatisfiable, for `n` = 3 and 4. The `s`-chain
/// of `B`s from an `A` has infinitely many different elements, each an
/// `r`-predecessor of `o` in `∃q.D`, against `o`'s bound of `n`. The choose
/// rule waited for more than `n` undecided neighbours of `o`, and the blocked
/// graph held only `n`, so none was put in `∃q.D`, the NN-rule never saw
/// one, and `A` was reported satisfiable, `complete: true`. A nominal node's
/// blockable predecessors now get their choice at once.
#[test]
fn a_nominal_s_bound_decides_every_blockable_predecessor() {
    for n in [3, 4] {
        let v = owl_dl(&hidden_filler_case(n, false));
        complete(&v);
        assert_eq!(v["consistent"], true, "n = {n}: {v}");
        assert_eq!(unsat(&v), set(&["A"]), "n = {n}");
    }
}

/// HermiT: inconsistent, for `n` = 3 and 4, since `i` is an `A`. It was
/// reported consistent, `complete: true`, with `A` and `B` in the same
/// report's unsatisfiable classes.
#[test]
fn an_individual_in_a_class_a_nominal_s_bound_empties_is_an_inconsistency() {
    for n in [3, 4] {
        let v = owl_dl(&hidden_filler_case(n, true));
        complete(&v);
        assert_eq!(v["consistent"], false, "n = {n}: {v}");
    }
}

/// Pizza, with its nominals, is decided and complete inside 400 steps a
/// tableau. Its answers are HermiT's (`pizza_classifies_exactly_as_hermit_does`
/// in `tests/tableaux_classification_test.rs`). `Country ≡ DomainConcept ⊓
/// {America, England, France, Germany, Italy}` absorbed its reverse half as a
/// choice on every `DomainConcept` node, which tried `Country` first, then one
/// of the five countries through the o-rule, and clashed back. Each test
/// needed between 3,200 and 6,400 steps, and the debug build ran past the
/// 10 s phase budget on four threads. With the union split before absorption
/// the run needs between 150 and 200 steps a tableau and tests 176 pairs
/// instead of 322.
#[test]
fn pizza_is_decided_within_four_hundred_steps_a_tableau() {
    let v = pizza_within(400);
    complete(&v);
    assert!(v["unsatisfiable_classes"].as_array().unwrap().len() == 2, "{}", v["unsatisfiable_classes"]);
}

/// HermiT: inconsistent. `o` has two different `r`-successors in `C`, each
/// of which has an `s`-edge to `o2`, and `o2` has at most one
/// `s`-predecessor. The two successors carry the same label under the same
/// parent, so the second would be blocked by the first, its edge to `o2`
/// never made, and the graph returned as a model. A node whose predecessor
/// is a nominal node blocks nothing and is never blocked (SHOIQ's blocking
/// asks for blockable predecessors), so both edges are made and clash.
#[test]
fn a_successor_of_an_individual_is_never_blocked() {
    let v = owl_dl(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty . :C a owl:Class .
        :o a owl:NamedIndividual , [ a owl:Restriction ; owl:onProperty :r ;
            owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onClass :C ] .
        :C rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :s ; owl:hasValue :o2 ] .
        :o2 a owl:NamedIndividual , [ a owl:Restriction ; owl:onProperty [ owl:inverseOf :s ] ;
            owl:maxCardinality "1"^^xsd:nonNegativeInteger ] .
        "#,
    );
    complete(&v);
    assert_eq!(v["consistent"], false, "{v}");
}

/// HermiT: consistent, `C2` unsatisfiable, no subsumption. No nominal is
/// used, and `a0` is only declared. Every individual has a nominal, and a
/// node was made for each one nothing else gave a node, `a0` here, with
/// only the GCIs on it. Building that element's tree next to the other two
/// individuals took the ABox check past 20,000 steps. Without the node (and
/// before nominals there was none either) the whole run fits in 800 steps
/// a tableau. The case was generated for the HermiT differential
/// (`owl2-1-1523`, its `owl:differentFrom` dropped).
#[test]
fn an_individual_nothing_mentions_adds_no_node() {
    let v = owl_dl_within(
        r#"
        :C0 a owl:Class . :C1 a owl:Class . :C2 a owl:Class .
        :r0 a owl:ObjectProperty , owl:FunctionalProperty . :r1 a owl:ObjectProperty , owl:SymmetricProperty .
        :a0 a owl:NamedIndividual . :a1 a owl:NamedIndividual . :a2 a owl:NamedIndividual .
        :C2 rdfs:subClassOf [ a owl:Class ; owl:intersectionOf (
            [ a owl:Restriction ; owl:onProperty :r1 ; owl:maxCardinality "2"^^xsd:nonNegativeInteger ]
            [ a owl:Class ; owl:intersectionOf ( :C2 :C0 ) ] ) ] .
        :C0 owl:equivalentClass [ a owl:Restriction ; owl:onProperty :r0 ;
            owl:maxQualifiedCardinality "0"^^xsd:nonNegativeInteger ;
            owl:onClass [ a owl:Restriction ; owl:onProperty :r1 ; owl:allValuesFrom :C1 ] ] .
        :C2 owl:disjointWith [ a owl:Restriction ; owl:onProperty :r0 ;
            owl:maxQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onClass :C1 ] .
        :C0 owl:equivalentClass [ a owl:Restriction ; owl:onProperty [ owl:inverseOf :r0 ] ;
            owl:cardinality "2"^^xsd:nonNegativeInteger ] .
        :a1 a [ a owl:Class ; owl:unionOf ( :C0 :C1 ) ] .
        :a2 a :C0 .
        "#,
        20_000,
    );
    complete(&v);
    assert_eq!(v["consistent"], true, "{v}");
    assert_eq!(unsat(&v), set(&["C2"]));
    assert_eq!(pairs(&v), pair_set(&[]));
}

const PUNNING: &str = r#"
:X a owl:Class , owl:NamedIndividual ; rdfs:subClassOf owl:Nothing .
:Y a owl:Class ; owl:equivalentClass [ a owl:Class ; owl:oneOf ( :X ) ] .
"#;

/// HermiT: consistent, `X` unsatisfiable, `Y` satisfiable. `:X` names an
/// empty class and an individual (OWL 2 punning), which are two entities:
/// `Y` is `{X}`, the individual, which exists.
#[test]
fn a_punned_iri_s_class_and_individual_stay_two_entities() {
    let v = owl_dl(PUNNING);
    complete(&v);
    assert_eq!(v["consistent"], true, "{v}");
    assert_eq!(unsat(&v), set(&["X"]));
}

/// The inferred types of individual `name` in a run's ABox section.
fn inferred_types(v: &serde_json::Value, name: &str) -> BTreeSet<String> {
    v["abox"]["inferred"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| row["individual"].as_str().map(local).as_deref() == Some(name))
        .flat_map(|row| row["inferred_types"].as_array().unwrap().iter().map(|t| local(t.as_str().unwrap())))
        .collect()
}

const PUNNED_FILLER: &str = r#"
:r a owl:ObjectProperty .
:X a owl:Class , owl:NamedIndividual .
:C a owl:Class ; owl:equivalentClass [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom :X ] .
:a a owl:NamedIndividual ; :r :X .
"#;

/// HermiT: `a : C` is not entailed (the ontology stays consistent with `a`
/// typed `¬C`). `:X` names a class and an individual, and `C` is `∃r.X` over
/// the class. Realization compared the edge's object, the individual `X`,
/// with the filler, the class `X`, by id, and inferred `a : C` from the
/// shared IRI alone.
#[test]
fn a_punned_iri_s_individual_is_not_taken_for_its_class() {
    let v = owl_dl(PUNNED_FILLER);
    complete(&v);
    assert_eq!(v["consistent"], true, "{v}");
    assert!(!inferred_types(&v, "a").contains("C"), "{}", v["abox"]);
}

/// HermiT: inconsistent once the individual `X` is in the class `X` and `a`
/// is typed `¬C`, and without the `¬C`, `a : C` is entailed. A subject
/// declared a class was never read as an individual, even when it was also
/// declared `owl:NamedIndividual`, so `:X a :X` was dropped and the first
/// came back consistent, `complete: true`.
#[test]
fn a_punned_iri_s_individual_keeps_its_own_types() {
    let v = owl_dl(&format!("{PUNNED_FILLER} :X a :X . :a a [ a owl:Class ; owl:complementOf :C ] ."));
    complete(&v);
    assert_eq!(v["consistent"], false, "{v}");
    let v = owl_dl(&format!("{PUNNED_FILLER} :X a :X ."));
    complete(&v);
    assert_eq!(v["consistent"], true, "{v}");
    assert!(inferred_types(&v, "a").contains("C"), "{}", v["abox"]);
}

const HAS_VALUE_TYPE: &str = r#"
:r a owl:ObjectProperty . :B a owl:Class . :E a owl:Class . :a a owl:NamedIndividual , :B .
:A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:hasValue :a ] .
[ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom :B ] rdfs:subClassOf :E .
"#;

/// HermiT: consistent, `A ⊑ E`. `A`'s `r`-successor is `a`, a `B`.
#[test]
fn has_value_carries_the_individual_s_type_into_a_subsumption() {
    let v = owl_dl(HAS_VALUE_TYPE);
    complete(&v);
    assert_eq!(v["consistent"], true, "{v}");
    assert_eq!(pairs(&v), pair_set(&[("A", "E")]));
}

/// A data value is no nominal, and it is read by value: `A ⊑ ∃age.{5}` and
/// `B ⊑ ∃age.{5}` say nothing about each other. HermiT: consistent, no
/// subsumption between `A` and `B`. Rewritten with stage D: the run used to
/// list "owl:hasValue on a data value" and say it was not complete.
#[test]
fn a_data_has_value_is_read_by_value() {
    let v = owl_dl(
        r#"
        :age a owl:DatatypeProperty .
        :A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :age ; owl:hasValue "5"^^xsd:integer ] .
        :B a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :age ; owl:hasValue "5"^^xsd:integer ] .
        "#,
    );
    complete(&v);
    assert_eq!(v["consistent"], true, "{v}");
    let reported: Vec<&str> =
        v["constructs_not_modelled"].as_array().unwrap().iter().filter_map(|c| c["construct"].as_str()).collect();
    assert!(!reported.contains(&"owl:hasValue on a data value"), "{reported:?}");
    assert!(!reported.contains(&"owl:hasValue"), "{reported:?}");
    assert_eq!(pairs(&v), pair_set(&[]));
}

/// `lean/Dl` has no nominal constructor, so a model of axioms that use one
/// would be checked there against a weaker axiom set, in which `{a}` is an
/// ordinary class. The reasoner says `D` is satisfiable (HermiT agrees: it
/// is not among HermiT's unsatisfiable classes), and the emitter writes no
/// model for it.
#[test]
fn no_model_certificate_is_written_for_axioms_with_a_nominal() {
    let dir = std::env::temp_dir().join(format!("oo-nominal-cert-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let reasoner = DlReasoner::from_graph(&store(HAS_VALUE)).unwrap();
    let outcome = reasoner.certify_class_satisfiable("<http://example.org/D>", &dir).unwrap();
    assert!(!outcome.is_certified(), "{}", outcome.describe());
    assert!(outcome.describe().contains("nominal"), "{}", outcome.describe());
    assert!(!dir.join("model.tsv").exists(), "a model file was written");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The EL saturation reads `{a}` as an atom, which is sound for what it
/// derives, and takes an individual's node to be that atom. HermiT: `A ⊑ E`
/// in `HAS_VALUE_TYPE`, and in `PUNNING` `X` unsatisfiable and `Y` not.
#[test]
fn the_el_classifier_reads_an_individual_as_its_nominal() {
    let r = classify(&store(HAS_VALUE_TYPE)).unwrap();
    let got: BTreeSet<(String, String)> = r.subsumptions.iter().map(|(a, b)| (local(a), local(b))).collect();
    assert!(got.contains(&("A".into(), "E".into())), "{:?}", r.subsumptions);
    assert!(!r.complete, "EL does not model a nominal: {:?}", r.incompleteness);

    let r = classify(&store(PUNNING)).unwrap();
    let unsat: BTreeSet<String> = r.unsatisfiable.iter().map(|s| local(s)).collect();
    assert_eq!(unsat, set(&["X"]), "{:?}", r.unsatisfiable);
}
