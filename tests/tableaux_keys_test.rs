// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Keys (`owl:hasKey`) in the OWL 2 DL tableau.
//!
//! The semantics is the OWL 2 Direct Semantics, Section 2.3.5: two named
//! individuals in the key class that share a named value on every object
//! property of the key, and a value on every data property, are one
//! individual. A key binds named individuals only, so it is a DL-safe rule
//! (Motik, Sattler and Studer, JWS 3(1), 2005) and never merges an element
//! the tableau made.
//!
//! Every expected answer was produced by HermiT 1.4.3.456 (OWL API 4.5.29)
//! over the same Turtle, except where a doc comment says it was checked in
//! functional syntax. HermiT is incomplete on keys over a class expression,
//! a non-simple property or `owl:topObjectProperty`, so those keys are
//! tested as not modelled, with no answer expected.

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

/// The vocabulary of every object case.
const BASE: &str = r#"
:p a owl:ObjectProperty . :q a owl:ObjectProperty .
:C a owl:Class . :A a owl:Class . :B a owl:Class .
:a a owl:NamedIndividual . :b a owl:NamedIndividual . :c a owl:NamedIndividual .
:z a owl:NamedIndividual . :w a owl:NamedIndividual .
"#;

/// The vocabulary of every data case.
const DBASE: &str = r#"
:d a owl:DatatypeProperty . :e a owl:DatatypeProperty . :p a owl:ObjectProperty .
:C a owl:Class . :B a owl:Class .
:a a owl:NamedIndividual . :b a owl:NamedIndividual . :c a owl:NamedIndividual . :z a owl:NamedIndividual .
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
    s.trim_start_matches('<').trim_end_matches('>').trim_start_matches("http://example.org/").to_string()
}

