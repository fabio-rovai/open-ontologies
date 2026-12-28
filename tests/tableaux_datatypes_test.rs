// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Data properties and the OWL 2 datatype map in the OWL 2 DL tableau.
//!
//! A data value is a leaf node under its subject. Its labels name data
//! ranges, and the datatype clash of Horrocks and Sattler (*Ontology
//! Reasoning in the SHOQ(D) Description Logic*, IJCAI 2001) asks, for each
//! group of abstract nodes, whether one value can be chosen for each data
//! node from the set its labels name, different wherever two must differ.
//! The checker is that of Motik and Horrocks (*OWL Datatypes: Design and
//! Implementation*, ISWC 2008), with the value spaces of Section 4 of the
//! OWL 2 Structural Specification.
//!
//! Every expected answer was produced by HermiT 1.4.3.456 (OWL API 4.5.29)
//! over the same Turtle through `benchmark/reasoner/JavaReasoner.java`.
//! Where this engine reads a construct approximately or not at all, the test
//! asserts that the run reports it and claims no answer HermiT contradicts.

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

/// The unsatisfiable classes by local name; none when the run lists none,
/// as an inconsistent run may not.
fn unsat(v: &serde_json::Value) -> BTreeSet<String> {
    v["unsatisfiable_classes"]
        .as_array()
        .into_iter()
        .flatten()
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

/// The `(class, superclass)` pairs of the classification, by local name,
/// leaving out `owl:Thing` and every other W3C name.
fn pairs(v: &serde_json::Value) -> BTreeSet<(String, String)> {
    let mut out = BTreeSet::new();
    for row in v["classification"].as_array().into_iter().flatten() {
        let class = row["class"].as_str().unwrap();
        for sup in row["superclasses"].as_array().into_iter().flatten() {
            let sup = sup.as_str().unwrap();
            if !class.contains("www.w3.org") && !sup.contains("www.w3.org") {
                out.insert((local(class), local(sup)));
            }
        }
    }
    out
}

/// Complete and consistent, with every pair of `yes` a subsumption and no
/// pair of `no` one.
fn subsumed(body: &str, yes: &[(&str, &str)], no: &[(&str, &str)]) {
    let v = owl_dl(body);
    complete(&v);
    assert_eq!(v["consistent"], true, "{v}");
    let got = pairs(&v);
    for (a, b) in yes {
        assert!(
            got.contains(&(a.to_string(), b.to_string())),
            "{a} ⊑ {b} is missing: {got:?}"
        );
    }
    for (a, b) in no {
        assert!(
            !got.contains(&(a.to_string(), b.to_string())),
            "{a} ⊑ {b} does not hold: {got:?}"
        );
    }
}

/// The inferred types of individual `name` in the run's ABox section.
fn inferred(v: &serde_json::Value, name: &str) -> BTreeSet<String> {
    v["abox"]["inferred"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| row["individual"].as_str().map(local).as_deref() == Some(name))
        .flat_map(|row| {
            row["inferred_types"]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| local(t.as_str().unwrap()))
        })
        .collect()
}

/// Complete and consistent, with each `(individual, class)` of `yes`
/// inferred and none of `no`.
fn typed(body: &str, yes: &[(&str, &str)], no: &[(&str, &str)]) {
    let v = owl_dl(body);
    complete(&v);
    assert_eq!(v["consistent"], true, "{v}");
    for (i, c) in yes {
        assert!(inferred(&v, i).contains(*c), "{i} is a {c}: {v}");
    }
    for (i, c) in no {
        assert!(!inferred(&v, i).contains(*c), "{i} is not a {c}: {v}");
    }
}

/// HermiT's answer on a case this engine reads approximately or not at all.
enum Hermit {
    /// Consistent, with these classes unsatisfiable.
    Consistent(&'static [&'static str]),
    Inconsistent,
    /// HermiT threw on the file, with this exception.
    Refused(&'static str),
}

/// A run that lists `construct`, does not call itself complete, never says
/// `consistent: true`, and where HermiT finds the ontology consistent never
/// says `false` and finds no class unsatisfiable that HermiT finds
/// satisfiable: the answer both readings support (design, "Outside the map,
/// and where HermiT reads differently").
fn flagged(body: &str, construct: &str, hermit: Hermit) -> serde_json::Value {
    let v = owl_dl(body);
    let said = match &hermit {
        Hermit::Consistent(u) => format!("consistent, {u:?} unsatisfiable"),
        Hermit::Inconsistent => "inconsistent".to_string(),
        Hermit::Refused(why) => format!("refused the file: {why}"),
    };
    let listed: Vec<&str> = v["constructs_not_modelled"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| c["construct"].as_str())
        .collect();
    assert!(
        listed.contains(&construct),
        "{construct} is not listed (HermiT: {said}): {listed:?}"
    );
    assert_eq!(v["complete"], false, "HermiT: {said}; {v}");
    assert_ne!(v["consistent"], true, "HermiT: {said}; {v}");
    if let Hermit::Consistent(expected) = hermit {
        assert_ne!(v["consistent"], false, "HermiT: {said}; {v}");
        assert!(unsat(&v).is_subset(&set(expected)), "HermiT: {said}; {v}");
    }
    v
}

// ── 1. Numbers on the owl:real line ──────────────────────────────────────

/// HermiT: `A` unsatisfiable. No value is both an `xsd:integer` and an
/// `xsd:string`.
#[test]
fn an_integer_is_not_a_string() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:integer ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom xsd:string ] .
        "#,
        &["A"],
    );
}

