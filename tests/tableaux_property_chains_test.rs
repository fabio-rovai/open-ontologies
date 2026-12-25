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

// ── 2. Chains ─────────────────────────────────────────────────────────

/// HermiT: `A` unsatisfiable. `r ∘ s ⊑ t`, so the end of an `r`-then-`s` path is a
/// `t`-successor, and `∀t.¬B` meets the `B` there.
#[test]
fn a_two_step_chain_carries_the_universal() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] ] ,
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: everything satisfiable. An `s`-then-`r` path is not an `r ∘ s` path.
#[test]
fn the_order_of_a_chain_matters() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom :B ] ] ,
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        "#,
        &[],
    );
}

/// HermiT: `A3` unsatisfiable, `A2` satisfiable. Two steps of `r ∘ s ∘ q` are no
/// `t` edge.
#[test]
fn a_three_step_chain_needs_all_three_steps() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty . :q a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s :q ) .
        :B a owl:Class .
        :A3 a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom
                    [ a owl:Restriction ; owl:onProperty :q ; owl:someValuesFrom :B ] ] ] ,
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        :A2 a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] ] ,
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        "#,
        &["A3"],
    );
}

/// HermiT: inconsistent. `a r b` and `b s c` make `a t c`, so `c` is a `B`.
#[test]
fn a_chain_through_individuals_is_inconsistent() {
    inconsistent(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :a a owl:NamedIndividual , [ a owl:Restriction ;
            owl:onProperty :t ;
            owl:allValuesFrom :B ] ;
            :r :b .
        :b a owl:NamedIndividual ; :s :c .
        :c a owl:NamedIndividual , [ owl:complementOf :B ] .
        "#,
    );
}

/// HermiT: inconsistent. `a r b` and `b s c` make `a t c`, which the negative
/// assertion denies.
#[test]
fn a_chain_meets_a_negative_assertion() {
    inconsistent(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :a a owl:NamedIndividual ; :r :b . :b a owl:NamedIndividual ; :s :c . :c a owl:NamedIndividual .
        [] a owl:NegativePropertyAssertion ;
            owl:sourceIndividual :a ;
            owl:assertionProperty :t ;
            owl:targetIndividual :c .
        "#,
    );
}

/// HermiT: `D ⊑ C`. A `D` has an `r ∘ s` path to a `B`, which is a `t` edge.
#[test]
fn classification_finds_the_subsumption_a_chain_makes() {
    let v = owl_dl(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :C a owl:Class ; owl:equivalentClass
            [ a owl:Restriction ; owl:onProperty :t ; owl:someValuesFrom :B ] .
        :D a owl:Class ; owl:equivalentClass
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] ] .
        "#,
    );
    complete(&v);
    assert_eq!(unsat(&v), set(&[]), "{v}");
    assert!(below(&v, "D", "C"), "{v}");
}

/// HermiT: `A` unsatisfiable. The `r` successor is made in a `⊔` branch,
/// after the `∀t.¬B` on the `A` has walked every edge there was, so the
/// state reaches it only as the edge is made.
#[test]
fn a_successor_made_after_the_universal_still_gets_its_state() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :E a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] ] .
        :F a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] ] .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom [ owl:complementOf :B ] ] ,
            [ owl:unionOf ( :E :F ) ] .
        "#,
        &["A"],
    );
}

// ── 3. A chain with its own head in it, and transitivity ──────────────

