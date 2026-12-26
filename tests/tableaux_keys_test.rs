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

// ── 1. The key rule on a named class ──────────────────────────────────

case! {
    /// k01. HermiT: consistent, and `a = b` is entailed (k02 adds `a ≠ b`).
    a_shared_value_makes_two_named_one: BASE + r#"
    :C owl:hasKey ( :p ) .
    :a a :C ; :p :z . :b a :C ; :p :z .
    "# => consistent
}

case! {
    /// k02. HermiT: inconsistent.
    the_merge_meets_different_from: BASE + r#"
    :C owl:hasKey ( :p ) .
    :a a :C ; :p :z ; owl:differentFrom :b . :b a :C ; :p :z .
    "# => inconsistent
}

case! {
    /// k03. HermiT: consistent, `a = b` not entailed.
    different_values_do_not_merge: BASE + r#"
    :C owl:hasKey ( :p ) .
    :a a :C ; :p :z ; owl:differentFrom :b . :b a :C ; :p :w .
    "# => consistent
}

case! {
    /// k04. HermiT: consistent. `b` is not known to be a `C`.
    one_outside_the_class_does_not_merge: BASE + r#"
    :C owl:hasKey ( :p ) .
    :a a :C ; :p :z ; owl:differentFrom :b . :b :p :z .
    "# => consistent
}

case! {
    /// k05. HermiT: consistent. The `q` values differ.
    every_key_property_must_share: BASE + r#"
    :C owl:hasKey ( :p :q ) .
    :a a :C ; :p :z ; :q :w ; owl:differentFrom :b . :b a :C ; :p :z ; :q :z .
    "# => consistent
}

case! {
    /// k06. HermiT: inconsistent.
    both_key_properties_shared_merges: BASE + r#"
    :C owl:hasKey ( :p :q ) .
    :a a :C ; :p :z ; :q :w ; owl:differentFrom :b . :b a :C ; :p :z ; :q :w .
    "# => inconsistent
}

case! {
    /// k07. HermiT: inconsistent.
    the_merge_meets_disjoint_types: BASE + r#"
    :C owl:hasKey ( :p ) .
    :A owl:disjointWith :B .
    :a a :C , :A ; :p :z . :b a :C , :B ; :p :z .
    "# => inconsistent
}

case! {
    /// k08. HermiT: consistent, `a : B` entailed (k30 refutes `a : ¬B`).
    the_merge_carries_types: BASE + r#"
    :C owl:hasKey ( :p ) .
    :a a :C ; :p :z . :b a :C , :B ; :p :z .
    "# => consistent
}

case! {
    /// k09. HermiT: inconsistent. `a = b` makes `c` and `w` share a value.
    merges_cascade: BASE + r#"
    :C owl:hasKey ( :p ) .
    :a a :C ; :p :z . :b a :C ; :p :z .
    :c a :C ; :p :a ; owl:differentFrom :w . :w a :C ; :p :b .
    "# => inconsistent
}

case! {
    /// k10. HermiT, checked in functional syntax (the OWL API's Turtle
    /// reader reads `[ owl:inverseOf :p ]` in a key list as a named
    /// property): inconsistent.
    a_key_on_an_inverse_property: BASE + r#"
    :C owl:hasKey ( [ owl:inverseOf :p ] ) .
    :z :p :a , :b . :a a :C ; owl:differentFrom :b . :b a :C .
    "# => inconsistent
}

case! {
    /// k10b. HermiT, checked in functional syntax: consistent.
    an_inverse_key_with_different_values: BASE + r#"
    :C owl:hasKey ( [ owl:inverseOf :p ] ) .
    :z :p :a . :w :p :b . :a a :C ; owl:differentFrom :b . :b a :C .
    "# => consistent
}

case! {
    /// k11. HermiT: inconsistent. A `q` value is a `p` value.
    the_key_reads_a_sub_property: BASE + r#"
    :C owl:hasKey ( :p ) .
    :q rdfs:subPropertyOf :p .
    :a a :C ; :q :z ; owl:differentFrom :b . :b a :C ; :p :z .
    "# => inconsistent
}

case! {
    /// k12. HermiT: inconsistent. The value comes from `∃p.{z}`.
    a_value_from_a_has_value_restriction: BASE + r#"
    :C owl:hasKey ( :p ) .
    :A rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:hasValue :z ] .
    :a a :C , :A ; owl:differentFrom :b . :b a :C ; :p :z .
    "# => inconsistent
}

case! {
    /// k13. HermiT: inconsistent. `z` and `w` are one value.
    values_made_one_by_same_as: BASE + r#"
    :C owl:hasKey ( :p ) .
    :z owl:sameAs :w .
    :a a :C ; :p :z ; owl:differentFrom :b . :b a :C ; :p :w .
    "# => inconsistent
}

case! {
    /// k14. HermiT: inconsistent. Membership comes from a domain.
    the_class_from_a_domain: BASE + r#"
    :C owl:hasKey ( :p ) .
    :q rdfs:domain :C .
    :a :q :w ; :p :z ; owl:differentFrom :b . :b :q :w ; :p :z .
    "# => inconsistent
}

case! {
    /// k15. HermiT: inconsistent. The shared value is `a` itself.
    the_value_is_one_of_the_two: BASE + r#"
    :C owl:hasKey ( :p ) .
    :a a :C ; :p :a ; owl:differentFrom :b . :b a :C ; :p :a .
    "# => inconsistent
}

