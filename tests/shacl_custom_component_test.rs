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

// ─────────────────────────────────────────────────────────────────────────────
// A component that is not evaluated is recorded, never silently passed.
// ─────────────────────────────────────────────────────────────────────────────

const NESTED_PARAM_DATA: &str = r#"
@prefix ex: <http://ex.org/> .
ex:alice a ex:Person ; ex:address ex:addr .
ex:addr ex:label "Paris"@fr .
"#;

/// A parameter carried by a nested `sh:property` shape is not reached: the
/// nested walk evaluates Core constraints only. Before this it was neither
/// evaluated nor recorded, so a component that never ran answered clean.
#[test]
fn a_nested_property_shape_parameter_is_recorded_not_passed() {
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:LanguageComponent a sh:ConstraintComponent ;
  sh:parameter [ sh:path ex:lang ] ;
  sh:propertyValidator [
    a sh:SPARQLSelectValidator ;
    sh:select "SELECT DISTINCT $this ?value WHERE { $this $PATH ?value . FILTER (!langMatches(lang(?value), $lang)) }"
  ] .
ex:PersonShape a sh:NodeShape ;
  sh:targetClass ex:Person ;
  sh:property [
    sh:path ex:address ;
    sh:property ex:NestedLabelShape
  ] .
ex:NestedLabelShape sh:path ex:label ; ex:lang "en" .
"#;
    let r = validate("nested-param", NESTED_PARAM_DATA, shapes);
    assert!(
        r["conforms"].is_null(),
        "an unevaluated nested custom component must not answer true: {r}"
    );
    let skipped = r["skipped_constraints"]
        .as_array()
        .expect("skipped_constraints array");
    assert!(
        skipped.iter().any(|s| {
            // The entry names the nested shape that carries the parameter, not
            // the outer property shape the caller walked from.
            s["shape"] == "http://ex.org/NestedLabelShape"
                && s["constraint"] == "custom"
                && s["reason"]
                    .as_str()
                    .is_some_and(|m| m.contains("http://ex.org/lang"))
        }),
        "the skipped entry must name the nested shape and the parameter it could not evaluate: {r}"
    );
}

const NODE_ASK_BIND_DATA: &str = r#"
@prefix ex: <http://ex.org/> .
ex:alice a ex:Person .
"#;

/// `sparql/pre-binding/unsupported-sparql-006`: `BIND (true AS ?value)` in a
/// node-shape ASK validator reassigns a variable the engine pre-binds, which
/// SHACL Appendix A forbids. It used to be executed, so the fixture answered
/// `conforms:false` instead of the `sht:Failure` it declares.
#[test]
fn a_node_ask_that_reassigns_the_pre_bound_value_is_recorded() {
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:LanguageComponent a sh:ConstraintComponent ;
  sh:parameter [ sh:path ex:lang ] ;
  sh:validator [
    a sh:SPARQLAskValidator ;
    sh:ask "ASK { BIND (true AS ?value) . FILTER (isLiteral(?value) && langMatches(lang(?value), $lang)) }"
  ] .
ex:PersonShape a sh:NodeShape ;
  sh:targetClass ex:Person ;
  ex:lang "en" .
"#;
    let r = validate("node-ask-bind", NODE_ASK_BIND_DATA, shapes);
    assert!(
        r["conforms"].is_null(),
        "the pre-bound ?value cannot be reassigned, so the component cannot run: {r}"
    );
    let skipped = r["skipped_constraints"]
        .as_array()
        .expect("skipped_constraints array");
    assert!(
        skipped.iter().any(|s| {
            s["reason"].as_str().is_some_and(|m| {
                m.contains("?value") && m.contains("pre-bound")
            })
        }),
        "the skipped entry must name the pre-binding construct and variable: {r}"
    );
}

/// A `sh:propertyValidator` that carries only `sh:ask` is a partial validator:
/// the engine cannot run it and must say so rather than call it clean.
#[test]
fn a_property_validator_without_select_is_recorded() {
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:LanguageComponent a sh:ConstraintComponent ;
  sh:parameter [ sh:path ex:lang ] ;
  sh:propertyValidator [
    a sh:SPARQLAskValidator ;
    sh:ask "ASK { $this $PATH ?value . FILTER (!langMatches(lang(?value), $lang)) }"
  ] .
ex:CountryShape a sh:NodeShape ;
  sh:targetClass ex:Country ;
  sh:property [ sh:path ex:label ; ex:lang "en" ] .
"#;
    let r = validate("property-validator-no-select", SELECT_DATA, shapes);
    assert!(
        r["conforms"].is_null(),
        "a propertyValidator with no sh:select is not evaluated, so no verdict: {r}"
    );
    let skipped = r["skipped_constraints"]
        .as_array()
        .expect("skipped_constraints array");
    assert!(
        skipped.iter().any(|s| {
            s["constraint"] == "custom"
                && s["reason"]
                    .as_str()
                    .is_some_and(|m| m.contains("no sh:select"))
        }),
        "the skipped entry must say the validator has no sh:select: {r}"
    );
}

