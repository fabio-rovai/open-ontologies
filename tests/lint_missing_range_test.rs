// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! `lint` reports a declared property with no `rdfs:range`.
//!
//! The CLI help and the `onto_lint` description both promise range checks, but
//! `collect_lint_issues` had a missing-domain query and no missing-range one,
//! so a property with no range passed lint in silence (#444). The rule is
//! `info`, like `missing_domain`, and the Python lite engine already had it.

use open_ontologies::ontology::OntologyService;

const REPRO: &str = r#"
@prefix ex:   <http://example.org/ns#> .
@prefix owl:  <http://www.w3.org/2002/07/owl#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd:  <http://www.w3.org/2001/XMLSchema#> .
ex:Pump a owl:Class ; rdfs:label "Pump" .
ex:Valve a owl:Class ; rdfs:label "Valve" .
ex:ratedPower a owl:DatatypeProperty ; rdfs:label "rated power" ; rdfs:domain ex:Pump ; rdfs:range xsd:decimal .
ex:serialNumber a owl:DatatypeProperty ; rdfs:label "serial number" ; rdfs:domain ex:Pump ; rdfs:range xsd:string .
ex:connectedTo a owl:ObjectProperty ; rdfs:label "connected to" ; rdfs:domain ex:Pump .
ex:tagNumber a owl:DatatypeProperty ; rdfs:label "tag number" ; rdfs:domain ex:Valve .
"#;

fn issues_of(kind: &str, ttl: &str) -> Vec<serde_json::Value> {
    let out: serde_json::Value =
        serde_json::from_str(&OntologyService::lint(ttl).unwrap()).unwrap();
    let mut v: Vec<serde_json::Value> = out["issues"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["type"] == kind)
        .cloned()
        .collect();
    v.sort_by_key(|i| i["entity"].as_str().unwrap().to_string());
    v
}

#[test]
fn a_property_with_no_range_is_reported_once_as_info() {
    let found = issues_of("missing_range", REPRO);
    let entities: Vec<&str> = found.iter().map(|i| i["entity"].as_str().unwrap()).collect();
    assert_eq!(
        entities,
        vec!["<http://example.org/ns#connectedTo>", "<http://example.org/ns#tagNumber>"],
        "the object property and the datatype property with no rdfs:range, and nothing else"
    );
    for issue in &found {
        assert_eq!(issue["severity"], "info", "{issue}");
    }
}

#[test]
fn properties_that_declare_a_range_are_not_reported() {
    let ttl = r#"
@prefix ex:   <http://example.org/ns#> .
@prefix owl:  <http://www.w3.org/2002/07/owl#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd:  <http://www.w3.org/2001/XMLSchema#> .
ex:Pump a owl:Class .
ex:connectedTo a owl:ObjectProperty ; rdfs:domain ex:Pump ; rdfs:range ex:Pump .
ex:tagNumber a owl:DatatypeProperty ; rdfs:domain ex:Pump ; rdfs:range xsd:string .
"#;
    assert!(issues_of("missing_range", ttl).is_empty());
}
