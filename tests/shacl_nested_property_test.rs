// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! A property shape's `sh:property` is evaluated, not silently dropped.
//!
//! The main property loop only walks the property shapes a target reaches
//! directly. A nested `sh:property` used to be whitelisted by the unknown
//! complement and never evaluated, so `core/property/property-001` and
//! `core/validation-reports/shared` answered `conforms:true` with an empty
//! `skipped_constraints`. These tests pin the nested pass: its results carry the
//! nested shape's focus, path, value and source shape; unsupported constraints
//! are named instead of answered clean; and the recursion bound is recorded.

use std::sync::Arc;

use open_ontologies::graph::GraphStore;
use open_ontologies::shacl::ShaclValidator;

fn validate(tag: &str, data: &str, shapes: &str) -> serde_json::Value {
    let dir = std::env::temp_dir().join(format!(
        "oo-shacl-nested-{}-{tag}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let data_path = dir.join("data.ttl");
    std::fs::write(&data_path, data).unwrap();

    let store = Arc::new(GraphStore::new());
    store
        .load_file(data_path.to_str().expect("temp path is UTF-8"))
        .expect("load the data");
    let report = ShaclValidator::validate(&store, shapes).expect("validate");
    serde_json::from_str(&report).expect("the report is JSON")
}

const NESTED_DATA: &str = r#"
@prefix ex: <http://ex.org/> .
ex:InvalidPerson1 a ex:Person ; ex:address ex:InvalidAddress .
ex:InvalidPerson2 a ex:Person ; ex:address ex:InvalidAddress .
ex:InvalidAddress ex:city ex:InvalidCity .
"#;

const NESTED_SHAPES: &str = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:PersonShape a sh:NodeShape ;
  sh:targetClass ex:Person ;
  sh:property [
    sh:path ex:address ;
    sh:property ex:PersonShape-address-city
  ] .
ex:PersonShape-address-city
  sh:path ex:city ;
  sh:class ex:City .
"#;

/// `core/property/property-001`: two root focus nodes reach the same invalid
/// address, so the nested violation is a multiset of two, attributed to the
/// nested shape and path, not the root's.
#[test]
fn nested_class_violation_is_attributed_to_the_nested_shape() {
    let r = validate("class", NESTED_DATA, NESTED_SHAPES);
    assert_eq!(r["conforms"], false, "the nested class must fail: {r}");
    let violations = r["violations"].as_array().expect("violations array");
    assert_eq!(
        violations.len(),
        2,
        "two persons reach the same invalid address; the W3C case expects two: {r}"
    );
    for v in violations {
        assert_eq!(v["focus_node"], "http://ex.org/InvalidAddress");
        assert_eq!(v["path"], "http://ex.org/city");
        assert_eq!(v["value"], "http://ex.org/InvalidCity");
        assert_eq!(v["source_shape"], "http://ex.org/PersonShape-address-city");
        assert_eq!(v["constraint"], "class");
    }
}

/// `core/validation-reports/shared`: `s2` and `s3` both reach `s4`, and each
/// hop is its own result.
#[test]
fn nested_class_results_keep_the_shared_value_multiset() {
    let data = r#"
@prefix ex: <http://ex.org/> .
ex:i ex:p ex:j .
ex:i ex:q ex:j .
ex:j ex:r ex:k .
"#;
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:s1 sh:targetNode ex:i ; sh:property ex:s2, ex:s3 .
ex:s2 sh:path ex:p ; sh:property ex:s4 .
ex:s3 sh:path ex:q ; sh:property ex:s4 .
ex:s4 sh:path ex:r ; sh:class ex:C .
"#;
    let r = validate("shared", data, shapes);
    assert_eq!(r["conforms"], false, "the shared nested value must fail: {r}");
    let violations = r["violations"].as_array().expect("violations array");
    assert_eq!(
        violations.len(),
        2,
        "s2 and s3 each reach s4 once; the W3C case expects two: {r}"
    );
    for v in violations {
        assert_eq!(v["focus_node"], "http://ex.org/j");
        assert_eq!(v["path"], "http://ex.org/r");
        assert_eq!(v["value"], "http://ex.org/k");
        assert_eq!(v["source_shape"], "http://ex.org/s4");
    }
}

/// A nested constraint this pass does not implement is NAMED and nulls the
/// verdict. Answering clean for a constraint that never ran is the failure mode
/// the nested pass exists to prevent.
#[test]
fn unsupported_nested_constraint_is_named_and_forces_null() {
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:PersonShape a sh:NodeShape ;
  sh:targetClass ex:Person ;
  sh:property [
    sh:path ex:address ;
    sh:property ex:PersonShape-address-city
  ] .
ex:PersonShape-address-city
  sh:path ex:city ;
  sh:minCount 1 .
"#;
    let r = validate("unsupported", NESTED_DATA, shapes);
    assert!(
        r["conforms"].is_null(),
        "an unevaluated nested constraint must not answer true or false: {r}"
    );
    let skipped = r["skipped_constraints"]
        .as_array()
        .expect("skipped_constraints array");
    assert!(
        skipped.iter().any(|s| {
            s["shape"] == "http://ex.org/PersonShape-address-city"
                && s["constraint"] == "sh:minCount"
        }),
        "the skipped entry must name the nested shape and the constraint: {r}"
    );
}

/// A chain deeper than the bound is recorded, not followed or silently passed.
#[test]
fn a_chain_deeper_than_the_bound_is_recorded() {
    let mut shapes = String::from(
        "@prefix sh: <http://www.w3.org/ns/shacl#> .\n\
         @prefix ex: <http://ex.org/> .\n\
         ex:S0 a sh:NodeShape ; sh:targetClass ex:Person ; sh:property ex:S1 .\n",
    );
    for i in 1..=10 {
        let tail = if i < 10 {
            format!(" ; sh:property ex:S{}", i + 1)
        } else {
            " ; sh:class ex:City".to_string()
        };
        shapes.push_str(&format!("ex:S{i} sh:path ex:p{tail} .\n"));
    }

    let mut data = String::from("@prefix ex: <http://ex.org/> .\nex:alice a ex:Person ; ex:p ex:n1 .\n");
    for i in 1..=10 {
        data.push_str(&format!("ex:n{i} ex:p ex:n{} .\n", i + 1));
    }

    let r = validate("depth", &data, &shapes);
    assert!(
        r["conforms"].is_null(),
        "the chain is deeper than the bound, so the verdict is undetermined: {r}"
    );
    let skipped = r["skipped_constraints"]
        .as_array()
        .expect("skipped_constraints array");
    assert!(
        skipped
            .iter()
            .any(|s| s["reason"].as_str().is_some_and(|m| m.contains("deeper than 8"))),
        "the bound must be recorded with its reason: {r}"
    );
}

/// A property shape that reaches itself through `sh:property` is recursive,
/// and SHACL leaves recursive shapes to the implementation. The pass used to
/// follow the self-reference to the depth bound, evaluating every level on the
/// way: in review a self-referencing `ex:knows` shape over 1,000 people with
/// five edges each took 145 s in a release build, only to answer
/// `conforms: null` for the depth bound. The repeat is now recognised where it
/// occurs and recorded as recursion, before any level below it runs.
#[test]
fn a_recursive_nested_shape_is_recorded_where_it_repeats() {
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:PersonShape a sh:NodeShape ;
  sh:targetClass ex:Person ;
  sh:property ex:Knows .
ex:Knows sh:path ex:knows ;
  sh:class ex:Person ;
  sh:property ex:Knows .
"#;
    let data = r#"
@prefix ex: <http://ex.org/> .
ex:a a ex:Person ; ex:knows ex:b .
ex:b a ex:Person ; ex:knows ex:c .
ex:c a ex:Person ; ex:knows ex:a .
"#;

    let r = validate("recursive", data, shapes);
    assert!(
        r["conforms"].is_null(),
        "a recursive shape is not evaluated, so the verdict is undetermined: {r}"
    );
    let reasons: Vec<&str> = r["skipped_constraints"]
        .as_array()
        .expect("skipped_constraints array")
        .iter()
        .filter_map(|s| s["reason"].as_str())
        .collect();
    assert!(
        reasons.iter().any(|m| m.contains("recursive shape")),
        "the recursion must be recorded by name: {r}"
    );
    assert!(
        !reasons.iter().any(|m| m.contains("deeper than")),
        "the pass must stop at the repeat, not walk on to the depth bound: {r}"
    );
}
