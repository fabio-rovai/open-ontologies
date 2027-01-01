// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

use open_ontologies::mapping::{MappingConfig, FieldMapping};
use std::collections::HashMap;

#[test]
fn test_mapping_from_csv_headers() {
    let headers = vec!["id".to_string(), "name".to_string(), "category".to_string()];
    let config = MappingConfig::from_headers(&headers, "http://example.org/data/", "http://example.org/ont#Thing");
    assert_eq!(config.mappings.len(), 3);
    assert_eq!(config.base_iri, "http://example.org/data/");
    assert_eq!(config.class, "http://example.org/ont#Thing");
    assert_eq!(config.id_field, "id");
}

#[test]
fn test_mapping_serialize_deserialize() {
    let config = MappingConfig {
        base_iri: "http://example.org/data/".to_string(),
        id_field: "id".to_string(),
        class: "http://example.org/ont#Building".to_string(),
        mappings: vec![
            FieldMapping {
                field: "name".to_string(),
                predicate: "http://www.w3.org/2000/01/rdf-schema#label".to_string(),
                datatype: Some("http://www.w3.org/2001/XMLSchema#string".to_string()),
                class: None,
                lookup: false,
            },
        ],
    };
    let json = serde_json::to_string(&config).unwrap();
    let parsed: MappingConfig = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed.mappings[0].field, "name");
    assert_eq!(parsed.base_iri, "http://example.org/data/");
}

#[test]
fn test_mapping_apply_to_row() {
    let config = MappingConfig {
        base_iri: "http://example.org/data/".to_string(),
        id_field: "id".to_string(),
        class: "http://example.org/ont#Building".to_string(),
        mappings: vec![
            FieldMapping {
                field: "id".to_string(),
                predicate: "http://example.org/ont#id".to_string(),
                datatype: Some("http://www.w3.org/2001/XMLSchema#string".to_string()),
                class: None,
                lookup: false,
            },
            FieldMapping {
                field: "name".to_string(),
                predicate: "http://www.w3.org/2000/01/rdf-schema#label".to_string(),
                datatype: Some("http://www.w3.org/2001/XMLSchema#string".to_string()),
                class: None,
                lookup: false,
            },
        ],
    };
    let row: std::collections::HashMap<String, String> = [
        ("id".to_string(), "b1".to_string()),
        ("name".to_string(), "Tower Bridge".to_string()),
    ].into();
    let triples = config.row_to_triples(&row);
    assert!(triples.len() >= 3); // type + id + name
    assert!(triples.iter().any(|t| t.contains("rdf:type") || t.contains("22-rdf-syntax-ns#type")));
    assert!(triples.iter().any(|t| t.contains("Tower Bridge")));
}

#[test]
fn test_mapping_rows_to_ntriples() {
    let config = MappingConfig {
        base_iri: "http://example.org/data/".to_string(),
        id_field: "id".to_string(),
        class: "http://example.org/ont#Item".to_string(),
        mappings: vec![
            FieldMapping {
                field: "id".to_string(),
                predicate: "http://example.org/ont#id".to_string(),
                datatype: None,
                class: None,
                lookup: false,
            },
            FieldMapping {
                field: "label".to_string(),
                predicate: "http://www.w3.org/2000/01/rdf-schema#label".to_string(),
                datatype: None,
                class: None,
                lookup: false,
            },
        ],
    };
    let rows: Vec<std::collections::HashMap<String, String>> = vec![
        [("id".into(), "a1".into()), ("label".into(), "Alpha".into())].into(),
        [("id".into(), "a2".into()), ("label".into(), "Beta".into())].into(),
    ];
    let nt = config.rows_to_ntriples(&rows);
    assert!(nt.contains("Alpha"));
    assert!(nt.contains("Beta"));
    // Should have triples for both rows
    let lines: Vec<&str> = nt.lines().filter(|l| !l.is_empty()).collect();
    assert!(lines.len() >= 6); // 2 rows * (type + id + label)
}

#[test]
fn rows_without_identifiers_receive_distinct_subjects() {
    let config = MappingConfig {
        base_iri: "http://example.org/data/".to_string(),
        id_field: "id".to_string(),
        class: "http://example.org/ont#Item".to_string(),
        mappings: vec![],
    };
    let rows: Vec<std::collections::HashMap<String, String>> = vec![
        [("id".into(), String::new())].into(),
        [("id".into(), String::new())].into(),
    ];

    let subjects: Vec<_> = config
        .rows_to_ntriples(&rows)
        .lines()
        .map(|triple| {
            triple
                .split_whitespace()
                .next()
                .unwrap()
                .to_string()
        })
        .collect();
    assert_eq!(subjects.len(), 2);
    assert_ne!(subjects[0], subjects[1]);
}

