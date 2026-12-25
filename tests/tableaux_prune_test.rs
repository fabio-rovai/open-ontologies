// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! A ≤ merge deletes the generated nodes below the node it removes.
//!
//! When the ≤-rule merged a generated node into a root, the node's own
//! successors stayed in the graph and hung from the root. On `owl2-1-692`,
//! from the HermiT differential (`tools/dl_differential.py --gen-owl2 2000
//! --seed 1`), an inverse-functional bound on the root then met the old
//! node's successor, merged it in, met that one's successor, and went on to
//! the depth cap: a hundred merges of one shape, and the ABox check gave up.
//! The SHIQ ≤-rule of Horrocks, Sattler and Tobies deletes that subtree
//! (Prune, in their SHIQ calculus with individuals), and the merged node's
//! labels, now on the survivor, grow what is still needed.
//!
//! Each run here has a step budget per tableau far above what it needs with
//! pruning and a wall-clock guard. Every expected answer was produced by
//! HermiT 1.4.3.456 (OWL API 4.5.29), run on 2026-12-23 over the same Turtle
//! through `benchmark/reasoner/JavaReasoner.java`.

use open_ontologies::graph::GraphStore;
use open_ontologies::reason::Reasoner;
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// The budgets are process-wide settings, so the tests take turns.
static LOCK: Mutex<()> = Mutex::new(());

const PREFIXES: &str = r#"
@prefix g: <http://oo-dl-differential.invalid/gen#> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
"#;

/// Steps per tableau. The runs below need far fewer with pruning.
const BUDGET: usize = 200_000;

/// The whole `owl-dl` run of `body`, clocks off, under `BUDGET` steps per
/// tableau, given up after 60 s.
fn owl_dl(body: &str) -> serde_json::Value {
    let _guard: MutexGuard<'static, ()> = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    open_ontologies::runtime::set_tableaux_test_timeout_ms(0);
    open_ontologies::runtime::set_classify_timeout_ms(0);
    open_ontologies::runtime::set_tableaux_max_steps(BUDGET);
    let store = Arc::new(GraphStore::new());
    store
        .load_turtle(&format!("{PREFIXES}{body}"), None)
        .unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(Reasoner::run(&store, "owl-dl", false).unwrap());
    });
    let out = rx.recv_timeout(Duration::from_secs(60));
    open_ontologies::runtime::set_tableaux_max_steps(0);
    let out = out.expect("the run was still going after 60 s");
    serde_json::from_str(&out).unwrap()
}

fn g(name: &str) -> String {
    format!("<http://oo-dl-differential.invalid/gen#{name}>")
}

/// Whether the classification puts `sub` under `sup`.
fn subsumed(v: &serde_json::Value, sub: &str, sup: &str) -> bool {
    v["classification"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["class"].as_str() == Some(&g(sub)))
        .flat_map(|c| c["superclasses"].as_array().unwrap().iter())
        .any(|s| s.as_str() == Some(&g(sup)))
}

/// Every phase finished: no budget stopped any of them.
fn finished(v: &serde_json::Value) {
    assert_eq!(v["budget_exhausted_in"], serde_json::json!([]), "{v}");
    assert_eq!(v["search_finished"], true, "{v}");
    assert_eq!(v["abox"]["undecided"], false, "{v}");
}

/// `owl2-1-692` without the two axioms the engine did not model when the
/// case was found (an `owl:AsymmetricProperty` and a bound on an
/// `owl:oneOf`). `a1 r0 a1`, `a1 r1 a0`, `r0 ⊑ r1` and `r1` functional make
/// `a0` and `a1` one element; `C1 ≡ ∃r0⁻.C1` gives it a generated `r0⁻`
/// successor, and `r0` inverse functional merges that successor into it.
/// HermiT: consistent, with `C3 ⊑ C1`.
#[test]
fn owl2_1_692_without_its_unmodelled_axioms_is_consistent() {
    let v = owl_dl(
        r#"
        <http://oo-dl-differential.invalid/gen/ontology> a owl:Ontology .
        g:C0 a owl:Class .
        g:C1 a owl:Class .
        g:C3 a owl:Class .
        g:r0 a owl:ObjectProperty .
        g:r1 a owl:ObjectProperty .
        g:a0 a owl:NamedIndividual .
        g:a1 a owl:NamedIndividual .
        g:r0 rdfs:subPropertyOf g:r1 .
        g:r0 a owl:InverseFunctionalProperty .
        g:r1 a owl:FunctionalProperty .
        g:C1 owl:equivalentClass [ a owl:Restriction ; owl:onProperty [ owl:inverseOf g:r0 ] ; owl:someValuesFrom g:C1 ] .
        g:C3 rdfs:subClassOf g:C1 .
        g:a0 a [ a owl:Class ; owl:intersectionOf ( g:C3 g:C1 ) ] .
        g:a1 a g:C0 .
        g:a1 g:r0 g:a1 .
        g:a1 g:r1 g:a0 .
        "#,
    );
    finished(&v);
    assert_eq!(v["consistent"], true, "{v}");
    assert_eq!(v["complete"], true, "{v}");
    assert!(subsumed(&v, "C3", "C1"), "HermiT: g:C3 ⊑ g:C1; engine: {v}");
}