case! {
    /// k16. HermiT: inconsistent.
    a_key_on_owl_thing: BASE + r#"
    owl:Thing owl:hasKey ( :p ) .
    :a :p :z ; owl:differentFrom :b . :b :p :z .
    "# => inconsistent
}

case! {
    /// k17. HermiT: inconsistent. The merge turns `a q b` into a loop.
    the_merge_makes_an_irreflexive_loop: BASE + r#"
    :C owl:hasKey ( :p ) .
    :q a owl:IrreflexiveProperty .
    :a a :C ; :p :z ; :q :b . :b a :C ; :p :z .
    "# => inconsistent
}

case! {
    /// k18. HermiT: inconsistent. Two of the three are in one of `A`, `B`.
    a_pigeonhole_over_a_disjunction: BASE + r#"
    :A owl:hasKey ( :p ) . :B owl:hasKey ( :p ) .
    :U a owl:Class ; owl:equivalentClass [ owl:unionOf ( :A :B ) ] .
    :a a :U ; :p :z . :b a :U ; :p :z . :c a :U ; :p :z .
    [] a owl:AllDifferent ; owl:distinctMembers ( :a :b :c ) .
    "# => inconsistent
}

case! {
    /// k19. HermiT: consistent. Two can take one class each.
    two_of_a_disjunction_can_avoid_the_key: BASE + r#"
    :A owl:hasKey ( :p ) . :B owl:hasKey ( :p ) .
    :U a owl:Class ; owl:equivalentClass [ owl:unionOf ( :A :B ) ] .
    :a a :U ; :p :z ; owl:differentFrom :b . :b a :U ; :p :z .
    "# => consistent
}

case! {
    /// k20. HermiT: inconsistent. The second key is shared.
    two_keys_on_one_class: BASE + r#"
    :C owl:hasKey ( :p ) . :C owl:hasKey ( :q ) .
    :a a :C ; :p :z ; :q :w ; owl:differentFrom :b . :b a :C ; :p :w ; :q :w .
    "# => inconsistent
}

case! {
    /// k21. HermiT: inconsistent. The merge gives a functional `q` two
    /// disjoint values.
    the_merge_breaks_a_functional_bound: BASE + r#"
    :C owl:hasKey ( :p ) .
    :q a owl:FunctionalProperty . :A owl:disjointWith :B .
    :a a :C ; :p :z ; :q :c . :b a :C ; :p :z ; :q :w . :c a :A . :w a :B .
    "# => inconsistent
}

case! {
    /// k22. HermiT: consistent.
    no_value_no_merge: BASE + r#"
    :C owl:hasKey ( :p ) .
    :a a :C ; owl:differentFrom :b . :b a :C .
    "# => consistent
}

case! {
    /// k23. HermiT: inconsistent. Either disjunct puts `a` in `C`.
    membership_from_either_disjunct: BASE + r#"
    :C owl:hasKey ( :p ) .
    :A rdfs:subClassOf :C . :B rdfs:subClassOf :C .
    :a a [ owl:unionOf ( :A :B ) ] ; :p :z ; owl:differentFrom :b . :b a :C ; :p :z .
    "# => inconsistent
}

case! {
    /// k24. HermiT: consistent, `a = b` not entailed, `a : B` entailed. The
    /// merge under `a : A` clashes and must be undone.
    a_merge_under_a_choice_is_undone: BASE + r#"
    :C owl:hasKey ( :p ) .
    :A rdfs:subClassOf :C .
    :a a [ owl:unionOf ( :A :B ) ] ; :p :z . :b a :C , [ owl:complementOf :A ] ; :p :z .
    "# => consistent
}

case! {
    /// k24b. HermiT: consistent.
    the_undone_merge_allows_different_from: BASE + r#"
    :C owl:hasKey ( :p ) .
    :A rdfs:subClassOf :C .
    :a a [ owl:unionOf ( :A :B ) ] ; :p :z ; owl:differentFrom :b . :b a :C , [ owl:complementOf :A ] ; :p :z .
    "# => consistent
}

case! {
    /// k24c. HermiT: inconsistent. With `a : ¬B` the merge is forced.
    the_other_branch_is_forced: BASE + r#"
    :C owl:hasKey ( :p ) .
    :A rdfs:subClassOf :C .
    :a a [ owl:unionOf ( :A :B ) ] , [ owl:complementOf :B ] ; :p :z . :b a :C , [ owl:complementOf :A ] ; :p :z .
    "# => inconsistent
}

case! {
    /// k25. HermiT: inconsistent. The merge puts `r` and `q` on one pair.
    the_merge_meets_disjoint_roles: BASE + r#"
    :C owl:hasKey ( :p ) . :r a owl:ObjectProperty ; owl:propertyDisjointWith :q .
    :a a :C ; :p :z ; :r :w . :b a :C ; :p :z ; :q :w .
    "# => inconsistent
}

case! {
    /// k26. HermiT: inconsistent.
    the_merge_meets_a_negative_assertion: BASE + r#"
    :C owl:hasKey ( :p ) .
    :a a :C ; :p :z . :b a :C ; :p :z ; :q :w .
    [] a owl:NegativePropertyAssertion ; owl:sourceIndividual :a ; owl:assertionProperty :q ; owl:targetIndividual :w .
    "# => inconsistent
}

