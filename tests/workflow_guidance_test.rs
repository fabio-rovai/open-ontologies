// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! **Every guide that tells an agent to reason tells it to check first.**
//!
//! `CLAUDE.md` says to call `onto_defects` before `onto_reason`, because a
//! self-contradicting ontology makes every inference suspect. An agent only
//! reads the guide it was given. Three skill files and the `ingest_data` prompt
//! reached `onto_reason` without naming the check, so these tests read each
//! guide on its own.

use std::path::PathBuf;

fn read(p: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(p);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{p}: {e}"))
}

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

fn assert_checks_first(name: &str, text: &str) {
    let Some(reason) = first_reason(text) else { return };
    let defects = text
        .find("onto_defects")
        .unwrap_or_else(|| panic!("{name} reaches onto_reason and never names onto_defects"));
    assert!(defects < reason, "{name} names onto_defects only after onto_reason");
}

#[test]
fn every_skill_file_checks_before_it_reasons() {
    for p in ["SKILL.md", "skills/ontology-engineer.md", "skills/ontology-engineering/SKILL.md"] {
        let text = read(p);
        assert!(first_reason(&text).is_some(), "{p} no longer mentions onto_reason");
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
    assert_eq!(prompts.len(), 6, "the prompt scan is not finding the prompts");
    for p in &prompts {
        let name = &p[..p.find('"').expect("unterminated prompt name")];
        // The last chunk runs to the end of the file, so stop at the function's
        // return value.
        let body = &p[..p.find(".with_description(").expect("a prompt has a description")];
        assert_checks_first(name, body);
        if ["build_ontology", "validate_ontology", "ingest_data"].contains(&name) {
            assert!(body.contains("onto_defects"), "{name} must name onto_defects");
        }
    }
}