/// HermiT: `A` unsatisfiable. `t ∘ s ⊑ t` makes a `t` edge followed by any number
/// of `s` edges a `t` edge.
#[test]
fn a_chain_led_by_its_head_follows_any_number_of_steps() {
    classes(
        r#"
        :s a owl:ObjectProperty . :B a owl:Class .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :t :s ) .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :t ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom
                    [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom
                        [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] ] ] ] ,
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. `s ∘ t ⊑ t` makes any number of `s` edges followed
/// by a `t` edge a `t` edge.
#[test]
fn a_chain_ended_by_its_head_follows_any_number_of_steps() {
    classes(
        r#"
        :s a owl:ObjectProperty . :B a owl:Class .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :s :t ) .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom
                    [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom
                        [ a owl:Restriction ; owl:onProperty :t ; owl:someValuesFrom :B ] ] ] ] ,
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: everything satisfiable. `t ∘ s ⊑ t` needs the `t` edge first, and a
/// path of `s` edges alone is no `t` edge.
#[test]
fn a_chain_led_by_its_head_needs_the_head_first() {
    classes(
        r#"
        :s a owl:ObjectProperty . :B a owl:Class .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :t :s ) .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :t ; owl:someValuesFrom :B ] ] ,
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        :A2 a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] ] ,
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable. With `t ∘ s ⊑ t` and `q ∘ t ⊑ t`, `q q t s s` is a
/// `t` path.
#[test]
fn a_head_led_and_a_head_ended_chain_on_one_role() {
    classes(
        r#"
        :s a owl:ObjectProperty . :q a owl:ObjectProperty . :B a owl:Class .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :t :s ) , ( :q :t ) .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :q ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :q ; owl:someValuesFrom
                    [ a owl:Restriction ; owl:onProperty :t ; owl:someValuesFrom
                        [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom
                            [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] ] ] ] ] ,
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. `r ∘ r ⊑ r` is transitivity.
#[test]
fn a_chain_of_a_role_with_itself_is_transitivity() {
    classes(
        r#"
        :B a owl:Class .
        :r a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :r ) .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                    [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom :B ] ] ] ,
            [ a owl:Restriction ; owl:onProperty :r ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. `s` is transitive, so `r s s` is an `r ∘ s` path.
#[test]
fn a_transitive_member_repeats_inside_the_chain() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty , owl:TransitiveProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom
                    [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] ] ] ,
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable, `A2` satisfiable. `t` is transitive, so `r s r s` is
/// a `t` path, and `r s r` is not.
#[test]
fn a_transitive_head_repeats_the_whole_chain() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty , owl:TransitiveProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom
                    [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                        [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] ] ] ] ,
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        :A2 a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom
                    [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom :B ] ] ] ,
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. `s2 ⊑ s` with `s2` transitive, so `r s2 s2` is an
/// `r ∘ s` path. The letter `s` is not simple, so its automaton is copied in.
#[test]
fn a_transitive_sub_role_of_a_member_repeats_inside_the_chain() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :s2 a owl:ObjectProperty , owl:TransitiveProperty ; rdfs:subPropertyOf :s .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s2 ; owl:someValuesFrom
                    [ a owl:Restriction ; owl:onProperty :s2 ; owl:someValuesFrom :B ] ] ] ,
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. `u` is above the chain head `t` and the transitive
/// `q`, and its automaton replaces the ∀+ rule, so it has to carry `q q q`.
#[test]
fn a_transitive_sibling_of_a_chain_head_keeps_its_closure() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :q a owl:ObjectProperty , owl:TransitiveProperty .
        :u a owl:ObjectProperty . :t rdfs:subPropertyOf :u . :q rdfs:subPropertyOf :u .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :q ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :q ; owl:someValuesFrom
                    [ a owl:Restriction ; owl:onProperty :q ; owl:someValuesFrom :B ] ] ] ,
            [ a owl:Restriction ; owl:onProperty :u ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        "#,
        &["A"],
    );
}

// ── 4. Inverses ───────────────────────────────────────────────────────

/// HermiT: `A` unsatisfiable. A member may be an inverse.
#[test]
fn an_inverse_member_of_a_chain() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty . :B a owl:Class .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( [ owl:inverseOf :r ] :s ) .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty [ owl:inverseOf :r ] ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] ] ,
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `C` unsatisfiable. `r ∘ s ⊑ t` gives `s⁻ ∘ r⁻ ⊑ t⁻`.
#[test]
fn the_inverse_of_a_chain_runs_backwards() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :D a owl:Class .
        :C a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty [ owl:inverseOf :s ] ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty [ owl:inverseOf :r ] ; owl:someValuesFrom :D ] ] ,
            [ a owl:Restriction ; owl:onProperty [ owl:inverseOf :t ] ; owl:allValuesFrom [ owl:complementOf :D ] ] .
        "#,
        &["C"],
    );
}

