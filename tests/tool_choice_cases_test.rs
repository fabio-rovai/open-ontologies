// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! **The tool-choice cases name tools that exist.**
//!
//! `benchmark/tool_choice` scores a model against the tools each case accepts. A
//! renamed tool would leave a case no model can pass, and the score would drop
//! for a reason that has nothing to do with the descriptions.

use std::collections::BTreeSet;
use std::path::Path;

#[test]
fn every_case_names_only_registered_tools() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |p: &str| std::fs::read_to_string(root.join(p)).unwrap();
    let src = read("src/server.rs");
    let registered: BTreeSet<&str> = src
        .split("#[tool(name = \"")
        .skip(1)
        .map(|rest| &rest[..rest.find('"').unwrap()])
        .collect();
    let file: serde_json::Value =
        serde_json::from_str(&read("benchmark/tool_choice/cases.json")).unwrap();
    let cases = file["cases"].as_array().unwrap();
    assert!(!cases.is_empty());

    let mut ids = BTreeSet::new();
    for case in cases {
        let id = case["id"].as_str().unwrap();
        assert!(ids.insert(id), "case id {id} is used twice");

        let task = case["task"].as_str().unwrap();
        for tool in &registered {
            assert!(!task.contains(tool), "{id} gives the answer away by naming {tool}");
        }

        let accept = case["accept"].as_array().unwrap();
        assert!(!accept.is_empty(), "{id} accepts nothing");
        for tool in accept {
            let tool = tool.as_str().unwrap();
            assert!(registered.contains(tool), "{id} accepts {tool}, which is not a tool");
        }

        // `why` names the tool a model is likely to mix up, so it goes stale the
        // same way.
        let why = case.get("why").map_or("", |w| w.as_str().unwrap());
        for word in why.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
            assert!(
                !word.starts_with("onto_") || registered.contains(word),
                "{id} mentions {word}, which is not a tool"
            );
        }
    }
}