/// HermiT: consistent, `A` satisfiable. `1` and `2` are the integers in
/// `(0, 3)`.
#[test]
fn two_integers_fit_strictly_between_zero_and_three() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minExclusive 0 ] [ xsd:maxExclusive 3 ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable. Only `1` and `2` are left for three distinct
/// values.
#[test]
fn three_integers_do_not_fit_strictly_between_zero_and_three() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "3"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minExclusive 0 ] [ xsd:maxExclusive 3 ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: consistent, `A` satisfiable. `(0, 1)` over `owl:real` is infinite.
#[test]
fn three_reals_fit_strictly_between_zero_and_one() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "3"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:onDatatype owl:real ; owl:withRestrictions ( [ xsd:minExclusive 0 ] [ xsd:maxExclusive 1 ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable. `[1.5, 2.5]` holds one integer, `2`.
#[test]
fn a_decimal_bound_narrows_the_integers() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 1.5 ] [ xsd:maxInclusive 2.5 ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. `(1/3, 1/2)` holds decimals but no integer.
#[test]
fn no_integer_lies_between_a_third_and_a_half() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:intersectionOf ( xsd:integer [ a rdfs:Datatype ; owl:onDatatype owl:real ; owl:withRestrictions ( [ xsd:minExclusive "1/3"^^owl:rational ] [ xsd:maxExclusive "1/2"^^owl:rational ] ) ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: consistent, `A` satisfiable. `0.4` is a decimal in `(1/3, 1/2)`.
#[test]
fn a_decimal_lies_between_a_third_and_a_half() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:intersectionOf ( xsd:decimal [ a rdfs:Datatype ; owl:onDatatype owl:real ; owl:withRestrictions ( [ xsd:minExclusive "1/3"^^owl:rational ] [ xsd:maxExclusive "1/2"^^owl:rational ] ) ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: consistent, `A` satisfiable. `1/3` is rational and not decimal.
#[test]
fn some_rationals_are_not_decimals() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:intersectionOf ( owl:rational [ a rdfs:Datatype ; owl:datatypeComplementOf xsd:decimal ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: consistent, `A` satisfiable. `owl:real` has irrational values.
#[test]
fn some_reals_are_not_rationals() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:intersectionOf ( owl:real [ a rdfs:Datatype ; owl:datatypeComplementOf owl:rational ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable. The only real in `[0, 0]` is `0`, which is
/// rational.
#[test]
fn a_point_holds_no_irrational() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:intersectionOf ( owl:real [ a rdfs:Datatype ; owl:datatypeComplementOf owl:rational ] [ a rdfs:Datatype ; owl:onDatatype owl:real ; owl:withRestrictions ( [ xsd:minInclusive 0 ] [ xsd:maxInclusive 0 ] ) ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. The three types share one value, `0`.
#[test]
fn byte_and_unsigned_byte_and_non_positive_meet_in_zero() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:intersectionOf ( xsd:byte xsd:unsignedByte xsd:nonPositiveInteger ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. Removing the positive, the negative and `0`
/// leaves no integer.
#[test]
fn the_integers_are_positive_negative_or_zero() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:intersectionOf ( xsd:integer [ a rdfs:Datatype ; owl:datatypeComplementOf xsd:positiveInteger ] [ a rdfs:Datatype ; owl:datatypeComplementOf xsd:negativeInteger ] [ a rdfs:Datatype ; owl:datatypeComplementOf [ a rdfs:Datatype ; owl:oneOf ( 0 ) ] ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: consistent, `A` satisfiable. `18446744073709551615` is the one
/// value left.
#[test]
fn one_unsigned_long_lies_above_its_maximum_less_one() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:intersectionOf ( xsd:unsignedLong [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minExclusive "18446744073709551614"^^xsd:integer ] ) ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable. There is one value, not two.
#[test]
fn two_unsigned_longs_do_not_lie_above_its_maximum_less_one() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:intersectionOf ( xsd:unsignedLong [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minExclusive "18446744073709551614"^^xsd:integer ] ) ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. `xsd:int` ends at `2147483647`.
#[test]
fn no_int_lies_above_its_maximum() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:intersectionOf ( xsd:int [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minExclusive 2147483647 ] ) ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. `254` and `255` are the two values left.
#[test]
fn three_unsigned_bytes_do_not_lie_from_254() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "3"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:intersectionOf ( xsd:unsignedByte [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 254 ] ) ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. A datatype definition names `[0, 9]`, which has
/// ten values.
#[test]
fn eleven_digits_do_not_fit_in_ten_values() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :digit a rdfs:Datatype ;
            owl:equivalentClass [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 0 ] [ xsd:maxInclusive 9 ] ) ] .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "11"^^xsd:nonNegativeInteger ; owl:onDataRange :digit ] .
        "#,
        &["A"],
    );
}

/// HermiT: consistent, `A` satisfiable. Ten distinct values for ten
/// successors.
#[test]
fn ten_digits_fit_in_ten_values() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :digit a rdfs:Datatype ;
            owl:equivalentClass [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 0 ] [ xsd:maxInclusive 9 ] ) ] .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "10"^^xsd:nonNegativeInteger ; owl:onDataRange :digit ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable. `{1, 01}` has one value, so two distinct
/// successors do not fit.
#[test]
fn two_lexical_forms_in_a_one_of_are_one_value() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:oneOf ( 1 "01"^^xsd:integer ) ] ] .
        "#,
        &["A"],
    );
}

// ── 2. Floating point ────────────────────────────────────────────────────

/// HermiT: consistent, `A` satisfiable. `1.0` and the next float, `1.0000001`.
#[test]
fn two_floats_lie_between_one_and_its_successor() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:onDatatype xsd:float ; owl:withRestrictions ( [ xsd:minInclusive "1.0"^^xsd:float ] [ xsd:maxInclusive "1.0000001"^^xsd:float ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable. There are two floats in the interval.
#[test]
fn three_floats_do_not_lie_between_one_and_its_successor() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "3"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:onDatatype xsd:float ; owl:withRestrictions ( [ xsd:minInclusive "1.0"^^xsd:float ] [ xsd:maxInclusive "1.0000001"^^xsd:float ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: consistent, `A` satisfiable. `+0` and `-0` are equal, so both
/// satisfy `[0, 0]`, and they are two values.
#[test]
fn the_zero_interval_holds_both_zeros() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:onDatatype xsd:float ; owl:withRestrictions ( [ xsd:minInclusive "0.0"^^xsd:float ] [ xsd:maxInclusive "0.0"^^xsd:float ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable. Only the two zeros.
#[test]
fn the_zero_interval_holds_no_third_value() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "3"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:onDatatype xsd:float ; owl:withRestrictions ( [ xsd:minInclusive "0.0"^^xsd:float ] [ xsd:maxInclusive "0.0"^^xsd:float ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. `-0` equals `0`, so it is not greater.
#[test]
fn minus_zero_is_not_above_zero() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "-0.0"^^xsd:double ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:double ; owl:withRestrictions ( [ xsd:minExclusive "0.0"^^xsd:double ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: consistent, `A` satisfiable. `-0` equals `0`.
#[test]
fn minus_zero_is_at_least_zero() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "-0.0"^^xsd:double ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:double ; owl:withRestrictions ( [ xsd:minInclusive "0.0"^^xsd:double ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: consistent, `A` satisfiable.
#[test]
fn plus_and_minus_zero_in_a_one_of_are_two_values() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:oneOf ( "0.0"^^xsd:float "-0.0"^^xsd:float ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: consistent, `A` satisfiable. `NaN` is in the value space.
#[test]
fn not_a_number_is_a_double() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "NaN"^^xsd:double ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom xsd:double ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable. `NaN` is not `>= -INF`.
#[test]
fn not_a_number_is_outside_every_bounded_range() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "NaN"^^xsd:double ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:double ; owl:withRestrictions ( [ xsd:minInclusive "-INF"^^xsd:double ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. `+INF` is the one value left.
#[test]
fn only_infinity_lies_above_the_largest_double() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:onDatatype xsd:double ; owl:withRestrictions ( [ xsd:minExclusive "1.7976931348623157E308"^^xsd:double ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: consistent, `A` satisfiable. `4.9E-324`, `1.0E-323` and `1.5E-323`.
#[test]
fn three_doubles_are_the_first_three_subnormals() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "3"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:onDatatype xsd:double ; owl:withRestrictions ( [ xsd:minExclusive "0.0"^^xsd:double ] [ xsd:maxInclusive "1.5E-323"^^xsd:double ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable. Three values, not four.
#[test]
fn four_doubles_are_not_the_first_three_subnormals() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "4"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:onDatatype xsd:double ; owl:withRestrictions ( [ xsd:minExclusive "0.0"^^xsd:double ] [ xsd:maxInclusive "1.5E-323"^^xsd:double ] ) ] ] .
        "#,
        &["A"],
    );
}

// ── 3. Strings and plain literals ────────────────────────────────────────

/// HermiT: `A` unsatisfiable. The empty string, once.
#[test]
fn one_string_has_length_zero() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:length 0 ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: consistent, `A` satisfiable. The empty string with any language
/// tag.
#[test]
fn many_plain_literals_have_length_zero() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ xsd:length 0 ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn the_empty_string_removed_leaves_no_string_of_length_zero() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:intersectionOf ( [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:length 0 ] ) ] [ a rdfs:Datatype ; owl:datatypeComplementOf [ a rdfs:Datatype ; owl:oneOf ( "" ) ] ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: consistent, `A` satisfiable. `""@en` is a plain literal outside
/// `xsd:string`.
#[test]
fn a_tagged_empty_string_is_not_a_string() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:intersectionOf ( [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ xsd:length 0 ] ) ] [ a rdfs:Datatype ; owl:datatypeComplementOf xsd:string ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: consistent, `A` satisfiable. `"x"@en` has length one.
#[test]
fn length_counts_the_string_of_a_tagged_literal() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "x"@en ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ xsd:length 1 ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn a_minimum_length_above_the_maximum_is_empty() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:minLength 3 ] [ xsd:maxLength 2 ] ) ] ] .
        "#,
        &["A"],
    );
}

// ── 4. Booleans, binary data and URIs ────────────────────────────────────

/// HermiT: `A` unsatisfiable. `xsd:boolean` has two values.
#[test]
fn three_booleans_do_not_fit() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "3"^^xsd:nonNegativeInteger ; owl:onDataRange xsd:boolean ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn one_octet_string_has_length_zero() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:onDatatype xsd:hexBinary ; owl:withRestrictions ( [ xsd:length 0 ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: consistent, `A` satisfiable. 256 of them.
#[test]
fn two_octet_strings_have_length_one() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:onDatatype xsd:hexBinary ; owl:withRestrictions ( [ xsd:length 1 ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn hex_and_base64_have_no_common_value() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:hexBinary ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom xsd:base64Binary ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn a_uri_is_longer_than_its_maximum_length() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "ab"^^xsd:anyURI ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:anyURI ; owl:withRestrictions ( [ xsd:maxLength 1 ] ) ] ] .
        "#,
        &["A"],
    );
}

// ── 5. Date and time ─────────────────────────────────────────────────────

/// HermiT: consistent, `A` satisfiable. `10:00Z` is `05:00-05:00`, after
/// `04:00-05:00`.
#[test]
fn an_instant_compares_across_offsets() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "1956-01-01T10:00:00Z"^^xsd:dateTime ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:dateTime ; owl:withRestrictions ( [ xsd:minInclusive "1956-01-01T04:00:00-05:00"^^xsd:dateTime ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable. Without a time zone, `12:00` may be before or
/// after `12:00Z`.
#[test]
fn a_local_time_within_fourteen_hours_is_not_comparable() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "2000-01-01T12:00:00"^^xsd:dateTime ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:dateTime ; owl:withRestrictions ( [ xsd:maxInclusive "2000-01-01T12:00:00Z"^^xsd:dateTime ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. `2000-01-02T02:00` local is at the earliest
/// `12:00Z` on the 1st, equal and so not determinately above.
#[test]
fn a_local_time_fourteen_hours_on_is_still_not_above() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "2000-01-02T02:00:00"^^xsd:dateTime ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:dateTime ; owl:withRestrictions ( [ xsd:minExclusive "2000-01-01T12:00:00Z"^^xsd:dateTime ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: consistent, `A` satisfiable. One second more and every time zone
/// puts it after.
#[test]
fn a_local_time_past_fourteen_hours_is_above() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "2000-01-02T02:00:01"^^xsd:dateTime ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:dateTime ; owl:withRestrictions ( [ xsd:minExclusive "2000-01-01T12:00:00Z"^^xsd:dateTime ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: consistent, `A` satisfiable.
#[test]
fn two_local_times_compare() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "2000-01-01T12:00:00"^^xsd:dateTime ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:dateTime ; owl:withRestrictions ( [ xsd:maxInclusive "2000-01-01T12:00:00"^^xsd:dateTime ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable. `xsd:dateTimeStamp` is `xsd:dateTime` with a
/// required time zone.
#[test]
fn a_time_stamp_needs_a_time_zone() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "2020-01-01T00:00:00"^^xsd:dateTime ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom xsd:dateTimeStamp ] .
        "#,
        &["A"],
    );
}

/// HermiT: consistent, `A` satisfiable. One instant in each of 1,681 offsets.
#[test]
fn one_instant_holds_many_values() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:onDatatype xsd:dateTime ; owl:withRestrictions ( [ xsd:minInclusive "2000-01-01T12:00:00Z"^^xsd:dateTime ] [ xsd:maxInclusive "2000-01-01T12:00:00Z"^^xsd:dateTime ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable. Local bounds admit only the local value itself.
#[test]
fn one_local_time_is_one_value() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:onDatatype xsd:dateTime ; owl:withRestrictions ( [ xsd:minInclusive "2000-01-01T12:00:00"^^xsd:dateTime ] [ xsd:maxInclusive "2000-01-01T12:00:00"^^xsd:dateTime ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: consistent, `A` satisfiable. Seconds have fractions.
#[test]
fn a_second_holds_many_instants() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "3"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:onDatatype xsd:dateTime ; owl:withRestrictions ( [ xsd:minExclusive "2000-01-01T00:00:00Z"^^xsd:dateTime ] [ xsd:maxExclusive "2000-01-01T00:00:01Z"^^xsd:dateTime ] ) ] ] .
        "#,
        &[],
    );
}

// ── 6. Data ranges and cardinality ───────────────────────────────────────

/// HermiT: `A` unsatisfiable. `"01"` and `1` are one value, and a class reads
/// it so.
#[test]
fn a_negated_constant_meets_another_spelling() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "01"^^xsd:integer ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:datatypeComplementOf [ a rdfs:Datatype ; owl:oneOf ( 1 ) ] ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn nothing_is_outside_rdfs_literal() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:datatypeComplementOf rdfs:Literal ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: consistent, `A` satisfiable. `rdfs:Literal` may hold more than the
/// union of the value spaces.
#[test]
fn some_values_lie_outside_every_datatype_of_the_map() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:datatypeComplementOf [ a rdfs:Datatype ; owl:unionOf ( owl:real xsd:double xsd:float rdf:PlainLiteral xsd:boolean xsd:hexBinary xsd:base64Binary xsd:anyURI xsd:dateTime rdf:XMLLiteral ) ] ] ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn three_values_do_not_fit_in_a_union_of_two() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "3"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:unionOf ( [ a rdfs:Datatype ; owl:oneOf ( 1 ) ] [ a rdfs:Datatype ; owl:oneOf ( 2 ) ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: consistent, `A` satisfiable.
#[test]
fn two_values_fit_in_a_union_of_two() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:unionOf ( [ a rdfs:Datatype ; owl:oneOf ( 1 ) ] [ a rdfs:Datatype ; owl:oneOf ( 2 ) ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable. `=2 p.[0, 1]` needs `0`, which `∀p.[1, ∞)`
/// forbids.
#[test]
fn an_exact_two_of_zero_or_one_meets_at_least_one() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:qualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 0 ] [ xsd:maxInclusive 1 ] ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 1 ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn at_most_one_integer_is_not_two() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:maxQualifiedCardinality "1"^^xsd:nonNegativeInteger ; owl:onDataRange xsd:integer ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( 1 ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( 2 ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: consistent, `A` satisfiable.
#[test]
fn at_most_one_integer_leaves_room_for_a_string() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:maxQualifiedCardinality "1"^^xsd:nonNegativeInteger ; owl:onDataRange xsd:integer ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( 1 ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "a" ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: consistent, `A` satisfiable.
#[test]
fn at_most_one_integer_merges_two_forms_of_one() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:maxQualifiedCardinality "1"^^xsd:nonNegativeInteger ; owl:onDataRange xsd:integer ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( 1 ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "01"^^xsd:integer ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable. `∃p.{5}` against `∀p.[10, ∞)`.
#[test]
fn a_data_has_value_meets_a_range() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:hasValue 5 ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 10 ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. `≥ 5` and `≤ 3` cannot be one value.
#[test]
fn a_functional_data_property_has_one_value() {
    classes(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 5 ] ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:maxInclusive 3 ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. Unqualified `≤1 p` over two integers.
#[test]
fn at_most_one_value_on_a_data_property_is_not_two() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:maxCardinality "1"^^xsd:nonNegativeInteger ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( 1 ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( 2 ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. `owl:bottomDataProperty` relates nothing.
#[test]
fn the_empty_data_property_has_no_value() {
    classes(
        r#"
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty owl:bottomDataProperty ; owl:someValuesFrom rdfs:Literal ] .
        "#,
        &["A"],
    );
}

// ── 8. Data nodes in the tableau ─────────────────────────────────────────

/// HermiT: `A` unsatisfiable.
#[test]
fn a_universal_reaches_data_on_a_successor() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :r a owl:ObjectProperty .
        :B a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:hasValue 5 ] .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom :B ] ,
                [ a owl:Restriction ; owl:onProperty :r ; owl:allValuesFrom [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 10 ] ) ] ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: consistent, `A` satisfiable. The search ends: data nodes are never
/// blocked and never block.
#[test]
fn a_cycle_with_data_is_blocked() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :r a owl:ObjectProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom :A ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 0 ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn a_cycle_with_data_meets_a_universal_one_step_on() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :r a owl:ObjectProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom :A ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( 1 ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :r ; owl:allValuesFrom [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:oneOf ( 2 ) ] ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. Two `r`-successors under a functional `r` are
/// one, with both data constraints.
#[test]
fn merged_neighbours_keep_their_data_values() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :r a owl:ObjectProperty , owl:FunctionalProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( 1 ) ] ] ] ,
                [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 2 ] ) ] ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn a_sub_property_value_meets_a_super_property_universal() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :q a owl:DatatypeProperty ; rdfs:subPropertyOf :p .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :q ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( 1 ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 2 ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn two_sub_properties_of_a_functional_data_property_share_one_value() {
    classes(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :q1 a owl:DatatypeProperty ; rdfs:subPropertyOf :p .
        :q2 a owl:DatatypeProperty ; rdfs:subPropertyOf :p .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :q1 ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( 1 ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :q2 ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( 2 ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. `∃p.[10, ∞) ⊑ B` with `A ⊑ ∃p.{12} ⊓ ¬B`.
#[test]
fn a_data_restriction_on_the_left_is_absorbed_into_a_domain() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :B a owl:Class .
        [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 10 ] ) ] ] rdfs:subClassOf :B .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( 12 ) ] ] ,
                [ owl:complementOf :B ] .
        "#,
        &["A"],
    );
}

// ── 1. Numbers on the owl:real line, with asserted values ────────────────

/// HermiT: inconsistent. Integers are exact, however long.
#[test]
fn two_long_integers_one_apart_are_two_values() {
    inconsistent(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p "123456789012345678901234567890"^^xsd:integer ; :p "123456789012345678901234567891"^^xsd:integer .
        "#,
    );
}

/// HermiT: inconsistent. Decimals are exact, however long.
#[test]
fn two_decimals_apart_in_the_twenty_third_place_are_two_values() {
    inconsistent(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p "0.10000000000000000000001"^^xsd:decimal ; :p "0.1"^^xsd:decimal .
        "#,
    );
}

/// HermiT: consistent. `"1"` and `"01"` are two lexical forms of one value.
/// Pinned before as "identity of literals with different lexical forms".
#[test]
fn one_and_zero_one_are_one_integer() {
    classes(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p 1 ; :p "01"^^xsd:integer .
        "#,
        &[],
    );
}

/// HermiT: consistent. `1` and `1.0` are one value of `owl:real`.
#[test]
fn an_integer_and_a_decimal_can_be_one_value() {
    classes(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p 1 ; :p 1.0 .
        "#,
        &[],
    );
}

/// HermiT: consistent. `2/4` is `0.5`.
#[test]
fn a_rational_and_a_decimal_can_be_one_value() {
    classes(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p "2/4"^^owl:rational ; :p 0.5 .
        "#,
        &[],
    );
}

/// HermiT: consistent. `+1.50` is `1.5`.
#[test]
fn two_lexical_forms_of_a_decimal_are_one_value() {
    classes(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p "+1.50"^^xsd:decimal ; :p 1.5 .
        "#,
        &[],
    );
}

/// HermiT: inconsistent. `owl:real` and `xsd:double` are disjoint.
#[test]
fn an_integer_and_a_double_are_two_values() {
    inconsistent(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p 1 ; :p "1"^^xsd:double .
        "#,
    );
}

// ── 2. Floating point, with asserted values ──────────────────────────────

/// HermiT: inconsistent. Equal, but not identical (the W3C test "Plus and
/// Minus Zero are Distinct"). Pinned before as "identity of literals with
/// different lexical forms".
#[test]
fn plus_and_minus_zero_are_two_values() {
    inconsistent(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p "-0.0"^^xsd:float ; :p "0.0"^^xsd:float .
        "#,
    );
}

/// HermiT: consistent. Two `NaN` literals of one type are one value.
#[test]
fn not_a_number_is_one_value() {
    classes(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p "NaN"^^xsd:double ; :p "NaN"^^xsd:double .
        "#,
        &[],
    );
}

/// HermiT: inconsistent. `xsd:double` and `xsd:float` are disjoint.
#[test]
fn not_a_number_in_double_and_in_float_are_two_values() {
    inconsistent(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p "NaN"^^xsd:double ; :p "NaN"^^xsd:float .
        "#,
    );
}

/// HermiT: inconsistent. `1.5` in each type, disjoint value spaces.
#[test]
fn a_float_and_a_double_are_two_values() {
    inconsistent(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p "1.5"^^xsd:float ; :p "1.5"^^xsd:double .
        "#,
    );
}

/// HermiT: consistent. `0.1` and `0.100000001` round to the same float.
#[test]
fn two_decimals_that_round_to_one_float_are_one_value() {
    classes(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p "0.1"^^xsd:float ; :p "0.100000001"^^xsd:float .
        "#,
        &[],
    );
}

/// HermiT: consistent. `1e0` is `1`.
#[test]
fn two_lexical_forms_of_one_double_are_one_value() {
    classes(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p "1e0"^^xsd:double ; :p "1"^^xsd:double .
        "#,
        &[],
    );
}

// ── 3. Strings and plain literals, with asserted values ──────────────────

/// HermiT: consistent. `"x"@en` and `"x"@EN` are one value.
#[test]
fn language_tags_compare_without_case() {
    classes(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p "x"@en ; :p "x"@EN .
        "#,
        &[],
    );
}

/// HermiT: consistent. `"x"` and `"x"^^xsd:string` are one value.
#[test]
fn a_plain_string_is_an_xsd_string() {
    classes(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p "x" ; :p "x"^^xsd:string .
        "#,
        &[],
    );
}

/// HermiT: consistent. `"x@en"^^rdf:PlainLiteral` is `"x"@en`.
#[test]
fn a_plain_literal_in_its_own_lexical_form_is_the_tagged_literal() {
    classes(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p "x@en"^^rdf:PlainLiteral ; :p "x"@en .
        "#,
        &[],
    );
}

/// HermiT: inconsistent. `1` and `"1"`.
#[test]
fn an_integer_and_a_string_are_two_values() {
    inconsistent(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p 1 ; :p "1" .
        "#,
    );
}

/// HermiT: inconsistent. `"x"@en` is not an `xsd:string`.
#[test]
fn a_tagged_literal_is_outside_a_string_range() {
    inconsistent(
        r#"
        :p a owl:DatatypeProperty ; rdfs:range xsd:string .
        :a a owl:NamedIndividual ; :p "x"@en .
        "#,
    );
}

// ── 4. Booleans, binary data and URIs, with asserted values ──────────────

/// HermiT: consistent.
#[test]
fn one_and_true_are_one_boolean() {
    classes(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p "1"^^xsd:boolean ; :p true .
        "#,
        &[],
    );
}

/// HermiT: consistent.
#[test]
fn hex_digits_compare_without_case() {
    classes(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p "0a0B"^^xsd:hexBinary ; :p "0A0b"^^xsd:hexBinary .
        "#,
        &[],
    );
}

/// HermiT: inconsistent. The two value spaces are disjoint (the example of the
/// OWL 2 Structural Specification, Section 4.5).
#[test]
fn a_hex_value_is_outside_a_base64_range() {
    inconsistent(
        r#"
        :p a owl:DatatypeProperty ; rdfs:range xsd:base64Binary .
        :a a owl:NamedIndividual ; :p "0203"^^xsd:hexBinary .
        "#,
    );
}

/// HermiT: inconsistent. `xsd:anyURI` and `xsd:string` are disjoint.
#[test]
fn a_uri_and_a_string_are_two_values() {
    inconsistent(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p "http://x"^^xsd:anyURI ; :p "http://x" .
        "#,
    );
}

// ── 5. Date and time, with asserted values ───────────────────────────────

/// HermiT: inconsistent. Equal, but not identical: the time zone is part of
/// the value.
#[test]
fn one_instant_in_two_offsets_is_two_values() {
    inconsistent(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p "2000-01-01T12:00:00Z"^^xsd:dateTime ; :p "2000-01-01T13:00:00+01:00"^^xsd:dateTime .
        "#,
    );
}

/// HermiT: consistent.
#[test]
fn z_and_plus_zero_are_one_value() {
    classes(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p "2000-01-01T12:00:00Z"^^xsd:dateTime ; :p "2000-01-01T12:00:00+00:00"^^xsd:dateTime .
        "#,
        &[],
    );
}

/// HermiT: consistent.
#[test]
fn trailing_zeros_in_seconds_are_one_value() {
    classes(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p "2000-01-01T12:00:00.50Z"^^xsd:dateTime ; :p "2000-01-01T12:00:00.5Z"^^xsd:dateTime .
        "#,
        &[],
    );
}

/// HermiT: consistent.
#[test]
fn a_time_stamp_is_a_date_time() {
    classes(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p "2020-01-01T00:00:00Z"^^xsd:dateTimeStamp ; :p "2020-01-01T00:00:00Z"^^xsd:dateTime .
        "#,
        &[],
    );
}

// ── 7. Data properties in the ABox ───────────────────────────────────────

/// HermiT: inconsistent.
#[test]
fn two_values_of_a_functional_data_property_clash() {
    inconsistent(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p 1 ; :p 2 .
        "#,
    );
}

/// HermiT: inconsistent. Pinned before as "identity of literals with different
/// lexical forms".
#[test]
fn two_values_brought_together_by_same_as_clash() {
    inconsistent(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p 1 .
        :b a owl:NamedIndividual ; :p 2 .
        :a owl:sameAs :b .
        "#,
    );
}

/// HermiT: inconsistent.
#[test]
fn values_on_sub_properties_of_a_functional_data_property_clash() {
    inconsistent(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :q a owl:DatatypeProperty ; rdfs:subPropertyOf :p .
        :a a owl:NamedIndividual ; :p 1 ; :q 2 .
        "#,
    );
}

/// HermiT: inconsistent.
#[test]
fn a_data_domain_types_the_subject() {
    inconsistent(
        r#"
        :B a owl:Class .
        :p a owl:DatatypeProperty ; rdfs:domain :B .
        :a a owl:NamedIndividual , [ owl:complementOf :B ] ; :p 1 .
        "#,
    );
}

/// HermiT: inconsistent.
#[test]
fn a_data_range_types_the_value() {
    inconsistent(
        r#"
        :p a owl:DatatypeProperty ; rdfs:range xsd:integer .
        :a a owl:NamedIndividual ; :p "x" .
        "#,
    );
}

/// HermiT: inconsistent.
#[test]
fn a_data_range_types_the_value_of_a_sub_property() {
    inconsistent(
        r#"
        :p a owl:DatatypeProperty ; rdfs:range xsd:integer .
        :q a owl:DatatypeProperty ; rdfs:subPropertyOf :p .
        :a a owl:NamedIndividual ; :q "x" .
        "#,
    );
}

/// HermiT: consistent.
#[test]
fn a_value_of_the_range_datatype_is_consistent() {
    classes(
        r#"
        :p a owl:DatatypeProperty ; rdfs:range xsd:integer .
        :a a owl:NamedIndividual ; :p 1 .
        "#,
        &[],
    );
}

/// HermiT: inconsistent.
#[test]
fn a_negative_data_assertion_meets_its_value() {
    inconsistent(
        r#"
        :p a owl:DatatypeProperty .
        :a a owl:NamedIndividual ; :p 1 .
        [] a owl:NegativePropertyAssertion ; owl:sourceIndividual :a ; owl:assertionProperty :p ; owl:targetValue 1 .
        "#,
    );
}

/// HermiT: inconsistent.
#[test]
fn a_negative_data_assertion_meets_a_value_of_a_sub_property() {
    inconsistent(
        r#"
        :p a owl:DatatypeProperty .
        :q a owl:DatatypeProperty ; rdfs:subPropertyOf :p .
        :a a owl:NamedIndividual ; :q 1 .
        [] a owl:NegativePropertyAssertion ; owl:sourceIndividual :a ; owl:assertionProperty :p ; owl:targetValue 1 .
        "#,
    );
}

/// HermiT: inconsistent. `a` has a value in `[1, 1]`, which is `1`.
#[test]
fn a_negative_data_assertion_meets_a_value_from_a_range() {
    inconsistent(
        r#"
        :p a owl:DatatypeProperty .
        :a a owl:NamedIndividual , [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 1 ] [ xsd:maxInclusive 1 ] ) ] ] .
        [] a owl:NegativePropertyAssertion ; owl:sourceIndividual :a ; owl:assertionProperty :p ; owl:targetValue 1 .
        "#,
    );
}

/// HermiT: consistent. `¬p(a, 1)` with `p(a, "1")`: an integer and a string.
#[test]
fn a_negative_data_assertion_leaves_other_values() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :a a owl:NamedIndividual ; :p "1" .
        [] a owl:NegativePropertyAssertion ; owl:sourceIndividual :a ; owl:assertionProperty :p ; owl:targetValue 1 .
        "#,
        &[],
    );
}

/// HermiT: inconsistent. `1` and `1.0` are one value.
#[test]
fn disjoint_data_properties_share_no_value() {
    inconsistent(
        r#"
        :p a owl:DatatypeProperty .
        :q a owl:DatatypeProperty .
        :p owl:propertyDisjointWith :q .
        :a a owl:NamedIndividual ; :p 1 ; :q 1.0 .
        "#,
    );
}

/// HermiT: consistent. `1` and `1.0e0` are an integer and a double.
#[test]
fn disjoint_data_properties_allow_different_values() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :q a owl:DatatypeProperty .
        :p owl:propertyDisjointWith :q .
        :a a owl:NamedIndividual ; :p 1 ; :q 1.0e0 .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable. Two booleans on `p` leave no value for `q`.
#[test]
fn disjoint_data_properties_with_two_booleans_leave_none() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :q a owl:DatatypeProperty .
        :p owl:propertyDisjointWith :q .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onDataRange xsd:boolean ] ,
                [ a owl:Restriction ; owl:onProperty :q ; owl:someValuesFrom xsd:boolean ] .
        "#,
        &["A"],
    );
}

/// HermiT: `B` unsatisfiable. Every `B` is `a`, and `a`'s value `3` is below
/// `5`.
#[test]
fn a_nominal_carries_its_data_values() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ; owl:equivalentClass [ a owl:Class ; owl:oneOf ( :a ) ] .
        :a a owl:NamedIndividual ; :p 3 .
        :B a owl:Class ;
            rdfs:subClassOf :A ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 5 ] ) ] ] .
        "#,
        &["B"],
    );
}

// ── 11. Value identity across nodes ──────────────────────────────────────

/// HermiT: consistent. `1` and `"01"^^xsd:integer` on two individuals that are
/// one.
#[test]
fn two_spellings_brought_together_by_same_as_are_one_value() {
    classes(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p 1 .
        :b a owl:NamedIndividual ; :p "01"^^xsd:integer .
        :a owl:sameAs :b .
        "#,
        &[],
    );
}

/// HermiT: consistent. `x r a`, `x r b` under a functional `r` make `a` and
/// `b` one, with `1` and `"01"`.
#[test]
fn two_spellings_on_merged_neighbours_are_one_value() {
    classes(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :r a owl:ObjectProperty , owl:FunctionalProperty .
        :x a owl:NamedIndividual ; :r :a , :b .
        :a a owl:NamedIndividual ; :p 1 .
        :b a owl:NamedIndividual ; :p "01"^^xsd:integer .
        "#,
        &[],
    );
}

/// HermiT: inconsistent. `x r a`, `x r b` under a functional `r` make `a` and
/// `b` one, with `1` and `2`.
#[test]
fn two_values_on_merged_neighbours_clash() {
    inconsistent(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :r a owl:ObjectProperty , owl:FunctionalProperty .
        :x a owl:NamedIndividual ; :r :a , :b .
        :a a owl:NamedIndividual ; :p 1 .
        :b a owl:NamedIndividual ; :p 2 .
        "#,
    );
}

/// HermiT: inconsistent. `-0` and `+0` are equal and are two values of
/// `xsd:float`.
#[test]
fn the_float_zeros_on_merged_neighbours_clash() {
    inconsistent(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :r a owl:ObjectProperty , owl:FunctionalProperty .
        :x a owl:NamedIndividual ; :r :a , :b .
        :a a owl:NamedIndividual ; :p "-0.0"^^xsd:float .
        :b a owl:NamedIndividual ; :p "0.0"^^xsd:float .
        "#,
    );
}

/// HermiT: consistent. `xsd:int` is a subtype of `xsd:integer`, so
/// `"1"^^xsd:int` is the integer `1`.
#[test]
fn an_int_and_an_integer_are_one_value() {
    classes(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p "1"^^xsd:int ; :p "1"^^xsd:integer .
        "#,
        &[],
    );
}

/// HermiT: inconsistent. `12:00Z` and `13:00+01:00` are one instant and two
/// values.
#[test]
fn one_instant_at_two_offsets_brought_together_by_same_as_clash() {
    inconsistent(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p "2000-01-01T12:00:00Z"^^xsd:dateTime .
        :b a owl:NamedIndividual ; :p "2000-01-01T13:00:00+01:00"^^xsd:dateTime .
        :a owl:sameAs :b .
        "#,
    );
}

/// HermiT: consistent. `[1, 1]` fixes the value to `1`, which is `"01"`.
#[test]
fn a_value_fixed_by_a_range_meets_an_asserted_spelling() {
    classes(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual , [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 1 ] [ xsd:maxInclusive 1 ] ) ] ] ; :p "01"^^xsd:integer .
        "#,
        &[],
    );
}

/// HermiT: inconsistent. `[2, 2]` fixes the value to `2`, and the functional
/// `p` has `1`.
#[test]
fn a_value_fixed_by_a_range_meets_another_asserted_value() {
    inconsistent(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual , [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 2 ] [ xsd:maxInclusive 2 ] ) ] ] ; :p 1 .
        "#,
    );
}