case! {
    /// k27. HermiT: consistent. The value `z` exists under one disjunct
    /// only, so the merge it causes is undone with it.
    a_value_under_a_choice_is_undone_with_it: BASE + r#"
    :C owl:hasKey ( :p ) .
    :a a :C , :A , [ owl:unionOf ( [ a owl:Restriction ; owl:onProperty :p ; owl:hasValue :z ]
                                   [ a owl:Restriction ; owl:onProperty :p ; owl:hasValue :w ] ) ] .
    :b a :C , [ owl:complementOf :A ] ; :p :z .
    "# => consistent
}

case! {
    /// k28. HermiT: inconsistent. Each disjunct's value is shared.
    both_values_of_a_choice_meet_the_key: BASE + r#"
    :C owl:hasKey ( :p ) .
    :a a :C , :A , [ owl:unionOf ( [ a owl:Restriction ; owl:onProperty :p ; owl:hasValue :z ]
                                   [ a owl:Restriction ; owl:onProperty :p ; owl:hasValue :w ] ) ] .
    :b a :C , [ owl:complementOf :A ] ; :p :z , :w .
    "# => inconsistent
}

case! {
    /// k30. HermiT: inconsistent.
    types_carried_by_a_merge_refute_a_negation: BASE + r#"
    :C owl:hasKey ( :p ) .
    :a a :C , [ owl:complementOf :B ] ; :p :z . :b a :C , :B ; :p :z .
    "# => inconsistent
}

case! {
    /// k31. HermiT: inconsistent. `a = b` and `b = c` make `a = c`.
    two_merges_through_one_shared_individual: BASE + r#"
    :C owl:hasKey ( :p ) .
    :a a :C ; :p :z . :b a :C ; :p :z , :w . :c a :C ; :p :w ; owl:differentFrom :a .
    "# => inconsistent
}

case! {
    /// k32. HermiT: inconsistent. `a`'s one value must be `z`.
    a_value_from_a_one_of: BASE + r#"
    :C owl:hasKey ( :p ) .
    :a a :C , [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ owl:oneOf ( :z ) ] ] ,
           [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom owl:Thing ] ; owl:differentFrom :b .
    :b a :C ; :p :z .
    "# => inconsistent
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

/// k29. HermiT: consistent, `a : B` and `b : A` entailed. The merge
/// removes one of the two nodes, and that individual's types are read off
/// the node kept.
#[test]
fn a_merge_carries_types_both_ways() {
    let v = owl_dl(&format!(
        "{BASE}:C owl:hasKey ( :p ) .\n:a a :C , :A ; :p :z . :b a :C , :B ; :p :z .\n"
    ));
    complete(&v);
    assert_eq!(v["consistent"], true, "{v}");
    assert!(inferred_types(&v, "a").contains("B"), "{v}");
    assert!(inferred_types(&v, "b").contains("A"), "{v}");
}

/// k01 again: the tableau models the key, so it lists nothing.
#[test]
fn a_modelled_key_is_not_listed() {
    let v = owl_dl(&format!("{BASE}:C owl:hasKey ( :p ) .\n:a a :C ; :p :z . :b a :C ; :p :z .\n"));
    complete(&v);
    assert!(listed(&v).is_empty(), "{v}");
}

// ── 2. DL safety: an element the tableau made is never merged ─────────

case! {
    /// s01. HermiT: consistent. The `r`-successor has the key values and
    /// differs from `b`, but it is anonymous.
    an_anonymous_successor_with_the_key_values: BASE + r#"
    :C owl:hasKey ( :p ) .
    :r a owl:ObjectProperty .
    :b a :C , :B ; :p :z .
    :a a [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
           [ owl:intersectionOf ( :C [ owl:complementOf :B ]
             [ a owl:Restriction ; owl:onProperty :p ; owl:hasValue :z ] ) ] ] .
    "# => consistent
}

case! {
    /// s02. HermiT: consistent, `D` satisfiable.
    a_class_of_anonymous_key_holders_is_satisfiable: BASE + r#"
    :C owl:hasKey ( :p ) .
    :D a owl:Class ; owl:equivalentClass [ owl:intersectionOf ( :C [ owl:complementOf :B ]
           [ a owl:Restriction ; owl:onProperty :p ; owl:hasValue :z ] ) ] .
    :b a :C , :B ; :p :z .
    "# => consistent
}

case! {
    /// s03. HermiT: consistent. A blank-node individual is not named.
    a_blank_node_individual_with_the_key_values: BASE + r#"
    :C owl:hasKey ( :p ) .
    _:x a :C , :B ; :p :z .
    :b a :C , [ owl:complementOf :B ] ; :p :z .
    "# => consistent
}

case! {
    /// s04. HermiT: consistent. A blank-node value is not named.
    a_shared_blank_node_value: BASE + r#"
    :C owl:hasKey ( :p ) .
    :a a :C ; :p _:v ; owl:differentFrom :b . :b a :C ; :p _:v .
    "# => consistent
}

case! {
    /// s05. HermiT: consistent. The shared value is an anonymous element.
    a_shared_anonymous_value_from_an_existential: BASE + r#"
    :C owl:hasKey ( :p ) . :s a owl:ObjectProperty .
    :a a :C ; owl:differentFrom :b . :b a :C .
    :c a [ a owl:Restriction ; owl:onProperty :s ; owl:someValuesFrom [ owl:intersectionOf (
           [ a owl:Restriction ; owl:onProperty [ owl:inverseOf :p ] ; owl:hasValue :a ]
           [ a owl:Restriction ; owl:onProperty [ owl:inverseOf :p ] ; owl:hasValue :b ] ) ] ] .
    "# => consistent
}

