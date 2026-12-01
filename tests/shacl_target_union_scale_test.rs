// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! A shape with thousands of targets validates without exhausting the stack.
//!
//! SHACL 2.1.3 makes a shape's focus nodes the union of what its target
//! declarations select, and #439 builds that union as one SPARQL pattern. Built
//! as `{ t1 } UNION { t2 } UNION ...` it parses into a left-deep union one level
//! per target, so `sh:targetNode` with 1,000 values overflowed a 2 MiB thread
//! (the size of a tokio worker's stack) and `serve` died with SIGABRT, where the
//! per-declaration loop it replaced did not. Node targets are now one `VALUES`
//! block and the remaining declarations a balanced union, so nesting grows with
//! the logarithm of the target count.

use open_ontologies::graph::GraphStore;
use open_ontologies::shacl::ShaclValidator;
use std::sync::Arc;

const TARGETS: usize = 2_000;
const STACK: usize = 2 * 1024 * 1024;

fn data() -> String {
    let mut ttl = String::from("@prefix ex: <http://example.org/> .\n");
    for i in 0..TARGETS {
        // n7 is the one node with no name.
        if i != 7 {
            ttl.push_str(&format!("ex:n{i} ex:name \"n{i}\" .\n"));
        }
    }
    ttl
}

fn node_list() -> String {
    (0..TARGETS).map(|i| format!("ex:n{i}")).collect::<Vec<_>>().join(", ")
}

/// Validate on a thread with a 2 MiB stack, the size that aborted.
fn validate_on_small_stack(data: String, shapes: String) -> serde_json::Value {
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            let store = Arc::new(GraphStore::new());
            store.load_turtle(&data, None).unwrap();
            let out = ShaclValidator::validate(&store, &shapes).unwrap();
            serde_json::from_str::<serde_json::Value>(&out).unwrap()
        })
        .unwrap()
        .join()
        .expect("validation thread must not die")
}

fn focus_nodes(report: &serde_json::Value) -> Vec<String> {
    let mut v: Vec<String> = report["violations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["focus_node"].as_str().unwrap().to_string())
        .collect();
    v.sort();
    v
}

#[test]
fn a_property_constraint_over_thousands_of_target_nodes() {
    let shapes = format!(
        "@prefix sh: <http://www.w3.org/ns/shacl#> .\n@prefix ex: <http://example.org/> .\n\
         ex:S a sh:NodeShape ; sh:targetNode {} ;\n  sh:property [ sh:path ex:name ; sh:minCount 1 ] .\n",
        node_list()
    );
    let r = validate_on_small_stack(data(), shapes);
    assert_eq!(r["conforms"], false, "{r}");
    assert_eq!(focus_nodes(&r), vec!["http://example.org/n7".to_string()], "{r}");
}

#[test]
fn a_sparql_constraint_over_thousands_of_target_nodes() {
    let shapes = format!(
        "@prefix sh: <http://www.w3.org/ns/shacl#> .\n@prefix ex: <http://example.org/> .\n\
         ex:S a sh:NodeShape ; sh:targetNode {} ;\n  sh:sparql [ sh:select \"\"\"\
         SELECT $this WHERE {{ FILTER NOT EXISTS {{ $this <http://example.org/name> ?n }} }}\"\"\" ] .\n",
        node_list()
    );
    let r = validate_on_small_stack(data(), shapes);
    assert_eq!(r["conforms"], false, "{r}");
    assert_eq!(focus_nodes(&r), vec!["http://example.org/n7".to_string()], "{r}");
}

#[test]
fn every_target_kind_together_still_validates_each_node_once() {
    // n7 is selected four ways: as a node target, by class, as a subject of
    // ex:tagged and as an object of ex:points. It is one focus node.
    let mut extra = data();
    extra.push_str(
        "ex:n7 a ex:Thing ; ex:tagged true .\nex:m ex:points ex:n7 .\nex:x a ex:Thing .\n",
    );
    let shapes = format!(
        "@prefix sh: <http://www.w3.org/ns/shacl#> .\n@prefix ex: <http://example.org/> .\n\
         ex:S a sh:NodeShape ; sh:targetNode {} ; sh:targetClass ex:Thing ;\n\
           sh:targetSubjectsOf ex:tagged ; sh:targetObjectsOf ex:points ;\n\
           sh:property [ sh:path ex:name ; sh:minCount 1 ] .\n",
        node_list()
    );
    let r = validate_on_small_stack(extra, shapes);
    assert_eq!(
        focus_nodes(&r),
        vec!["http://example.org/n7".to_string(), "http://example.org/x".to_string()],
        "n7 once, and ex:x, selected by class only: {r}"
    );
}
