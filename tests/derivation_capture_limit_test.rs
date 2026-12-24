// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! **A derivation capture that would multiply is refused by name (#518).**
//!
//! The derivation graph that provenance and justification read records every
//! instance of a rule. For two rules the instances of ONE conclusion are a
//! product: `prp-spo2` has one per path through a property chain and
//! `prp-key` one per choice of a shared value at every key property. A graph
//! of 52 lines then asked for 524,288 instances and the run did not come back.
//!
//! That capture stops at the first conclusion with more instances than
//! [`MAX_CAPTURED_INSTANCES_OF_ONE_CONCLUSION`], names the rule, the
//! conclusion and what multiplied, and writes nothing. A product inside the
//! limit is still recorded whole.
//!
//! `reason --track-derivations` refused the same graphs until #529. It now
//! records the two rules in product form, so the same graphs are tracked and
//! committed, and the tests below show that too.

use open_ontologies::graph::GraphStore;
use open_ontologies::reason::{
    InferenceTarget, MAX_CAPTURED_INSTANCES_OF_ONE_CONCLUSION, Reasoner,
};
use open_ontologies::temporal::ScopeRequest;
use std::sync::Arc;

const PREFIXES: &str = "@prefix : <http://example.org/> .\n\
                        @prefix owl: <http://www.w3.org/2002/07/owl#> .\n";

fn graph(ttl: &str) -> Arc<GraphStore> {
    let g = Arc::new(GraphStore::new());
    g.load_turtle(ttl, None).expect("turtle parses");
    g
}

fn tracked(g: &Arc<GraphStore>, profile: &str) -> anyhow::Result<serde_json::Value> {
    let out = Reasoner::run_scoped_with_tracking(
        g,
        profile,
        true,
        InferenceTarget::DefaultGraph,
        None,
        &ScopeRequest::Unscoped,
        true,
    )?;
    Ok(serde_json::from_str(&out).expect("the result is JSON"))
}

/// Two members of a class with a key of six properties, and `shared` values
/// in common at each: `shared` to the sixth witness tuples in each direction.
fn key(shared: usize) -> String {
    let mut t = String::from(PREFIXES);
    t.push_str(":C owl:hasKey ( :p0 :p1 :p2 :p3 :p4 :p5 ) .\n:x a :C . :y a :C .\n");
    for p in 0..6 {
        for v in 0..shared {
            t.push_str(&format!(":x :p{p} :v{p}_{v} . :y :p{p} :v{p}_{v} .\n"));
        }
    }
    t
}

/// A chain of six links from `:a` to `:z` through five layers of `width`
/// nodes, every node joined to every node of the next layer: `width` to the
/// fifth paths.
fn chain(width: usize) -> String {
    let mut t = String::from(PREFIXES);
    t.push_str(":t owl:propertyChainAxiom ( :r :r :r :r :r :r ) .\n");
    for j in 0..width {
        t.push_str(&format!(":a :r :m1_{j} .\n:m5_{j} :r :z .\n"));
    }
    for layer in 1..5 {
        for i in 0..width {
            for j in 0..width {
                t.push_str(&format!(":m{layer}_{i} :r :m{}_{j} .\n", layer + 1));
            }
        }
    }
    t
}

#[test]
fn a_key_whose_witness_tuples_multiply_past_the_limit_is_refused_by_name() {
    let ttl = key(8);
    assert!(8u64.pow(6) > MAX_CAPTURED_INSTANCES_OF_ONE_CONCLUSION);
    let g = graph(&ttl);
    let before = g.all_triples().expect("the store reads back");

    let refusal =
        Reasoner::derivation_graph(&g, "owl-rl").expect_err("262,144 instances of one conclusion");
    let said = refusal.to_string();
    assert!(said.contains("prp-key"), "{said}");
    assert!(said.contains("262144"), "the count is the product, computed and not walked: {said}");
    assert!(
        said.contains("<http://example.org/x>") && said.contains("<http://example.org/y>"),
        "{said}"
    );
    assert!(said.contains("--track-derivations"), "it says what to run instead: {said}");
    // Nothing was written, so the store is the one the run was given.
    assert_eq!(g.all_triples().expect("the store reads back"), before);

    // The same graph without the capture is an ordinary run: one witness per
    // conclusion, both directions concluded.
    let plain: serde_json::Value =
        serde_json::from_str(&Reasoner::run(&g, "owl-rl", true).expect("the run completes"))
            .expect("the result is JSON");
    assert_eq!(plain["inferred_count"], 2, "{plain}");

    // And a tracked run over it, refused before #529, commits the same two.
    let g = graph(&ttl);
    let run = tracked(&g, "owl-rl").expect("the product form is a sum");
    assert_eq!(run["inferred_count"], 2, "{run}");
}

