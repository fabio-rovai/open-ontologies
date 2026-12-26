// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! `onto_extract_scaffold` marks a property required when the ontology says
//! every instance has one (#584).
//!
//! Every property used to come back `required: false`, so
//! `onto_extract_validate` could never report `missing_required`. The flag now
//! comes from `sh:minCount` 1 or more on a shape that targets the class, or
//! from an `owl:minCardinality`, `owl:cardinality` or `owl:someValuesFrom`
//! restriction the class is a subclass of. Each source is pinned on its own,
//! with the near misses that must stay optional beside it.

use std::sync::Arc;

use open_ontologies::extract_scaffold::{ExtractionScaffold, build_scaffold, validate_extraction};
use open_ontologies::graph::GraphStore;
use oxigraph::io::RdfFormat;

const PREFIXES: &str = r#"
@prefix ex: <https://example.org/> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
ex:Order a owl:Class ; rdfs:label "Order" .
ex:reference a owl:DatatypeProperty ; rdfs:domain ex:Order ; rdfs:range xsd:string ; rdfs:label "reference" .
ex:note a owl:DatatypeProperty ; rdfs:domain ex:Order ; rdfs:range xsd:string ; rdfs:label "note" .
"#;

fn scaffold(extra: &str) -> ExtractionScaffold {
    let graph = Arc::new(GraphStore::new());
    graph
        .load_turtle(&format!("{PREFIXES}{extra}"), None)
        .unwrap();
    build_scaffold(&graph, "https://example.org/Order").unwrap()
}

fn required(s: &ExtractionScaffold, label: &str) -> bool {
    s.property_schema
        .iter()
        .find(|p| p.property_label.as_deref() == Some(label))
        .unwrap_or_else(|| panic!("{label} is not in the schema: {:?}", s.property_schema))
        .required
}

fn missing_required(s: &ExtractionScaffold, extraction: &str) -> Vec<String> {
    validate_extraction(s, extraction)
        .unwrap()
        .issues
        .into_iter()
        .filter(|i| i.kind == "missing_required")
        .filter_map(|i| i.field)
        .collect()
}

#[test]
fn with_no_axiom_every_property_stays_optional() {
    let s = scaffold("");
    assert!(!required(&s, "reference"));
    assert!(!required(&s, "note"));
    assert!(missing_required(&s, r#"[{}]"#).is_empty());
}

#[test]
fn sh_min_count_one_on_a_shape_targeting_the_class_makes_it_required() {
    let s = scaffold(
        "ex:OrderShape a sh:NodeShape ; sh:targetClass ex:Order ;
           sh:property [ sh:path ex:reference ; sh:minCount 1 ] ;
           sh:property [ sh:path ex:note ; sh:minCount 0 ] .",
    );
    assert!(required(&s, "reference"));
    assert!(!required(&s, "note"), "sh:minCount 0 requires nothing");
    assert_eq!(missing_required(&s, r#"[{"note":"x"}]"#), ["reference"]);
    assert!(missing_required(&s, r#"[{"reference":"A-1"}]"#).is_empty());
    assert!(
        s.prompt_template
            .contains("`reference` (range: `http://www.w3.org/2001/XMLSchema#string`, required)")
    );
}

#[test]
fn a_shape_that_is_the_class_targets_it_implicitly() {
    let s = scaffold(
        "ex:Order a sh:NodeShape ; sh:property [ sh:path ex:reference ; sh:minCount 2 ] .",
    );
    assert!(required(&s, "reference"));
}

#[test]
fn a_shape_on_a_superclass_reaches_the_subclass() {
    let graph = Arc::new(GraphStore::new());
    graph
        .load_turtle(
            &format!(
                "{PREFIXES}
                 ex:Record a owl:Class .
                 ex:Order rdfs:subClassOf ex:Record .
                 ex:RecordShape a sh:NodeShape ; sh:targetClass ex:Record ;
                   sh:property [ sh:path ex:reference ; sh:minCount 1 ] ."
            ),
            None,
        )
        .unwrap();
    let s = build_scaffold(&graph, "https://example.org/Order").unwrap();
    assert!(required(&s, "reference"));
    assert!(!required(&s, "note"));
}

#[test]
fn owl_min_cardinality_and_cardinality_make_it_required() {
    for axiom in ["owl:minCardinality", "owl:cardinality"] {
        let s = scaffold(&format!(
            "ex:Order rdfs:subClassOf [ a owl:Restriction ; owl:onProperty ex:reference ;
               {axiom} \"1\"^^xsd:nonNegativeInteger ] ."
        ));
        assert!(required(&s, "reference"), "{axiom} 1");
        assert!(!required(&s, "note"), "{axiom} names reference only");
        assert_eq!(
            missing_required(&s, r#"[{"note":"x"}]"#),
            ["reference"],
            "{axiom}"
        );
    }
}

#[test]
fn a_cardinality_of_zero_or_a_maximum_requires_nothing() {
    for axiom in [
        "owl:minCardinality \"0\"^^xsd:nonNegativeInteger",
        "owl:cardinality \"0\"^^xsd:nonNegativeInteger",
        "owl:maxCardinality \"1\"^^xsd:nonNegativeInteger",
        "owl:allValuesFrom xsd:string",
    ] {
        let s = scaffold(&format!(
            "ex:Order rdfs:subClassOf [ a owl:Restriction ; owl:onProperty ex:reference ; {axiom} ] ."
        ));
        assert!(!required(&s, "reference"), "{axiom}");
    }
}

#[test]
fn owl_some_values_from_makes_it_required() {
    let s = scaffold(
        "ex:Order rdfs:subClassOf [ a owl:Restriction ; owl:onProperty ex:reference ;
           owl:someValuesFrom xsd:string ] .",
    );
    assert!(required(&s, "reference"));
}

#[test]
fn a_restriction_on_a_superclass_is_inherited() {
    let s = scaffold(
        "ex:Record a owl:Class .
         ex:Order rdfs:subClassOf ex:Record .
         ex:Record rdfs:subClassOf [ a owl:Restriction ; owl:onProperty ex:reference ;
           owl:minCardinality \"1\"^^xsd:nonNegativeInteger ] .",
    );
    assert!(required(&s, "reference"));
}

#[test]
fn a_required_property_with_no_domain_joins_the_schema() {
    let s = scaffold(
        "ex:customer a owl:ObjectProperty ; rdfs:label \"customer\" ; rdfs:range ex:Customer .
         ex:Order rdfs:subClassOf [ a owl:Restriction ; owl:onProperty ex:customer ;
           owl:someValuesFrom ex:Customer ] .",
    );
    let spec = s
        .property_schema
        .iter()
        .find(|p| p.property_iri == "https://example.org/customer")
        .expect("the required property is in the schema");
    assert!(spec.required);
    assert_eq!(spec.range, "https://example.org/Customer");
    assert_eq!(
        missing_required(&s, r#"[{"reference":"A-1"}]"#),
        ["customer"]
    );
}

#[test]
fn shapes_in_a_named_graph_count_as_well() {
    let graph = Arc::new(GraphStore::new());
    let trig = format!(
        "{PREFIXES}
         <https://example.org/shapes> {{
           ex:OrderShape a sh:NodeShape ; sh:targetClass ex:Order ;
             sh:property [ sh:path ex:reference ; sh:minCount 1 ] .
         }}"
    );
    graph.load_content(&trig, RdfFormat::TriG).unwrap();
    let s = build_scaffold(&graph, "https://example.org/Order").unwrap();
    assert!(required(&s, "reference"));
}