/// HermiT: `C` unsatisfiable. The same through a named inverse `ti` of `t`.
#[test]
fn a_named_inverse_of_a_chain_head_runs_backwards() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) ; owl:inverseOf :ti .
        :ti a owl:ObjectProperty .
        :D a owl:Class .
        :C a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty [ owl:inverseOf :s ] ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty [ owl:inverseOf :r ] ; owl:someValuesFrom :D ] ] ,
            [ a owl:Restriction ; owl:onProperty :ti ; owl:allValuesFrom [ owl:complementOf :D ] ] .
        "#,
        &["C"],
    );
}

/// HermiT: `A` unsatisfiable. The end of the path has `∀t⁻.¬A`, and its `t⁻`
/// path leads back to the `A`.
#[test]
fn a_universal_on_the_inverse_climbs_the_chain() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom
                    [ a owl:Restriction ; owl:onProperty [ owl:inverseOf :t ] ; owl:allValuesFrom [ owl:complementOf :A ] ] ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. `r` is symmetric, so an `r⁻` edge is an `r` edge.
#[test]
fn a_symmetric_member_is_its_own_inverse() {
    classes(
        r#"
        :r a owl:ObjectProperty , owl:SymmetricProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty [ owl:inverseOf :r ] ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] ] ,
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        "#,
        &["A"],
    );
}

// ── 5. Domain and range ───────────────────────────────────────────────

/// HermiT: `A` unsatisfiable. The start of a `t` path is in `t`'s domain.
#[test]
fn the_domain_of_a_chain_head_binds_the_start_of_the_path() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty . :D a owl:Class .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) ; rdfs:domain :D .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom owl:Thing ] ] ,
            [ owl:complementOf :D ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. The end of a `t` path is in `t`'s range.
#[test]
fn the_range_of_a_chain_head_binds_the_end_of_the_path() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty . :R a owl:Class .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) ; rdfs:range :R .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom
                    [ owl:complementOf :R ] ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. `∃t.⊤ ⊑ D` is absorbed as a domain, and it binds
/// the start of a path too.
#[test]
fn an_absorbed_domain_binds_the_start_of_the_path() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty . :D a owl:Class .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        [ a owl:Restriction ; owl:onProperty :t ; owl:someValuesFrom owl:Thing ] rdfs:subClassOf
            :D .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom owl:Thing ] ] ,
            [ owl:complementOf :D ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. With `t ∘ s ⊑ t`, every node after the first `t`
/// edge is at the end of a `t` path.
#[test]
fn the_range_of_a_head_led_chain_binds_every_step() {
    classes(
        r#"
        :s a owl:ObjectProperty . :R a owl:Class .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :t :s ) ; rdfs:range :R .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :t ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom
                    [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom
                        [ owl:complementOf :R ] ] ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: everything satisfiable. `s`'s domain binds the start of the `s` edge,
/// not the start of the chain.
#[test]
fn a_domain_on_a_chain_member_stays_on_its_own_edge() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty ; rdfs:domain :D . :D a owl:Class .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom owl:Thing ] ] ,
            [ owl:complementOf :D ] .
        "#,
        &[],
    );
}

// ── 6. The role hierarchy ─────────────────────────────────────────────