#[test]
fn a_chain_with_more_paths_than_the_limit_is_refused_by_name() {
    let ttl = chain(8);
    assert!(8u64.pow(5) > MAX_CAPTURED_INSTANCES_OF_ONE_CONCLUSION);
    let g = graph(&ttl);
    let before = g.all_triples().expect("the store reads back");

    let refusal =
        Reasoner::derivation_graph(&g, "owl-rl").expect_err("32,768 paths to one conclusion");
    let said = refusal.to_string();
    assert!(said.contains("prp-spo2"), "{said}");
    assert!(
        said.contains("<http://example.org/a> <http://example.org/t> <http://example.org/z>"),
        "{said}"
    );
    assert!(said.contains("--track-derivations"), "{said}");
    assert_eq!(g.all_triples().expect("the store reads back"), before);

    let plain: serde_json::Value =
        serde_json::from_str(&Reasoner::run(&g, "owl-rl", true).expect("the run completes"))
            .expect("the result is JSON");
    assert_eq!(plain["inferred_count"], 1, "{plain}");

    let g = graph(&ttl);
    let run = tracked(&g, "owl-rl").expect("the product form is a sum");
    assert_eq!(run["inferred_count"], 1, "{run}");
}

/// The product form is only for a tracked run. The graph it reads is a
/// different capture from the one provenance reads, and that one still
/// refuses.
#[test]
fn the_derivation_graph_refuses_the_same_product() {
    let g = graph(&key(8));
    let refusal = Reasoner::derivation_graph(&g, "owl-rl").expect_err("the same product");
    assert!(refusal.to_string().contains("prp-key"), "{refusal}");
    let dag = Reasoner::tracked_derivation_graph(&g, "owl-rl").expect("the product form");
    assert!(dag.instances.iter().all(|i| i.rule != "prp-key"), "no prp-key instance expanded");
    assert_eq!(dag.supports.iter().filter(|s| s.rule == "prp-key").count(), 2 * (6 * 8 + 1));
}

/// The control. A product inside the limit is recorded whole: every witness
/// tuple in both directions, and every path. Without this the refusal could
/// fire on every key and every chain and the tests above would still pass.
#[test]
fn a_product_inside_the_limit_is_recorded_whole() {
    let g = graph(&key(3));
    let dag = Reasoner::derivation_graph(&g, "owl-rl").expect("729 instances a direction");
    let by_key = dag.instances.iter().filter(|i| i.rule == "prp-key").count();
    assert_eq!(by_key, 2 * 3usize.pow(6), "every witness tuple, both directions");

    let g = graph(&chain(3));
    let dag = Reasoner::derivation_graph(&g, "owl-rl").expect("243 paths");
    let by_chain = dag.instances.iter().filter(|i| i.rule == "prp-spo2").count();
    assert_eq!(by_chain, 3usize.pow(5), "every path");

    // And the tracked run over the same key commits, with the ledger holding
    // the product form: one record per key property and shared value and one
    // joining record, in each direction (#529).
    let g = graph(&key(3));
    tracked(&g, "owl-rl").expect("inside the limit");
    let ledger = g.ledger().expect("the ledger reads").expect("a tracked run left a ledger");
    let by_key = ledger.derivations.values().filter(|d| d.rule == "prp-key").count();
    assert_eq!(by_key, 2 * (6 * 3 + 1), "the sum of the shared values, both directions");
}