// ── 9. Subsumption and realization ───────────────────────────────────────

/// HermiT: `A ⊑ B`, and not `B ⊑ A`.
#[test]
fn at_least_ten_is_at_least_five() {
    subsumed(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            owl:equivalentClass [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 10 ] ) ] ] .
        :B a owl:Class ;
            owl:equivalentClass [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 5 ] ) ] ] .
        "#,
        &[("A", "B")],
        &[("B", "A")],
    );
}

/// HermiT: `A ⊑ B`, and not `B ⊑ A`.
#[test]
fn only_integers_is_only_decimals() {
    subsumed(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            owl:equivalentClass [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom xsd:integer ] .
        :B a owl:Class ;
            owl:equivalentClass [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom xsd:decimal ] .
        "#,
        &[("A", "B")],
        &[("B", "A")],
    );
}

/// HermiT: `C ⊑ D`; `D ⊑ C`. Equivalent classes, both ways.
#[test]
fn the_non_zero_integers_are_the_positive_and_the_negative() {
    subsumed(
        r#"
        :p a owl:DatatypeProperty .
        :C a owl:Class ;
            owl:equivalentClass [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:intersectionOf ( xsd:integer [ a rdfs:Datatype ; owl:datatypeComplementOf [ a rdfs:Datatype ; owl:oneOf ( 0 ) ] ] ) ] ] .
        :D a owl:Class ;
            owl:equivalentClass [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:unionOf ( xsd:positiveInteger xsd:negativeInteger ) ] ] .
        "#,
        &[("C", "D"), ("D", "C")],
        &[],
    );
}