/// HermiT: `A` unsatisfiable. A `t` path is a `u` path when `t ⊑ u`.
#[test]
fn a_chain_is_below_every_super_role_of_its_head() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :u a owl:ObjectProperty . :t rdfs:subPropertyOf :u .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] ] ,
            [ a owl:Restriction ; owl:onProperty :u ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. An `r2 s2` path is an `r s` path.
#[test]
fn sub_roles_of_the_members_make_the_chain() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :r2 a owl:ObjectProperty ; rdfs:subPropertyOf :r . :s2 a owl:ObjectProperty ; rdfs:subPropertyOf :s .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r2 ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s2 ; owl:someValuesFrom :B ] ] ,
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. `r s q` is a `t q` path, so a `u` path.
#[test]
fn a_chain_head_inside_another_chain() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :q a owl:ObjectProperty .
        :u a owl:ObjectProperty ; owl:propertyChainAxiom ( :t :q ) .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom
                    [ a owl:Restriction ; owl:onProperty :q ; owl:someValuesFrom :B ] ] ] ,
            [ a owl:Restriction ; owl:onProperty :u ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. `t2 ≡ t`, so a `t` path is a `t2` path.
#[test]
fn an_equivalent_of_the_head_carries_the_chain() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :t2 a owl:ObjectProperty ; owl:equivalentProperty :t .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] ] ,
            [ a owl:Restriction ; owl:onProperty :t2 ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: everything satisfiable. `v ⊑ t` does not make a `t` path a `v` path.
#[test]
fn a_sub_role_of_the_head_gets_no_chain() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :v a owl:ObjectProperty ; rdfs:subPropertyOf :t .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] ] ,
            [ a owl:Restriction ; owl:onProperty :v ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable. `q` and `r` are below the functional `f`, so the
/// `q`-successor is the `r`-successor, and its `s`-successor ends an `r ∘ s`
/// path.
#[test]
fn a_merge_joins_the_two_steps_of_a_chain() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :f a owl:ObjectProperty , owl:FunctionalProperty .
        :q a owl:ObjectProperty ; rdfs:subPropertyOf :f . :r rdfs:subPropertyOf :f .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :q ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] ] ,
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom owl:Thing ] ,
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        "#,
        &["A"],
    );
}

// ── 7. Loops ──────────────────────────────────────────────────────────

/// HermiT: `A` unsatisfiable. The `r` loop is the first step of an `r ∘ s` path.
#[test]
fn a_loop_is_one_step_of_a_chain() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:hasSelf true ] ,
            [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] ,
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. The loop taken twice is an `r ∘ r` path back to
/// the node.
#[test]
fn a_loop_taken_twice_is_a_chain() {
    classes(
        r#"
        :r a owl:ObjectProperty . :B a owl:Class .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :r ) .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:hasSelf true ] ,
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom :B ] ,
            [ owl:complementOf :B ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. `r` is reflexive, so an `s` edge is an `r ∘ s` path.
#[test]
fn a_reflexive_member_can_be_skipped() {
    classes(
        r#"
        :r a owl:ObjectProperty , owl:ReflexiveProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] ,
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. The `r` loop is made in a `⊔` branch, after
/// the `∀t.¬B` on the `A` has walked every edge there was, so the Self rule
/// has to send it round again.
#[test]
fn a_loop_made_after_the_universal_still_carries_it() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :E a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:hasSelf true ] .
        :F a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:hasSelf true ] .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] ,
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom [ owl:complementOf :B ] ] ,
            [ owl:unionOf ( :E :F ) ] .
        "#,
        &["A"],
    );
}

// ── 8. The automaton's size ───────────────────────────────────────────

/// HermiT: `A8` unsatisfiable, `A7` satisfiable. `R(i-1) ∘ R(i-1) ⊑ R(i)` up to
/// `R3` makes eight `R0` steps an `R3` edge, and seven not.
#[test]
fn an_automaton_counts_the_steps_it_needs() {
    classes(
        r#"
        :R0 a owl:ObjectProperty .
        :R1 a owl:ObjectProperty ; owl:propertyChainAxiom ( :R0 :R0 ) .
        :R2 a owl:ObjectProperty ; owl:propertyChainAxiom ( :R1 :R1 ) .
        :R3 a owl:ObjectProperty ; owl:propertyChainAxiom ( :R2 :R2 ) .
        :B a owl:Class .
        :A8 a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :R0 ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :R0 ; owl:someValuesFrom
                    [ a owl:Restriction ; owl:onProperty :R0 ; owl:someValuesFrom
                        [ a owl:Restriction ; owl:onProperty :R0 ; owl:someValuesFrom
                            [ a owl:Restriction ; owl:onProperty :R0 ; owl:someValuesFrom
                                [ a owl:Restriction ; owl:onProperty :R0 ; owl:someValuesFrom
                                    [ a owl:Restriction ; owl:onProperty :R0 ; owl:someValuesFrom
                                        [ a owl:Restriction ; owl:onProperty :R0 ; owl:someValuesFrom :B ] ] ] ] ] ] ] ] ,
            [ a owl:Restriction ; owl:onProperty :R3 ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        :A7 a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :R0 ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :R0 ; owl:someValuesFrom
                    [ a owl:Restriction ; owl:onProperty :R0 ; owl:someValuesFrom
                        [ a owl:Restriction ; owl:onProperty :R0 ; owl:someValuesFrom
                            [ a owl:Restriction ; owl:onProperty :R0 ; owl:someValuesFrom
                                [ a owl:Restriction ; owl:onProperty :R0 ; owl:someValuesFrom
                                    [ a owl:Restriction ; owl:onProperty :R0 ; owl:someValuesFrom :B ] ] ] ] ] ] ] ,
            [ a owl:Restriction ; owl:onProperty :R3 ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        "#,
        &["A8"],
    );
}

