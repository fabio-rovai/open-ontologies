// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Two ways an `sh:sparql` constraint was answered without being evaluated as
//! written.
//!
//! #447: the `sh:sparql` pass walked only shapes with targets of their own, so
//! a constraint on a property shape reached through `sh:property` was never
//! run and never listed as skipped, and the report said `conforms: true`. It
//! now runs over the parent's focus nodes with the property shape's path in
//! place of `$PATH` (SHACL 2.3, SHACL-SPARQL 5.3), and the result names the
//! property shape as its source and the node shape that selected the node.
//!
//! #448: a node shape has no path, so a node shape's query that uses `$PATH`
//! ran with `PATH` as an ordinary variable and matched every predicate of the
//! focus node. It is now refused, with `conforms: null` and a reason.

use open_ontologies::graph::GraphStore;
use open_ontologies::shacl::ShaclValidator;
use std::sync::Arc;

const DATA: &str = r#"
@prefix ex: <http://example.org/> .
ex:a ex:p 20 ; ex:other 99 .
ex:b ex:p 3 .
"#;

fn validate(shapes: &str) -> serde_json::Value {
    let store = Arc::new(GraphStore::new());
    store.load_turtle(DATA, None).unwrap();
    serde_json::from_str(&ShaclValidator::validate(&store, shapes).unwrap()).unwrap()
}

const PREFIXES: &str =
    "@prefix sh: <http://www.w3.org/ns/shacl#> .\n@prefix ex: <http://example.org/> .\n";

#[test]
fn a_sparql_constraint_under_sh_property_runs_over_the_parents_focus_nodes() {
    let r = validate(&format!(
        "{PREFIXES}ex:NS a sh:NodeShape ; sh:targetNode ex:a, ex:b ;\n\
         sh:property [ sh:path ex:p ;\n\
           sh:sparql [ sh:message \"too big {{?value}}\" ;\n\
             sh:select \"SELECT $this ?value WHERE {{ $this $PATH ?value . FILTER(?value > 10) }}\" ] ] .\n"
    ));
    assert_eq!(r["conforms"], false, "{r}");
    let v = r["violations"].as_array().unwrap();
    assert_eq!(v.len(), 1, "ex:a has 20 under ex:p, ex:b has 3: {r}");
    assert_eq!(v[0]["focus_node"], "http://example.org/a", "{r}");
    assert_eq!(v[0]["value"], "\"20\"^^<http://www.w3.org/2001/XMLSchema#integer>", "{r}");
    assert_eq!(v[0]["node_shape"], "http://example.org/NS", "{r}");
    assert_ne!(
        v[0]["source_shape"], "http://example.org/NS",
        "the source is the property shape that carries the constraint: {r}"
    );
}

#[test]
fn a_nested_constraint_on_conforming_data_conforms_because_it_ran() {
    let r = validate(&format!(
        "{PREFIXES}ex:NS a sh:NodeShape ; sh:targetNode ex:a, ex:b ;\n\
         sh:property [ sh:path ex:p ;\n\
           sh:sparql [ sh:select \"SELECT $this ?value WHERE {{ $this $PATH ?value . FILTER(?value > 100) }}\" ] ] .\n"
    ));
    assert_eq!(r["conforms"], true, "{r}");
    assert!(r["skipped_constraints"].as_array().is_none_or(Vec::is_empty), "{r}");
}

#[test]
fn a_deactivated_nested_property_shape_is_not_run() {
    let r = validate(&format!(
        "{PREFIXES}ex:NS a sh:NodeShape ; sh:targetNode ex:a ;\n\
         sh:property [ sh:path ex:p ; sh:deactivated true ;\n\
           sh:sparql [ sh:select \"SELECT $this ?value WHERE {{ $this $PATH ?value }}\" ] ] .\n"
    ));
    assert_eq!(r["violations"].as_array().map_or(0, Vec::len), 0, "{r}");
}

#[test]
fn a_node_shape_query_that_uses_path_is_refused() {
    let r = validate(&format!(
        "{PREFIXES}ex:NS a sh:NodeShape ; sh:targetNode ex:a ;\n\
         sh:sparql [ sh:select \"SELECT $this ?value WHERE {{ $this $PATH ?value . FILTER(?value > 10) }}\" ] .\n"
    ));
    assert!(r["conforms"].is_null(), "{r}");
    assert_eq!(r["violations"].as_array().map_or(0, Vec::len), 0, "nothing was run: {r}");
    let skipped = r["skipped_constraints"].as_array().expect("skipped_constraints");
    assert!(
        skipped.iter().any(|s| s["reason"].as_str().unwrap_or("").contains("$PATH")),
        "{r}"
    );
}

#[test]
fn a_node_shape_query_without_path_still_runs() {
    let r = validate(&format!(
        "{PREFIXES}ex:NS a sh:NodeShape ; sh:targetNode ex:a ;\n\
         sh:sparql [ sh:select \"SELECT $this ?value WHERE {{ $this <http://example.org/other> ?value }}\" ] .\n"
    ));
    assert_eq!(r["conforms"], false, "{r}");
    assert_eq!(r["violations"].as_array().unwrap().len(), 1, "{r}");
}