/// HermiT: `E ⊑ F`; `F ⊑ E`. Equivalent classes, both ways.
#[test]
fn two_booleans_are_true_and_false() {
    subsumed(
        r#"
        :p a owl:DatatypeProperty .
        :E a owl:Class ;
            owl:equivalentClass [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onDataRange xsd:boolean ] .
        :F a owl:Class ;
            owl:equivalentClass [ a owl:Class ; owl:intersectionOf ( [ a owl:Restriction ; owl:onProperty :p ; owl:hasValue true ] [ a owl:Restriction ; owl:onProperty :p ; owl:hasValue false ] ) ] .
        "#,
        &[("E", "F"), ("F", "E")],
        &[],
    );
}

/// HermiT: `a` is a `B`; `c` is not a `B`. `a` has `7`, so it is a `B`; `c`
/// has `3`.
#[test]
fn a_value_realizes_a_range_class() {
    typed(
        r#"
        :p a owl:DatatypeProperty .
        :B a owl:Class ;
            owl:equivalentClass [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 5 ] ) ] ] .
        :a a owl:NamedIndividual ; :p 7 .
        :c a owl:NamedIndividual ; :p 3 .
        "#,
        &[("a", "B")],
        &[("c", "B")],
    );
}

/// HermiT: `a` is a `B`; `b` is a `B`; `c` is not a `B`. `"01"` and `1.0` are
/// both the value `1`.
#[test]
fn a_value_in_another_lexical_form_realizes_a_has_value_class() {
    typed(
        r#"
        :p a owl:DatatypeProperty .
        :B a owl:Class ;
            owl:equivalentClass [ a owl:Restriction ; owl:onProperty :p ; owl:hasValue 1 ] .
        :a a owl:NamedIndividual ; :p "01"^^xsd:integer .
        :b a owl:NamedIndividual ; :p 1.0 .
        :c a owl:NamedIndividual ; :p "1" .
        "#,
        &[("a", "B"), ("b", "B")],
        &[("c", "B")],
    );
}

/// HermiT: `b` is a `C`; `a` is not a `C`. `a` has one value, `b` has two.
#[test]
fn two_forms_of_one_value_do_not_count_twice() {
    typed(
        r#"
        :p a owl:DatatypeProperty .
        :C a owl:Class ;
            owl:equivalentClass [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onDataRange xsd:integer ] .
        :a a owl:NamedIndividual ; :p 1 ; :p "01"^^xsd:integer .
        :b a owl:NamedIndividual ; :p 1 ; :p 2 .
        "#,
        &[("b", "C")],
        &[("a", "C")],
    );
}

// ── 10. Outside the datatype map, and readings that differ ───────────────

/// HermiT: consistent. `xsd:date` is not in the OWL 2 datatype map, so the run
/// reports it and withholds `consistent`.
#[test]
fn a_date_is_outside_the_map() {
    flagged(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p "2020-01-01"^^xsd:date ; :p "2020-01-02"^^xsd:date .
        "#,
        "datatype outside the OWL 2 datatype map",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: consistent.
#[test]
fn a_date_restriction_is_outside_the_map() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:date ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom xsd:integer ] .
        "#,
        "datatype outside the OWL 2 datatype map",
        Hermit::Consistent(&[]),
    );
}

/// HermiT refuses the file (`MalformedLiteralException`). OWL 2 DL bars the
/// literal (Structural Specification, Section 5.7); under the RDF-Based
/// Semantics it denotes no data value (Section 4.2) and a data property
/// relates individuals to data values only (Table 5.1), so the ontology is
/// inconsistent.
#[test]
fn an_ill_typed_literal_is_reported() {
    let v = flagged(
        r#"
        :p a owl:DatatypeProperty .
        :a a owl:NamedIndividual ; :p "abc"^^xsd:integer .
        "#,
        "literal outside the lexical space of its datatype",
        Hermit::Refused("MalformedLiteralException"),
    );
    assert_eq!(v["consistent"], false, "{v}");
}

/// HermiT refuses the file (`MalformedLiteralException`). Under the RDF-Based
/// Semantics `{"abc"^^xsd:integer}` holds no data value, so `A` is
/// unsatisfiable.
#[test]
fn an_ill_typed_literal_in_an_enumeration_holds_no_value() {
    let v = flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "abc"^^xsd:integer ) ] ] .
        "#,
        "literal outside the lexical space of its datatype",
        Hermit::Refused("MalformedLiteralException"),
    );
    assert!(unsat(&v).is_superset(&set(&["A"])), "{v}");
}

/// HermiT: refuses the file (MalformedLiteralException). The data of
/// `tests/w3c-shacl/core/property/datatype-ill-formed-data.ttl`, where `p` is
/// a data property by its use. HermiT, given that declaration as the
/// differential gives it, refuses the file (`MalformedLiteralException`):
/// `300` and `c` are no `xsd:byte`.
#[test]
fn the_ill_formed_values_of_the_shacl_datatype_test_are_inconsistent() {
    let v = flagged(
        r#"
        :i :p "300"^^xsd:byte , "55"^^xsd:integer , "c"^^xsd:byte .
        "#,
        "literal outside the lexical space of its datatype",
        Hermit::Refused("MalformedLiteralException"),
    );
    assert_eq!(v["consistent"], false, "{v}");
}

/// HermiT refuses the file (`UnsupportedFacetException`).
#[test]
fn a_facet_value_outside_the_facet_space_is_reported() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive "1.5"^^xsd:double ] ) ] ] .
        "#,
        "facet value outside the facet space",
        Hermit::Refused("UnsupportedFacetException"),
    );
}

/// HermiT: `A` unsatisfiable. An undeclared datatype is outside OWL 2 DL; read
/// as an unknown set, it and its complement still clash on one value.
#[test]
fn an_undefined_datatype_and_its_complement_clash() {
    let v = flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom :dt ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:datatypeComplementOf :dt ] ] .
        "#,
        "datatype outside the OWL 2 datatype map",
        Hermit::Consistent(&["A"]),
    );
    assert_eq!(unsat(&v), set(&["A"]), "{v}");
}

/// HermiT: `A` satisfiable. By the specification no value is `>= NaN`; HermiT
/// ignores the bound.
#[test]
fn a_nan_facet_is_read_both_ways() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "1.0"^^xsd:double ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:double ; owl:withRestrictions ( [ xsd:minInclusive "NaN"^^xsd:double ] ) ] ] .
        "#,
        "facet value NaN",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: `A` unsatisfiable. HermiT counts UTF-16 code units, so it gives the
/// character length two.
#[test]
fn a_character_outside_the_basic_plane_has_length_one_by_the_specification() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "😀" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:length 1 ] ) ] ] .
        "#,
        "length of a string with a character outside the Basic Multilingual Plane",
        Hermit::Consistent(&["A"]),
    );
}

/// HermiT: `A` satisfiable.
#[test]
fn a_character_outside_the_basic_plane_has_length_two_for_hermit() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "😀" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:length 2 ] ) ] ] .
        "#,
        "length of a string with a character outside the Basic Multilingual Plane",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: inconsistent. By XML Schema 1.1, `24:00:00` is `00:00:00` of the
/// next day, one value.
#[test]
fn hour_twenty_four_is_read_both_ways() {
    flagged(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p "2000-01-01T24:00:00Z"^^xsd:dateTime ; :p "2000-01-02T00:00:00Z"^^xsd:dateTime .
        "#,
        "hour 24 in an xsd:dateTime literal",
        Hermit::Inconsistent,
    );
}

/// HermiT: consistent. By the specification the two value spaces are disjoint,
/// so the two values differ.
#[test]
fn hex_and_base64_of_the_same_octets_are_read_both_ways() {
    flagged(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p "0203"^^xsd:hexBinary ; :p "AgM="^^xsd:base64Binary .
        "#,
        "xsd:hexBinary and xsd:base64Binary values with the same octets",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: `A` satisfiable. `rdf:langString` is not in the OWL 2 datatype map.
#[test]
fn a_lang_string_is_outside_the_map() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "x" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom rdf:langString ] .
        "#,
        "datatype outside the OWL 2 datatype map",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: no answer. The oracle's class path lacks the canonicaliser HermiT
/// loads for `rdf:XMLLiteral`.
#[test]
fn an_xml_literal_is_reported() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :a a owl:NamedIndividual ; :p "<b>x</b>"^^rdf:XMLLiteral .
        "#,
        "rdf:XMLLiteral value",
        Hermit::Refused("NoClassDefFoundError"),
    );
}

/// HermiT: `A` unsatisfiable. Stage D1 read the pattern as no constraint; D2
/// reads it exactly.
#[test]
fn a_pattern_with_two_alternatives_has_no_third_value() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "3"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "a|b" ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. `xsd:token` has no double spaces. Stage D1 read
/// the type as `xsd:string`; D2 reads it by the specification in `lo` and,
/// since HermiT admits a tab in a token, as every string in `up`.
#[test]
fn a_token_has_no_double_space() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "a  b" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom xsd:token ] .
        "#,
        "string datatype defined by a pattern",
        Hermit::Consistent(&["A"]),
    );
}

/// HermiT refuses the file (`MalformedLiteralException`): `a b` is no
/// `xsd:NCName`. Stage D1 read the literal as some string; D2 checks the type
/// and reads the ill-typed literal as denoting no data value, so the assertion
/// cannot hold.
#[test]
fn a_literal_outside_a_pattern_type_is_ill_typed() {
    let v = flagged(
        r#"
        :p a owl:DatatypeProperty .
        :a a owl:NamedIndividual ; :p "a b"^^xsd:NCName .
        "#,
        "literal outside the lexical space of its datatype",
        Hermit::Refused("MalformedLiteralException"),
    );
    assert_eq!(v["consistent"], false, "{v}");
}

/// HermiT: inconsistent, since it keeps the spaces of `" en "`. By the
/// specification `xsd:language` collapses them, so the two values are one `en`
/// and the ontology is consistent. Stage D2 reads the literal as `" en "` or
/// `en` and claims neither answer.
#[test]
fn a_padded_language_literal_is_read_both_ways() {
    flagged(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p " en "^^xsd:language ; :p "en" .
        "#,
        "literal of a string datatype defined by a pattern",
        Hermit::Inconsistent,
    );
}

/// HermiT: consistent. `a b` is no `xsd:NCName`, so it lies in the complement
/// of `xsd:NCName[maxLength 5]`. Stage D1 read the restricted type as any
/// string of at most five characters; D2 reads `xsd:NCName` by the
/// specification in `up`, so the complement surely holds `a b`.
#[test]
fn the_complement_of_a_restricted_ncname_holds_a_space() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "a b" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:datatypeComplementOf [ a rdfs:Datatype ; owl:onDatatype xsd:NCName ; owl:withRestrictions ( [ xsd:maxLength 5 ] ) ] ] ] .
        "#,
        "string datatype defined by a pattern",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: `A` unsatisfiable. Stage D1 read `rdf:langRange` as any language
/// tag; D2 reads a range of one sub-tag exactly.
#[test]
fn a_language_range_excludes_another_language() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ rdf:langRange "en" ] ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "x"@de ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: consistent. By the specification `+0` and `-0` are two values of
/// `xsd:double`; HermiT reads two such constants as one (it keeps them apart
/// for `xsd:float`).
#[test]
fn double_zeros_are_read_both_ways() {
    flagged(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p "0.0"^^xsd:double ; :p "-0.0"^^xsd:double .
        "#,
        "xsd:double constants +0 and -0",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: `A` satisfiable. HermiT identifies the two constants by their
/// octets.
#[test]
fn hex_and_base64_constants_with_the_same_octets_meet() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "0203"^^xsd:hexBinary ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "AgM="^^xsd:base64Binary ) ] ] .
        "#,
        "xsd:hexBinary and xsd:base64Binary values with the same octets",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: consistent. By the specification `"01"` and `1` are one value, so
