// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! A run stops when its budget does.
//!
//! The step count and the clock are bounds on the whole run: one counter
//! shared by every branch of a tableau, and one deadline. Once either is
//! reached, every branch stops at its first step. The ⊔- and ≤-rules still
//! went on to their next alternative after a branch came back stopped, and
//! each alternative is a clone of the completion graph (and for a merge a
//! `merge_nodes`) before that first step, so the unwinding alone could
//! outlast the budget many times over. The two ontologies here are from the
//! HermiT differential (`tools/dl_differential.py --gen-owl2 2000 --seed 1`),
//! where both were killed at the driver's 300 s cap. With the default budget
//! (10 s a phase, 180 s for the run) the release build took 375 s on
//! `owl2-1-1945` and was still running at 400 s on `owl2-1-1121`; with the
//! fix it takes 31 s and 10 s.
//!
//! The tests use the step budget, which stops a run at the same place on
//! every machine. Under a budget of `N` steps a tableau has to stop at step
//! `N`: the ABox check of `owl2-1-1121` reports exactly `N`, and the whole
//! `owl-dl` run has to come back. Without the fix the ABox check takes 311
//! steps under a budget of 300. Before a ≤ merge deleted the subtree of the
//! node it removes, the unwinding was far longer, and both tests were still
//! running after 60 s, which is where `within` gives up on them.
//!
//! `owl2-1-1945` no longer reaches its budget. It uses `owl:topObjectProperty`,
//! which the engine read as an ordinary role when these runs were measured;
//! it is the universal property now, so every tableau runs with the
//! individuals, and their clash ends each one at once. Read with an ordinary
//! role `g:u` in its place, as it was then, it ran to its budget until a
//! merge deleted the subtree of the node it removes (see
//! `tableaux_prune_test.rs`), and now it is answered too. Two tests pin those
//! answers.
//!
//! What HermiT says, for the record: `owl2-1-1121` is consistent, and
//! `owl2-1-1945` is not, with the universal property or with `g:u`. The
//! answers on `owl2-1-1945` are asserted; the run on `owl2-1-1121` is cut
//! short by design.

use open_ontologies::graph::GraphStore;
use open_ontologies::reason::Reasoner;
use open_ontologies::tableaux::DlReasoner;
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// The budgets are process-wide settings, so the tests take turns.
static LOCK: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

const PREFIXES: &str = r#"
@prefix g: <http://oo-dl-differential.invalid/gen#> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
"#;

/// `owl2-1-1121`, 18 axioms, as generated.
const OWL2_1_1121: &str = r#"
<http://oo-dl-differential.invalid/gen/ontology> a owl:Ontology .
g:C0 a owl:Class .
g:C1 a owl:Class .
g:C2 a owl:Class .
g:C3 a owl:Class .
g:C4 a owl:Class .
g:r0 a owl:ObjectProperty .
g:r1 a owl:ObjectProperty .
g:a0 a owl:NamedIndividual .
g:a1 a owl:NamedIndividual .
g:a2 a owl:NamedIndividual .
g:r0 rdfs:subPropertyOf g:r1 .
[ a owl:Restriction ; owl:onProperty g:r0 ; owl:someValuesFrom [ a owl:Restriction ; owl:onProperty [ owl:inverseOf g:r1 ] ; owl:minCardinality "1"^^xsd:nonNegativeInteger ] ] rdfs:subClassOf [ a owl:Restriction ; owl:onProperty g:r1 ; owl:allValuesFrom [ a owl:Restriction ; owl:onProperty g:r0 ; owl:someValuesFrom [ a owl:Restriction ; owl:onProperty g:r0 ; owl:someValuesFrom g:C2 ] ] ] .
g:C1 owl:equivalentClass [ a owl:Class ; owl:unionOf ( [ a owl:Restriction ; owl:onProperty g:r1 ; owl:cardinality "1"^^xsd:nonNegativeInteger ] [ a owl:Class ; owl:unionOf ( g:C2 [ a owl:Restriction ; owl:onProperty [ owl:inverseOf g:r0 ] ; owl:someValuesFrom g:C0 ] ) ] ) ] .
g:C2 rdfs:subClassOf [ a owl:Restriction ; owl:onProperty g:r1 ; owl:someValuesFrom [ a owl:Restriction ; owl:onProperty g:r1 ; owl:allValuesFrom g:C4 ] ] .
g:C4 rdfs:subClassOf [ a owl:Restriction ; owl:onProperty g:r1 ; owl:someValuesFrom [ a owl:Restriction ; owl:onProperty g:r0 ; owl:allValuesFrom [ a owl:Class ; owl:complementOf g:C2 ] ] ] .
g:C3 rdfs:subClassOf [ a owl:Restriction ; owl:onProperty [ owl:inverseOf g:r1 ] ; owl:qualifiedCardinality "1"^^xsd:nonNegativeInteger ; owl:onClass g:C2 ] .
g:a0 a g:C3 .
g:a1 a g:C0 .
g:a2 g:r0 g:a1 .
g:a1 g:r0 g:a1 .
g:a2 g:r1 g:a0 .
[ a owl:Restriction ; owl:onProperty g:r0 ; owl:hasValue g:a0 ] rdfs:subClassOf g:C4 .
"#;

