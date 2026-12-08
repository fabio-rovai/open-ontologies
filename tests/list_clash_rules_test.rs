// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! #454: the four OWL 2 RL rules that read an RDF list and conclude `false`.
//!
//! `cax-adc`, `prp-adp`, `eq-diff2` and `eq-diff3` were listed in
//! `reason::CLASH_RULES_NOT_DETECTED`, so `owl:AllDisjointClasses`,
//! `owl:AllDisjointProperties` and `owl:AllDifferent` contradicted by the data
//! came back with no `inconsistency` at all, while the pairwise spelling of the
//! same axiom was caught. The detector reads the list now. The clash is this
//! engine's finding and stays UNCERTIFIABLE, because the refutation step format
//! cannot carry a list; the report says so per clash.

use open_ontologies::graph::GraphStore;
use open_ontologies::reason::{InferenceTarget, Reasoner};
use std::sync::Arc;

const PREFIXES: &str = "@prefix ex: <http://example.org/> .\n\
                        @prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
                        @prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .\n";

fn reason(ttl: &str, profile: &str) -> serde_json::Value {
    let g = Arc::new(GraphStore::new());
    g.load_turtle(&format!("{PREFIXES}{ttl}"), None).expect("fixture parses");
    let out = Reasoner::run_full(&g, profile, false, InferenceTarget::DefaultGraph, None)
        .expect("reason");
    serde_json::from_str(&out).expect("json")
}

fn assert_one_uncertifiable(r: &serde_json::Value, rule: &str) {
    let inc = &r["inconsistency"];
    assert_eq!(inc["found"], true, "{rule}: no inconsistency reported: {r}");
    assert_eq!(inc["clash_count"], 1, "{rule}: one contradiction, one clash: {inc}");
    assert_eq!(inc["by_rule"][rule], 1, "{inc}");
    assert_eq!(inc["clashes"][0]["certifiable"], false, "a list cannot be certified: {inc}");
    assert!(
        inc["uncertifiable_rules_found"].as_array().unwrap().iter().any(|x| x == rule),
        "{inc}"
    );
    assert!(
        !inc["rules_not_detected"].as_array().unwrap().iter().any(|x| x["rule"] == rule),
        "{rule} was found and is still listed as not looked for: {inc}"
    );
}

/// The issue's three cases, under both OWL-RL profiles it names.
#[test]
fn the_list_spellings_are_detected_as_the_pairwise_ones_are() {
    for profile in ["owl-rl", "owl-rl-ext"] {
        let r = reason(
            "ex:A a owl:Class . ex:B a owl:Class . ex:C a owl:Class .\n\
             [] a owl:AllDisjointClasses ; owl:members ( ex:A ex:B ex:C ) .\n\
             ex:x a ex:A, ex:B .",
            profile,
        );
        assert_one_uncertifiable(&r, "cax-adc");

        let r = reason(
            "[] a owl:AllDisjointProperties ; owl:members ( ex:p ex:q ) .\n\
             ex:x ex:p ex:y ; ex:q ex:y .",
            profile,
        );
        assert_one_uncertifiable(&r, "prp-adp");

        // eq-sym puts both directions of the owl:sameAs in the closure; the
        // pair is still one contradiction.
        let r = reason(
            "[] a owl:AllDifferent ; owl:distinctMembers ( ex:a ex:b ) .\n\
             ex:a owl:sameAs ex:b .",
            profile,
        );
        assert_one_uncertifiable(&r, "eq-diff3");

        let r = reason(
            "[] a owl:AllDifferent ; owl:members ( ex:a ex:b ) .\n\
             ex:a owl:sameAs ex:b .",
            profile,
        );
        assert_one_uncertifiable(&r, "eq-diff2");
    }
}

/// The objects of the `rdf:first` premises a clash cites, in the order cited,
/// which is the order of the list it read.
fn members_cited(clash: &serde_json::Value) -> Vec<String> {
    clash["premises"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| t[1].as_str().unwrap().ends_with("22-rdf-syntax-ns#first>"))
        .map(|t| t[2].as_str().unwrap().to_string())
        .collect()
}

fn ex(local: &str) -> String {
    format!("<http://example.org/{local}>")
}

/// A list is syntax, and is read from the triples the user wrote. Under
/// `owl-rl` eq-rep-o puts `cell rdf:first b` in the closure beside the asserted
/// `cell rdf:first a` whenever `a owl:sameAs b`, so a list read from the
/// CLOSURE has cells with two members. Reading one of them per cell either
/// loses the clash (both cells read the same member, and no reflexive
/// `owl:sameAs` is concluded to contradict) or cites a list nobody wrote.
#[test]
fn a_list_is_read_from_the_asserted_triples_not_the_closure() {
    for profile in ["owl-rl", "owl-rl-ext"] {
        // Two members of one AllDifferent are the same individual. Each of
        // their cells holds both of them in the closure.
        let r = reason(
            "[] a owl:AllDifferent ; owl:members ( ex:a ex:b ex:c ) .\n\
             ex:a owl:sameAs ex:b .",
            profile,
        );
        assert_one_uncertifiable(&r, "eq-diff2");
        let clash = &r["inconsistency"]["clashes"][0];
        assert_eq!(members_cited(clash), [ex("a"), ex("b"), ex("c")], "{clash}");

        // Two members of one AllDisjointClasses are the same class, so an
        // instance of one is an instance of both.
        let r = reason(
            "[] a owl:AllDisjointClasses ; owl:members ( ex:A ex:B ex:C ) .\n\
             ex:A owl:sameAs ex:B .\n\
             ex:x a ex:A .",
            profile,
        );
        assert_one_uncertifiable(&r, "cax-adc");
        let clash = &r["inconsistency"]["clashes"][0];
        assert_eq!(members_cited(clash), [ex("A"), ex("B"), ex("C")], "{clash}");

        // A member class is the same as an IRI outside the list. The clash is
        // real (`x` is in A and in B), and it is the asserted list A, B that
        // states it, not a list with the alias in A's place. Several spellings
        // of the alias, because which of a cell's two closure members a
        // one-per-cell index kept depended on their interned order.
        for alias in ["A0", "Alias", "Z", "a", "zz"] {
            let r = reason(
                &format!(
                    "[] a owl:AllDisjointClasses ; owl:members ( ex:A ex:B ) .\n\
                     ex:A owl:sameAs ex:{alias} .\n\
                     ex:x a ex:A, ex:B ."
                ),
                profile,
            );
            assert_one_uncertifiable(&r, "cax-adc");
            let clash = &r["inconsistency"]["clashes"][0];
            assert_eq!(members_cited(clash), [ex("A"), ex("B")], "{alias}: {clash}");
        }
    }
}

/// A list that loops states no members, so it supports no clash, and reading
/// it must terminate.
#[test]
fn a_malformed_list_supports_no_clash() {
    let r = reason(
        "ex:x a owl:AllDisjointClasses ; owl:members ex:l1 .\n\
         ex:l1 rdf:first ex:A ; rdf:rest ex:l2 .\n\
         ex:l2 rdf:first ex:B ; rdf:rest ex:l1 .\n\
         ex:i a ex:A, ex:B .",
        "owl-rl",
    );
    assert!(r.get("inconsistency").is_none(), "a cyclic list has no members: {r}");
}