/// HermiT: consistent, `X` unsatisfiable. The automaton for `R12` would
/// have 8,192 states, over the budget of 4,096 for one automaton, so no
/// automaton is built. The chains are left out and listed, and the answer
/// that needs no chain stands.
#[test]
fn an_automaton_over_its_budget_withholds_the_answer() {
    let v = owl_dl(&format!(
        "{}{}",
        doubling(12),
        r#"
        :Y a owl:Class .
        :X a owl:Class ; rdfs:subClassOf :Y , [ owl:complementOf :Y ] .
        :Z a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :R12 ; owl:someValuesFrom :Y ] .
        "#
    ));
    assert_eq!(v["search_finished"], true, "{v}");
    assert_eq!(v["complete"], false, "{v}");
    assert!(v["consistent"].is_null(), "{v}");
    assert_eq!(unsat(&v), set(&["X"]), "{v}");
    let got = listed(&v);
    assert!(got.contains("owl:propertyChainAxiom"), "{v}");
    assert!(
        got.contains("property chain automata over their state budget"),
        "{v}"
    );
}

// ── 9. The EL classifier ──────────────────────────────────────────────

/// The EL classifier does not read chains, so it still lists them.
/// HermiT: `D ⊑ C`, which the EL classifier misses and does not claim to
/// have found.
#[test]
fn the_el_classifier_still_lists_a_chain() {
    let r = classify(&store(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :C a owl:Class ; owl:equivalentClass
            [ a owl:Restriction ; owl:onProperty :t ; owl:someValuesFrom :B ] .
        :D a owl:Class ; owl:equivalentClass
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] ] .
        "#,
    ))
    .unwrap();
    assert!(!r.complete, "{:?}", r.incompleteness);
    assert!(
        r.incompleteness
            .iter()
            .any(|s| s.contains("owl:propertyChainAxiom")),
        "{:?}",
        r.incompleteness
    );
}

// ── 10. Nominals, the universal role and the empty roles ──────────────

/// HermiT: `A` unsatisfiable. The `r` step goes to the individual `o`, whose `s`
/// edge ends the path.
#[test]
fn a_chain_through_a_nominal() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :o a owl:NamedIndividual , [ a owl:Restriction ;
            owl:onProperty :s ;
            owl:someValuesFrom :B ] .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:hasValue :o ] ,
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: inconsistent. `b = c`, so `a r b` and `c s d` make `a t d`.
#[test]
fn a_chain_across_same_as() {
    inconsistent(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :a a owl:NamedIndividual ; :r :b . :b a owl:NamedIndividual ; owl:sameAs :c .
        :c a owl:NamedIndividual ; :s :d . :d a owl:NamedIndividual .
        [] a owl:NegativePropertyAssertion ;
            owl:sourceIndividual :a ;
            owl:assertionProperty :t ;
            owl:targetIndividual :d .
        "#,
    );
}

