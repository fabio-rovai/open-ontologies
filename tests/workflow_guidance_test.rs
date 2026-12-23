// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! **Every guide that tells an agent to reason tells it to check first.**
//!
//! `CLAUDE.md` says to call `onto_defects` before `onto_reason`, because a
//! self-contradicting ontology makes every inference suspect. An agent only
//! reads the guide it was given. Three skill files and the `ingest_data` prompt
//! reached `onto_reason` without naming the check, so these tests read each
//! guide on its own.
//!
//! A guide that applies an ontology to data checks it before the first data
//! step, not merely before reasoning (#540): a defect fixed after the ingest
//! changes the ontology the mapping, the ingest and the SHACL run were made
//! against, so all three have to be done again. And the one-call pipeline,
//! `onto_extend`, does not run the check, so every line that offers it says to.

use std::path::PathBuf;

fn read(p: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(p);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{p}: {e}"))
}

/// The guides an agent may be given: the repository's own instructions and
/// the three skill files.
const GUIDES: [&str; 4] = [
    "CLAUDE.md",
    "SKILL.md",
    "skills/ontology-engineer.md",
    "skills/ontology-engineering/SKILL.md",
];

/// The `##` sections of a skill file. Each holds one workflow at most, so the
/// check named in one does not stand in for another.
fn sections(text: &str) -> impl Iterator<Item = &str> {
    text.split("\n## ").skip(1)
}

/// `onto_reason` as a whole name, so `onto_reason_incremental` does not match.
fn first_reason(text: &str) -> Option<usize> {
    text.match_indices("onto_reason")
        .find(|(i, m)| !text[i + m.len()..].starts_with('_'))
        .map(|(i, _)| i)
}

/// The first mention of `tool` as a whole name.
fn first(text: &str, tool: &str) -> Option<usize> {
    text.match_indices(tool)
        .find(|(i, m)| {
            !text[i + m.len()..].starts_with(|c: char| c == '_' || c.is_ascii_alphanumeric())
        })
        .map(|(i, _)| i)
}

/// The tools that put data into the store or prepare its mapping.
/// `onto_import_schema` is not one: it builds the ontology itself from a
/// database schema, so the check rightly comes after it.
const DATA_STEPS: [&str; 4] = ["onto_map", "onto_ingest", "onto_sql_ingest", "onto_extend"];

/// Where the first data step is named, outside reference tables: a table lists
/// tools in no order, so its rows are not steps.
fn first_data_step(text: &str) -> Option<usize> {
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        if !line.trim_start().starts_with('|') {
            if let Some(i) = DATA_STEPS.iter().filter_map(|t| first(line, t)).min() {
                return Some(offset + i);
            }
        }
        offset += line.len();
    }
    None
}

/// A guide that reasons, or offers the one-call pipeline that does, names the
/// check; and wherever the check is named, it comes before the first data step
/// and before reasoning. A section that only names an ingest tool, such as a
/// note on connection strings, is not a pipeline and needs no check.
fn assert_checks_first(name: &str, text: &str) {
    let reason = first_reason(text);
    let reasons = reason.is_some() || first(text, "onto_extend").is_some();
    let Some(defects) = text.find("onto_defects") else {
        assert!(!reasons, "{name} reasons and never names onto_defects");
        return;
    };
    if let Some(reason) = reason {
        assert!(
            defects < reason,
            "{name} names onto_defects only after onto_reason"
        );
    }
    if let Some(data) = first_data_step(text) {
        assert!(
            defects <= data,
            "{name} names onto_defects only after a data step: check the ontology before any \
             data is mapped or ingested"
        );
    }
}

#[test]
fn every_line_that_offers_onto_extend_says_to_check_first() {
    for p in GUIDES {
        for line in read(p)
            .lines()
            .filter(|l| first(l, "onto_extend").is_some())
        {
            // A table row names the tool and what it does; the line that
            // offers it as a shortcut is the one that has to say so.
            if line.trim_start().starts_with('|') {
                continue;
            }
            assert!(
                line.contains("onto_defects"),
                "{p} offers onto_extend without saying to run onto_defects first: {line}"
            );
        }
    }
    let src = read("src/server.rs");
    let at = src
        .find("name = \"onto_extend\"")
        .expect("onto_extend is a tool");
    let description = &src[at..at + src[at..].find("\")]").expect("a closed attribute")];
    assert!(
        description.contains("onto_defects"),
        "onto_extend's description does not say to run onto_defects first"
    );
}

#[test]
fn every_skill_file_checks_before_it_reasons() {
    for p in GUIDES {
        let text = read(p);
        assert!(
            first_reason(&text).is_some(),
            "{p} no longer mentions onto_reason"
        );
        for section in sections(&text) {
            let title = section.lines().next().unwrap_or_default();
            assert_checks_first(&format!("{p}, \"{title}\""), section);
        }
    }
}

#[test]
fn every_prompt_checks_before_it_reasons() {
    let src = read("src/server.rs");
    let prompts: Vec<&str> = src.split("#[prompt(name = \"").skip(1).collect();
    assert_eq!(
        prompts.len(),
        6,
        "the prompt scan is not finding the prompts"
    );
    for p in &prompts {
        let name = &p[..p.find('"').expect("unterminated prompt name")];
        // The last chunk runs to the end of the file, so stop at the function's
        // return value.
        let body = &p[..p
            .find(".with_description(")
            .expect("a prompt has a description")];
        assert_checks_first(name, body);
        if ["build_ontology", "validate_ontology", "ingest_data"].contains(&name) {
            assert!(
                body.contains("onto_defects"),
                "{name} must name onto_defects"
            );
        }
    }
}
