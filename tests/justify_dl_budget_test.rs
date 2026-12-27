// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! An owl-dl justification under a budget that cannot be met says so.
//!
//! The step budget is process-wide, so this file holds one test and runs in
//! a process of its own. A step budget of one stops every satisfiability
//! test, and the answer must then be `undecided` naming that budget, never a
//! justification list and never `not_entailed`. With the budget lifted the
//! same question has its one justification, which shows the first answer
//! was the budget and not the ontology.

use open_ontologies::graph::GraphStore;
use open_ontologies::justify::{JustifyOptions, justify};
use std::sync::Arc;

const ONTOLOGY: &str = r#"
@prefix :     <http://example.org/budget#> .
@prefix owl:  <http://www.w3.org/2002/07/owl#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
:A rdfs:subClassOf :B , :C .
:B owl:disjointWith :C .
"#;

#[test]
fn a_step_budget_of_one_is_undecided_and_names_the_budget() {
    let g = GraphStore::new();
    g.load_turtle(ONTOLOGY, None).unwrap();
    let g = Arc::new(g);
    let target = "<http://example.org/budget#A> <http://www.w3.org/2000/01/rdf-schema#subClassOf> \
                  <http://www.w3.org/2002/07/owl#Nothing>";
    let opts = JustifyOptions {
        profile: "owl-dl".into(),
        ..Default::default()
    };

    let before = open_ontologies::runtime::tableaux_max_steps();
    open_ontologies::runtime::set_tableaux_max_steps(1);
    let starved = justify(&g, Some(target), false, None, &opts);
    open_ontologies::runtime::set_tableaux_max_steps(before.map(|n| n as usize).unwrap_or(0));
    let starved = starved.unwrap();
    assert_eq!(starved["status"], "undecided", "{starved:#}");
    assert_eq!(starved["undecided_by"], "step_budget", "{starved:#}");
    assert_eq!(starved["justification_count"], 0);
    assert!(starved["undecided_calls"].as_u64().unwrap() >= 1);
    assert!(starved.get("complete").is_none_or(|c| c == false));

    let fed = justify(&g, Some(target), false, None, &opts).unwrap();
    assert_eq!(fed["status"], "entailed", "{fed:#}");
    assert_eq!(fed["justification_count"], 1);
    assert_eq!(fed["complete"], true);
    assert_eq!(fed["undecided_calls"], 0);
}