/// Two targeted shapes share one property shape whose path cannot be
/// translated. The custom pass visits that shape once per target; the skip is
/// recorded once, not once per visit.
#[test]
fn an_unsupported_path_is_recorded_once_per_shape() {
    let data = r#"
@prefix ex: <http://ex.org/> .
ex:alice a ex:Person .
ex:bob a ex:Person .
"#;
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:LanguageComponent a sh:ConstraintComponent ;
  sh:parameter [ sh:path ex:lang ] ;
  sh:propertyValidator [
    a sh:SPARQLSelectValidator ;
    sh:select "SELECT DISTINCT $this ?value WHERE { $this $PATH ?value . FILTER (!langMatches(lang(?value), $lang)) }"
  ] .
ex:BadPathShape
  sh:path [ sh:inversePath ex:q ; sh:oneOrMorePath ex:r ] ;
  ex:lang "en" .
ex:ShapeA a sh:NodeShape ; sh:targetNode ex:alice ; sh:property ex:BadPathShape .
ex:ShapeB a sh:NodeShape ; sh:targetNode ex:bob ; sh:property ex:BadPathShape .
"#;
    let r = validate("unsupported-path-once", data, shapes);
    assert!(r["conforms"].is_null(), "the path was not evaluated: {r}");
    let skipped = r["skipped_constraints"]
        .as_array()
        .expect("skipped_constraints array");
    let count = skipped
        .iter()
        .filter(|s| {
            s["shape"] == "http://ex.org/BadPathShape"
                && s["reason"]
                    .as_str()
                    .is_some_and(|m| m.starts_with("unsupported property path"))
        })
        .count();
    assert_eq!(
        count, 1,
        "one shape that cannot be evaluated is recorded once: {r}"
    );
}

/// A shape that supplies some but not all of a component's mandatory
/// parameters looks like an attempt to use it, so the missing value is
/// recorded instead of read as "this component does not apply".
#[test]
fn a_missing_mandatory_parameter_is_recorded() {
    let data = r#"
@prefix ex: <http://ex.org/> .
ex:alice a ex:Person .
"#;
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:PairComponent a sh:ConstraintComponent ;
  sh:parameter [ sh:path ex:first ] ;
  sh:parameter [ sh:path ex:second ] ;
  sh:validator [
    a sh:SPARQLAskValidator ;
    sh:ask "ASK { FILTER (STRLEN($first) > 0 && STRLEN($second) > 0) }"
  ] .
ex:PersonShape a sh:NodeShape ;
  sh:targetClass ex:Person ;
  ex:first "a" .
"#;
    let r = validate("missing-mandatory", data, shapes);
    assert!(
        r["conforms"].is_null(),
        "the component could not be instantiated, so no verdict: {r}"
    );
    let skipped = r["skipped_constraints"]
        .as_array()
        .expect("skipped_constraints array");
    assert!(
        skipped.iter().any(|s| {
            s["constraint"] == "custom"
                && s["reason"].as_str().is_some_and(|m| {
                    m.contains("requires a value for parameter http://ex.org/second")
                })
        }),
        "the skipped entry must name the missing parameter: {r}"
    );
}

/// The `sparql/pre-binding/unsupported-sparql-006` fixture shape: a component
/// declares only `sh:validator` (ASK), used on a property shape. The form is
/// not implemented, and the ASK also reassigns the pre-bound `?value`, so the
/// reason must name that construct, not only the missing validator form.
#[test]
fn a_property_shape_validator_ask_that_reassigns_value_is_named() {
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:LanguageComponent a sh:ConstraintComponent ;
  sh:parameter [ sh:path ex:lang ] ;
  sh:validator [
    a sh:SPARQLAskValidator ;
    sh:ask "ASK { BIND (true AS ?value) . FILTER (isLiteral(?value) && langMatches(lang(?value), $lang)) }"
  ] .
ex:CountryShape a sh:NodeShape ;
  sh:targetClass ex:Country ;
  sh:property [ sh:path ex:label ; ex:lang "en" ] .
"#;
    let r = validate("property-validator-ask-bind", SELECT_DATA, shapes);
    assert!(
        r["conforms"].is_null(),
        "the component cannot be evaluated, so no verdict: {r}"
    );
    let skipped = r["skipped_constraints"]
        .as_array()
        .expect("skipped_constraints array");
    assert!(
        skipped.iter().any(|s| {
            s["reason"].as_str().is_some_and(|m| {
                m.contains("no sh:propertyValidator")
                    && m.contains("assigning to ?value")
            })
        }),
        "the reason must name the missing validator form and the pre-binding: {r}"
    );
}

const RANGE_DATA: &str = r#"
@prefix ex: <http://ex.org/> .
ex:a a ex:Item ; ex:n 5 .
ex:b a ex:Item ; ex:n 50 .
ex:c a ex:Item ; ex:n -3 .
"#;

fn focus_nodes(r: &serde_json::Value) -> Vec<String> {
    let mut nodes: Vec<String> = r["violations"]
        .as_array()
        .expect("violations array")
        .iter()
        .map(|v| v["focus_node"].as_str().unwrap_or_default().to_string())
        .collect();
    nodes.sort();
    nodes
}