/// the ontology is inconsistent; HermiT compares the target of a negative data
/// assertion with a constant by its spelling.
#[test]
fn a_negative_data_assertion_against_another_spelling_is_read_both_ways() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :a a owl:NamedIndividual ; :p "01"^^xsd:integer .
        [] a owl:NegativePropertyAssertion ; owl:sourceIndividual :a ; owl:assertionProperty :p ; owl:targetValue 1 .
        "#,
        "negative data assertion on a value spelled two ways",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: inconsistent. HermiT, given the declaration
/// `p a owl:DatatypeProperty` the engine infers from the data restriction, as
/// the differential gives it: inconsistent. Without it the OWL API reads
/// `a p 1` as an annotation.
#[test]
fn an_assertion_on_a_property_typed_by_use_is_a_data_assertion() {
    inconsistent(
        r#"
        :a a owl:NamedIndividual , [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom xsd:string ] ; :p 1 .
        "#,
    );
}

/// HermiT: inconsistent. HermiT, given the declaration
/// `p a owl:DatatypeProperty` the engine infers from the literal values, as
/// the differential gives it: inconsistent.
#[test]
fn two_values_of_a_functional_property_typed_by_use_are_two() {
    inconsistent(
        r#"
        :p a owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p 1 ; :p 2 .
        "#,
    );
}

/// HermiT: inconsistent. A datatype range is what the OWL API reads a data
/// property from.
#[test]
fn a_datatype_range_makes_an_undeclared_property_a_data_property() {
    inconsistent(
        r#"
        :p rdfs:range xsd:string .
        :a a owl:NamedIndividual ; :p 1 .
        "#,
    );
}

/// HermiT: consistent. The domain and range of an annotation property have no
/// logical meaning (OWL 2 Direct Semantics, Section 2), so a datatype range
/// makes a data property only of a property not declared an annotation one
/// (#610).
#[test]
fn a_datatype_range_leaves_an_annotation_property_an_annotation_property() {
    let v = owl_dl(
        r#"
        :A a owl:Class ; owl:disjointWith :B .
        :B a owl:Class .
        :n a owl:AnnotationProperty ; rdfs:domain :A ; rdfs:range xsd:string .
        :a a owl:NamedIndividual , :B ; :n "x" , 4 .
        "#,
    );
    complete(&v);
    assert_eq!(v["consistent"], true, "{v}");
}

/// HermiT: inconsistent. The same ontology with `n` a data property.
#[test]
fn the_same_domain_on_a_data_property_still_clashes() {
    inconsistent(
        r#"
        :A a owl:Class ; owl:disjointWith :B .
        :B a owl:Class .
        :n a owl:DatatypeProperty ; rdfs:domain :A ; rdfs:range xsd:string .
        :a a owl:NamedIndividual , :B ; :n "x" .
        "#,
    );
}

/// HermiT: inconsistent. `p` has a datatype range, so `1` and `2` are its
/// values.
#[test]
fn a_datatype_range_makes_two_values_of_a_functional_property_clash() {
    inconsistent(
        r#"
        :p a owl:FunctionalProperty ; rdfs:range xsd:integer .
        :a a owl:NamedIndividual ; :p 1 ; :p 2 .
        "#,
    );
}

/// HermiT: consistent. A literal is no value of an object property; the run
/// leaves the assertion out and says so.
#[test]
fn a_literal_value_of_an_object_property_is_reported() {
    flagged(
        r#"
        :p a owl:ObjectProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p 1 ; :p 2 .
        "#,
        "literal value of an object property",
        Hermit::Consistent(&[]),
    );
}

// ── 12. Reporting and certificates ───────────────────────────────────────

/// The six data constructs the tableau used to list, in one ontology: a
/// data restriction, a value against a data range, a data `owl:hasValue`,
/// an `owl:oneOf` over literals, disjoint data properties and a negative
/// data assertion.
const ALL_SIX: &str = r#"
:p a owl:DatatypeProperty ; rdfs:range xsd:decimal ; owl:propertyDisjointWith :q .
:q a owl:DatatypeProperty .
:A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:integer ] ,
    [ a owl:Restriction ; owl:onProperty :q ; owl:hasValue "x" ] ,
    [ a owl:Restriction ; owl:onProperty :q ; owl:allValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "x" "y" ) ] ] .
:a a owl:NamedIndividual ; :p 5 .
[] a owl:NegativePropertyAssertion ; owl:sourceIndividual :a ; owl:assertionProperty :p ; owl:targetValue 6 .
"#;

/// HermiT: consistent, `A` satisfiable. The tableau reads all six by
/// value, so it lists none of them and calls the run complete.
#[test]
fn the_tableau_lists_none_of_the_six_data_constructs() {
    classes(ALL_SIX, &[]);
}

/// The EL classifier reads a data restriction as a name and drops a
/// datatype range, so for it both stay listed.
#[test]
fn the_el_classifier_still_lists_its_two_data_entries() {
    let listed: Vec<String> = DlReasoner::unmodelled_constructs(&store(ALL_SIX))
        .into_iter()
        .map(|(c, _)| c)
        .collect();
    assert!(
        listed.contains(&"datatype restriction".to_string()),
        "{listed:?}"
    );
    assert!(
        listed.contains(&"data value tested against a data range".to_string()),
        "{listed:?}"
    );
}

/// HermiT: consistent, `A` satisfiable (the OWL API reads the restriction
/// as an error class). A data restriction on two properties needs a data
/// range of arity two, which the map has none of, so it is a set this
/// engine does not know, and it is reported.
#[test]
fn a_data_restriction_on_several_properties_is_reported() {
    flagged(
        r#"
        :p a owl:DatatypeProperty . :q a owl:DatatypeProperty .
        :A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperties ( :p :q ) ; owl:allValuesFrom xsd:integer ] .
        "#,
        "data restriction on several properties",
        Hermit::Consistent(&[]),
    );
}

fn files_in(dir: &std::path::Path) -> usize {
    std::fs::read_dir(dir).map(|d| d.count()).unwrap_or(0)
}

/// `lean/Dl` has no data values, so a model of an axiom with a data range
/// would be checked against a weaker axiom set. HermiT: consistent, `A`
/// satisfiable.
#[test]
fn no_model_certificate_is_written_for_a_data_range() {
    let dir = tempfile::tempdir().unwrap();
    let reasoner = DlReasoner::from_graph(&store(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:integer ] .
        "#,
    ))
    .unwrap();
    match reasoner.certify_tbox_consistent(dir.path()).unwrap() {
        ModelOutcome::Refused(why) => assert!(why.contains("data range"), "{why}"),
        other => panic!("expected a refusal, got {}", other.describe()),
    }
    assert_eq!(files_in(dir.path()), 0);
}

/// A refutation of a subset of the axioms refutes the whole set, so the
/// axiom with a data range is left out and the rest still certify. HermiT:
/// `A` unsatisfiable.
#[test]
fn a_refutation_leaves_out_the_data_axiom() {
    let dir = tempfile::tempdir().unwrap();
    let reasoner = DlReasoner::from_graph(&store(
        r#"
        :p a owl:DatatypeProperty . :B a owl:Class .
        :A a owl:Class ; rdfs:subClassOf :B , [ owl:complementOf :B ] .
        :C a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:integer ] .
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

/// When the refutation needs the data axioms there is none, and the reason
/// says what was left out. HermiT: `A` unsatisfiable, since no value is an
/// integer and a string.
#[test]
fn a_refutation_that_needs_the_data_axioms_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let reasoner = DlReasoner::from_graph(&store(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:integer ] ,
            [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom xsd:string ] .
        "#,
    ))
    .unwrap();
    match reasoner
        .certify_class_unsatisfiable("<http://example.org/A>", dir.path())
        .unwrap()
    {
        RefuteOutcome::NotFound(why) => {
            assert!(why.contains("data property or a data range"), "{why}")
        }
        other => panic!("expected no refutation, got {}", other.describe()),
    }
}

// ── 13. Complements as labels, and untyped subjects of values ────────────

/// HermiT: inconsistent. A complement in a range is the negated label of
/// its operand, so `5` is no value of it.
#[test]
fn a_complement_range_excludes_a_value_of_its_operand() {
    inconsistent(
        r#"
        :p a owl:DatatypeProperty ; rdfs:range [ a rdfs:Datatype ; owl:datatypeComplementOf xsd:integer ] .
        :a a owl:NamedIndividual ; :p 5 .
        "#,
    );
}

/// HermiT: consistent. Control: a string is outside `xsd:integer`.
#[test]
fn a_complement_range_admits_a_value_outside_its_operand() {
    classes(
        r#"
        :p a owl:DatatypeProperty ; rdfs:range [ a rdfs:Datatype ; owl:datatypeComplementOf xsd:integer ] .
        :a a owl:NamedIndividual ; :p "x" .
        "#,
        &[],
    );
}

/// HermiT: inconsistent. Nothing is outside `rdfs:Literal`, so a range of its
/// complement admits no value.
#[test]
fn the_complement_of_literal_admits_no_value() {
    inconsistent(
        r#"
        :p a owl:DatatypeProperty ; rdfs:range [ a rdfs:Datatype ; owl:datatypeComplementOf rdfs:Literal ] .
        :a a owl:NamedIndividual ; :p "x" .
        "#,
    );
}

/// HermiT: `A` unsatisfiable. A filler and the complement of the same range
/// on one value clash.
#[test]
fn a_filler_and_its_complement_clash() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:integer ] ,
            [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:datatypeComplementOf xsd:integer ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: inconsistent. `i` has no type, and its two values on a functional
/// data property still make it an individual with two values.
#[test]
fn an_untyped_subject_of_two_values_is_an_individual() {
    inconsistent(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :i :p 1 , 2 .
        "#,
    );
}

/// HermiT: inconsistent. The range reaches the value of an untyped subject.
#[test]
fn an_untyped_subject_of_a_value_meets_the_range() {
    inconsistent(
        r#"
        :p a owl:DatatypeProperty ; rdfs:range xsd:integer .
        :i :p "abc" .
        "#,
    );
}

/// HermiT: consistent. Control: `1` and `"01"^^xsd:integer` are one value.
#[test]
fn an_untyped_subject_of_one_value_spelled_twice_is_consistent() {
    classes(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :i :p 1 , "01"^^xsd:integer .
        "#,
        &[],
    );
}

/// HermiT refuses the file (`IllegalArgumentException`, a non-simple role
/// in a cardinality restriction). That violation keeps the run from reading
/// `p` with an inferred declaration, so `p` is a data property only by its
/// restriction, and its value is left out and reported.
#[test]
fn a_value_on_a_property_declared_only_by_use_is_reported() {
    flagged(
        r#"
        :r a owl:ObjectProperty , owl:TransitiveProperty .
        :B a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:maxCardinality "1"^^xsd:nonNegativeInteger ] .
        :A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:integer ] .
        :a a owl:NamedIndividual ; :p "x" .
        "#,
        "data property assertion on a property declared only by use",
        Hermit::Refused("IllegalArgumentException"),
    );
}

// ── 14. Base64 constants, which HermiT reads as hexBinary values ─────────
//
// HermiT 1.4.3 types every `xsd:base64Binary` constant as the `xsd:hexBinary`
// value with its octets, so there the constant is in a hexBinary range and in
// no base64Binary range. The differential's `dt-bin` cases found it. Each
// test gives HermiT's answer; the engine answers what both readings support.

/// HermiT: `A` satisfiable. By the specification the base64Binary value is
/// outside every hexBinary range, so `A` is unsatisfiable.
#[test]
fn a_base64_constant_meets_a_hex_range_in_one_reading() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:hexBinary ; owl:withRestrictions ( [ xsd:length "1"^^xsd:nonNegativeInteger ] ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:hasValue "AA=="^^xsd:base64Binary ] .
        "#,
        "xsd:base64Binary constant",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: `A` unsatisfiable. By the specification one octet is within a
/// maximum length of one, so `A` is satisfiable.
#[test]
fn a_base64_constant_misses_a_base64_range_in_one_reading() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:base64Binary ; owl:withRestrictions ( [ xsd:maxLength "1"^^xsd:nonNegativeInteger ] ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:hasValue "AA=="^^xsd:base64Binary ] .
        "#,
        "xsd:base64Binary constant",
        Hermit::Consistent(&["A"]),
    );
}

/// HermiT: consistent. By the specification the value is outside the range,
/// so the ontology is inconsistent.
#[test]
fn an_asserted_base64_value_meets_a_hex_range_in_one_reading() {
    flagged(
        r#"
        :p a owl:DatatypeProperty ; rdfs:range xsd:hexBinary .
        :a a owl:NamedIndividual ; :p "AA=="^^xsd:base64Binary .
        "#,
        "xsd:base64Binary constant",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: inconsistent, for a base64Binary value under a base64Binary range.
/// By the specification the ontology is consistent.
#[test]
fn an_asserted_base64_value_misses_its_own_range_in_one_reading() {
    flagged(
        r#"
        :p a owl:DatatypeProperty ; rdfs:range xsd:base64Binary .
        :a a owl:NamedIndividual ; :p "AgM="^^xsd:base64Binary .
        "#,
        "xsd:base64Binary constant",
        Hermit::Inconsistent,
    );
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:base64Binary ; owl:withRestrictions ( [ xsd:maxLength "1"^^xsd:nonNegativeInteger ] ) ] ] .
        :a a owl:NamedIndividual , :A ; :p "AA=="^^xsd:base64Binary .
        "#,
        "xsd:base64Binary constant",
        Hermit::Inconsistent,
    );
}

