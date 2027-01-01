// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

use open_ontologies::drift::DriftDetector;
use open_ontologies::state::StateDb;
use tempfile::NamedTempFile;

fn setup() -> StateDb {
    let tmp = NamedTempFile::new().unwrap();
    let path = tmp.path().to_path_buf();
    std::mem::forget(tmp);
    StateDb::open(&path).unwrap()
}

#[test]
fn test_drift_no_changes() {
    let db = setup();

    let v1 = r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:Dog a owl:Class .
        ex:Cat a owl:Class .
    "#;

    let detector = DriftDetector::new(db);
    let result = detector.detect(v1, v1).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

    assert!(parsed["likely_renames"].as_array().unwrap().is_empty());
    assert!(parsed["added"].as_array().unwrap().is_empty());
    assert!(parsed["removed"].as_array().unwrap().is_empty());
    assert!(parsed["drift_velocity"].as_f64().unwrap() < 0.01);
}

#[test]
fn test_drift_detects_addition_and_removal() {
    let db = setup();

    let v1 = r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:Dog a owl:Class .
        ex:Cat a owl:Class .
    "#;

    let v2 = r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:Dog a owl:Class .
        ex:Bird a owl:Class .
    "#;

    let detector = DriftDetector::new(db);
    let result = detector.detect(v1, v2).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

    assert!(parsed["removed"].as_array().unwrap().iter().any(|v| v.as_str().unwrap().contains("Cat")));
    assert!(parsed["added"].as_array().unwrap().iter().any(|v| v.as_str().unwrap().contains("Bird")));
}

#[test]
fn test_drift_detects_likely_rename_by_domain_range() {
    let db = setup();

    let v1 = r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
        @prefix ex: <http://example.org/> .
        ex:authoredBy a owl:ObjectProperty ;
            rdfs:domain ex:Paper ;
            rdfs:range ex:Person .
    "#;

    let v2 = r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
        @prefix ex: <http://example.org/> .
        ex:writtenBy a owl:ObjectProperty ;
            rdfs:domain ex:Paper ;
            rdfs:range ex:Person .
    "#;

    let detector = DriftDetector::new(db);
    let result = detector.detect(v1, v2).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

    let renames = parsed["likely_renames"].as_array().unwrap();
    assert!(!renames.is_empty());
    assert!(renames[0]["from"].as_str().unwrap().contains("authoredBy"));
    assert!(renames[0]["to"].as_str().unwrap().contains("writtenBy"));
    assert!(renames[0]["confidence"].as_f64().unwrap() > 0.5);
}

/// A property that states only a range is still compared by its range when
/// another property of the same version states a domain.
#[test]
fn a_range_only_property_is_compared_by_its_range() {
    let version = |property: &str| {
        format!(
            r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
        @prefix ex: <http://example.org/> .
        ex:title a owl:DatatypeProperty ; rdfs:domain ex:Document .
        ex:{property} a owl:ObjectProperty ; rdfs:range ex:Person .
    "#
        )
    };

    let result = DriftDetector::new(setup())
        .detect(&version("createdBy"), &version("creator"))
        .unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

    let renames = parsed["likely_renames"].as_array().unwrap();
    assert_eq!(renames.len(), 1, "{parsed}");
    assert_eq!(renames[0]["signals"]["domain_range_match"], true, "{parsed}");
}

/// Several ranges are compared as a set, whatever order they are written in.
#[test]
fn several_ranges_match_only_as_the_same_set() {
    let matches = |old: &str, new: &str| {
        let version = |property: &str, ranges: &str| {
            format!(
                r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
        @prefix ex: <http://example.org/> .
        ex:{property} a owl:ObjectProperty ; rdfs:range {ranges} .
    "#
            )
        };
        let result = DriftDetector::new(setup())
            .detect(&version("createdBy", old), &version("creator", new))
            .unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
        parsed["likely_renames"][0]["signals"]["domain_range_match"].as_bool().unwrap()
    };

    assert!(matches("ex:A , ex:B", "ex:B , ex:A"), "the same set in another order");
    assert!(!matches("ex:A , ex:B", "ex:C , ex:B"), "only B is shared, written last");
    assert!(!matches("ex:B , ex:A", "ex:B , ex:C"), "only B is shared, written first");
}

