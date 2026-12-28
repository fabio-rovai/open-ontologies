// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Apache Ossie ontology import, checked against the reference document.
//!
//! `tests/fixtures/ossie_enterprise_ontology.yaml` is an Ossie ontology document
//! exercising every construct in the 0.2.0.dev0 spec. The expected counts here
//! are cross-checked against an independent Python implementation of the same
//! mapping, so a divergence in either direction shows up as a test failure
//! rather than as a quietly different graph.

use open_ontologies::graph::GraphStore;
use open_ontologies::ossie::{parse_document, parse_requires, to_owl_shacl};
use std::collections::BTreeMap;

const BASE: &str = "https://example.org/onto#";

fn fixture() -> String {
    std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/ossie_enterprise_ontology.yaml"
    ))
    .expect("fixture is present")
}

fn convert() -> open_ontologies::ossie::OssieConversion {
    let document = parse_document(&fixture()).expect("fixture parses");
    to_owl_shacl(&document, Some(BASE), true).expect("fixture converts")
}

#[test]
fn structure_counts_match_the_source_document() {
    let result = convert();
    assert_eq!(result.concepts, 14);
    assert_eq!(result.entity_types, 6);
    assert_eq!(result.value_types, 8);
    assert_eq!(result.relationships, 15);
}

#[test]
fn every_unenforceable_construct_is_reported() {
    let result = convert();
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for issue in &result.issues {
        *counts.entry(issue.kind).or_default() += 1;
    }

    assert_eq!(counts.get("DERIVATION_NOT_EXPRESSIBLE"), Some(&4));
    assert_eq!(counts.get("INVERSE_FUNCTIONAL_DATA_PROPERTY"), Some(&3));
    assert_eq!(counts.get("REQUIRES_NOT_EXPRESSIBLE"), Some(&3));
    assert_eq!(counts.get("NARY_RELATIONSHIP_REIFIED"), Some(&2));
    assert_eq!(counts.get("NARY_MULTIPLICITY_SHACL_ONLY"), Some(&2));
    assert_eq!(counts.get("UNARY_RELATIONSHIP_AS_CLASS"), Some(&2));
    assert_eq!(result.issues.len(), 16);
}

#[test]
fn no_identifier_in_the_document_survives_into_owl() {
    // Every OneToOne in the fixture is onto a ValueType, which is
    // InverseFunctionalDataProperty and therefore outside OWL 2 DL. This is the
    // structural point: fact-based models identify entity types by value types,
    // so an Ossie-to-OWL path that does not also emit SHACL loses every
    // identifier in the model.
    let result = convert();
    let one_to_one = result
        .issues
        .iter()
        .filter(|i| i.kind == "INVERSE_FUNCTIONAL_DATA_PROPERTY")
        .count();
    assert_eq!(one_to_one, 3);
    assert!(!result.turtle.contains("owl:InverseFunctionalProperty"));
}

#[test]
fn shacl_carries_what_owl_cannot() {
    let result = convert();
    // 3 OneToOne uniqueness constraints + 2 n-ary tuple dependencies.
    assert_eq!(result.sparql_constraints, 5);
    assert!(result.turtle.contains("?otherLast != ?last"));
    assert!(result.turtle.contains("FILTER (?other != $this)"));
}

#[test]
fn the_compiled_graph_loads_into_the_store() {
    let result = convert();
    let store = GraphStore::new();
    let triples = store
        .load_turtle(&result.turtle, None)
        .expect("compiled Ossie ontology must load");
    assert!(triples > 300, "expected a full graph, got {triples}");
}

#[test]
fn compiled_ontology_is_queryable() {
    let result = convert();
    let store = GraphStore::new();
    store.load_turtle(&result.turtle, None).expect("loads");

    // The whole point of the compile: an Ossie ontology becomes answerable by
    // SPARQL, which it is not in its native form.
    let answer = store
        .sparql_select(
            "PREFIX owl: <http://www.w3.org/2002/07/owl#> \
             SELECT (COUNT(DISTINCT ?c) AS ?n) WHERE { ?c a owl:Class }",
        )
        .expect("query runs");
    // 6 concepts + 2 unary classes + 2 link classes.
    assert!(answer.contains("10"), "unexpected class count: {answer}");
}

#[test]
fn shacl_is_optional_but_lossy() {
    let document = parse_document(&fixture()).expect("parses");
    let owl_only = to_owl_shacl(&document, Some(BASE), false).expect("converts");
    assert_eq!(owl_only.sparql_constraints, 0);
    assert!(!owl_only.turtle.contains("sh:NodeShape"));
    // The issues are still reported: the constraints are lost, not hidden.
    assert_eq!(owl_only.issues.len(), 16);
}

#[test]
fn requires_parser_does_not_treat_nan_as_xsd_decimal() {
    // Rust's f64 parser accepts IEEE special values, but XSD decimal has no
    // NaN or infinity lexical forms. Preserve these expressions as unrecognised
    // Ossie text instead of emitting ill-typed xsd:decimal facets.
    for expression in [
        "SocialSecurityNr > -inf",
        "SocialSecurityNr < +inf",
        "SocialSecurityNr > -NaN",
    ] {
        assert!(parse_requires(expression).is_none(), "{expression}");
    }

    assert!(parse_requires("SocialSecurityNr > 0.5").is_some());
    assert!(parse_requires("SocialSecurityNr < 10.").is_some());

    let document = parse_document(
        "version: 0.2.0.dev0\nname: SpecialBounds\nontology:\n  - concept: SocialSecurityNr\n    type: ValueType\n    extends: [Integer]\n    requires: [\"SocialSecurityNr > -inf\"]\n",
    )
    .expect("document parses");
    let result = to_owl_shacl(&document, Some(BASE), true).expect("conversion succeeds");
    assert!(!result.turtle.contains("owl:withRestrictions"));
    assert!(result.issues.iter().any(|issue| issue.kind == "REQUIRES_NOT_EXPRESSIBLE"));
}

/// The same document in the two layouts Ossie writers use. Both carry
/// `version: 0.3.0.dev0`, so only the keys differ (#609).
fn layout(list_key: &str, name_key: &str) -> String {
    format!(
        "version: 0.3.0.dev0
name: sales
{list_key}:
- {name_key}: Orders
  type: EntityType
  identify_by: [order_id]
  relationships:
  - name: order_id
    roles: [{{concept: Integer}}]
    multiplicity: OneToOne
  - name: customers
    roles: [{{concept: Customers}}]
    multiplicity: ManyToOne
- {name_key}: Customers
  type: EntityType
"
    )
}

#[test]
fn the_concepts_layout_compiles_to_the_same_graph_as_the_ontology_layout() {
    let compile = |source: String| {
        let document = parse_document(&source).expect("layout parses");
        to_owl_shacl(&document, Some(BASE), true).expect("layout converts")
    };
    let old = compile(layout("ontology", "concept"));
    let new = compile(layout("concepts", "name"));
    assert_eq!(new.concepts, 2);
    assert_eq!(new.relationships, 2);
    assert_eq!(new.turtle, old.turtle);
}

#[test]
fn a_document_with_both_component_lists_is_refused() {
    let both = format!("{}concepts: []\n", layout("ontology", "concept"));
    let err = parse_document(&both).expect_err("two component lists are ambiguous");
    assert!(err.contains("duplicate field"), "{err}");
}