/// HermiT: inconsistent. Two base64Binary constants with different octets are
/// two values in both readings, so the engine still says so.
#[test]
fn two_base64_constants_with_different_octets_differ_in_both_readings() {
    let v = flagged(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p "AA=="^^xsd:base64Binary , "AQ=="^^xsd:base64Binary .
        "#,
        "xsd:base64Binary constant",
        Hermit::Inconsistent,
    );
    assert_eq!(v["consistent"], false, "{v}");
}

/// HermiT: consistent, and `A` satisfiable. A hexBinary constant and the
/// base64Binary datatype read alike in both, so neither is reported.
#[test]
fn a_hex_constant_and_the_base64_datatype_are_read_exactly() {
    classes(
        r#"
        :p a owl:DatatypeProperty ; rdfs:range xsd:hexBinary .
        :a a owl:NamedIndividual ; :p "0203"^^xsd:hexBinary .
        "#,
        &[],
    );
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:base64Binary ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:base64Binary ; owl:withRestrictions ( [ xsd:maxLength "1"^^xsd:nonNegativeInteger ] ) ] ] .
        "#,
        &[],
    );
}

// ── 15. Merges of generated nodes and their data values ──────────────────
//
// A generated node merged into another loses its data values with its other
// children, and the survivor makes again the ones its labels ask for. The
// differential's seed 2 case 174 found the cost of keeping them: a search
// HermiT and the object analogue finish at once ran out of time.

/// HermiT: `A` unsatisfiable and `B` satisfiable. The two `r`-successors are
/// one under a functional `r`, so it needs `1` and `2` under a functional `d`
/// in `A`, and `1` twice in `B`.
#[test]
fn merged_successors_make_their_values_again() {
    classes(
        r#"
        :r a owl:ObjectProperty , owl:FunctionalProperty .
        :d a owl:DatatypeProperty , owl:FunctionalProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom [ a owl:Restriction ; owl:onProperty :d ; owl:hasValue 1 ] ] ,
                [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom [ a owl:Restriction ; owl:onProperty :d ; owl:hasValue 2 ] ] .
        :B a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom [ a owl:Restriction ; owl:onProperty :d ; owl:hasValue 1 ] ] ,
                [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom [ a owl:Restriction ; owl:onProperty :d ; owl:hasValue "01"^^xsd:integer ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: consistent, nothing unsatisfiable, `C0 ⊑ C1` and `C0 ⊑ C2`. Each
/// merge of two `r0`-successors under `= 2 r0` used to leave the survivor two
/// values of `d0` to merge under its bound of one, and the run did not finish
/// within the step budget.
#[test]
fn merges_under_a_bounded_data_property_finish() {
    subsumed(
        r#"
        :r0 a owl:ObjectProperty .
        :d0 a owl:DatatypeProperty .
        :C0 a owl:Class . :C1 a owl:Class . :C2 a owl:Class .
        :C2 owl:equivalentClass [ a owl:Class ; owl:unionOf ( [ a owl:Class ; owl:unionOf ( [ a owl:Restriction ; owl:onProperty :r0 ; owl:someValuesFrom :C0 ] [ a owl:Class ; owl:intersectionOf ( :C0 :C1 ) ] ) ] [ a owl:Restriction ; owl:onProperty [ owl:inverseOf :r0 ] ; owl:someValuesFrom :C2 ] ) ] .
        :C2 rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r0 ; owl:cardinality "2"^^xsd:nonNegativeInteger ] .
        [ a owl:Restriction ; owl:onProperty :r0 ; owl:minQualifiedCardinality "1"^^xsd:nonNegativeInteger ; owl:onClass [ a owl:Restriction ; owl:onProperty :r0 ; owl:someValuesFrom :C0 ] ] rdfs:subClassOf [ a owl:Class ; owl:intersectionOf ( :C1 :C0 ) ] .
        :C0 rdfs:subClassOf :C2 .
        :C0 rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r0 ; owl:someValuesFrom [ a owl:Restriction ; owl:onProperty :r0 ; owl:minQualifiedCardinality "1"^^xsd:nonNegativeInteger ; owl:onClass [ a owl:Class ; owl:intersectionOf ( :C2 :C0 ) ] ] ] .
        :C2 rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :d0 ; owl:someValuesFrom xsd:dateTime ] ,
            [ a owl:Restriction ; owl:onProperty :d0 ; owl:maxCardinality "1"^^xsd:nonNegativeInteger ] .
        "#,
        &[("C0", "C1"), ("C0", "C2")],
        &[("C1", "C0"), ("C2", "C0")],
    );
}

// ── 16. Readings the mutation check found unpinned ───────────────────────
//
// Written for the mutations of Task 9, Step 6, that no test caught: the
// sure reading of a range in realization, the complement of the anyURI and
// XMLLiteral parts, and each departure from HermiT read as if `lo` were
// `up` (a merge that leaves an inequality behind is pinned in
// `value_relation_tests`). The first test is for a data node blocked as an
// abstract one, which changes the search but no answer: a value is blocked
// only by one with its labels, so it clashes where that one does, and the
// checker reads every value of an unblocked node.

/// HermiT: `A` unsatisfiable, `B` satisfiable. The two values of `A` start
/// with equal labels, and the bound counts both.
#[test]
fn a_qualified_bound_counts_two_values_with_equal_labels() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onDataRange xsd:integer ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:maxQualifiedCardinality "1"^^xsd:nonNegativeInteger ; owl:onDataRange xsd:decimal ] .
        :B a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onDataRange xsd:integer ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:maxQualifiedCardinality "1"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 5 ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `b` is a `D` and `a` is not. `"x y"` is no `xsd:Name` in either
/// reading of the type, so realization, which reads it approximately, does
/// not make `a` a `D`.
#[test]
fn a_string_outside_an_approximate_range_realizes_nothing() {
    let v = flagged(
        r#"
        :p a owl:DatatypeProperty .
        :D a owl:Class ; owl:equivalentClass [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:Name ] .
        :a a owl:NamedIndividual ; :p "x y" .
        :b a owl:NamedIndividual ; :p "xy" .
        "#,
        "string datatype defined by a pattern",
        Hermit::Consistent(&[]),
    );
    assert!(!inferred(&v, "a").contains("D"), "{v}");
}

/// HermiT: `A` and `B` satisfiable, `C` and `D` unsatisfiable. No URI and
/// no XML literal is a string, so each lies in the complement of
/// `xsd:string`, and none in the complement of its own type.
#[test]
fn a_uri_or_an_xml_literal_is_outside_the_strings() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:anyURI ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:datatypeComplementOf xsd:string ] ] .
        :B a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom rdf:XMLLiteral ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:datatypeComplementOf xsd:string ] ] .
        :C a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:anyURI ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:datatypeComplementOf xsd:anyURI ] ] .
        :D a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom rdf:XMLLiteral ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:datatypeComplementOf rdf:XMLLiteral ] ] .
        "#,
        &["C", "D"],
    );
}

/// HermiT throws on an `rdf:XMLLiteral` constant (`NoClassDefFoundError`, for
/// its canonicaliser). By the specification `A` is satisfiable: other XML
/// literals than the one excluded exist.
#[test]
fn an_xml_literal_other_than_one_constant_exists() {
    let v = flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom rdf:XMLLiteral ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:datatypeComplementOf [ a rdfs:Datatype ; owl:oneOf ( "<b>x</b>"^^rdf:XMLLiteral ) ] ] ] .
        "#,
        "rdf:XMLLiteral value",
        Hermit::Refused("NoClassDefFoundError"),
    );
    assert!(!unsat(&v).contains("A"), "{v}");
}

/// HermiT: `A` satisfiable, and `a` is not a `D`. By the specification `a`
/// is a `D`, since `24:00:00` is the next day's midnight; HermiT reads the
/// constant as another value, so neither answer is given.
#[test]
fn hour_twenty_four_neither_excludes_nor_realizes() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:dateTime ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:datatypeComplementOf [ a rdfs:Datatype ; owl:oneOf ( "2000-01-01T24:00:00Z"^^xsd:dateTime ) ] ] ] .
        "#,
        "hour 24 in an xsd:dateTime literal",
        Hermit::Consistent(&[]),
    );
    let v = flagged(
        r#"
        :p a owl:DatatypeProperty .
        :D a owl:Class ; owl:equivalentClass [ a owl:Restriction ; owl:onProperty :p ; owl:hasValue "2000-01-01T24:00:00Z"^^xsd:dateTime ] .
        :a a owl:NamedIndividual ; :p "2000-01-02T00:00:00Z"^^xsd:dateTime .
        "#,
        "hour 24 in an xsd:dateTime literal",
        Hermit::Consistent(&[]),
    );
    assert!(!inferred(&v, "a").contains("D"), "{v}");
}

/// HermiT: `A` satisfiable. Excluding one string, whatever its length, leaves
/// others.
#[test]
fn a_string_other_than_one_outside_the_plane_exists() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:string ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:datatypeComplementOf [ a rdfs:Datatype ; owl:oneOf ( "\U0001F600" ) ] ] ] .
        :B a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:length 1 ] ) ] ] .
        "#,
        "length of a string with a character outside the Basic Multilingual Plane",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: `A` satisfiable, with and without a hexBinary constant of the same
/// octets. The range holds the empty hexBinary and the empty base64Binary;
/// the specification excludes the second and HermiT the first.
#[test]
fn an_empty_binary_other_than_the_base64_constant_exists() {
    let body = r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:unionOf (
                    [ a rdfs:Datatype ; owl:onDatatype xsd:hexBinary ; owl:withRestrictions ( [ xsd:maxLength 0 ] ) ]
                    [ a rdfs:Datatype ; owl:onDatatype xsd:base64Binary ; owl:withRestrictions ( [ xsd:maxLength 0 ] ) ] ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:datatypeComplementOf [ a rdfs:Datatype ; owl:oneOf ( ""^^xsd:base64Binary ) ] ] ] .
        "#;
    flagged(body, "xsd:base64Binary constant", Hermit::Consistent(&[]));
    flagged(
        &format!(
            "{body}\n        :B a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:hasValue \"\"^^xsd:hexBinary ] ."
        ),
        "xsd:hexBinary and xsd:base64Binary values with the same octets",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: `A` satisfiable. Between `-0` and `+0` inclusive both zeros lie,
/// and excluding the constant `+0` leaves `-0`.
#[test]
fn a_zero_other_than_the_positive_zero_constant_exists() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:double ; owl:withRestrictions ( [ xsd:minInclusive "-0.0"^^xsd:double ] [ xsd:maxInclusive "0.0"^^xsd:double ] ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:datatypeComplementOf [ a rdfs:Datatype ; owl:oneOf ( "0.0"^^xsd:double ) ] ] ] .
        :B a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:hasValue "-0.0"^^xsd:double ] .
        "#,
        "xsd:double constants +0 and -0",
        Hermit::Consistent(&[]),
    );
}

// ── 17. Values of anonymous individuals ──────────────────────────────────
//
// A blank node that gives a data property a literal is an anonymous
// individual (Structural Specification, Section 5.6.2), and HermiT reads
// its values. The tableau read a blank node only when a named class typed
// it, so these values were dropped with no report.

/// HermiT: inconsistent, typed `owl:Thing` or not typed at all.
#[test]
fn two_values_of_a_functional_property_on_a_blank_node_clash() {
    for typed in ["a owl:Thing ;", ""] {
        inconsistent(&format!(
            r#"
        :fp a owl:DatatypeProperty , owl:FunctionalProperty .
        [] {typed} :fp 1 , 2 .
        "#
        ));
    }
}

/// HermiT: inconsistent.
#[test]
fn a_value_outside_the_range_on_a_blank_node_clashes() {
    inconsistent(
        r#"
        :fp a owl:DatatypeProperty ; rdfs:range xsd:string .
        [] :fp 1 .
        "#,
    );
}

/// HermiT: consistent, both. `"x"` is a string, and `1` and
/// `"01"^^xsd:integer` are one value.
#[test]
fn values_of_a_blank_node_that_fit_are_consistent() {
    classes(
        r#"
        :fp a owl:DatatypeProperty ; rdfs:range xsd:string .
        [] :fp "x" .
        "#,
        &[],
    );
    classes(
        r#"
        :fp a owl:DatatypeProperty , owl:FunctionalProperty .
        [] :fp 1 , "01"^^xsd:integer .
        "#,
        &[],
    );
}

/// HermiT: inconsistent.
#[test]
fn a_blank_node_value_on_the_bottom_data_property_clashes() {
    inconsistent(
        r#"
        [] owl:bottomDataProperty "x" .
        "#,
    );
}

/// HermiT: inconsistent. Read as an individual for its value, the blank node
/// has its edge read too, and the two domains are disjoint.
#[test]
fn a_blank_node_value_and_its_edge_meet() {
    inconsistent(
        r#"
        :fp a owl:DatatypeProperty ; rdfs:domain :A .
        :A a owl:Class ; owl:disjointWith :B .
        :r a owl:ObjectProperty ; rdfs:domain :B .
        :b a owl:NamedIndividual .
        [] :fp "x" ; :r :b .
        "#,
    );
}

// ── 18. The EL classifier ────────────────────────────────────────────────

