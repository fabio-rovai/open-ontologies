// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! `onto_support_check` and `onto_support_report` read every claim and every
//! source link (#526).
//!
//! Both queries behind them used to end in `LIMIT 5000`. A graph of 6,000
//! sourced claims was reported as 5,000 claims, and nothing in the output
//! said the graph was larger. The first query builds the map from subject to
//! source, so a claim whose source link fell past its 5,000th row was listed
//! as unsourced while it cited a source.

use open_ontologies::graph::GraphStore;
use open_ontologies::state::StateDb;
use open_ontologies::support::SupportChecker;
use std::fmt::Write;
use std::sync::Arc;

const PREFIXES: &str = "@prefix ex: <http://example.org/> .\n\
                        @prefix prov: <http://www.w3.org/ns/prov#> .\n\
                        @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n";

fn checker(ttl: &str) -> (SupportChecker, tempfile::TempDir) {
    let store = Arc::new(GraphStore::new());
    store.load_turtle(ttl, None).unwrap();
    let dir = tempfile::TempDir::new().unwrap();
    let db = StateDb::open(&dir.path().join("support.db")).unwrap();
    (SupportChecker::new(store, db), dir)
}

fn json(raw: String) -> serde_json::Value {
    serde_json::from_str(&raw).unwrap()
}

/// The graph from the issue: 6,000 subjects, each with one claim and one
/// source.
#[test]
fn six_thousand_claims_are_all_counted_by_check_and_report() {
    let mut ttl = String::from(PREFIXES);
    for i in 0..6000 {
        writeln!(ttl, "ex:c{i} ex:about ex:T ; prov:wasDerivedFrom ex:src{i} .").unwrap();
    }
    let (checker, _dir) = checker(&ttl);

    let check = json(checker.check(None, 25).unwrap());
    let report = json(checker.report(None).unwrap());
    assert_eq!(
        (&check["claims_total"], &report["claims_total"]),
        (&serde_json::json!(6000), &serde_json::json!(6000)),
        "(onto_support_check, onto_support_report)\ncheck: {}\nreport: {report}",
        summary(&check)
    );
    assert_eq!(check["unsourced_total"], 0, "onto_support_check: {}", summary(&check));
    assert_eq!(check["tasks"].as_array().unwrap().len(), 25, "the task list is still capped by limit");

    assert_eq!(report["unsourced_total"], 0, "onto_support_report: {report}");
    assert_eq!(report["unsourced_rate"], 0.0, "onto_support_report: {report}");
}

/// A claim whose source link lies past the 5,000th row of the source query
/// still cites that source.
///
/// Two claims, `ex:a` and `ex:b`, each cite a source that carries 5,000
/// labels. The source query optionally joins each link to the source's
/// label, so each link yields 5,000 rows and the two links yield 10,000.
/// Whichever subject the query reaches second has every one of its rows
/// past row 5,000, so this does not depend on the order the store returns
/// them in: under the cap exactly one of the two claims was listed as
/// unsourced.
#[test]
fn a_source_link_past_row_five_thousand_still_counts() {
    let mut ttl = String::from(PREFIXES);
    ttl.push_str("ex:a ex:about ex:T ; prov:wasDerivedFrom ex:srcA .\n");
    ttl.push_str("ex:b ex:about ex:T ; prov:wasDerivedFrom ex:srcB .\n");
    for i in 0..5000 {
        writeln!(ttl, "ex:srcA rdfs:label \"Source A, name {i}\" .").unwrap();
        writeln!(ttl, "ex:srcB rdfs:label \"Source B, name {i}\" .").unwrap();
    }
    let (checker, _dir) = checker(&ttl);

    let check = json(checker.check(None, 25).unwrap());
    assert_eq!(check["claims_total"], 2, "{}", summary(&check));
    assert_eq!(
        check["unsourced_total"], 0,
        "both claims cite a source: {}",
        summary(&check)
    );
    assert_eq!(check["unsourced"], serde_json::json!([]), "{}", summary(&check));
    let mut subjects: Vec<&str> = check["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["subject"].as_str().unwrap())
        .collect();
    subjects.sort();
    assert_eq!(
        subjects,
        ["http://example.org/a", "http://example.org/b"],
        "each claim gets a verification task against its source"
    );

    let report = json(checker.report(None).unwrap());
    assert_eq!(report["unsourced_total"], 0, "{report}");
    assert_eq!(report["unsourced_rate"], 0.0, "{report}");
}

/// The counts and the unsourced list without the task bodies, so a failure
/// message stays readable.
fn summary(v: &serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "claims_total": v["claims_total"],
        "unsourced_total": v["unsourced_total"],
        "unsourced_rate": v["unsourced_rate"],
        "unsourced": v["unsourced"],
        "tasks": v["tasks"].as_array().map(|t| t.len()),
    })
}