/// A component's parameters are pre-bound in every group that names them,
/// not only in the query's outer group. A range check written as two UNION
/// branches reads `$lo` and `$hi` inside each branch's FILTER; with a single
/// `VALUES` at the outer group both were unbound there, both filters raised
/// an error, no row came back, and the run answered `conforms: true` with an
/// empty `skipped_constraints` over two out-of-range values.
#[test]
fn component_parameters_reach_union_branches() {
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:RangeComponent a sh:ConstraintComponent ;
  sh:parameter [ sh:path ex:lo ] ;
  sh:parameter [ sh:path ex:hi ] ;
  sh:propertyValidator [
    a sh:SPARQLSelectValidator ;
    sh:message "out of range" ;
    sh:select """SELECT $this ?value WHERE {
        { $this $PATH ?value . FILTER (?value > $hi) }
        UNION
        { $this $PATH ?value . FILTER (?value < $lo) }
    }"""
  ] .
ex:ItemShape a sh:NodeShape ;
  sh:targetClass ex:Item ;
  sh:property [ sh:path ex:n ; ex:lo 0 ; ex:hi 10 ] .
"#;
    let r = validate("union-branches", RANGE_DATA, shapes);
    assert_eq!(r["conforms"], false, "b and c are out of range: {r}");
    assert_eq!(
        focus_nodes(&r),
        vec!["http://ex.org/b".to_string(), "http://ex.org/c".to_string()],
        "{r}"
    );
}

/// The ASK form of the same defect, in the other direction: `$value` and
/// `$hi` unbound inside the nested group made its filter fail for EVERY focus
/// node, so a node inside the bound was reported as a violation.
#[test]
fn component_parameters_reach_a_nested_group_in_an_ask() {
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:MaxComponent a sh:ConstraintComponent ;
  sh:parameter [ sh:path ex:hi ] ;
  sh:validator [
    a sh:SPARQLAskValidator ;
    sh:message "too big" ;
    sh:ask """ASK { { $value <http://ex.org/n> ?n . FILTER (?n <= $hi) } }"""
  ] .
ex:ItemShape a sh:NodeShape ; sh:targetClass ex:Item ; ex:hi 10 .
"#;
    let r = validate("nested-ask", RANGE_DATA, shapes);
    assert_eq!(r["conforms"], false, "{r}");
    assert_eq!(focus_nodes(&r), vec!["http://ex.org/b".to_string()], "{r}");
}

/// A blank focus node, and a parameter the ASK reads only in a FILTER. Each
/// was written into the query as `VALUES`, and a blank focus made the query
/// unparseable, so the run was `conforms: null` with one skip per blank
/// person (#495). Upstream Oxigraph could not substitute `$minAge` either: it
/// projects an ASK on the variables in scope, and a FILTER-only variable is
/// not one, so the pinned fork projects it.
#[test]
fn a_blank_focus_and_a_filter_only_parameter_are_prebound() {
    let data = r#"
@prefix ex: <http://ex.org/> .
ex:p17 a ex:Person ; ex:age 17 .
ex:p30 a ex:Person ; ex:age 30 .
[] a ex:Person ; ex:age 16 .
[] a ex:Person ; ex:age 31 .
"#;
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:MinAge a sh:ConstraintComponent ;
  sh:parameter [ sh:path ex:minAge ] ;
  sh:validator [ a sh:SPARQLAskValidator ; sh:message "too young" ;
    sh:ask """ASK { $this <http://ex.org/age> ?a . { FILTER(bound($this)) } FILTER(?a >= $minAge) }""" ] .
ex:Adult a sh:NodeShape ; sh:targetClass ex:Person ; ex:minAge 18 .
"#;
    let report = validate("blank-focus-filter-param", data, shapes);
    assert_eq!(report["conforms"], false, "{report}");
    assert!(
        report["skipped_constraints"]
            .as_array()
            .is_none_or(|s| s.is_empty()),
        "nothing may be skipped: {report}"
    );
    let focus = focus_nodes(&report);
    assert_eq!(focus.len(), 2, "the two under-18s, IRI and blank: {report}");
    assert!(focus.contains(&"http://ex.org/p17".to_string()), "{report}");
    assert!(focus.iter().any(|f| f.starts_with("_:")), "{report}");
}

/// A parameter whose value is a blank node is pre-bound like any other term.
#[test]
fn a_blank_parameter_value_is_prebound() {
    let data = r#"
@prefix ex: <http://ex.org/> .
ex:x ex:knows ex:y .
"#;
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:Knows a sh:ConstraintComponent ;
  sh:parameter [ sh:path ex:mustKnow ] ;
  sh:validator [ a sh:SPARQLAskValidator ; sh:message "does not know" ;
    sh:ask """ASK { $this <http://ex.org/knows> $mustKnow }""" ] .
ex:S a sh:NodeShape ; sh:targetNode ex:x ; ex:mustKnow [ ex:label "anon" ] .
"#;
    let report = validate("blank-param", data, shapes);
    assert_eq!(report["conforms"], false, "{report}");
    assert_eq!(focus_nodes(&report), vec!["http://ex.org/x".to_string()]);
}