/// The EL classifier's subsumptions and unsatisfiable classes for `body`, by
/// local name.
fn el(body: &str) -> (BTreeSet<(String, String)>, BTreeSet<String>) {
    let r = classify(&store(body)).unwrap();
    assert!(!r.complete, "a data restriction is not modelled: {:?}", r.incompleteness);
    let pairs = r.subsumptions.iter().map(|(a, b)| (local(a), local(b))).collect();
    let unsat = r.unsatisfiable.iter().map(|c| local(c)).collect();
    (pairs, unsat)
}

const EL_CLASSES: &str = r#"
    :p a owl:DatatypeProperty . :q a owl:DatatypeProperty .
    :A a owl:Class . :C a owl:Class . :D a owl:Class . :E a owl:Class .
"#;

/// HermiT: `D ⊑ C` in each. A data restriction keeps its data role in the EL
/// classifier, so the domain of the role, or of a role above it, applies to
/// it as to an object restriction.
#[test]
fn the_el_classifier_puts_a_data_restriction_under_its_domain() {
    for axioms in [
        ":p rdfs:domain :C . :D rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:integer ] .",
        ":p rdfs:domain :C . :D rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minCardinality \"1\"^^xsd:nonNegativeInteger ] .",
        ":p rdfs:domain :C . :D rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:hasValue 3 ] .",
        ":p rdfs:subPropertyOf :q . :q rdfs:domain :C . :D rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:integer ] .",
    ] {
        let (pairs, _) = el(&format!("{EL_CLASSES}{axioms}"));
        assert!(pairs.contains(&("D".to_string(), "C".to_string())), "{axioms}: {pairs:?}");
    }
}

/// HermiT: `A` unsatisfiable. No value of `p` is allowed, and one is required.
#[test]
fn the_el_classifier_finds_no_room_for_a_required_value() {
    let (_, unsat) = el(&format!(
        "{EL_CLASSES}:A rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:maxCardinality \"0\"^^xsd:nonNegativeInteger ] , [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:integer ] ."
    ));
    assert_eq!(unsat, set(&["A"]));
}

/// HermiT: `D ⊑ E`. One data range is one name to the EL classifier.
#[test]
fn the_el_classifier_matches_one_data_range_on_both_sides() {
    let (pairs, _) = el(&format!(
        "{EL_CLASSES}:E owl:equivalentClass [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:integer ] . :D rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:integer ] ."
    ));
    assert!(pairs.contains(&("D".to_string(), "E".to_string())), "{pairs:?}");
}

/// A run that stops undecided, as when a budget is spent: it neither
/// finishes nor calls itself complete, and claims nothing HermiT
/// contradicts.
fn stops(body: &str, hermit: Hermit) {
    let v = owl_dl(body);
    assert_eq!(v["search_finished"], false, "{v}");
    assert_eq!(v["complete"], false, "{v}");
    if let Hermit::Consistent(expected) = hermit {
        assert_ne!(v["consistent"], false, "{v}");
        assert!(unsat(&v).is_subset(&set(expected)), "{v}");
    }
}

// ── 19. Patterns ─────────────────────────────────────────────────────────

/// HermiT: consistent, `A` satisfiable.
#[test]
fn a_pattern_with_two_alternatives_has_two_values() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "a|b" ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn a_pattern_and_a_maximum_length_conflict() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "[0-9]{3}" ] [ xsd:maxLength 2 ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. XML Schema patterns are anchored at both ends.
#[test]
fn a_pattern_matches_the_whole_string() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "ba" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "a" ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: consistent, `A` satisfiable.
#[test]
fn a_caret_is_an_ordinary_character() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "^a" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "^a" ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn name_start_and_name_characters_exclude_a_leading_digit() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "1a" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "\\i\\c*" ] ) ] ] .
        "#,
        "xsd:pattern construct read differently by HermiT",
        Hermit::Consistent(&["A"]),
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn name_start_and_name_characters_admit_a_name() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "ab" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "\\i\\c*" ] ) ] ] .
        "#,
        "xsd:pattern construct read differently by HermiT",
        Hermit::Consistent(&["A"]),
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn class_subtraction_removes_the_vowels() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "e" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "[a-z-[aeiou]]" ] ) ] ] .
        "#,
        "xsd:pattern construct read differently by HermiT",
        Hermit::Consistent(&["A"]),
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn class_subtraction_keeps_the_consonants() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "b" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "[a-z-[aeiou]]" ] ) ] ] .
        "#,
        "xsd:pattern construct read differently by HermiT",
        Hermit::Consistent(&["A"]),
    );
}

/// HermiT: consistent, `A` satisfiable.
#[test]
fn ten_one_digit_strings_fit() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "10"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "[0-9]" ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn eleven_one_digit_strings_do_not_fit() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "11"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "[0-9]" ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn a_star_without_a_plus_is_the_empty_string() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:intersectionOf ( [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "a*" ] ) ] [ a rdfs:Datatype ; owl:datatypeComplementOf [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "a+" ] ) ] ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable. OWL 2 intersects the facets of one restriction.
#[test]
fn two_pattern_facets_in_one_restriction_both_hold() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "[ab]+" ] [ xsd:pattern "[bc]+" ] [ xsd:length 2 ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: consistent, `A` satisfiable.
#[test]
fn two_patterns_intersect_in_one_string() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "[ab]+" ] [ xsd:pattern "[bc]+" ] [ xsd:length 2 ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable. `aa` and `aaa`.
#[test]
fn a_bounded_repeat_has_two_values() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "3"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "a{2,3}" ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: consistent.
#[test]
fn a_dot_does_not_match_a_new_line() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "\n" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "." ] ) ] ] .
        "#,
        "xsd:pattern construct read differently by HermiT",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn a_digit_escape_matches_a_digit() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "5" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "\\d" ] ) ] ] .
        "#,
        "xsd:pattern construct read differently by HermiT",
        Hermit::Consistent(&["A"]),
    );
}

/// HermiT: consistent.
#[test]
fn a_digit_escape_does_not_match_the_letter_d() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "d" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "\\d" ] ) ] ] .
        "#,
        "xsd:pattern construct read differently by HermiT",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn a_digit_escape_matches_an_arabic_indic_digit() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "٣" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "\\d" ] ) ] ] .
        "#,
        "xsd:pattern construct read differently by HermiT",
        Hermit::Consistent(&["A"]),
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn a_word_escape_matches_an_accented_letter() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "é" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "\\w" ] ) ] ] .
        "#,
        "xsd:pattern construct read differently by HermiT",
        Hermit::Consistent(&["A"]),
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn a_space_escape_matches_a_tab() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "\t" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "\\s" ] ) ] ] .
        "#,
        "xsd:pattern construct read differently by HermiT",
        Hermit::Consistent(&["A"]),
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn an_ampersand_is_an_ordinary_character() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "a&b" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "a&b" ] ) ] ] .
        "#,
        "xsd:pattern construct read differently by HermiT",
        Hermit::Consistent(&["A"]),
    );
}

/// HermiT: consistent.
#[test]
fn a_tilde_is_an_ordinary_character() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "~a" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "~a" ] ) ] ] .
        "#,
        "xsd:pattern construct read differently by HermiT",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: consistent.
#[test]
fn an_at_sign_is_an_ordinary_character() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "@" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "@" ] ) ] ] .
        "#,
        "xsd:pattern construct read differently by HermiT",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn a_hash_is_an_ordinary_character() {
    flagged(
        r##"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "#" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "#" ] ) ] ] .
        "##,
        "xsd:pattern construct read differently by HermiT",
        Hermit::Consistent(&["A"]),
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn angle_brackets_are_ordinary_characters() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "<1-2>" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "<1-2>" ] ) ] ] .
        "#,
        "xsd:pattern construct read differently by HermiT",
        Hermit::Consistent(&["A"]),
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn a_quote_is_an_ordinary_character() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( '"a"' ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern '"a"' ] ) ] ] .
        "#,
        "xsd:pattern construct read differently by HermiT",
        Hermit::Consistent(&["A"]),
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn a_dot_matches_an_astral_character() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "😀" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "." ] ) ] ] .
        "#,
        "xsd:pattern construct read differently by HermiT",
        Hermit::Consistent(&["A"]),
    );
}

/// HermiT: consistent.
#[test]
fn a_negated_class_matches_other_characters() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "z" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "[^a-c]" ] ) ] ] .
        "#,
        "xsd:pattern construct read differently by HermiT",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn an_escaped_dot_is_a_dot() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "x" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "\\." ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn a_pattern_on_a_uri_tests_its_string() {
    let v = flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "ftp://x"^^xsd:anyURI ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:anyURI ; owl:withRestrictions ( [ xsd:pattern "http:.*" ] ) ] ] .
        "#,
        "xsd:pattern construct read differently by HermiT",
        Hermit::Consistent(&["A"]),
    );
    assert_eq!(unsat(&v), set(&["A"]), "{v}");
}

/// HermiT: refuses the file (UnsupportedFacetException).
#[test]
fn a_category_escape_is_refused_by_hermit() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "A" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "\\p{Lu}" ] ) ] ] .
        "#,
        "xsd:pattern construct read differently by HermiT",
        Hermit::Refused("UnsupportedFacetException"),
    );
}

/// HermiT: consistent. Lengths that are multiples of 67 and of 71 are
/// multiples of 4757, past the automaton allowance, so the run stops
/// undecided, as when a budget is spent.
#[test]
fn a_meet_of_two_patterns_past_the_allowance_stops_the_run() {
    stops(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:intersectionOf ( [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "([ab]{67})*" ] ) ] [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "([ab]{71})*" ] ) ] ) ] ] .
        :a a owl:NamedIndividual .
        :a a :A .
        "#,
        Hermit::Consistent(&[]),
    );
}

/// HermiT: `A` unsatisfiable. Its automaton needs 8,192 states, past the
/// allowance, so the pattern is dropped: every string in `up`, none in `lo`.
#[test]
fn a_pattern_past_the_allowance_is_reported() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "bbbbbbbbbbbbb" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "[ab]*a[ab]{12}" ] ) ] ] .
        "#,
        "xsd:pattern beyond the automaton allowance",
        Hermit::Consistent(&["A"]),
    );
}

/// HermiT: refuses the file (UnsupportedFacetException).
#[test]
fn a_malformed_pattern_is_refused() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "(a" ] ) ] ] .
        "#,
        "facet value outside the facet space",
        Hermit::Refused("UnsupportedFacetException"),
    );
}

/// HermiT: consistent.
#[test]
fn a_pattern_matches_a_tagged_string() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "ab"@en ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ xsd:pattern "a." ] ) ] ] .
        "#,
        "xsd:pattern construct read differently by HermiT",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn a_pattern_tests_the_string_of_a_tagged_literal() {
    let v = flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "b"@en ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ xsd:pattern "a." ] ) ] ] .
        "#,
        "xsd:pattern construct read differently by HermiT",
        Hermit::Consistent(&["A"]),
    );
    assert_eq!(unsat(&v), set(&["A"]), "{v}");
}

/// HermiT: consistent, `A` satisfiable.
#[test]
fn a_dollar_is_an_ordinary_character() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "a$" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "a$" ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: consistent, `A` satisfiable. `aa` and `aaa`.
#[test]
fn an_open_repeat_counts_its_strings() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:intersectionOf ( [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "a{2,}" ] ) ] [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:maxLength 3 ] ) ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn an_open_repeat_has_no_third_string() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "3"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:intersectionOf ( [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "a{2,}" ] ) ] [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:maxLength 3 ] ) ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: consistent. brics reads `\n` as the letter `n`.
#[test]
fn an_escaped_n_is_a_line_feed() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "n" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "\\n" ] ) ] ] .
        "#,
        "xsd:pattern construct read differently by HermiT",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: consistent.
#[test]
fn a_pattern_on_uris_matches_a_uri() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "http://x"^^xsd:anyURI ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:anyURI ; owl:withRestrictions ( [ xsd:pattern "http:.*" ] ) ] ] .
        "#,
        "xsd:pattern construct read differently by HermiT",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn a_pattern_on_strings_holds_no_uri() {
    let v = flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "http://x"^^xsd:anyURI ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "http:.*" ] ) ] ] .
        "#,
        "xsd:pattern construct read differently by HermiT",
        Hermit::Consistent(&["A"]),
    );
    assert_eq!(unsat(&v), set(&["A"]), "{v}");
}

/// HermiT: `A` unsatisfiable.
#[test]
fn the_empty_pattern_matches_the_empty_string_only() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "" ] ) ] ] .
        "#,
        &["A"],
    );
}

// ── 20. String datatypes defined by a pattern ────────────────────────────

/// HermiT: `A` unsatisfiable.
#[test]
fn a_colon_is_not_in_an_ncname() {
    let v = flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "a:b" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom xsd:NCName ] .
        "#,
        "string datatype defined by a pattern",
        Hermit::Consistent(&["A"]),
    );
    assert_eq!(unsat(&v), set(&["A"]), "{v}");
}

/// HermiT: consistent.
#[test]
fn a_colon_is_in_a_name() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "a:b" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom xsd:Name ] .
        "#,
        "string datatype defined by a pattern",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: consistent.
#[test]
fn a_normalized_string_has_no_tab() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "a\tb" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom xsd:normalizedString ] .
        "#,
        "string datatype defined by a pattern",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: consistent.
#[test]
fn a_token_has_no_tab() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "a\tb" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom xsd:token ] .
        "#,
        "string datatype defined by a pattern",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: consistent.
#[test]
fn a_language_tag_is_a_language() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "en-GB" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom xsd:language ] .
        "#,
        "string datatype defined by a pattern",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn an_underscore_is_not_in_a_language() {
    let v = flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "en_GB" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom xsd:language ] .
        "#,
        "string datatype defined by a pattern",
        Hermit::Consistent(&["A"]),
    );
    assert_eq!(unsat(&v), set(&["A"]), "{v}");
}