/// `owl2-1-1945`, 11 axioms, as generated.
const OWL2_1_1945: &str = r#"
<http://oo-dl-differential.invalid/gen/ontology> a owl:Ontology .
g:C1 a owl:Class .
g:C2 a owl:Class .
g:C3 a owl:Class .
g:C4 a owl:Class .
g:r0 a owl:ObjectProperty .
g:r1 a owl:ObjectProperty .
g:a0 a owl:NamedIndividual .
g:a1 a owl:NamedIndividual .
g:a2 a owl:NamedIndividual .
g:r1 owl:inverseOf g:r0 .
g:r1 a owl:InverseFunctionalProperty .
g:r0 rdfs:range g:C4 .
g:C3 owl:equivalentClass g:C1 .
g:C3 owl:equivalentClass [ a owl:Restriction ; owl:onProperty g:r0 ; owl:someValuesFrom [ a owl:Restriction ; owl:onProperty g:r0 ; owl:someValuesFrom [ a owl:Restriction ; owl:onProperty g:r1 ; owl:allValuesFrom g:C2 ] ] ] .
owl:Thing rdfs:subClassOf [ a owl:Restriction ; owl:onProperty g:r0 ; owl:someValuesFrom g:C1 ] .
g:C3 owl:equivalentClass [ a owl:Class ; owl:unionOf ( g:C1 g:C4 ) ] .
g:a0 a [ a owl:Restriction ; owl:onProperty g:r0 ; owl:minCardinality "2"^^xsd:nonNegativeInteger ] .
g:a1 a g:C1 .
g:a2 a [ a owl:Restriction ; owl:onProperty g:r1 ; owl:someValuesFrom g:C2 ] .
g:a2 g:r1 g:a2 .
g:C3 rdfs:subClassOf [ a owl:Restriction ; owl:onProperty owl:topObjectProperty ; owl:allValuesFrom [ a owl:Restriction ; owl:onProperty g:r1 ; owl:minCardinality "2"^^xsd:nonNegativeInteger ] ] .
"#;

fn store(body: &str) -> Arc<GraphStore> {
    let store = Arc::new(GraphStore::new());
    store
        .load_turtle(&format!("{PREFIXES}{body}"), None)
        .unwrap();
    store
}

/// Run `work` on its own thread and give up after `limit`. A run that does
/// not stop is the failure being tested for, so the test must not wait for
/// it; the thread is left behind and ends with the test process.
fn within<T: Send + 'static>(
    limit: Duration,
    what: &str,
    work: impl FnOnce() -> T + Send + 'static,
) -> T {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(work());
    });
    match rx.recv_timeout(limit) {
        Ok(v) => v,
        Err(_) => panic!("{what} was still running after {limit:?}"),
    }
}

/// The ABox check of `body` under a step budget of `BUDGET`, with the
/// clocks off.
const BUDGET: usize = 300;

