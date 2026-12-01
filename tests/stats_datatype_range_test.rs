// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! `stats` does not count datatypes as classes.
//!
//! The class count takes every `rdfs:range` object as an implicit class, so
//! `xsd:decimal` and `xsd:string` in a datatype property's range were counted
//! (4 classes reported for 2 declared, #443). A range that is an XSD or RDF
//! datatype, or anything declared `rdfs:Datatype`, is a datatype and not a
//! class. An object property's IRI range still counts as an implicit class.

use open_ontologies::graph::GraphStore;

fn classes(ttl: &str) -> serde_json::Value {
    let graph = GraphStore::new();
    graph.load_turtle(ttl, None).unwrap();
    let stats: serde_json::Value = serde_json::from_str(&graph.get_stats().unwrap()).unwrap();
    stats["classes"].clone()
}

#[test]
fn xsd_datatypes_in_a_range_are_not_classes() {
    let ttl = r#"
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
    assert_eq!(classes(ttl), 2, "ex:Pump and ex:Valve only");
}

#[test]
fn rdf_datatypes_and_declared_datatypes_are_not_classes() {
    let ttl = r#"
@prefix ex:   <http://example.org/ns#> .
@prefix owl:  <http://www.w3.org/2002/07/owl#> .
@prefix rdf:  <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd:  <http://www.w3.org/2001/XMLSchema#> .
ex:Doc a owl:Class .
ex:Celsius a rdfs:Datatype ; owl:onDatatype xsd:decimal .
ex:title a owl:DatatypeProperty ; rdfs:domain ex:Doc ; rdfs:range rdf:langString .
ex:body a owl:DatatypeProperty ; rdfs:domain ex:Doc ; rdfs:range rdf:HTML .
ex:temperature a owl:DatatypeProperty ; rdfs:domain ex:Doc ; rdfs:range ex:Celsius .
"#;
    assert_eq!(classes(ttl), 1, "ex:Doc only");
}

#[test]
fn an_undeclared_object_property_range_still_counts_as_an_implicit_class() {
    let ttl = r#"
@prefix ex:   <http://example.org/ns#> .
@prefix owl:  <http://www.w3.org/2002/07/owl#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
ex:Pump a owl:Class .
ex:feeds a owl:ObjectProperty ; rdfs:domain ex:Pump ; rdfs:range ex:Tank .
"#;
    assert_eq!(classes(ttl), 2, "ex:Pump declared, ex:Tank implicit from the range");
}
