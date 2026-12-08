// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! SHACL-SPARQL custom constraint components are evaluated, not ignored.
//!
//! A component is selected by the parameter values on the shape. The ASK
//! validator runs once per focus node and a false answer is a violation; the
//! SELECT property validator runs once per focus node and every row is a
//! result. A `sh:parameter` path's local name is the query variable (`ex:lang`
//! becomes `$lang`), while `$this` and `$value` are pre-bound by the engine.
//! These tests pin the two paths and the optional-parameter case.

use std::sync::Arc;

use open_ontologies::graph::GraphStore;
use open_ontologies::shacl::ShaclValidator;

fn validate(tag: &str, data: &str, shapes: &str) -> serde_json::Value {
    let dir = std::env::temp_dir().join(format!(
        "oo-shacl-custom-{}-{tag}",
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

const ASK_DATA: &str = r#"
@prefix ex: <http://ex.org/> .
ex:alice a ex:Person ; ex:age 17 .
ex:bob a ex:Person ; ex:age 20 .
"#;

const ASK_SHAPES: &str = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:AgeComponent a sh:ConstraintComponent ;
  sh:parameter [ sh:path ex:min ] ;
  sh:parameter [ sh:path ex:max ; sh:optional true ] ;
  sh:validator [
    a sh:SPARQLAskValidator ;
    sh:ask "ASK { $this <http://ex.org/age> ?age . FILTER (?age >= $min && ?age <= COALESCE(?max, 200)) }"
  ] .
ex:PersonShape a sh:NodeShape ;
  sh:targetClass ex:Person ;
  ex:min 18 .
"#;

/// `optional-001`/`validator-001`: the ASK validator sees `$value`, `$this` and
/// the component's parameter values; on a node shape `$value` is the focus node.
/// An absent optional parameter is unbound, so `COALESCE` sees its default.
#[test]
fn ask_component_binds_parameters_and_optional_parameter() {
    let r = validate("ask", ASK_DATA, ASK_SHAPES);
    assert_eq!(r["conforms"], false, "alice is under the minimum: {r}");
    let violations = r["violations"].as_array().expect("violations array");
    assert_eq!(violations.len(), 1, "only alice is under 18: {r}");
    let v = &violations[0];
    assert_eq!(v["focus_node"], "http://ex.org/alice");
    assert_eq!(v["constraint"], "custom");
    assert_eq!(v["source_shape"], "http://ex.org/PersonShape");
    assert_eq!(
        v["source_constraint_component"],
        "http://ex.org/AgeComponent"
    );
}

const SELECT_DATA: &str = r#"
@prefix ex: <http://ex.org/> .
ex:fr a ex:Country ; ex:label "France"@fr .
ex:us a ex:Country ; ex:label "United States"@en .
"#;

const SELECT_SHAPES: &str = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:LanguageComponent a sh:ConstraintComponent ;
  sh:parameter [ sh:path ex:lang ] ;
  sh:propertyValidator [
    a sh:SPARQLSelectValidator ;
    sh:select "SELECT DISTINCT $this ?value WHERE { $this $PATH ?value . FILTER (!isLiteral(?value) || !langMatches(lang(?value), $lang)) }"
  ] .
ex:CountryShape a sh:NodeShape ;
  sh:targetClass ex:Country ;
  sh:property [ sh:path ex:label ; ex:lang "en" ] .
"#;

/// `propertyValidator-select-001`: the SELECT validator is evaluated against
/// the property shape's path, once per row, with the component's `$lang`.
#[test]
fn select_component_reports_one_result_per_row() {
    let r = validate("select", SELECT_DATA, SELECT_SHAPES);
    assert_eq!(r["conforms"], false, "the French label is not English: {r}");
    let violations = r["violations"].as_array().expect("violations array");
    assert_eq!(violations.len(), 1, "only the French label violates: {r}");
    let v = &violations[0];
    assert_eq!(v["focus_node"], "http://ex.org/fr");
    assert_eq!(v["path"], "http://ex.org/label");
    assert!(
        v["value"].as_str().unwrap_or_default().contains("France"),
        "the failing value is the label: {v}"
    );
    assert_eq!(v["constraint"], "custom");
    assert_eq!(
        v["source_constraint_component"],
        "http://ex.org/LanguageComponent"
    );
}