// ── 3. Blocking ───────────────────────────────────────────────────────

case! {
    /// b01. HermiT: consistent. Every `C` has the key value `z`, and the
    /// chain of anonymous `C`s blocks.
    a_chain_of_key_holders_blocks_beside_one_named: BASE + r#"
    :C owl:hasKey ( :q ) .
    :C rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom :C ] ,
                       [ a owl:Restriction ; owl:onProperty :q ; owl:hasValue :z ] .
    :a a :C , :A . :b a [ owl:complementOf :A ] .
    "# => consistent
}

case! {
    /// b02. HermiT: inconsistent. Two named `C`s share `z`.
    a_chain_of_key_holders_merges_two_named: BASE + r#"
    :C owl:hasKey ( :q ) .
    :C rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom :C ] ,
                       [ a owl:Restriction ; owl:onProperty :q ; owl:hasValue :z ] .
    :a a :C ; owl:differentFrom :b . :b a :C .
    "# => inconsistent
}

case! {
    /// b03. HermiT: consistent, `D` satisfiable, `D ⊑ C`.
    a_chain_of_key_holders_leaves_a_class_satisfiable: BASE + r#"
    :C owl:hasKey ( :q ) .
    :C rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom :C ] ,
                       [ a owl:Restriction ; owl:onProperty :q ; owl:hasValue :z ] .
    :D a owl:Class ; rdfs:subClassOf :C , [ owl:complementOf :A ] .
    :a a :C , :A .
    "# => consistent
}

// ── 4. Classification through nominals ────────────────────────────────