/// HermiT: `C` unsatisfiable. With the individual `a` an `A`, every element has a
/// `u ∘ s` path to a `B`.
#[test]
fn the_universal_role_inside_a_chain() {
    classes(
        r#"
        :s a owl:ObjectProperty . :B a owl:Class .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( owl:topObjectProperty :s ) .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] .
        :C a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        :a a owl:NamedIndividual , :A .
        "#,
        &["C"],
    );
}

/// HermiT: everything satisfiable. Without an individual nothing forces a `B`.
#[test]
fn the_universal_role_inside_a_chain_needs_a_witness() {
    classes(
        r#"
        :s a owl:ObjectProperty . :B a owl:Class .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( owl:topObjectProperty :s ) .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] .
        :C a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable, `D` satisfiable. No `r ∘ s` path exists.
#[test]
fn a_chain_into_the_empty_role() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        owl:bottomObjectProperty owl:propertyChainAxiom ( :r :s ) .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom owl:Thing ] ] .
        :D a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom owl:Thing ] .
        "#,
        &["A"],
    );
}

/// HermiT: everything satisfiable. A path through the empty role does not
/// exist, so `∀t.⊥` holds.
#[test]
fn a_chain_through_the_empty_role() {
    classes(
        r#"
        :r a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r owl:bottomObjectProperty ) .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom owl:Thing ] ,
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom owl:Nothing ] .
        "#,
        &[],
    );
}

/// HermiT: everything satisfiable. A chain into the universal role says
/// nothing.
#[test]
fn a_chain_into_the_universal_role() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        owl:topObjectProperty owl:propertyChainAxiom ( :r :s ) .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom owl:Thing ] ] .
        "#,
        &[],
    );
}

// ── 11. Blocking and backjumping ──────────────────────────────────────

/// HermiT: `A` unsatisfiable. The third node of the `s` path is the first with a
/// final state, and it only differs from the second by its state. Leaving
/// the automaton states out of blocking blocks it and misses the clash.
#[test]
fn a_chain_longer_than_the_blocking_distance() {
    classes(
        r#"
        :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :s :s :s ) .
        :C a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :C ] .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :C ] ,
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom [ owl:complementOf :C ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: everything satisfiable. The `s` path blocks, and the state at the
/// blocker is the one at the blocked node.
#[test]
fn a_recursive_chain_on_a_cyclic_tbox_is_satisfiable() {
    classes(
        r#"
        :s a owl:ObjectProperty . :D a owl:Class .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :t :s ) .
        :C a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :C ] .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :t ; owl:someValuesFrom :C ] ,
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom :D ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable. Two `s` steps down a cyclic TBox, `∀t⁻.E` climbs
/// back to the `A`.
#[test]
fn an_upward_universal_along_a_cyclic_chain() {
    classes(
        r#"
        :s a owl:ObjectProperty . :E a owl:Class .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :s :s ) .
        :C a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :C ] ,
            [ a owl:Restriction ; owl:onProperty [ owl:inverseOf :t ] ; owl:allValuesFrom :E ] .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :C ] ,
            [ owl:complementOf :E ] .
        "#,
        &["A"],
    );
}

/// HermiT: everything satisfiable. The `∀t.¬B` branch clashes through the chain,
/// and the clash depends on that branch, so the other one is tried.
#[test]
fn a_chain_clash_backjumps_to_the_choice_it_depends_on() {
    classes(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :q a owl:ObjectProperty .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] ] ,
            [ owl:unionOf (
                [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom [ owl:complementOf :B ] ]
                [ a owl:Restriction ; owl:onProperty :q ; owl:maxCardinality "0"^^xsd:nonNegativeInteger ]
            ) ] .
        "#,
        &[],
    );
}

// ── 12. Outside OWL 2 DL ──────────────────────────────────────────────

/// `r ∘ s ⊑ r` needs `s` below `r` in a regular order, and `s ∘ r ⊑ s`
/// needs `r` below `s`, so no regular order exists. HermiT refuses the
/// ontology ("the given property hierarchy is not regular"). The tableau
/// builds no automaton and says why.
#[test]
fn an_irregular_pair_of_chains_is_refused() {
    let v = owl_dl(
        r#"
        :r a owl:ObjectProperty ; owl:propertyChainAxiom ( :s :r ) .
        :s a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :A a owl:Class .
        "#,
    );
    outside_dl(&v);
    assert!(
        listed(&v).contains("an irregular property hierarchy"),
        "{v}"
    );
}

