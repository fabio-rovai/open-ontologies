// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! A SWRL rule is an axiom, and none of these readers reads one (#624).
//!
//! The ontology below is inconsistent because of its rule. Every reader that
//! leaves the rule out has to say so, or its answer reads as one about the
//! whole ontology.

use open_ontologies::graph::GraphStore;
use open_ontologies::tableaux::DlReasoner;
use std::sync::Arc;

const PREFIXES: &str = r#"
@prefix ex: <http://example.org/> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix swrl: <http://www.w3.org/2003/11/swrl#> .
"#;
const ONTOLOGY: &str = r#"
ex:A a owl:Class .
ex:B a owl:Class ; owl:disjointWith ex:A .
ex:a a owl:NamedIndividual , ex:A .
"#;
const RULE: &str = r#"
<urn:x> a swrl:Variable .
[] a swrl:Imp ;
  swrl:body ( [ a swrl:ClassAtom ; swrl:classPredicate ex:A ; swrl:argument1 <urn:x> ] ) ;
  swrl:head ( [ a swrl:ClassAtom ; swrl:classPredicate ex:B ; swrl:argument1 <urn:x> ] ) .
"#;

fn store(parts: &[&str]) -> Arc<GraphStore> {
    let store = Arc::new(GraphStore::new());
    store.load_turtle(&format!("{PREFIXES}{}", parts.concat()), None).unwrap();
    store
}

fn owl_dl(parts: &[&str]) -> serde_json::Value {
    serde_json::from_str(&DlReasoner::run(&store(parts), false).unwrap()).unwrap()
}

fn listed(report: &serde_json::Value, field: &str) -> Vec<(String, u64)> {
    let entries = report[field].as_array().unwrap();
    entries
        .iter()
        .filter(|e| e["construct"].as_str().unwrap().contains("SWRL"))
        .map(|e| (e["construct"].as_str().unwrap().to_string(), e["occurrences"].as_u64().unwrap()))
        .collect()
}

#[test]
fn owl_dl_lists_the_rules_and_withholds_consistent() {
    let with = owl_dl(&[ONTOLOGY, RULE]);
    assert_eq!(listed(&with, "constructs_not_modelled"), [("SWRL rule".to_string(), 1)]);
    assert_eq!(with["complete"], false);
    assert_eq!(with["consistent"], serde_json::Value::Null);

    let two = owl_dl(&[ONTOLOGY, RULE, RULE]);
    assert_eq!(listed(&two, "constructs_not_modelled"), [("SWRL rule".to_string(), 2)]);

    let without = owl_dl(&[ONTOLOGY]);
    assert_eq!(listed(&without, "constructs_not_modelled"), []);
    assert_eq!(without["complete"], true);
    assert_eq!(without["consistent"], true);
}

/// A rule only adds consequences, so a clash found without it stands.
#[test]
fn a_clash_found_without_the_rules_still_stands() {
    assert_eq!(owl_dl(&[ONTOLOGY, RULE, "ex:a a ex:B ."])["consistent"], false);
}

/// `rdf:type swrl:Imp` is what makes a rule in the RDF of SWRL, but a rule
/// that lacks it still states something nobody read.
#[test]
fn a_rule_without_its_type_is_listed_too() {
    let untyped = RULE.replace("[] a swrl:Imp ;", "[]");
    assert_ne!(untyped, RULE);
    let report = owl_dl(&[ONTOLOGY, &untyped]);
    assert_eq!(listed(&report, "constructs_not_modelled"), [("SWRL rule".to_string(), 1)]);
    assert_eq!(report["complete"], false);
}

#[test]
fn the_el_classifier_lists_the_rules() {
    let found = DlReasoner::unmodelled_constructs(&store(&[ONTOLOGY, RULE]));
    assert!(found.contains(&("SWRL rule".to_string(), 1)), "{found:?}");
}

#[test]
fn the_first_order_export_lists_the_rules() {
    let read = open_ontologies::tptp::read_graph(store(&[ONTOLOGY, RULE]).all_triples().unwrap());
    let rules: Vec<_> = read.dropped.iter().filter(|d| d.construct == "SWRL rule").collect();
    assert_eq!(rules.len(), 1, "{:?}", read.dropped.iter().map(|d| &d.construct).collect::<Vec<_>>());
    assert_eq!(rules[0].occurrences, 1);

    let read = open_ontologies::tptp::read_graph(store(&[ONTOLOGY]).all_triples().unwrap());
    assert!(read.dropped.iter().all(|d| d.construct != "SWRL rule"));
}
