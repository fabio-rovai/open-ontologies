// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! A ≤ merge that clashes makes its two nodes distinct for the merges tried
//! after it.
//!
//! The ≤-rule branches over the pairs of neighbours it could merge. When a
//! bound of `≤1` meets seven neighbours, every order of the six merges that
//! put them in one node ends in the same node, and when that node clashes
//! the old search tried all of them: 1 x 3 x 6 x 10 x 15 x 21 = 56,700
//! leaves. A merge that clashed proves that its two nodes are different
//! elements, on the choice points of its clash, so every later alternative
//! now carries that inequality, and a sequence that would merge them again
//! clashes at its first step (semantic branching).
//!
//! The fixture: `f` is functional and `A` has seven `f`-successors, `Bi`
//! for i = 1..7. Each `Bi` has a `g`-successor in `Ci`, the `Ci` are
//! pairwise disjoint, and each `Bi` allows at most six `g`-successors. Any
//! six of the `Bi` merged are fine; all seven merged have seven distinct
//! `g`-successors under `≤6 g`. So `A` is unsatisfiable, and only the last
//! merge shows it.
//!
//! The expected answer was produced by HermiT 1.4.3.456 (OWL API 4.5.29),
//! run on 2026-12-23 over the same Turtle through
//! `benchmark/reasoner/JavaReasoner.java`: consistent, `A` unsatisfiable,
//! no other subsumption.

use open_ontologies::graph::GraphStore;
use open_ontologies::reason::Reasoner;
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;

const K: usize = 7;

/// Steps per tableau: far above what the search needs with semantic
/// branching, far below the 56,700 merge orders without it.
const BUDGET: usize = 20_000;

fn fixture() -> String {
    let mut ttl = String::from(
        "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
         @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n\
         @prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n\
         @prefix ex: <http://example.org/> .\n\
         ex:f a owl:ObjectProperty , owl:FunctionalProperty .\n\
         ex:g a owl:ObjectProperty .\n",
    );
    let mut somes = Vec::new();
    for i in 1..=K {
        ttl.push_str(&format!(
            "ex:B{i} a owl:Class ; rdfs:subClassOf \
             [ a owl:Restriction ; owl:onProperty ex:g ; owl:someValuesFrom ex:C{i} ] , \
             [ a owl:Restriction ; owl:onProperty ex:g ; owl:maxCardinality \"{}\"^^xsd:nonNegativeInteger ] .\n\
             ex:C{i} a owl:Class .\n",
            K - 1
        ));
        somes.push(format!("[ a owl:Restriction ; owl:onProperty ex:f ; owl:someValuesFrom ex:B{i} ]"));
    }
    let members: Vec<String> = (1..=K).map(|i| format!("ex:C{i}")).collect();
    ttl.push_str(&format!("[] a owl:AllDisjointClasses ; owl:members ( {} ) .\n", members.join(" ")));
    ttl.push_str(&format!("ex:A a owl:Class ; rdfs:subClassOf {} .\n", somes.join(" , ")));
    ttl
}

#[test]
fn seven_successors_under_a_functional_role_are_refuted_without_every_merge_order() {
    open_ontologies::runtime::set_tableaux_test_timeout_ms(0);
    open_ontologies::runtime::set_classify_timeout_ms(0);
    open_ontologies::runtime::set_tableaux_max_steps(BUDGET);
    let store = Arc::new(GraphStore::new());
    store.load_turtle(&fixture(), None).unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(Reasoner::run(&store, "owl-dl", false).unwrap());
    });
    let out = rx.recv_timeout(Duration::from_secs(60));
    open_ontologies::runtime::set_tableaux_max_steps(0);
    let v: serde_json::Value = serde_json::from_str(&out.expect("the run was still going after 60 s")).unwrap();

    // HermiT: consistent, and `A` unsatisfiable.
    assert_eq!(v["consistent"], true, "{v}");
    let unsat: Vec<&str> = v["unsatisfiable_classes"].as_array().unwrap().iter().map(|s| s.as_str().unwrap()).collect();
    assert_eq!(
        unsat,
        vec!["<http://example.org/A>"],
        "A must be refuted inside {BUDGET} steps; budget_exhausted_in={}",
        v["budget_exhausted_in"]
    );
    assert_eq!(v["search_finished"], true, "{}", v["budget_exhausted_in"]);
}
