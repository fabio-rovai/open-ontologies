// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Property chains in the OWL 2 DL tableau.
//!
//! The calculus is the SROIQ one of Horrocks, Kutz and Sattler (*The Even
//! More Irresistible SROIQ*, KR 2006). Each role at or above the head of a
//! chain gets a finite automaton over role names that accepts exactly the
//! paths the role inclusions make an edge of that role. `∀r.C` becomes
//! `∀B(r, q0).C`, which walks the automaton along the edges of the
//! completion graph and puts `C` wherever it reaches a final state.
//! Transitivity is `r ∘ r ⊑ r` and the inverse of `r ∘ s ⊑ t` is
//! `s⁻ ∘ r⁻ ⊑ t⁻`. A hierarchy that is not regular, or automata over their
//! state budget, leave the chains out and say so.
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

/// Whether the classification puts `sub` under `sup`.
fn below(v: &serde_json::Value, sub: &str, sup: &str) -> bool {
    v["classification"].as_array().unwrap().iter().any(|row| {
        local(row["class"].as_str().unwrap()) == sub
            && row["superclasses"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| local(s.as_str().unwrap()) == sup)
    })
}

/// The names in `constructs_not_modelled`.
fn listed(v: &serde_json::Value) -> BTreeSet<String> {
    v["constructs_not_modelled"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["construct"].as_str().unwrap().to_string())
        .collect()
}

/// Outside OWL 2 DL: `owl2_dl` says so, and the report withholds
/// `consistent: true` and `complete`.
fn outside_dl(v: &serde_json::Value) {
    assert_eq!(v["owl2_dl"]["in_owl2_dl"], false, "{v}");
    assert!(v["consistent"].is_null(), "{v}");
    assert_eq!(v["complete"], false, "{v}");
}

/// `R(i-1) ∘ R(i-1) ⊑ R(i)` for `i` in `1..=n`, so `R(n)` is a path of
/// `2^n` `R0` edges. The smallest automaton for `R(n)` grows exponentially
/// with `n` (Kazakov, KR 2008), and the one built here has `2^(n+1)` states.
fn doubling(n: usize) -> String {
    let mut s = ":R0 a owl:ObjectProperty .\n".to_string();
    for i in 1..=n {
        s.push_str(&format!(
            ":R{i} a owl:ObjectProperty ; owl:propertyChainAxiom ( :R{j} :R{j} ) .\n",
            j = i - 1
        ));
    }
    s
}

fn files_in(dir: &std::path::Path) -> usize {
    std::fs::read_dir(dir).map(|d| d.count()).unwrap_or(0)
}

// ── 1. Reading the axiom ──────────────────────────────────────────────

/// OWL 2 DL needs at least two members in a chain (Structural Specification,
/// Section 9.2.1), so `owl2_dl` puts this ontology outside OWL 2 DL. HermiT
/// reads `( :r )` as `r ⊑ t`, and so does the tableau. HermiT: `A`
/// unsatisfiable.
#[test]
fn a_one_member_chain_is_read_as_a_sub_property() {
    let v = owl_dl(
        r#"
        :r a owl:ObjectProperty . :B a owl:Class .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r ) .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom :B ] ,
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        "#,
    );
    assert_eq!(v["owl2_dl"]["in_owl2_dl"], false, "{v}");
    assert!(v["consistent"].is_null(), "{v}");
    assert_eq!(unsat(&v), set(&["A"]), "{v}");
}

/// An empty list is no chain. HermiT refuses the ontology ("an empty
/// property chain ... is not allowed"). The tableau leaves the axiom
/// unread and says so.
#[test]
fn an_empty_chain_list_is_left_unread() {
    let v = owl_dl(
        r#"
        :t a owl:ObjectProperty ; owl:propertyChainAxiom () .
        :A a owl:Class .
        "#,
    );
    outside_dl(&v);
    assert!(
        listed(&v).contains("owl:propertyChainAxiom with an empty or broken list"),
        "{v}"
    );
}
