// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! A `$PATH` query whose syntax tree does not survive serialisation is refused,
//! not run in a changed form.
//!
//! SHACL-SPARQL 5.3 substitutes `$PATH` with the shape's path, and #439 does it
//! on the parsed query, then runs the query serialised back from the tree. The
//! serialiser drops the braces of a nested group on the left of a join, so the
//! group's FILTER or BIND moves to the outer group and changes what the query
//! means: `{ { $this ex:q ?q FILTER(!BOUND(?value)) } $this $PATH ?value }` came
//! back as a query whose FILTER sees `?value`, and the constraint reported
//! nothing where the same query with the path written out reports a violation.
//! The engine now serialises the parsed query before substituting, parses that
//! text again, and refuses the constraint (`conforms: null`, with a reason in
//! `skipped_constraints`) unless it gets the same tree back. Queries that do
//! round-trip are substituted as before, and each is checked against a control
//! that spells the path out.

use open_ontologies::graph::GraphStore;
use open_ontologies::shacl::ShaclValidator;
use std::sync::Arc;

const DATA: &str = r#"
@prefix ex: <http://example.org/> .
ex:a ex:p 20 ; ex:q 5 ; ex:p3 ex:v ; ex:r ex:b .
ex:b ex:s ex:c .
ex:c ex:back ex:a .
ex:w ex:zz 1 .
"#;

fn run(shape_path: &str, select: &str) -> serde_json::Value {
    let store = Arc::new(GraphStore::new());
    store.load_turtle(DATA, None).unwrap();
    let shapes = format!(
        "@prefix sh: <http://www.w3.org/ns/shacl#> .\n@prefix ex: <http://example.org/> .\n\
         ex:S a sh:PropertyShape ; sh:targetNode ex:a ; sh:path {shape_path} ;\n\
           sh:sparql [ sh:select \"\"\"{select}\"\"\" ] .\n"
    );
    serde_json::from_str(&ShaclValidator::validate(&store, &shapes).unwrap()).unwrap()
}

fn violations(r: &serde_json::Value) -> usize {
    r["violations"].as_array().map_or(0, Vec::len)
}

/// The `$PATH` form is refused, and the control with the path written out
/// still runs and gets the answer the refused query would have needed.
fn assert_refused(path: &str, with_path: &str, control: &str, control_violations: usize) {
    let r = run(path, with_path);
    assert!(r["conforms"].is_null(), "a refusal is a null verdict: {r}");
    let skipped = r["skipped_constraints"].as_array().expect("skipped_constraints");
    assert!(
        skipped.iter().any(|s| s["constraint"] == "sparql"
            && s["reason"].as_str().unwrap_or("").contains("$PATH")),
        "the refusal names the reason: {r}"
    );
    let c = run(path, control);
    assert_eq!(violations(&c), control_violations, "control: {c}");
    assert!(c["skipped_constraints"].as_array().is_none_or(Vec::is_empty), "{c}");
}

#[test]
fn a_nested_filter_that_would_move_is_refused() {
    assert_refused(
        "ex:p",
        "SELECT $this ?value WHERE { { $this <http://example.org/q> ?q FILTER(!BOUND(?value)) } $this $PATH ?value }",
        "SELECT $this ?value WHERE { { $this <http://example.org/q> ?q FILTER(!BOUND(?value)) } $this <http://example.org/p> ?value }",
        1,
    );
}

#[test]
fn a_nested_bind_that_would_move_is_refused() {
    assert_refused(
        "ex:p",
        "SELECT $this ?value WHERE { $this <http://example.org/q> ?q . { BIND(?q AS ?copy) $this $PATH ?value } FILTER(!BOUND(?copy)) }",
        "SELECT $this ?value WHERE { $this <http://example.org/q> ?q . { BIND(?q AS ?copy) $this <http://example.org/p> ?value } FILTER(!BOUND(?copy)) }",
        1,
    );
}

#[test]
fn a_nested_not_exists_that_would_move_is_refused() {
    assert_refused(
        "ex:p3",
        "SELECT $this ?value WHERE { { $this <http://example.org/q> ?q FILTER NOT EXISTS { ?value <http://example.org/zz> ?z } } $this $PATH ?value }",
        "SELECT $this ?value WHERE { { $this <http://example.org/q> ?q FILTER NOT EXISTS { ?value <http://example.org/zz> ?z } } $this <http://example.org/p3> ?value }",
        0,
    );
}

#[test]
fn queries_that_round_trip_are_still_substituted() {
    for (path, with_path, control) in [
        (
            "ex:p",
            "SELECT $this ?value WHERE { $this $PATH ?value FILTER(?value > 10) }",
            "SELECT $this ?value WHERE { $this <http://example.org/p> ?value FILTER(?value > 10) }",
        ),
        (
            "( ex:r ex:s ex:back )",
            "SELECT $this ?value WHERE { $this $PATH ?value }",
            "SELECT $this ?value WHERE { $this <http://example.org/r>/<http://example.org/s>/<http://example.org/back> ?value }",
        ),
        (
            "[ sh:alternativePath ( ex:p ex:p3 ex:r ) ]",
            "SELECT $this ?value WHERE { $this $PATH ?value }",
            "SELECT $this ?value WHERE { $this <http://example.org/p>|<http://example.org/p3>|<http://example.org/r> ?value }",
        ),
        (
            "[ sh:inversePath ex:back ]",
            "SELECT $this ?value WHERE { $this $PATH ?value }",
            "SELECT $this ?value WHERE { $this ^<http://example.org/back> ?value }",
        ),
    ] {
        let r = run(path, with_path);
        let c = run(path, control);
        assert!(r["skipped_constraints"].as_array().is_none_or(Vec::is_empty), "{path}: {r}");
        assert!(violations(&r) > 0, "{path}: the data matches every path here: {r}");
        assert_eq!(violations(&r), violations(&c), "{path}\n$PATH: {r}\ncontrol: {c}");
    }
}