/// HermiT: `A` unsatisfiable.
#[test]
fn a_space_is_not_in_an_nmtoken() {
    let v = flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "a b" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom xsd:NMTOKEN ] .
        "#,
        "string datatype defined by a pattern",
        Hermit::Consistent(&["A"]),
    );
    assert_eq!(unsat(&v), set(&["A"]), "{v}");
}

/// HermiT: `A` unsatisfiable.
#[test]
fn no_language_has_length_nine_in_one_subtag() {
    let v = flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "abcdefghi" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom xsd:language ] .
        "#,
        "string datatype defined by a pattern",
        Hermit::Consistent(&["A"]),
    );
    assert_eq!(unsat(&v), set(&["A"]), "{v}");
}

/// HermiT refuses `" a "^^xsd:token`, whose value by the specification is `a`.
#[test]
fn a_padded_token_literal_is_read_both_ways() {
    flagged(
        r#"
        :p a owl:DatatypeProperty , owl:FunctionalProperty .
        :a a owl:NamedIndividual ; :p " a "^^xsd:token ; :p "a" .
        "#,
        "literal of a string datatype defined by a pattern",
        Hermit::Refused("MalformedLiteralException"),
    );
}

/// HermiT: consistent.
#[test]
fn the_complement_of_ncname_holds_a_space() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "a b" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:datatypeComplementOf xsd:NCName ] ] .
        "#,
        "string datatype defined by a pattern",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: consistent.
#[test]
fn an_nmtoken_may_start_with_a_digit() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "1a" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom xsd:NMTOKEN ] .
        "#,
        "string datatype defined by a pattern",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn a_name_may_not_start_with_a_digit() {
    let v = flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "1a" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom xsd:Name ] .
        "#,
        "string datatype defined by a pattern",
        Hermit::Consistent(&["A"]),
    );
    assert_eq!(unsat(&v), set(&["A"]), "{v}");
}

/// HermiT: `A` unsatisfiable. `Ĳ` is a name start character in XML 1.0 (fifth
/// edition) and not in the fourth, which brics follows.
#[test]
fn a_name_character_of_the_fifth_edition_only() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "Ĳ" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom xsd:Name ] .
        "#,
        "string datatype defined by a pattern",
        Hermit::Consistent(&["A"]),
    );
}

/// HermiT: consistent. brics allows spaces at both ends of `xsd:Name`.
#[test]
fn a_padded_name_is_a_name_to_hermit() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( " a" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom xsd:Name ] .
        "#,
        "string datatype defined by a pattern",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: consistent.
#[test]
fn a_padded_language_value_is_a_language_to_hermit() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( " en" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom xsd:language ] .
        "#,
        "string datatype defined by a pattern",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn an_ncname_outside_the_plane_is_none_to_hermit() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "a𐀀" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom xsd:NCName ] .
        "#,
        "string datatype defined by a pattern",
        Hermit::Consistent(&["A"]),
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn a_token_outside_the_plane_is_none_to_hermit() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "a😀" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom xsd:token ] .
        "#,
        "string datatype defined by a pattern",
        Hermit::Consistent(&["A"]),
    );
}

/// HermiT: consistent.
#[test]
fn a_restricted_normalized_string_holds_a_tab_to_hermit() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "a\tb" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:normalizedString ; owl:withRestrictions ( [ xsd:maxLength 5 ] ) ] ] .
        "#,
        "string datatype defined by a pattern",
        Hermit::Consistent(&[]),
    );
}

// ── 21. Characters outside the Basic Multilingual Plane ──────────────────

/// HermiT: consistent. brics matches the character as two UTF-16 units.
#[test]
fn two_dots_hold_one_character_outside_the_plane_to_hermit() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "😀" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern ".." ] ) ] ] .
        "#,
        "xsd:pattern construct read differently by HermiT",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: consistent, `A` satisfiable. The three classes hold every character
/// of the plane, so what is left of length one lies outside it.
#[test]
fn a_character_outside_the_plane_has_length_one() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:intersectionOf ( [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:length 1 ] ) ] [ a rdfs:Datatype ; owl:datatypeComplementOf [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "[ -퟿]" ] ) ] ] [ a rdfs:Datatype ; owl:datatypeComplementOf [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "[-�]" ] ) ] ] [ a rdfs:Datatype ; owl:datatypeComplementOf [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "[\t\n\r]" ] ) ] ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable. Outside `[ -�]` the plane has only tab, line
/// feed and carriage return.
#[test]
fn a_negated_class_holds_three_characters_of_the_plane_to_hermit() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "4"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "[^ -�]" ] ) ] ] .
        "#,
        "xsd:pattern construct read differently by HermiT",
        Hermit::Consistent(&["A"]),
    );
}

/// HermiT: consistent. By the specification nothing is left; brics matches a
/// character outside the plane with the two ranges.
#[test]
fn two_wide_ranges_hold_a_character_outside_the_plane_to_hermit() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:intersectionOf ( [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "[ -�]{2}" ] ) ] [ a rdfs:Datatype ; owl:datatypeComplementOf [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "[ -퟿][ -�]" ] ) ] ] [ a rdfs:Datatype ; owl:datatypeComplementOf [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "[-�][ -�]" ] ) ] ] ) ] ] .
        "#,
        "xsd:pattern construct read differently by HermiT",
        Hermit::Consistent(&[]),
    );
}

// ── 22. Language ranges ──────────────────────────────────────────────────

/// HermiT: consistent, `A` satisfiable. `en` matches `en-GB`.
#[test]
fn a_language_range_admits_a_sub_tag() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ rdf:langRange "en" ] ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "x"@en-GB ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: consistent, `A` satisfiable.
#[test]
fn a_language_range_ignores_case() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "x"@en ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ rdf:langRange "EN" ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: `A` unsatisfiable. `en` does not match `eng`.
#[test]
fn a_language_range_is_a_prefix_of_whole_sub_tags() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "x"@eng ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ rdf:langRange "en" ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn the_wildcard_range_needs_a_tag() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "x" ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ rdf:langRange "*" ] ) ] ] .
        "#,
        &["A"],
    );
}

/// HermiT: consistent, `A` satisfiable.
#[test]
fn the_wildcard_range_admits_any_tag() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "x"@fr ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ rdf:langRange "*" ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: consistent.
#[test]
fn two_ranges_meet_in_the_longer() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:intersectionOf ( [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ rdf:langRange "en" ] ) ] [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ rdf:langRange "en-GB" ] ) ] [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ xsd:length 0 ] ) ] ) ] ] .
        "#,
        "rdf:langRange with more than one sub-tag",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: consistent. Under `en` and not `en-GB`, the empty string has
/// infinitely many tags (`en`, `en-US`, ...).
#[test]
fn a_range_and_its_complement_with_a_length_count() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onDataRange [ a rdfs:Datatype ; owl:intersectionOf ( [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ rdf:langRange "en" ] ) ] [ a rdfs:Datatype ; owl:datatypeComplementOf [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ rdf:langRange "en-GB" ] ) ] ] [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ xsd:length 0 ] ) ] ) ] ] .
        "#,
        "rdf:langRange with more than one sub-tag",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: `A` unsatisfiable. Extended filtering (RFC 4647, Section 3.3.2)
/// matches `de-DE` to `de-Latn-DE`; HermiT filters by prefix.
#[test]
fn an_extended_range_skips_a_script_sub_tag() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "x"@de-Latn-DE ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ rdf:langRange "de-DE" ] ) ] ] .
        "#,
        "rdf:langRange with more than one sub-tag",
        Hermit::Consistent(&["A"]),
    );
}

/// HermiT: consistent.
#[test]
fn a_longer_range_admits_a_longer_tag() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "x"@de-DE-1996 ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ rdf:langRange "de-DE" ] ) ] ] .
        "#,
        "rdf:langRange with more than one sub-tag",
        Hermit::Consistent(&[]),
    );
}

/// HermiT: `A` unsatisfiable.
#[test]
fn a_wildcard_inside_a_range() {
    flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( "x"@de-Latn-DE ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ rdf:langRange "de-*-DE" ] ) ] ] .
        "#,
        "rdf:langRange with more than one sub-tag",
        Hermit::Consistent(&["A"]),
    );
}

// ── 23. rdf:PlainLiteral beside a pattern or a language range ────────────

// HermiT finds no value on a data node that holds the whole of
// rdf:PlainLiteral, or a restriction of it by length alone, together with a
// pattern or language range or the complement of one, where the
// specification finds some. In every case checked HermiT found fewer values
// there, never more, so the run keeps the specification's reading, which
// finds every clash HermiT finds there, and reports the ranges.

/// HermiT: `A` unsatisfiable. The specification finds `"x"@en`.
#[test]
fn the_whole_of_plain_literal_beside_a_language_range_is_reported() {
    let v = flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom rdf:PlainLiteral ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ rdf:langRange "en" ] ) ] ] .
        "#,
        "pattern or language range beside rdf:PlainLiteral",
        Hermit::Consistent(&["A"]),
    );
    assert!(unsat(&v).is_empty(), "{v}");
}

/// HermiT: `A` unsatisfiable. The specification finds `"x"`.
#[test]
fn the_whole_of_plain_literal_beside_the_complement_of_a_language_range_is_reported() {
    let v = flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom rdf:PlainLiteral ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:datatypeComplementOf [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ rdf:langRange "en" ] ) ] ] ] .
        "#,
        "pattern or language range beside rdf:PlainLiteral",
        Hermit::Consistent(&["A"]),
    );
    assert!(unsat(&v).is_empty(), "{v}");
}

/// HermiT: `A` unsatisfiable. The specification finds `"x"`.
#[test]
fn a_length_range_of_plain_literal_beside_a_pattern_is_reported() {
    let v = flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ xsd:maxLength 3 ] ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ xsd:pattern "x" ] ) ] ] .
        "#,
        "pattern or language range beside rdf:PlainLiteral",
        Hermit::Consistent(&["A"]),
    );
    assert!(unsat(&v).is_empty(), "{v}");
}

/// HermiT: `A` unsatisfiable. The specification finds `"y"`.
#[test]
fn the_whole_of_plain_literal_beside_the_complement_of_a_string_pattern_is_reported() {
    let v = flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom rdf:PlainLiteral ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:datatypeComplementOf [ a rdfs:Datatype ; owl:onDatatype xsd:string ; owl:withRestrictions ( [ xsd:pattern "x" ] ) ] ] ] .
        "#,
        "pattern or language range beside rdf:PlainLiteral",
        Hermit::Consistent(&["A"]),
    );
    assert!(unsat(&v).is_empty(), "{v}");
}

/// HermiT: `A` unsatisfiable. The specification finds `"x"@en`.
#[test]
fn a_datatype_equal_to_plain_literal_beside_a_language_range_is_reported() {
    let v = flagged(
        r#"
        :p a owl:DatatypeProperty .
        :D a rdfs:Datatype ; owl:equivalentClass rdf:PlainLiteral .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom :D ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ rdf:langRange "en" ] ) ] ] .
        "#,
        "pattern or language range beside rdf:PlainLiteral",
        Hermit::Consistent(&["A"]),
    );
    assert!(unsat(&v).is_empty(), "{v}");
}

/// HermiT: `A` unsatisfiable, as the specification has it: a string has
/// no tag.
#[test]
fn a_clash_both_readings_find_beside_plain_literal_stands() {
    let v = flagged(
        r#"
        :p a owl:DatatypeProperty .
        :q a owl:DatatypeProperty ; rdfs:range rdf:PlainLiteral .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:string ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ rdf:langRange "en" ] ) ] ] .
        "#,
        "pattern or language range beside rdf:PlainLiteral",
        Hermit::Consistent(&["A"]),
    );
    assert_eq!(unsat(&v), set(&["A"]), "{v}");
}

/// HermiT: inconsistent. The specification finds a model with `"x"@en`.
#[test]
fn an_individual_beside_plain_literal_and_a_language_range_is_reported() {
    let v = flagged(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom rdf:PlainLiteral ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ rdf:langRange "en" ] ) ] ] .
        :a a :A ; :p "x"@en .
        "#,
        "pattern or language range beside rdf:PlainLiteral",
        Hermit::Inconsistent,
    );
    assert_ne!(v["consistent"], false, "{v}");
}

/// HermiT: consistent, `A` satisfiable.
#[test]
fn a_restriction_with_a_language_range_and_a_length_is_no_whole_plain_literal() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ xsd:length 1 ] [ rdf:langRange "en" ] ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ xsd:pattern "x" ] ) ] ] .
        "#,
        &[],
    );
}

/// HermiT: consistent, `A` satisfiable.
#[test]
fn a_length_range_beside_the_whole_of_plain_literal_is_not_reported() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype rdf:PlainLiteral ; owl:withRestrictions ( [ xsd:length 1 ] ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom rdf:PlainLiteral ] .
        "#,
        &[],
    );
}

/// HermiT: consistent, `A` satisfiable.
#[test]
fn a_uri_pattern_beside_plain_literal_is_not_reported() {
    classes(
        r#"
        :p a owl:DatatypeProperty .
        :q a owl:DatatypeProperty ; rdfs:range rdf:PlainLiteral .
        :A a owl:Class ;
            rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:anyURI ; owl:withRestrictions ( [ xsd:pattern "http:[a-z]*" ] ) ] ] ,
                [ a owl:Restriction ; owl:onProperty :p ; owl:allValuesFrom xsd:anyURI ] .
        "#,
        &[],
    );
}
