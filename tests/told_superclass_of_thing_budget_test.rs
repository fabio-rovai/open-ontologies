// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! **A superclass of `owl:Thing` is reported above every class when the
//! subsumption sweep is cut short.**
//!
//! `owl:Thing ⊑ Top` is absorbed as a GCI and defines no class, so the told
//! closure never put `Top` above anything. The pairs `A ⊑ Top` came only from
//! the sweep, and a run whose sweep was cut short lost the ones it had not
//! reached, although the file states them. On one ORE 2015 file whose 59
//! superclasses are all declared below `owl:Thing`, that was 7,771 classes
//! times 59.
//!
//! The fixture is a chain `C0 ⊑ … ⊑ C6` with `Ci ⊑ ∃r.(P ⊔ Ci)` on each link,
//! whose satisfiability tests do not fit a 1 ms phase budget, plus
//! `owl:Thing ⊑ Top`. Every class is satisfiable and every class is below
//! `Top`. One test, because it moves a process-wide budget setting.

use std::collections::BTreeSet;
use std::sync::Arc;

use open_ontologies::graph::GraphStore;
use open_ontologies::reason::Reasoner;
use open_ontologies::runtime;

const LINKS: usize = 7;

fn fixture() -> String {
    let mut ttl = String::from(
        "@prefix : <http://example.org/thing-below#> .\n\
         @prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
         @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n\
         :r a owl:ObjectProperty .\n:P a owl:Class .\n:Top a owl:Class .\n\
         owl:Thing rdfs:subClassOf :Top .\n",
    );
    for i in 0..LINKS {
        let next = if i + 1 < LINKS {
            format!(":C{} , ", i + 1)
        } else {
            String::new()
        };
        ttl.push_str(&format!(
            ":C{i} a owl:Class ; rdfs:subClassOf {next}[ a owl:Restriction ; owl:onProperty :r ; \
             owl:someValuesFrom [ a owl:Class ; owl:unionOf ( :P :C{i} ) ] ] .\n"
        ));
    }
    ttl
}

#[test]
fn every_class_is_below_a_superclass_of_owl_thing_when_the_sweep_is_cut_short() {
    let store = Arc::new(GraphStore::new());
    store.load_turtle(&fixture(), None).unwrap();

    let restore = runtime::tableaux_test_timeout_ms().unwrap_or(0) as usize;
    runtime::set_tableaux_test_timeout_ms(1);
    let out = Reasoner::run(&store, "owl-dl", false);
    runtime::set_tableaux_test_timeout_ms(restore);
    let v: serde_json::Value = serde_json::from_str(&out.unwrap()).unwrap();

    let below_top: BTreeSet<String> = v["classification"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| {
            row["superclasses"].as_array().is_some_and(|s| {
                s.iter()
                    .any(|x| x == "<http://example.org/thing-below#Top>")
            })
        })
        .filter_map(|row| row["class"].as_str().map(str::to_string))
        .collect();
    let mut expected: BTreeSet<String> = (0..LINKS)
        .map(|i| format!("<http://example.org/thing-below#C{i}>"))
        .collect();
    expected.insert("<http://example.org/thing-below#P>".to_string());
    let context = format!(
        "complete={} cut_short={} budget_exhausted_in={}",
        v["complete"], v["subsumption_sweep_cut_short"], v["budget_exhausted_in"]
    );
    assert_eq!(
        below_top, expected,
        "owl:Thing ⊑ Top puts every class below Top, reached by the sweep or not: {context}"
    );
    // The run stopped early and must say so. A run that finished would have
    // found every pair through the sweep and would prove nothing here.
    assert_eq!(v["complete"], false, "{context}");
}
