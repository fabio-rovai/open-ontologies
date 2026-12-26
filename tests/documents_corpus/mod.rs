// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The synthetic corpus under `tests/fixtures/documents/`, about invented
//! companies and people, and what a careful extractor reads in it. One
//! contradiction is planted: the board minutes (PDF, page 2) and the press
//! release name different chief executives of Brindlewick Instruments Ltd.
//!
//! [`facts_for`] plays the extractor: it returns the facts whose quote is in
//! the passage, plus one made-up quote and one value missing from its quote,
//! which the gates must drop.

#![allow(dead_code)]

use std::path::PathBuf;

use serde_json::{Value, json};

pub fn corpus() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/documents")
}

/// The five documents, the CSV that is skipped, and the chunks they make.
pub const DOCUMENTS: usize = 5;
pub const CHUNKS: usize = 6;
/// Facts the gates keep from the whole corpus.
pub const KEPT: usize = 13;

pub const PLANTED: &str = "Found 1 contradiction: Brindlewick Instruments Ltd's chief executive is Mara Ellison (board-minutes.pdf, page 2) and Tobias Renn (press-release.md).";

/// As the extractor copies it, with a straight apostrophe.
pub const MINUTES_QUOTE: &str =
    "Mara Ellison has been Brindlewick Instruments' chief executive since 2021.";
/// As the PDF has it: code 0x27 in the standard encoding of a Type 1 font is
/// the right single quotation mark.
pub const MINUTES_SENTENCE: &str =
    "Mara Ellison has been Brindlewick Instruments\u{2019} chief executive since 2021.";
pub const RELEASE_QUOTE: &str =
    "Brindlewick Instruments Ltd today named Tobias Renn as its chief executive.";

const BRINDLEWICK: &str = "Brindlewick Instruments Ltd";

fn entity(s: &str, st: &str, p: &str, o: &str, ot: &str, single: bool, quote: &str) -> Value {
    json!({"subject": s, "subject_type": st, "predicate": p, "object": o, "object_kind": "entity", "object_type": ot, "single_valued": single, "quote": quote})
}

fn value(s: &str, st: &str, p: &str, o: &str, single: bool, quote: &str) -> Value {
    json!({"subject": s, "subject_type": st, "predicate": p, "object": o, "object_kind": "value", "single_valued": single, "quote": quote})
}

/// Every fact the corpus states, keyed by the sentence it comes from.
pub fn table() -> Vec<Value> {
    vec![
        value(
            BRINDLEWICK,
            "Company",
            "founded in",
            "2012",
            true,
            "Brindlewick Instruments Ltd was founded in 2012.",
        ),
        entity(
            BRINDLEWICK,
            "Company",
            "chief executive",
            "Mara Ellison",
            "Person",
            true,
            MINUTES_QUOTE,
        ),
        entity(
            BRINDLEWICK,
            "Company",
            "chief executive",
            "Tobias Renn",
            "Person",
            true,
            RELEASE_QUOTE,
        ),
        entity(
            "Tobias Renn",
            "Person",
            "previously worked at",
            "Velloran Optics Ltd",
            "Company",
            false,
            "Tobias Renn joins from Velloran Optics Ltd, where he led the sensors division.",
        ),
        value(
            BRINDLEWICK,
            "Company",
            "founded in",
            "2012",
            true,
            "Brindlewick Instruments Ltd was founded in 2012 and makes laboratory balances.",
        ),
        value(
            BRINDLEWICK,
            "Company",
            "makes",
            "laboratory balances",
            false,
            "Brindlewick Instruments Ltd was founded in 2012 and makes laboratory balances.",
        ),
        value(
            "Velloran Optics Ltd",
            "Company",
            "founded in",
            "2009",
            true,
            "Velloran Optics Ltd was founded in 2009.",
        ),
        entity(
            "Velloran Optics Ltd",
            "Company",
            "chief executive",
            "Ines Varga",
            "Person",
            true,
            "Ines Varga is the chief executive of Velloran Optics Ltd.",
        ),
        entity(
            "Velloran Optics Ltd",
            "Company",
            "supplies lenses to",
            BRINDLEWICK,
            "Company",
            false,
            "Velloran Optics Ltd supplies lenses to Brindlewick Instruments Ltd.",
        ),
        entity(
            "Fenwold Logistics Ltd",
            "Company",
            "delivers components to",
            BRINDLEWICK,
            "Company",
            false,
            "Fenwold Logistics Ltd delivers components to Brindlewick Instruments Ltd.",
        ),
        entity(
            "Fenwold Logistics Ltd",
            "Company",
            "chief executive",
            "Dalia Moss",
            "Person",
            true,
            "Its chief executive is Dalia Moss.",
        ),
        entity(
            BRINDLEWICK,
            "Company",
            "based in",
            "Corrimby",
            "Place",
            true,
            "Brindlewick Instruments Ltd is based in Corrimby.",
        ),
        value(
            BRINDLEWICK,
            "Company",
            "employees",
            "140",
            true,
            "The factory employs 140 people & runs two shifts.",
        ),
    ]
}

/// What a careless extractor adds: a quote the document does not contain, and
/// a value its quote does not contain. Each is keyed by a sentence that is in
/// the corpus, so it is returned with the passage that holds that sentence.
pub fn mistakes() -> Vec<(&'static str, Value)> {
    vec![
        (
            RELEASE_QUOTE,
            value(
                "Tobias Renn",
                "Person",
                "born in",
                "1980",
                true,
                "Tobias Renn was born in 1980.",
            ),
        ),
        (
            "The company is based in Thessel Vale.",
            entity(
                "Velloran Optics Ltd",
                "Company",
                "based in",
                "Thessel Vale Park",
                "Place",
                true,
                "The company is based in Thessel Vale.",
            ),
        ),
    ]
}

/// The facts an extractor returns for a passage: each fact of [`table`]
/// whose quote is in it, and each of [`mistakes`] whose key sentence is. An
/// extractor writes a curly apostrophe as a straight one, so the passage is
/// read that way.
pub fn facts_for(passage: &str) -> Vec<Value> {
    let passage = passage.replace(['\u{2018}', '\u{2019}'], "'");
    let mut out: Vec<Value> = table()
        .into_iter()
        .filter(|f| passage.contains(f["quote"].as_str().unwrap()))
        .collect();
    for (key, fact) in mistakes() {
        if passage.contains(key) {
            out.push(fact);
        }
    }
    out
}