#[test]
fn test_mapping_lookup_field_produces_iri() {
    let config = MappingConfig {
        base_iri: "http://example.org/data/".to_string(),
        id_field: "id".to_string(),
        class: "http://example.org/ont#Item".to_string(),
        mappings: vec![
            FieldMapping {
                field: "category".to_string(),
                predicate: "http://example.org/ont#category".to_string(),
                datatype: None,
                class: Some("http://example.org/ont#Category".to_string()),
                lookup: true,
            },
        ],
    };
    let row: std::collections::HashMap<String, String> = [
        ("id".into(), "x1".into()),
        ("category".into(), "Electronics".into()),
    ].into();
    let triples = config.row_to_triples(&row);
    // lookup field should produce an IRI object, not a literal
    let cat_triple = triples.iter().find(|t| t.contains("ont#category")).unwrap();
    assert!(cat_triple.contains("<http://example.org/data/Electronics>"));
    assert!(!cat_triple.contains('"'));
}

#[test]
fn test_mapping_skip_empty_values() {
    let config = MappingConfig {
        base_iri: "http://example.org/data/".to_string(),
        id_field: "id".to_string(),
        class: "http://example.org/ont#Item".to_string(),
        mappings: vec![
            FieldMapping {
                field: "name".to_string(),
                predicate: "http://example.org/ont#name".to_string(),
                datatype: None,
                class: None,
                lookup: false,
            },
        ],
    };
    let row: std::collections::HashMap<String, String> = [
        ("id".into(), "x1".into()),
        ("name".into(), "".into()),
    ].into();
    let triples = config.row_to_triples(&row);
    // Should only have the rdf:type triple, not a triple for empty name
    assert_eq!(triples.len(), 1);
}

fn table(headers: &[&str], lines: &[&[&str]]) -> (Vec<String>, Vec<HashMap<String, String>>) {
    let headers: Vec<String> = headers.iter().map(|h| h.to_string()).collect();
    let rows = lines
        .iter()
        .map(|line| headers.iter().cloned().zip(line.iter().map(|v| v.to_string())).collect())
        .collect();
    (headers, rows)
}

fn generated_id_field(headers: &[&str], lines: &[&[&str]]) -> String {
    let (headers, mut rows) = table(headers, lines);
    let class = "http://example.org/data/Thing";
    MappingConfig::from_rows(&mut rows, &headers, "data.csv", "http://example.org/data/", class).id_field
}

#[test]
fn a_generated_mapping_keeps_a_first_column_that_tells_the_rows_apart() {
    let headers = ["name", "id"];
    let unique: &[&[&str]] = &[&["Ana", "1"], &["Bob", "2"]];
    let one_name_missing: &[&[&str]] = &[&["Ana", "1"], &["", "2"], &["", "3"]];
    let one_line_written_twice: &[&[&str]] = &[&["Ana", "1"], &["Bob", "2"], &["Ana", "1"]];
    for lines in [unique, one_name_missing, one_line_written_twice, &[]] {
        assert_eq!(generated_id_field(&headers, lines), "name", "{lines:?}");
    }
}

#[test]
fn a_generated_mapping_leaves_a_first_column_that_two_rows_share() {
    // Another column identifies the rows only if it is named like an
    // identifier, is filled in every row and is different in every row.
    let shared: &[&[&str]] = &[&["Ana", "1"], &["Ana", "2"]];
    assert_eq!(generated_id_field(&["name", "staff_id"], shared), "staff_id");
    assert_eq!(generated_id_field(&["name", "age"], shared), "__row");
    assert_eq!(generated_id_field(&["name", "__row"], shared), "__row_");
    let gap: &[&[&str]] = &[&["Ana", "1"], &["Ana", ""]];
    assert_eq!(generated_id_field(&["name", "staff_id"], gap), "__row");
    // Different cells that are written as the same IRI.
    let same_iri: &[&[&str]] = &[&["New York", "1"], &["New_York", "2"]];
    assert_eq!(generated_id_field(&["city", "visits"], same_iri), "__row");
}