fn abox_check_under_a_step_budget(body: &'static str, what: &str) {
    let _guard = lock();
    open_ontologies::runtime::set_tableaux_test_timeout_ms(0);
    open_ontologies::runtime::set_classify_timeout_ms(0);
    open_ontologies::runtime::set_tableaux_max_steps(BUDGET);
    let graph = store(body);
    let result = within(Duration::from_secs(60), what, move || {
        let abox = DlReasoner::from_graph(&graph).unwrap().check_abox();
        (abox.undecided, abox.stopped_by, abox.steps)
    });
    open_ontologies::runtime::set_tableaux_max_steps(0);
    let (undecided, stopped_by, steps) = result;
    assert!(
        undecided,
        "{what}: the check should be cut short by the step budget"
    );
    assert_eq!(stopped_by, Some("steps"), "{what}");
    assert_eq!(
        steps, BUDGET as u64,
        "{what}: the step budget was {BUDGET} and the check took {steps} steps"
    );
}

/// Under a step budget of `N` the ABox check stops at step `N`. Each
/// alternative the search goes on to try after that charges one more step,
/// so a count above `N` is the unwinding this pins.
#[test]
fn owl2_1_1121_stops_at_the_last_step_of_its_budget() {
    abox_check_under_a_step_budget(OWL2_1_1121, "the ABox check of owl2-1-1121");
}

/// The whole `owl-dl` run of `body` under a step budget of `BUDGET` per
/// tableau, with the clocks off. Every tableau stops at its last step, so the
/// run has to come back, and say it was cut short.
fn owl_dl_under_a_step_budget(body: &str, what: &str) {
    let _guard = lock();
    open_ontologies::runtime::set_tableaux_test_timeout_ms(0);
    open_ontologies::runtime::set_classify_timeout_ms(0);
    open_ontologies::runtime::set_tableaux_max_steps(BUDGET);
    let graph = store(body);
    let out = within(Duration::from_secs(60), what, move || {
        Reasoner::run(&graph, "owl-dl", false).unwrap()
    });
    open_ontologies::runtime::set_tableaux_max_steps(0);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        v["complete"], false,
        "{what} was cut short and must say so: {v}"
    );
    assert!(
        !v["budget_exhausted_in"].as_array().unwrap().is_empty(),
        "{what} should name the phases its budget stopped: {v}"
    );
}

#[test]
fn owl2_1_1121_comes_back_under_a_step_budget() {
    owl_dl_under_a_step_budget(OWL2_1_1121, "the owl-dl run of owl2-1-1121");
}

/// The whole `owl-dl` run of `body` with no budget, which has to come back
/// within 60 s with HermiT's answer: inconsistent.
fn owl_dl_inconsistent(body: &str, what: &str) {
    let _guard = lock();
    open_ontologies::runtime::set_tableaux_test_timeout_ms(0);
    open_ontologies::runtime::set_classify_timeout_ms(0);
    let graph = store(body);
    let out = within(Duration::from_secs(60), what, move || {
        Reasoner::run(&graph, "owl-dl", false).unwrap()
    });
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["consistent"], false, "{what}: {v}");
    assert_eq!(v["complete"], true, "{what}: {v}");
}

/// `owl2-1-1945` as generated. `r1` is the inverse of `r0` and inverse
/// functional, so `r0` is functional, and `a0` has at least two
/// `r0`-successors. The universal property puts the individuals in every
/// test, so each finds that clash at once. HermiT: inconsistent.
#[test]
fn owl2_1_1945_is_inconsistent() {
    owl_dl_inconsistent(OWL2_1_1945, "the owl-dl run of owl2-1-1945");
}

/// The same with an ordinary role `g:u` for the universal property. The
/// ABox check finds the clash, and the consistency, satisfiability and
/// subsumption tableaux, which used to go on unwinding for minutes, now
/// finish. HermiT: inconsistent.
#[test]
fn owl2_1_1945_with_an_ordinary_role_is_inconsistent() {
    let body = OWL2_1_1945.replace("owl:topObjectProperty", "g:u");
    owl_dl_inconsistent(&body, "the owl-dl run of owl2-1-1945 with g:u");
}
