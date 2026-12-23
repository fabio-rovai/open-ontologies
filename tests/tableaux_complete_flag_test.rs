// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! When the tableau's entry points may say `complete: true`.
//!
//! `complete: true` claims an answer as a proof: the search finished, and it
//! ran over every axiom the ontology states. This file pins the cases where
//! that claim used to be made, or could not be told apart, when it did not
//! hold:
//!
//! - `onto_dl_check` and `onto_dl_explain` gave an answer with no completeness
//!   field at all, so a subsumption the search gave up on read as refuted and
//!   an undecided class read as satisfiable.
//!
//! Every expected answer is HermiT 1.4.3.456's (OWL API 4.5.29), run on
//! 2026-12-23 over the same Turtle through `benchmark/reasoner/JavaReasoner.java`.
//!
//! Every test takes `LOCK`, because some of them set the process-wide step
//! budget, and that would change what the others see.

use open_ontologies::graph::GraphStore;
use open_ontologies::tableaux::DlReasoner;
use std::sync::{Arc, Mutex, MutexGuard};

static LOCK: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    let guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    open_ontologies::runtime::set_tableaux_test_timeout_ms(0);
    open_ontologies::runtime::set_classify_timeout_ms(0);
    open_ontologies::runtime::set_tableaux_max_steps(0);
    guard
}

const PREFIXES: &str = r#"
@prefix ex: <http://example.org/> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
"#;

fn store(body: &str) -> Arc<GraphStore> {
    let store = Arc::new(GraphStore::new());
    store
        .load_turtle(&format!("{PREFIXES}{body}"), None)
        .unwrap();
    store
}

fn ex(name: &str) -> String {
    format!("<http://example.org/{name}>")
}

// ── onto_dl_check and onto_dl_explain say whether the answer is complete ──

fn dl_check(body: &str, sub: &str, sup: &str) -> serde_json::Value {
    let out = DlReasoner::check_subsumption(&store(body), &ex(sub), &ex(sup)).unwrap();
    serde_json::from_str(&out).unwrap()
}

fn dl_explain(body: &str, class: &str) -> serde_json::Value {
    let out = DlReasoner::explain_class(&store(body), &ex(class)).unwrap();
    serde_json::from_str(&out).unwrap()
}

fn not_modelled(v: &serde_json::Value) -> Vec<(String, u64)> {
    v["constructs_not_modelled"]
        .as_array()
        .unwrap_or_else(|| panic!("no constructs_not_modelled in {v}"))
        .iter()
        .map(|c| {
            (
                c["construct"].as_str().unwrap().to_string(),
                c["occurrences"].as_u64().unwrap(),
            )
        })
        .collect()
}

/// `Q ≡ ∃s.∃s.N`, `P ≡ ∃r.N`, `Trans(s)`, `s ⊑ r`. HermiT: Q ⊑ P.
const SUBSUMPTION: &str = r#"
    ex:r a owl:ObjectProperty .
    ex:s a owl:ObjectProperty, owl:TransitiveProperty ; rdfs:subPropertyOf ex:r .
    ex:N a owl:Class .
    ex:Q a owl:Class ; owl:equivalentClass
      [ a owl:Restriction ; owl:onProperty ex:s ; owl:someValuesFrom
        [ a owl:Restriction ; owl:onProperty ex:s ; owl:someValuesFrom ex:N ] ] .
    ex:P a owl:Class ; owl:equivalentClass
      [ a owl:Restriction ; owl:onProperty ex:r ; owl:someValuesFrom ex:N ] .
"#;

/// `X ⊑ A`, `X ⊑ ¬A`. HermiT: X unsatisfiable.
const CONTRADICTION: &str = r#"
    ex:A a owl:Class .
    ex:X a owl:Class ; rdfs:subClassOf ex:A , [ a owl:Class ; owl:complementOf ex:A ] .
"#;

/// The same axioms plus an `owl:hasKey`, which the tableau does not model.
/// HermiT: the same answers.
fn with_has_key(body: &str) -> String {
    format!("{body}\n    ex:N owl:hasKey ( ex:r ) .\n")
}

/// HermiT: Q ⊑ P. A finished search over plain SHIQ is a proof.
#[test]
fn dl_check_says_a_finished_answer_is_complete() {
    let _g = lock();
    let v = dl_check(SUBSUMPTION, "Q", "P");
    assert_eq!(v["subsumed"], true, "{v}");
    assert_eq!(
        v["complete"], true,
        "onto_dl_check should say its answer is complete: {v}"
    );
    assert_eq!(v["search_finished"], true, "{v}");
    assert_eq!(not_modelled(&v), vec![], "{v}");
}

/// HermiT: Q ⊑ P, with the key or without it. The answer stands, but it was
/// reached over a weaker axiom set than the ontology states.
#[test]
fn dl_check_withholds_complete_over_a_construct_not_modelled() {
    let _g = lock();
    let v = dl_check(&with_has_key(SUBSUMPTION), "Q", "P");
    assert_eq!(v["subsumed"], true, "{v}");
    assert_eq!(v["complete"], false, "{v}");
    assert_eq!(not_modelled(&v), vec![("owl:hasKey".to_string(), 1)], "{v}");
}

/// One step of budget, so the search stops before it decides. HermiT: Q ⊑ P.
/// `subsumed: false` here is "not shown", and the output has to say so.
#[test]
fn dl_check_withholds_complete_when_the_search_is_cut_short() {
    let _g = lock();
    open_ontologies::runtime::set_tableaux_max_steps(1);
    let v = dl_check(SUBSUMPTION, "Q", "P");
    open_ontologies::runtime::set_tableaux_max_steps(0);
    assert_eq!(v["subsumed"], false, "{v}");
    assert_eq!(v["search_finished"], false, "{v}");
    assert_eq!(v["complete"], false, "{v}");
}

/// HermiT: X unsatisfiable.
#[test]
fn dl_explain_says_a_finished_answer_is_complete() {
    let _g = lock();
    let v = dl_explain(CONTRADICTION, "X");
    assert_eq!(v["satisfiable"], false, "{v}");
    assert_eq!(
        v["complete"], true,
        "onto_dl_explain should say its answer is complete: {v}"
    );
    assert_eq!(v["search_finished"], true, "{v}");
}

/// HermiT: X unsatisfiable. With one step of budget no clash is found, which
/// used to be printed as `satisfiable: true`.
#[test]
fn dl_explain_does_not_call_an_undecided_class_satisfiable() {
    let _g = lock();
    open_ontologies::runtime::set_tableaux_max_steps(1);
    let v = dl_explain(CONTRADICTION, "X");
    open_ontologies::runtime::set_tableaux_max_steps(0);
    assert!(
        v["satisfiable"].is_null(),
        "an undecided class is not satisfiable: {v}"
    );
    assert_eq!(v["search_finished"], false, "{v}");
    assert_eq!(v["complete"], false, "{v}");
}

/// HermiT: X unsatisfiable, with the key or without it.
#[test]
fn dl_explain_withholds_complete_over_a_construct_not_modelled() {
    let _g = lock();
    let body = format!(
        "{CONTRADICTION}\n    ex:r a owl:ObjectProperty .\n    ex:A owl:hasKey ( ex:r ) .\n"
    );
    let v = dl_explain(&body, "X");
    assert_eq!(v["satisfiable"], false, "{v}");
    assert_eq!(v["complete"], false, "{v}");
    assert_eq!(not_modelled(&v), vec![("owl:hasKey".to_string(), 1)], "{v}");
}