/// The similarity `drift` gives to a class that changed its IRI from `C1` to
/// `N7`, with these labels before and after.
fn label_similarity_of_a_renamed_class(old: &str, new: &str) -> f64 {
    let version = |class: &str, labels: &str| {
        format!(
            r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
        @prefix ex: <http://example.org/> .
        ex:{class} a owl:Class ; rdfs:label {labels} .
    "#
        )
    };
    let result = DriftDetector::new(setup())
        .detect(&version("C1", old), &version("N7", new))
        .unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
    // Below the reporting threshold there is no candidate, and so no score.
    parsed["likely_renames"][0]["signals"]["label_similarity"].as_f64().unwrap_or(0.0)
}

/// A translation that only one version has is not compared with a label in
/// another language, wherever it is written.
#[test]
fn a_translation_in_one_version_only_does_not_hide_a_rename() {
    let three = r#""Invoice"@en , "Rechnung"@de , "Fatura"@tr"#;
    for one in [r#""Invoice"@en"#, r#""Rechnung"@de"#, r#""Fatura"@tr"#] {
        assert_eq!(label_similarity_of_a_renamed_class(three, one), 1.0, "{one} kept");
        assert_eq!(label_similarity_of_a_renamed_class(one, three), 1.0, "others added to {one}");
    }
}

/// Two terms that share a word in one language are not the same term when
/// their labels in another language differ.
#[test]
fn one_equal_translation_does_not_outweigh_the_others() {
    let bank = r#""Bank"@de , "Bench"@en"#;
    let institute = r#""Bank"@de , "Financial institution"@en"#;
    let similarity = label_similarity_of_a_renamed_class(bank, institute);
    assert!(similarity < 0.8, "{similarity}");
}

/// With no language in common the labels are still compared, as a single
/// label always was, and the language tag is read without regard to case.
#[test]
fn a_tag_added_to_a_label_keeps_the_match() {
    assert_eq!(label_similarity_of_a_renamed_class(r#""Invoice""#, r#""Invoice"@en"#), 1.0);
    assert_eq!(
        label_similarity_of_a_renamed_class(
            r#""Invoice"@en-GB , "Rechnung"@de"#,
            r#""Invoice"@en-gb"#
        ),
        1.0
    );
}

#[test]
fn test_drift_label_similarity() {
    let db = setup();

    let v1 = r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
        @prefix ex: <http://example.org/> .
        ex:DomesticCat a owl:Class ; rdfs:label "Domestic Cat" .
    "#;

    let v2 = r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
        @prefix ex: <http://example.org/> .
        ex:HouseCat a owl:Class ; rdfs:label "House Cat" .
    "#;

    let detector = DriftDetector::new(db);
    let result = detector.detect(v1, v2).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

    let renames = parsed["likely_renames"].as_array().unwrap();
    assert!(!renames.is_empty());
    assert!(renames[0]["signals"]["label_similarity"].as_f64().unwrap() > 0.3);
}

#[test]
fn test_drift_velocity() {
    let db = setup();

    let v1 = r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:A a owl:Class .
        ex:B a owl:Class .
        ex:C a owl:Class .
        ex:D a owl:Class .
    "#;

    // Replace 3 of 4 classes = high drift
    let v2 = r#"
        @prefix owl: <http://www.w3.org/2002/07/owl#> .
        @prefix ex: <http://example.org/> .
        ex:A a owl:Class .
        ex:X a owl:Class .
        ex:Y a owl:Class .
        ex:Z a owl:Class .
    "#;

    let detector = DriftDetector::new(db);
    let result = detector.detect(v1, v2).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

    assert!(parsed["drift_velocity"].as_f64().unwrap() > 0.5);
}

#[test]
fn test_drift_feedback_improves_confidence() {
    let db = setup();
    let detector = DriftDetector::new(db);

    detector.record_feedback("ex:a", "ex:b", "rename", 0.8, "rename",
        true, 0.9, false, true);
    detector.record_feedback("ex:c", "ex:d", "rename", 0.6, "different_concept",
        false, 0.3, false, false);

    let weights = detector.get_learned_weights();
    assert_eq!(weights.len(), 4);
}

#[test]
fn test_jaro_winkler_similarity() {
    use open_ontologies::drift::jaro_winkler;
    assert!(jaro_winkler("authoredBy", "authoredBy") > 0.99);
    assert!(jaro_winkler("authoredBy", "writtenBy") > 0.4);
    assert!(jaro_winkler("Dog", "Cat") < 0.6);
    assert!(jaro_winkler("DomesticCat", "HouseCat") > 0.5);
}