/// n01. HermiT: consistent, `D` unsatisfiable: `a = b`, so `{a} ⊓ ¬{b}` is
/// empty.
#[test]
fn a_key_empties_a_class_through_nominals() {
    classes(
        &format!(
            "{BASE}{}",
            r#"
    :C owl:hasKey ( :p ) .
    :a a :C ; :p :z . :b a :C ; :p :z .
    :D a owl:Class ; owl:equivalentClass [ owl:intersectionOf ( [ owl:oneOf ( :a ) ] [ owl:complementOf [ owl:oneOf ( :b ) ] ] ) ] .
    "#
        ),
        &["D"],
    );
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

/// n02. HermiT: consistent, exactly `D ⊑ A`, `D ⊑ B`, `D ⊑ C`. `D` is
/// `{b}`, and `b = a`, so `D ⊑ A` needs the key.
#[test]
fn a_key_makes_a_subsumption_through_nominals() {
    let v = owl_dl(&format!(
        "{BASE}{}",
        r#"
    :C owl:hasKey ( :p ) .
    :a a :C , :A ; :p :z . :b a :C , :B ; :p :z .
    :D a owl:Class ; owl:equivalentClass [ owl:oneOf ( :b ) ] .
    "#
    ));
    complete(&v);
    assert_eq!(v["consistent"], true, "{v}");
    let expected: BTreeSet<(String, String)> =
        [("D", "A"), ("D", "B"), ("D", "C")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    assert_eq!(pairs(&v), expected, "{v}");
}

// ── 6. Edge cases the rule decides ────────────────────────────────────

case! {
    /// e02. HermiT: consistent. No pair is in the bottom property.
    a_key_on_the_bottom_property_never_fires: BASE + r#"
    :C owl:hasKey ( owl:bottomObjectProperty ) .
    :a a :C ; owl:differentFrom :b . :b a :C .
    "# => consistent
}

case! {
    /// e07. HermiT: inconsistent. `z p a` is `a p z` for a symmetric `p`.
    a_key_on_a_symmetric_property: BASE + r#"
    :p a owl:SymmetricProperty . :C owl:hasKey ( :p ) .
    :z :p :a , :b . :a a :C ; owl:differentFrom :b . :b a :C .
    "# => inconsistent
}

case! {
    /// e10. HermiT: consistent.
    a_key_on_owl_nothing_never_fires: BASE + r#"
    owl:Nothing owl:hasKey ( :p ) .
    :a :p :z ; owl:differentFrom :b . :b :p :z .
    "# => consistent
}

case! {
    /// e11. HermiT: consistent.
    a_key_on_the_bottom_data_property_never_fires: BASE + r#"
    :C owl:hasKey ( owl:bottomDataProperty ) .
    :a a :C ; owl:differentFrom :b . :b a :C .
    "# => consistent
}

// ── 7. Scale and the work bound ───────────────────────────────────────

/// `n` individuals in `C`, individual `i` with the value `value(i)` on the
/// key property, then `extra`.
fn many(n: usize, value: impl Fn(usize) -> String, extra: &str) -> String {
    let mut s = String::from(":p a owl:ObjectProperty . :C a owl:Class .\n:C owl:hasKey ( :p ) .\n");
    for i in 0..n {
        s.push_str(&format!(":i{i} a :C ; :p :{} .\n", value(i)));
    }
    s.push_str(extra);
    s
}

/// x01. HermiT: consistent. 2,000 distinct keys cost 2,000 tuples, not
/// two million pairs.
#[test]
fn two_thousand_distinct_keys() {
    classes(&many(2000, |i| format!("v{i}"), ""), &[]);
}

/// x02. HermiT: consistent, `i0 = i199` entailed (x03).
#[test]
fn two_hundred_share_one_value() {
    classes(&many(200, |_| "z".to_string(), ""), &[]);
}

/// x03. HermiT: inconsistent.
#[test]
fn two_hundred_share_one_value_and_two_differ() {
    inconsistent(&many(200, |_| "z".to_string(), ":i17 owl:differentFrom :i180 .\n"));
}

/// x04. HermiT: inconsistent.
#[test]
fn four_share_one_value_and_all_differ() {
    inconsistent(&many(4, |_| "z".to_string(), "[] a owl:AllDifferent ; owl:distinctMembers ( :i0 :i1 :i2 :i3 ) .\n"));
}

/// `owl_dl`, with the key rule bounded at `work` units per application.
fn owl_dl_with_key_work(body: &str, work: usize) -> serde_json::Value {
    let before = {
        let _guard: MutexGuard<'static, ()> = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let before = open_ontologies::runtime::tableaux_key_work();
        open_ontologies::runtime::set_tableaux_key_work(work);
        before
    };
    let v = owl_dl(body);
    let _guard: MutexGuard<'static, ()> = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    open_ontologies::runtime::set_tableaux_key_work(before.map_or(0, |n| n as usize));
    v
}

/// An application past its work bound stops its branch, as the depth cap
/// does, and the answer is withheld: on x02, which HermiT finds
/// consistent, and on x03, which it finds inconsistent.
#[test]
fn a_key_past_its_work_bound_withholds_the_answer() {
    for extra in ["", ":i17 owl:differentFrom :i180 .\n"] {
        let v = owl_dl_with_key_work(&many(200, |_| "z".to_string(), extra), 10);
        assert_eq!(v["search_finished"], false, "{v}");
        assert!(v["consistent"].is_null(), "{v}");
    }
}

// ── 5. A key on the complement of a named class ───────────────────────

case! {
    /// c05. HermiT: consistent. Both can be `A`s.
    a_complement_key_class_not_forced: BASE + r#"
    [ owl:complementOf :A ] owl:hasKey ( :p ) .
    :a :p :z ; owl:differentFrom :b . :b :p :z .
    "# => consistent
}

case! {
    /// c06. HermiT: inconsistent.
    a_complement_key_class_asserted: BASE + r#"
    [ owl:complementOf :A ] owl:hasKey ( :p ) .
    :a a [ owl:complementOf :A ] ; :p :z ; owl:differentFrom :b . :b a [ owl:complementOf :A ] ; :p :z .
    "# => inconsistent
}

case! {
    /// c07. HermiT: inconsistent. Both are `B`s, so neither is an `A`.
    a_complement_key_class_forced_by_disjointness: BASE + r#"
    [ owl:complementOf :A ] owl:hasKey ( :p ) . :A owl:disjointWith :B .
    :a a :B ; :p :z ; owl:differentFrom :b . :b a :B ; :p :z .
    "# => inconsistent
}

case! {
    /// c11. HermiT: consistent. `b` can be an `A`.
    a_complement_key_class_one_side_asserted: BASE + r#"
    [ owl:complementOf :A ] owl:hasKey ( :p ) .
    :a a [ owl:complementOf :A ] ; :p :z ; owl:differentFrom :b . :b :p :z .
    "# => consistent
}

case! {
    /// c12. HermiT: consistent, `a = b` entailed (c07 adds `a ≠ b`).
    a_complement_key_class_forced_merges: BASE + r#"
    [ owl:complementOf :A ] owl:hasKey ( :p ) . :A owl:disjointWith :B .
    :a a :B ; :p :z . :b a :B ; :p :z .
    "# => consistent
}

// ── 8. Data keys, through the datatype checker ────────────────────────
//
// Two data values are one when they are the same OWL 2 data value
// (identity, not equality): `"0.0"^^xsd:float` and `"-0.0"^^xsd:float` are
// equal and not one, and so are two dateTimes for one instant in two time
// zones.

case! {
    /// d01. HermiT: inconsistent.
    equal_literals_merge: DBASE + r#"
    :C owl:hasKey ( :d ) .
    :a a :C ; :d "1"^^xsd:integer ; owl:differentFrom :b . :b a :C ; :d "1"^^xsd:integer .
    "# => inconsistent
}

case! {
    /// d02. HermiT: inconsistent. `"01"` is the integer 1.
    integer_lexical_forms_are_one_value: DBASE + r#"
    :C owl:hasKey ( :d ) .
    :a a :C ; :d "1"^^xsd:integer ; owl:differentFrom :b . :b a :C ; :d "01"^^xsd:integer .
    "# => inconsistent
}

case! {
    /// d03. HermiT: consistent.
    an_integer_and_a_string_differ: DBASE + r#"
    :C owl:hasKey ( :d ) .
    :a a :C ; :d "1"^^xsd:integer ; owl:differentFrom :b . :b a :C ; :d "1"^^xsd:string .
    "# => consistent
}

case! {
    /// d04. HermiT: inconsistent.
    an_integer_and_a_decimal_are_one_value: DBASE + r#"
    :C owl:hasKey ( :d ) .
    :a a :C ; :d "1"^^xsd:integer ; owl:differentFrom :b . :b a :C ; :d "1.0"^^xsd:decimal .
    "# => inconsistent
}

case! {
    /// d05. HermiT: consistent. Float and double value spaces are disjoint.
    a_float_and_a_double_differ: DBASE + r#"
    :C owl:hasKey ( :d ) .
    :a a :C ; :d "1.0"^^xsd:float ; owl:differentFrom :b . :b a :C ; :d "1.0"^^xsd:double .
    "# => consistent
}

case! {
    /// d06. HermiT: inconsistent.
    a_plain_literal_and_a_string_are_one_value: DBASE + r#"
    :C owl:hasKey ( :d ) .
    :a a :C ; :d "abc" ; owl:differentFrom :b . :b a :C ; :d "abc"^^xsd:string .
    "# => inconsistent
}

case! {
    /// d07. HermiT: inconsistent. Language tags compare without case.
    language_tags_compare_without_case: DBASE + r#"
    :C owl:hasKey ( :d ) .
    :a a :C ; :d "abc"@en ; owl:differentFrom :b . :b a :C ; :d "abc"@EN .
    "# => inconsistent
}

case! {
    /// d08. HermiT: consistent.
    different_language_tags_differ: DBASE + r#"
    :C owl:hasKey ( :d ) .
    :a a :C ; :d "abc"@en ; owl:differentFrom :b . :b a :C ; :d "abc"@fr .
    "# => consistent
}

case! {
    /// d09. HermiT: consistent. Equal, not identical.
    float_zeros_of_two_signs_differ: DBASE + r#"
    :C owl:hasKey ( :d ) .
    :a a :C ; :d "0.0"^^xsd:float ; owl:differentFrom :b . :b a :C ; :d "-0.0"^^xsd:float .
    "# => consistent
}

case! {
    /// d10. HermiT: inconsistent.
    an_int_and_an_integer_are_one_value: DBASE + r#"
    :C owl:hasKey ( :d ) .
    :a a :C ; :d "7"^^xsd:int ; owl:differentFrom :b . :b a :C ; :d "7"^^xsd:integer .
    "# => inconsistent
}

case! {
    /// d11. HermiT: inconsistent.
    boolean_lexical_forms_are_one_value: DBASE + r#"
    :C owl:hasKey ( :d ) .
    :a a :C ; :d "true"^^xsd:boolean ; owl:differentFrom :b . :b a :C ; :d "1"^^xsd:boolean .
    "# => inconsistent
}

case! {
    /// d12. HermiT: consistent. One instant in two time zones: equal, not
    /// identical (Structural Specification, Section 4.7).
    one_instant_in_two_time_zones_differs: DBASE + r#"
    :C owl:hasKey ( :d ) .
    :a a :C ; :d "2026-12-25T10:00:00Z"^^xsd:dateTime ; owl:differentFrom :b .
    :b a :C ; :d "2026-12-25T11:00:00+01:00"^^xsd:dateTime .
    "# => consistent
}

case! {
    /// d13. HermiT: consistent.
    different_integers_differ: DBASE + r#"
    :C owl:hasKey ( :d ) .
    :a a :C ; :d "1"^^xsd:integer ; owl:differentFrom :b . :b a :C ; :d "2"^^xsd:integer .
    "# => consistent
}

case! {
    /// d20. HermiT: inconsistent. Three booleans cannot all differ.
    three_open_booleans_and_all_different: DBASE + r#"
    :C owl:hasKey ( :d ) .
    :a a :C , [ a owl:Restriction ; owl:onProperty :d ; owl:someValuesFrom xsd:boolean ] .
    :b a :C , [ a owl:Restriction ; owl:onProperty :d ; owl:someValuesFrom xsd:boolean ] .
    :c a :C , [ a owl:Restriction ; owl:onProperty :d ; owl:someValuesFrom xsd:boolean ] .
    [] a owl:AllDifferent ; owl:distinctMembers ( :a :b :c ) .
    "# => inconsistent
}

case! {
    /// d21. HermiT: consistent.
    two_open_booleans_can_differ: DBASE + r#"
    :C owl:hasKey ( :d ) .
    :a a :C , [ a owl:Restriction ; owl:onProperty :d ; owl:someValuesFrom xsd:boolean ] ; owl:differentFrom :b .
    :b a :C , [ a owl:Restriction ; owl:onProperty :d ; owl:someValuesFrom xsd:boolean ] .
    "# => consistent
}

case! {
    /// d22. HermiT: inconsistent. `[5, 5]` has one value.
    a_singleton_range_meets_a_literal: DBASE + r#"
    :C owl:hasKey ( :d ) .
    :a a :C , [ a owl:Restriction ; owl:onProperty :d ; owl:someValuesFrom
                [ a rdfs:Datatype ; owl:onDatatype xsd:integer ;
                  owl:withRestrictions ( [ xsd:minInclusive "5"^^xsd:integer ] [ xsd:maxInclusive "5"^^xsd:integer ] ) ] ] ;
         owl:differentFrom :b .
    :b a :C ; :d "5"^^xsd:integer .
    "# => inconsistent
}

case! {
    /// d23. HermiT: consistent.
    two_open_integers_can_differ: DBASE + r#"
    :C owl:hasKey ( :d ) .
    :a a :C , [ a owl:Restriction ; owl:onProperty :d ; owl:someValuesFrom xsd:integer ] ; owl:differentFrom :b .
    :b a :C , [ a owl:Restriction ; owl:onProperty :d ; owl:someValuesFrom xsd:integer ] .
    "# => consistent
}

case! {
    /// d24. HermiT: inconsistent.
    a_data_has_value_meets_an_assertion: DBASE + r#"
    :C owl:hasKey ( :d ) .
    :a a :C , [ a owl:Restriction ; owl:onProperty :d ; owl:hasValue "x" ] ; owl:differentFrom :b .
    :b a :C ; :d "x" .
    "# => inconsistent
}

case! {
    /// d25. HermiT: consistent. The element with the value is anonymous.
    an_anonymous_element_with_the_data_value: DBASE + r#"
    :C owl:hasKey ( :d ) .
    :r a owl:ObjectProperty .
    :b a :C , :B ; :d "x" .
    :a a [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom
           [ owl:intersectionOf ( :C [ owl:complementOf :B ] [ a owl:Restriction ; owl:onProperty :d ; owl:hasValue "x" ] ) ] ] .
    "# => consistent
}

case! {
    /// d26. HermiT: inconsistent.
    a_mixed_object_and_data_key: DBASE + r#"
    :C owl:hasKey ( :p :d ) .
    :a a :C ; :p :z ; :d "x" ; owl:differentFrom :b . :b a :C ; :p :z ; :d "x" .
    "# => inconsistent
}

case! {
    /// d27. HermiT: consistent.
    a_mixed_key_whose_data_part_differs: DBASE + r#"
    :C owl:hasKey ( :p :d ) .
    :a a :C ; :p :z ; :d "x" ; owl:differentFrom :b . :b a :C ; :p :z ; :d "y" .
    "# => consistent
}

case! {
    /// d28. HermiT: inconsistent. One value of several is enough.
    one_shared_value_among_several: DBASE + r#"
    :C owl:hasKey ( :d ) .
    :a a :C ; :d "x" , "y" ; owl:differentFrom :b . :b a :C ; :d "y" , "w" .
    "# => inconsistent
}

case! {
    /// d29. HermiT: inconsistent.
    two_data_properties_both_shared: DBASE + r#"
    :C owl:hasKey ( :d :e ) .
    :a a :C ; :d "x" ; :e "1"^^xsd:integer ; owl:differentFrom :b . :b a :C ; :d "x" ; :e "1"^^xsd:integer .
    "# => inconsistent
}

case! {
    /// d30. HermiT: consistent.
    two_data_properties_one_shared: DBASE + r#"
    :C owl:hasKey ( :d :e ) .
    :a a :C ; :d "x" ; :e "1"^^xsd:integer ; owl:differentFrom :b . :b a :C ; :d "x" ; :e "2"^^xsd:integer .
    "# => consistent
}

case! {
    /// d31. HermiT: inconsistent. The functional bound fixes `a`'s value.
    an_open_value_fixed_by_a_functional_bound: DBASE + r#"
    :C owl:hasKey ( :d ) .
    :d a owl:FunctionalProperty .
    :a a :C , [ a owl:Restriction ; owl:onProperty :d ; owl:someValuesFrom xsd:boolean ] ; :d "true"^^xsd:boolean ; owl:differentFrom :b .
    :b a :C ; :d "true"^^xsd:boolean .
    "# => inconsistent
}

case! {
    /// d32. HermiT: inconsistent. `a`'s boolean is one of `b`'s two.
    an_open_boolean_meets_both_booleans: DBASE + r#"
    :C owl:hasKey ( :d ) .
    :a a :C , [ a owl:Restriction ; owl:onProperty :d ; owl:someValuesFrom xsd:boolean ] ; owl:differentFrom :b .
    :b a :C ; :d "true"^^xsd:boolean , "false"^^xsd:boolean .
    "# => inconsistent
}

case! {
    /// d34. HermiT: consistent. Two of the three booleans are one value, so
    /// two of the individuals are one: the merge alternative is needed.
    three_open_booleans_merge_two: DBASE + r#"
    :C owl:hasKey ( :d ) .
    :a a :C , [ a owl:Restriction ; owl:onProperty :d ; owl:someValuesFrom xsd:boolean ] .
    :b a :C , [ a owl:Restriction ; owl:onProperty :d ; owl:someValuesFrom xsd:boolean ] .
    :c a :C , [ a owl:Restriction ; owl:onProperty :d ; owl:someValuesFrom xsd:boolean ] .
    "# => consistent
}

case! {
    /// d40. HermiT: consistent, and `c : B` entailed. `a` and `b` are in
    /// `¬B` and their booleans differ, so `c`'s boolean is one of theirs:
    /// only as a `B` does `c` escape the key, and the data branch has to
    /// offer that alternative.
    an_open_member_leaves_the_complement_key: DBASE + r#"
    [ owl:complementOf :B ] owl:hasKey ( :d ) .
    :a a [ owl:complementOf :B ] , [ a owl:Restriction ; owl:onProperty :d ; owl:someValuesFrom xsd:boolean ] .
    :b a [ owl:complementOf :B ] , [ a owl:Restriction ; owl:onProperty :d ; owl:someValuesFrom xsd:boolean ] .
    :c a [ a owl:Restriction ; owl:onProperty :d ; owl:someValuesFrom xsd:boolean ] .
    [] a owl:AllDifferent ; owl:distinctMembers ( :a :b :c ) .
    "# => consistent
}

case! {
    /// d41. HermiT: consistent. Under the first disjunct `b` shares `z` with
    /// `a` and `c`, and its boolean is one of theirs (d43). The data
    /// branch's failure has to depend on the choice that made the edge to
    /// `z`, or the search jumps past the second disjunct, where `b` shares
    /// nothing.
    a_shared_value_under_a_choice_is_undone_with_it: DBASE + r#"
    :w a owl:NamedIndividual .
    :C owl:hasKey ( :p :d ) .
    :d a owl:FunctionalProperty .
    :a a :C ; :p :z ; :d "true"^^xsd:boolean .
    :c a :C ; :p :z ; :d "false"^^xsd:boolean .
    :b a :C , [ a owl:Restriction ; owl:onProperty :d ; owl:someValuesFrom xsd:boolean ] ,
         [ owl:unionOf ( [ a owl:Restriction ; owl:onProperty :p ; owl:hasValue :z ]
                         [ a owl:Restriction ; owl:onProperty :p ; owl:hasValue :w ] ) ] ;
       owl:differentFrom :a , :c .
    "# => consistent
}

case! {
    /// d43. HermiT: inconsistent. d41 with the edge to `z` asserted.
    a_shared_value_left_no_way_out: DBASE + r#"
    :w a owl:NamedIndividual .
    :C owl:hasKey ( :p :d ) .
    :d a owl:FunctionalProperty .
    :a a :C ; :p :z ; :d "true"^^xsd:boolean .
    :c a :C ; :p :z ; :d "false"^^xsd:boolean .
    :b a :C , [ a owl:Restriction ; owl:onProperty :d ; owl:someValuesFrom xsd:boolean ] ;
       :p :z ; owl:differentFrom :a , :c .
    "# => inconsistent
}

case! {
    /// d42. HermiT: consistent. Only `a` and `b` share an object value, so
    /// only their booleans must differ; `c`, on `w`, is bound by nothing.
    open_values_without_a_shared_object_value: DBASE + r#"
    :w a owl:NamedIndividual .
    :C owl:hasKey ( :p :d ) .
    :a a :C , [ a owl:Restriction ; owl:onProperty :d ; owl:someValuesFrom xsd:boolean ] ; :p :z .
    :b a :C , [ a owl:Restriction ; owl:onProperty :d ; owl:someValuesFrom xsd:boolean ] ; :p :z .
    :c a :C , [ a owl:Restriction ; owl:onProperty :d ; owl:someValuesFrom xsd:boolean ] ; :p :w .
    [] a owl:AllDifferent ; owl:distinctMembers ( :a :b :c ) .
    "# => consistent
}

/// k02 with a nominal in the TBox, so every satisfiability test holds the
/// individuals. HermiT: inconsistent. The explanation of `C`, unsatisfiable
/// because the individuals are inconsistent, names the clash the key rule
/// found: two individuals that share a key and are different.
#[test]
fn the_explanation_names_the_key_clash() {
    let body = format!(
        "{BASE}:A owl:equivalentClass [ owl:oneOf ( :w ) ] .\n:C owl:hasKey ( :p ) .\n\
         :a a :C ; :p :z ; owl:differentFrom :b . :b a :C ; :p :z .\n"
    );
    let out = DlReasoner::explain_class(&store(&body), "<http://example.org/C>").unwrap();
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["satisfiable"], false, "{v}");
    let steps: Vec<&str> = v["explanation"].as_array().unwrap().iter().map(|s| s.as_str().unwrap()).collect();
    assert!(steps.iter().any(|s| s.contains("share a key and are different elements")), "{steps:?}");
}

// ── 11. Certificates ──────────────────────────────────────────────────

use open_ontologies::dl_refute::RefuteOutcome;
use open_ontologies::tableaux::ModelOutcome;

fn reasoner(body: &str) -> DlReasoner {
    DlReasoner::from_graph(&store(body)).unwrap()
}

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("oo-keys-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// k01. A model of the individuals would be checked without the key, so
/// none is written, and the reason says why.
#[test]
fn the_abox_model_certificate_is_refused_with_a_key() {
    let dir = scratch("abox");
    let r = reasoner(&format!("{BASE}:C owl:hasKey ( :p ) .\n:a a :C ; :p :z . :b a :C ; :p :z .\n"));
    match r.certify_abox_consistent(&dir).unwrap() {
        ModelOutcome::Refused(why) => assert!(why.contains("owl:hasKey"), "{why}"),
        other => panic!("expected a refusal, got {}", other.describe()),
    }
    assert!(!dir.join("model.tsv").exists());
}

/// k01. A model with no individual in it satisfies every key, so the TBox
/// certificate stands.
#[test]
fn the_tbox_model_certificate_stands_with_a_key() {
    let dir = scratch("tbox");
    let r = reasoner(&format!("{BASE}:C owl:hasKey ( :p ) .\n:a a :C ; :p :z . :b a :C ; :p :z .\n"));
    let out = r.certify_tbox_consistent(&dir).unwrap();
    assert!(out.is_certified(), "{}", out.describe());
}

/// k02. HermiT: inconsistent, through the key. The refutation calculus has
/// no key, so it finds nothing, and says which axioms it left out.
#[test]
fn a_refutation_that_needs_a_key_says_so() {
    let dir = scratch("refute");
    let r = reasoner(&format!(
        "{BASE}:C owl:hasKey ( :p ) .\n:a a :C ; :p :z ; owl:differentFrom :b . :b a :C ; :p :z .\n"
    ));
    match r.certify_abox_inconsistent(&dir).unwrap() {
        RefuteOutcome::NotFound(why) => assert!(why.contains("1 owl:hasKey axiom(s) were left out"), "{why}"),
        RefuteOutcome::Certified { .. } => panic!("a refutation without the key"),
        RefuteOutcome::Refused(why) => panic!("refused: {why}"),
    }
}