/// `owl2-1-692` as generated. HermiT: inconsistent, since `a1 r0 a1` and
/// `r0 ⊑ r1` relate `a1` to itself by the asymmetric `r1`. The engine reads
/// asymmetry now, as `r1` disjoint from its inverse, so it finds that clash
/// and the answer is complete. The `owl:oneOf` is read as nominals. Neither
/// is reported.
#[test]
fn owl2_1_692_as_generated_finishes_and_is_inconsistent() {
    let v = owl_dl(
        r#"
        <http://oo-dl-differential.invalid/gen/ontology> a owl:Ontology .
        g:C0 a owl:Class .
        g:C1 a owl:Class .
        g:C3 a owl:Class .
        g:r0 a owl:ObjectProperty .
        g:r1 a owl:ObjectProperty .
        g:a0 a owl:NamedIndividual .
        g:a1 a owl:NamedIndividual .
        g:r0 rdfs:subPropertyOf g:r1 .
        g:r0 a owl:InverseFunctionalProperty .
        g:r1 a owl:FunctionalProperty .
        g:C1 owl:equivalentClass [ a owl:Restriction ; owl:onProperty [ owl:inverseOf g:r0 ] ; owl:someValuesFrom g:C1 ] .
        g:C3 rdfs:subClassOf g:C1 .
        g:a0 a [ a owl:Class ; owl:intersectionOf ( g:C3 g:C1 ) ] .
        g:a1 a g:C0 .
        g:a1 g:r0 g:a1 .
        g:a1 g:r1 g:a0 .
        g:r1 a owl:AsymmetricProperty .
        [ a owl:Class ; owl:oneOf ( g:a0 g:a1 ) ] rdfs:subClassOf [ a owl:Restriction ; owl:onProperty g:r0 ; owl:maxCardinality "1"^^xsd:nonNegativeInteger ] .
        "#,
    );
    finished(&v);
    assert_eq!(v["consistent"], false, "{v}");
    assert_eq!(v["complete"], true, "{v}");
    let reported: Vec<&str> = v["constructs_not_modelled"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|c| c["construct"].as_str())
        .collect();
    assert!(!reported.contains(&"owl:AsymmetricProperty"), "{v}");
    assert!(!reported.contains(&"owl:oneOf"), "{v}");
}

/// `shiq-1-176`, one of eight generated SHIQ cases the differential agreed
/// on before the fixes to the ≤- and ≥-rules and that then ran out of time,
/// with generated nodes that had successors of their own merged into the
/// individuals some two hundred times in one run. HermiT: consistent, with
/// `C1 ⊑ C3`.
#[test]
fn shiq_1_176_is_consistent() {
    let v = owl_dl(
        r#"
        <http://oo-dl-differential.invalid/gen/ontology> a owl:Ontology .
        g:C0 a owl:Class .
        g:C1 a owl:Class .
        g:C2 a owl:Class .
        g:C3 a owl:Class .
        g:r0 a owl:ObjectProperty .
        g:r1 a owl:ObjectProperty .
        g:r2 a owl:ObjectProperty .
        g:a0 a owl:NamedIndividual .
        g:a1 a owl:NamedIndividual .
        g:a2 a owl:NamedIndividual .
        g:r0 rdfs:subPropertyOf g:r1 .
        g:r1 rdfs:subPropertyOf g:r2 .
        g:r0 owl:inverseOf g:r1 .
        g:r0 a owl:FunctionalProperty .
        g:r1 a owl:FunctionalProperty .
        g:r0 rdfs:domain [ a owl:Restriction ; owl:onProperty g:r2 ; owl:minQualifiedCardinality "3"^^xsd:nonNegativeInteger ; owl:onClass g:C3 ] .
        g:C1 owl:equivalentClass [ a owl:Restriction ; owl:onProperty g:r0 ; owl:someValuesFrom owl:Thing ] .
        g:C1 rdfs:subClassOf g:C3 .
        g:C0 owl:disjointWith [ a owl:Class ; owl:intersectionOf ( g:C1 g:C0 ) ] .
        g:C3 rdfs:subClassOf [ a owl:Restriction ; owl:onProperty [ owl:inverseOf g:r2 ] ; owl:someValuesFrom g:C0 ] .
        g:C3 rdfs:subClassOf [ a owl:Restriction ; owl:onProperty g:r2 ; owl:qualifiedCardinality "1"^^xsd:nonNegativeInteger ; owl:onClass [ a owl:Restriction ; owl:onProperty g:r2 ; owl:qualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onClass [ a owl:Class ; owl:intersectionOf ( g:C3 g:C2 ) ] ] ] .
        g:a0 a g:C0 .
        g:a1 a [ a owl:Restriction ; owl:onProperty [ owl:inverseOf g:r0 ] ; owl:allValuesFrom g:C0 ] .
        g:a2 g:r0 g:a2 .
        "#,
    );
    finished(&v);
    assert_eq!(v["consistent"], true, "{v}");
    assert_eq!(v["complete"], true, "{v}");
    assert!(subsumed(&v, "C1", "C3"), "HermiT: g:C1 ⊑ g:C3; engine: {v}");
}