/// The head may lead a chain or end it, not both. HermiT refuses the
/// ontology.
#[test]
fn a_chain_with_its_head_at_both_ends_is_refused() {
    let v = owl_dl(
        r#"
        :s a owl:ObjectProperty .
        :r a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s :r ) .
        :A a owl:Class .
        "#,
    );
    outside_dl(&v);
    assert!(
        listed(&v).contains("an irregular property hierarchy"),
        "{v}"
    );
}

/// The head of a chain is not simple, and a number restriction needs a
/// simple role. HermiT refuses the ontology. The tableau counts the
/// restriction as on a non-simple role.
#[test]
fn a_number_restriction_on_a_chain_head_is_refused() {
    let v = owl_dl(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :t ;
            owl:maxCardinality "1"^^xsd:nonNegativeInteger ] .
        "#,
    );
    outside_dl(&v);
    assert!(
        listed(&v).contains("cardinality restriction on a non-simple role"),
        "{v}"
    );
}

/// Irreflexivity needs a simple role too. HermiT refuses the ontology.
#[test]
fn an_irreflexive_chain_head_is_refused() {
    let v = owl_dl(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :t a owl:IrreflexiveProperty .
        "#,
    );
    outside_dl(&v);
}

// ── 13. Certificates ──────────────────────────────────────────────────

/// `lean/Dl` has no property chain, so a model written for it would be
/// checked against weaker axioms than the ones answered for. HermiT:
/// consistent.
#[test]
fn no_model_certificate_is_written_for_a_property_chain() {
    let dir = tempfile::tempdir().unwrap();
    let reasoner = DlReasoner::from_graph(&store(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] ] .
        "#,
    ))
    .unwrap();
    match reasoner.certify_tbox_consistent(dir.path()).unwrap() {
        ModelOutcome::Refused(why) => assert!(why.contains("owl:propertyChainAxiom"), "{why}"),
        other => panic!("expected a refusal, got {}", other.describe()),
    }
    assert_eq!(files_in(dir.path()), 0);
}

/// A refutation of a subset of the axioms refutes the whole set. The
/// refutation is searched for over axioms with no chain in them, so it
/// still certifies, and the axioms file never names the head. HermiT: `A`
/// unsatisfiable.
#[test]
fn a_refutation_leaves_out_the_chain() {
    let dir = tempfile::tempdir().unwrap();
    let reasoner = DlReasoner::from_graph(&store(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :A a owl:Class ; rdfs:subClassOf :B , [ owl:complementOf :B ] .
        :C a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] ] .
        "#,
    ))
    .unwrap();
    let outcome = reasoner
        .certify_class_unsatisfiable("<http://example.org/A>", dir.path())
        .unwrap();
    assert!(outcome.is_certified(), "{}", outcome.describe());
    let axioms = std::fs::read_to_string(dir.path().join("axioms.tsv")).unwrap();
    assert!(!axioms.contains("example.org/t"), "{axioms}");
}

/// When the refutation needs the chain, there is none, and the reason says
/// what was left out. HermiT: `A` unsatisfiable.
#[test]
fn a_refutation_that_needs_the_chain_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let reasoner = DlReasoner::from_graph(&store(
        r#"
        :r a owl:ObjectProperty . :s a owl:ObjectProperty .
        :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :r :s ) .
        :B a owl:Class .
        :A a owl:Class ; rdfs:subClassOf
            [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom :B ] ] ,
            [ a owl:Restriction ; owl:onProperty :t ; owl:allValuesFrom [ owl:complementOf :B ] ] .
        "#,
    ))
    .unwrap();
    match reasoner
        .certify_class_unsatisfiable("<http://example.org/A>", dir.path())
        .unwrap()
    {
        RefuteOutcome::NotFound(why) => assert!(why.contains("owl:propertyChainAxiom"), "{why}"),
        other => panic!("expected no refutation, got {}", other.describe()),
    }
}
