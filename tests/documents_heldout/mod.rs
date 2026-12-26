// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The held-out corpus under `tests/fixtures/documents-heldout/`, about
//! invented companies, people and places, and what an extractor that words
//! things differently from one document to the next reads in it.
//!
//! Four contradictions are planted, each of another kind: a relation worded
//! differently ("headquarters" and "head office"), one stated from the other
//! side ("chair" and "chairs board of"), and two names written with a legal
//! form in one document and with another or none in the other ("Quenby
//! Agritech Limited" and "Quenby Agritech Ltd", "Pellingham Freight LLP" and
//! "Pellingham Freight"). Two agreements are worded differently ("founded in"
//! and "established in" 1987; "chief engineer" from each side), and two
//! relations take several values ("makes", "carries cargo for"); none of
//! those may be reported.

#![allow(dead_code)]

use std::path::PathBuf;

use serde_json::{Value, json};

pub fn heldout() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/documents-heldout")
}

pub const DOCUMENTS: usize = 5;
pub const CHUNKS: usize = 6;
pub const KEPT: usize = 19;

/// What a settling model that sees the wordings for what they are answers.
pub const SETTLE_REPLY: &str = r#"{"relations": [
  {"canonical": "headquarters", "members": [{"term": "headquarters"}, {"term": "head office"}]},
  {"canonical": "chair", "members": [{"term": "chair"}, {"term": "chairs board of", "inverse": true}]},
  {"canonical": "founded in", "members": ["founded in", "established in"]},
  {"canonical": "chief engineer", "members": [{"term": "chief engineer"}, {"term": "chief engineer of", "inverse": true}]}
], "entities": []}"#;

/// The four contradictions, as the summary words each, in the order the
/// report lists them.
pub const PLANTED: [&str; 4] = [
    "Harrowfield Ceramics Limited's headquarters is Daskworth (harrowfield-annual-report.pdf, page 2) and Tarnby (regional-news.md)",
    "Ostlery Marine Systems plc's chair is Corvin Hale (company-profiles.html) and Ysolde Marr (board-statement.docx)",
    "Pellingham Freight LLP's managing partner is Edric Vane (company-profiles.html) and Tamsin Rook (board-statement.docx)",
    "Quenby Agritech Limited's founded in is 2014 (quenby-press.txt) and 2016 (regional-news.md)",
];

const HARROWFIELD: &str = "Harrowfield Ceramics Limited";
const OSTLERY: &str = "Ostlery Marine Systems plc";

fn entity(s: &str, st: &str, p: &str, o: &str, ot: &str, single: bool, quote: &str) -> Value {
    json!({"subject": s, "subject_type": st, "predicate": p, "object": o, "object_kind": "entity", "object_type": ot, "single_valued": single, "quote": quote})
}

fn value(s: &str, st: &str, p: &str, o: &str, single: bool, quote: &str) -> Value {
    json!({"subject": s, "subject_type": st, "predicate": p, "object": o, "object_kind": "value", "single_valued": single, "quote": quote})
}

/// Every fact the held-out corpus states, worded as it might be read.
pub fn table() -> Vec<Value> {
    vec![
        value(
            HARROWFIELD,
            "Company",
            "founded in",
            "1987",
            true,
            "Harrowfield Ceramics Limited was founded in 1987.",
        ),
        value(
            HARROWFIELD,
            "Company",
            "makes",
            "glazed floor tiles",
            false,
            "The company makes glazed floor tiles.",
        ),
        entity(
            HARROWFIELD,
            "Company",
            "headquarters",
            "Daskworth",
            "Place",
            true,
            "Harrowfield Ceramics Limited has its headquarters in Daskworth.",
        ),
        entity(
            "Pellingham Freight LLP",
            "Company",
            "carries cargo for",
            HARROWFIELD,
            "Company",
            false,
            "Pellingham Freight LLP carries cargo for Harrowfield Ceramics Limited.",
        ),
        entity(
            HARROWFIELD,
            "Company",
            "head office",
            "Tarnby",
            "Place",
            true,
            "The head office of Harrowfield Ceramics Limited is in Tarnby.",
        ),
        value(
            HARROWFIELD,
            "Company",
            "established in",
            "1987",
            true,
            "Harrowfield Ceramics Limited was established in 1987.",
        ),
        value(
            "Quenby Agritech Ltd",
            "Company",
            "founded in",
            "2016",
            true,
            "Quenby Agritech Ltd was founded in 2016.",
        ),
        value(
            "Quenby Agritech Ltd",
            "Company",
            "builds",
            "seed drills",
            false,
            "It builds seed drills.",
        ),
        entity(
            "Pellingham Freight",
            "Company",
            "carries cargo for",
            "Quenby Agritech Ltd",
            "Company",
            false,
            "Pellingham Freight also carries cargo for Quenby Agritech Ltd.",
        ),
        value(
            "Quenby Agritech Limited",
            "Company",
            "founded in",
            "2014",
            true,
            "Quenby Agritech Limited was founded in 2014.",
        ),
        entity(
            "Osric Penhallow",
            "Person",
            "chief engineer of",
            "Quenby Agritech Limited",
            "Company",
            true,
            "Osric Penhallow is the chief engineer of Quenby Agritech Limited.",
        ),
        entity(
            "Quenby Agritech Limited",
            "Company",
            "based in",
            "Stelling Cross",
            "Place",
            true,
            "The company is based in Stelling Cross.",
        ),
        entity(
            OSTLERY,
            "Company",
            "chair",
            "Corvin Hale",
            "Person",
            true,
            "The chair of Ostlery Marine Systems plc is Corvin Hale.",
        ),
        value(
            OSTLERY,
            "Company",
            "makes",
            "tidal gauges",
            false,
            "Ostlery Marine Systems plc also makes tidal gauges.",
        ),
        entity(
            "Pellingham Freight",
            "Company",
            "managing partner",
            "Edric Vane",
            "Person",
            true,
            "The managing partner of Pellingham Freight is Edric Vane.",
        ),
        entity(
            "Quenby Agritech Limited",
            "Company",
            "chief engineer",
            "Osric Penhallow",
            "Person",
            true,
            "Quenby Agritech Limited's chief engineer is Osric Penhallow.",
        ),
        entity(
            "Ysolde Marr",
            "Person",
            "chairs board of",
            OSTLERY,
            "Company",
            true,
            "Ysolde Marr chairs the board of Ostlery Marine Systems plc.",
        ),
        value(
            OSTLERY,
            "Company",
            "makes",
            "sonar buoys",
            false,
            "Ostlery Marine Systems plc makes sonar buoys.",
        ),
        entity(
            "Pellingham Freight LLP",
            "Company",
            "managing partner",
            "Tamsin Rook",
            "Person",
            true,
            "The managing partner of Pellingham Freight LLP is Tamsin Rook.",
        ),
    ]
}

/// The facts of [`table`] whose quote is in the passage.
pub fn facts_for(passage: &str) -> Vec<Value> {
    table()
        .into_iter()
        .filter(|f| passage.contains(f["quote"].as_str().unwrap()))
        .collect()
}