fn unsat(v: &serde_json::Value) -> BTreeSet<String> {
    v["unsatisfiable_classes"].as_array().unwrap().iter().map(|s| local(s.as_str().unwrap())).collect()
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

/// The constructs a run lists as not modelled, with their counts.
fn listed(v: &serde_json::Value) -> Vec<(String, u64)> {
    v["constructs_not_modelled"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| (e["construct"].as_str().unwrap().to_string(), e["occurrences"].as_u64().unwrap()))
        .collect()
}

/// The key is not modelled: the run lists `entry` once and no bare
/// `owl:hasKey`, and withholds `consistent`.
fn not_modelled(body: &str, entry: &str) {
    let v = owl_dl(body);
    assert_eq!(v["complete"], false, "{v}");
    assert!(v["consistent"].is_null(), "{v}");
    let found = listed(&v);
    assert!(found.contains(&(entry.to_string(), 1)), "{found:?}");
    assert!(!found.iter().any(|(c, _)| c == "owl:hasKey"), "{found:?}");
}

/// Outside OWL 2 DL: the check says so and `consistent` is withheld.
fn outside_dl(body: &str) {
    let v = owl_dl(body);
    assert_eq!(v["owl2_dl"]["in_owl2_dl"], false, "{v}");
    assert!(v["consistent"].is_null(), "{v}");
}

/// One HermiT-checked case: a test named `$name` over `BASE` or `DBASE`
/// plus `$body`, with the expected outcome after `=>`.
macro_rules! case {
    ($(#[doc = $d:literal])* $name:ident: $base:ident + $body:literal => consistent) => {
        $(#[doc = $d])*
        #[test]
        fn $name() {
            classes(&format!("{}{}", $base, $body), &[]);
        }
    };
    ($(#[doc = $d:literal])* $name:ident: $base:ident + $body:literal => inconsistent) => {
        $(#[doc = $d])*
        #[test]
        fn $name() {
            inconsistent(&format!("{}{}", $base, $body));
        }
    };
    ($(#[doc = $d:literal])* $name:ident: $base:ident + $body:literal => not modelled $entry:literal) => {
        $(#[doc = $d])*
        #[test]
        fn $name() {
            not_modelled(&format!("{}{}", $base, $body), $entry);
        }
    };
    ($(#[doc = $d:literal])* $name:ident: $base:ident + $body:literal => outside dl) => {
        $(#[doc = $d])*
        #[test]
        fn $name() {
            outside_dl(&format!("{}{}", $base, $body));
        }
    };
}

// ── 9. Keys the tableau does not model ────────────────────────────────

case! {
    /// c01. HermiT: consistent. The Direct Semantics makes it inconsistent:
    /// `a` and `b` are both in `∃r.⊤`, share `z` and differ. HermiT puts the
    /// key on a fresh `D ⊑ ∃r.⊤` and never infers `a : D`.
    an_existential_key_class_is_not_modelled: BASE + r#"
    :r a owl:ObjectProperty .
    [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom owl:Thing ] owl:hasKey ( :p ) .
    :a :r :c ; :p :z ; owl:differentFrom :b . :b :r :w ; :p :z .
    "# => not modelled "owl:hasKey on a class expression"
}

case! {
    /// c02. HermiT: inconsistent, because each type is the key class's own
    /// expression. Not modelled all the same.
    an_existential_key_class_asserted_as_a_type_is_not_modelled: BASE + r#"
    :r a owl:ObjectProperty .
    [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom owl:Thing ] owl:hasKey ( :p ) .
    :a a [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom owl:Thing ] ; :p :z ; owl:differentFrom :b .
    :b a [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom owl:Thing ] ; :p :z .
    "# => not modelled "owl:hasKey on a class expression"
}

case! {
    /// c03. HermiT: consistent; the semantics: inconsistent.
    an_existential_key_class_through_a_subclass_is_not_modelled: BASE + r#"
    :r a owl:ObjectProperty .
    [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom owl:Thing ] owl:hasKey ( :p ) .
    :A rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom owl:Thing ] .
    :a a :A ; :p :z ; owl:differentFrom :b . :b a :A ; :p :z .
    "# => not modelled "owl:hasKey on a class expression"
}

case! {
    /// c04. HermiT: consistent; the semantics: inconsistent.
    a_union_key_class_is_not_modelled: BASE + r#"
    [ owl:unionOf ( :A :B ) ] owl:hasKey ( :p ) .
    :a a :A ; :p :z ; owl:differentFrom :b . :b a :B ; :p :z .
    "# => not modelled "owl:hasKey on a class expression"
}

case! {
    /// c08. HermiT: consistent; the semantics: inconsistent.
    an_intersection_key_class_is_not_modelled: BASE + r#"
    :r a owl:ObjectProperty .
    [ owl:intersectionOf ( :A [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom :B ] ) ] owl:hasKey ( :p ) .
    :a a :A ; :r :c ; :p :z ; owl:differentFrom :b . :b a :A ; :r :w ; :p :z . :c a :B . :w a :B .
    "# => not modelled "owl:hasKey on a class expression"
}

case! {
    /// c09. HermiT: consistent, and so is the semantics: nothing forces
    /// `a` or `b` into `∀r.B`.
    a_universal_key_class_is_not_modelled: BASE + r#"
    :r a owl:ObjectProperty .
    [ a owl:Restriction ; owl:onProperty :r ; owl:allValuesFrom :B ] owl:hasKey ( :p ) .
    :a :p :z ; owl:differentFrom :b . :b :p :z .
    "# => not modelled "owl:hasKey on a class expression"
}

case! {
    /// c10. HermiT: consistent; the semantics: inconsistent, since `≤0 r`
    /// puts both in `∀r.B`.
    a_universal_key_class_closed_by_a_bound_is_not_modelled: BASE + r#"
    :r a owl:ObjectProperty .
    [ a owl:Restriction ; owl:onProperty :r ; owl:allValuesFrom :B ] owl:hasKey ( :p ) .
    :N a owl:Class ; owl:equivalentClass [ a owl:Restriction ; owl:onProperty :r ; owl:maxCardinality "0"^^xsd:nonNegativeInteger ] .
    :a a :N ; :p :z ; owl:differentFrom :b . :b a :N ; :p :z .
    "# => not modelled "owl:hasKey on a class expression"
}

case! {
    /// e01. HermiT: consistent; the semantics: inconsistent (`a` and `b`
    /// are both related to `a` on the top property).
    a_key_on_the_top_property_is_not_modelled: BASE + r#"
    :C owl:hasKey ( owl:topObjectProperty ) .
    :a a :C ; owl:differentFrom :b . :b a :C .
    "# => not modelled "owl:hasKey on owl:topObjectProperty"
}

case! {
    /// e03. HermiT: consistent; the semantics: inconsistent (`a t z` by
    /// transitivity through the named `w`).
    a_key_on_a_transitive_property_is_not_modelled: BASE + r#"
    :t a owl:ObjectProperty , owl:TransitiveProperty . :C owl:hasKey ( :t ) .
    :a a :C ; :t :w ; owl:differentFrom :b . :w :t :z . :b a :C ; :t :z .
    "# => not modelled "owl:hasKey on a non-simple property"
}

case! {
    /// e04. HermiT: consistent; the semantics: inconsistent, through an
    /// anonymous element.
    a_key_on_a_transitive_property_through_an_anonymous_element_is_not_modelled: BASE + r#"
    :t a owl:ObjectProperty , owl:TransitiveProperty . :C owl:hasKey ( :t ) .
    :a a :C , [ a owl:Restriction ; owl:onProperty :t ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :t ; owl:hasValue :z ] ] ; owl:differentFrom :b .
    :b a :C ; :t :z .
    "# => not modelled "owl:hasKey on a non-simple property"
}

case! {
    /// e05. HermiT: consistent; the semantics: inconsistent (`a t z` by the
    /// chain `p ∘ q ⊑ t`).
    a_key_on_a_chain_super_property_is_not_modelled: BASE + r#"
    :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :p :q ) . :C owl:hasKey ( :t ) .
    :a a :C ; :p :w ; owl:differentFrom :b . :w :q :z . :b a :C ; :t :z .
    "# => not modelled "owl:hasKey on a non-simple property"
}

case! {
    /// e06. HermiT: consistent; the semantics: inconsistent.
    a_key_on_a_chain_super_property_through_an_anonymous_element_is_not_modelled: BASE + r#"
    :t a owl:ObjectProperty ; owl:propertyChainAxiom ( :p :q ) . :C owl:hasKey ( :t ) .
    :a a :C , [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom
                [ a owl:Restriction ; owl:onProperty :q ; owl:hasValue :z ] ] ; owl:differentFrom :b .
    :b a :C ; :t :z .
    "# => not modelled "owl:hasKey on a non-simple property"
}

case! {
    /// e08. HermiT: consistent; the semantics: inconsistent.
    a_key_on_a_transitive_property_with_a_named_step_is_not_modelled: BASE + r#"
    :t a owl:ObjectProperty , owl:TransitiveProperty . :C owl:hasKey ( :t ) .
    :a a :C ; :t :z ; owl:differentFrom :b . :b a :C ; :t :w . :w :t :z .
    "# => not modelled "owl:hasKey on a non-simple property"
}

/// A literal in a key list is no property, and the OWL 2 DL check puts the
/// ontology outside DL. The tableau says it could not read the key.
#[test]
fn a_key_list_with_a_literal_is_reported_as_unread() {
    let v = owl_dl(&format!("{BASE}:C owl:hasKey ( \"x\" ) .\n"));
    assert!(listed(&v).contains(&("owl:hasKey the tableau could not read".to_string(), 1)), "{v}");
    assert!(v["consistent"].is_null(), "{v}");
}

/// The EL classifier has no key rule, so it still lists every key.
#[test]
fn the_el_reading_still_lists_keys() {
    let found = DlReasoner::unmodelled_constructs(&store(&format!("{BASE}:C owl:hasKey ( :p ) .\n")));
    assert!(found.contains(&("owl:hasKey".to_string(), 1)), "{found:?}");
}

// ── 10. Outside OWL 2 DL ──────────────────────────────────────────────

case! {
    /// e09. HermiT reports InsufficientPropertyExpressions, then answers
    /// inconsistent. Outside DL, so withheld.
    an_empty_key_list_is_outside_dl: BASE + r#"
    :C owl:hasKey () .
    :a a :C ; owl:differentFrom :b . :b a :C .
    "# => outside dl
}

case! {
    /// d33. HermiT refuses the ontology (owl:topDataProperty outside a
    /// SubDataPropertyOf). Outside DL, so withheld.
    a_key_on_the_top_data_property_is_outside_dl: DBASE + r#"
    :C owl:hasKey ( owl:topDataProperty ) .
    :a a :C ; owl:differentFrom :b . :b a :C .
    "# => outside dl
}
