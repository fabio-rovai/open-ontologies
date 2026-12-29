// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! SABRINA as an alternative to the built-in tableau, `--profile owl-dl-sabrina`.
//!
//! SABRINA (<https://github.com/TheHugoHypothesis/sabrina-reasoner>) is an OWL 2
//! DL reasoner written in Lean 4 that accepts its own answers only after a
//! checker proved correct in Lean. It is a separate program, run on a copy of
//! the graph, and it is never downloaded or started unless this profile is
//! asked for.
//!
//! Its `lean_verified` says that it proved the answer for the document as it
//! read it. This engine does not repeat that check, so the field is reported as
//! SABRINA's word and never as a certificate of ours. An answer without it is
//! about a weaker reading, and is reported as undecided.

use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Context;
use serde_json::{Value, json};

use crate::graph::GraphStore;

/// The name of the reasoning profile.
pub const PROFILE: &str = "owl-dl-sabrina";

const IMPORTS: &str = "<http://www.w3.org/2002/07/owl#imports>";
const SUBCLASS: &str = "<http://www.w3.org/2000/01/rdf-schema#subClassOf>";

/// `OO_SABRINA`, or `sabrina-query` on the PATH. An operator sets it: a client
/// that could name the program would run any program.
fn binary() -> String {
    std::env::var("OO_SABRINA").ok().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| "sabrina-query".into())
}

/// Classify the store with SABRINA. With `materialize`, the subclass axioms of
/// a verified answer are added to it, as `owl-dl` adds its own.
pub fn run(graph: &Arc<GraphStore>, materialize: bool) -> anyhow::Result<String> {
    let started = Instant::now();
    // N-Triples is Turtle, which SABRINA reads. An import is left out because
    // it would be refused: what the store holds is the whole ontology here.
    let mut document = String::new();
    let mut imports = Vec::new();
    for (s, p, o) in graph.all_triples()? {
        if p == IMPORTS {
            imports.push(o);
        } else {
            document.push_str(&format!("{s} {p} {o} .\n"));
        }
    }
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("ontology.ttl");
    std::fs::write(&input, document)?;
    let answer = classify(dir.path(), &input)?;

    let verdict = answer["verdict"].as_str().unwrap_or("UNKNOWN").to_string();
    let verified = answer["lean_verified"] == true;
    let consistent = match verdict.as_str() {
        "CLASSIFIED" if verified => Some(true),
        "INCONSISTENT_ONTOLOGY" if verified => Some(false),
        _ => None,
    };
    let found = &answer["classification"];
    let iri = |v: &Value| v.as_str().map(|s| format!("<{s}>"));
    let mut classification: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    let mut unsatisfiable = Vec::new();
    let mut equivalences = Vec::new();
    // Nothing from an unverified answer is presented as a finding.
    if consistent.is_some() {
        unsatisfiable = items(&found["unsatisfiable"]).filter_map(iri).collect();
        for pair in items(&found["subsumptions"]) {
            if let (Some(sub), Some(sup)) = (iri(&pair[0]), iri(&pair[1]))
                && sub != sup
            {
                classification.entry(sub).or_default().push(sup);
            }
        }
        for group in items(&found["equivalences"]) {
            let group: Vec<String> = items(group).filter_map(iri).collect();
            for (i, a) in group.iter().enumerate() {
                equivalences.extend(group[i + 1..].iter().map(|b| json!({"class_a": a, "class_b": b})));
            }
        }
    }

    let initial_triples = graph.triple_count();
    let mut inferred = 0;
    if materialize && consistent == Some(true) {
        let mut lines = String::new();
        for (sub, supers) in &classification {
            for sup in supers {
                lines.push_str(&format!("{sub} {SUBCLASS} {sup} .\n"));
                inferred += 1;
            }
        }
        graph.load_ntriples(&lines)?;
    }
    let mut report = json!({
        "profile_used": PROFILE,
        "algorithm": "sabrina",
        "consistent": consistent,
        "complete": consistent.is_some(),
        "named_classes": items(&found["classes"]).count(),
        "unsatisfiable_classes": unsatisfiable,
        "equivalences": equivalences,
        "classification": classification
            .iter()
            .map(|(class, superclasses)| json!({"class": class, "superclasses": superclasses}))
            .collect::<Vec<_>>(),
        "initial_triples": initial_triples,
        "final_triples": graph.triple_count(),
        "inferred_count": inferred,
        "time_ms": started.elapsed().as_millis() as u64,
        "sabrina": {
            "verdict": verdict,
            "lean_verified_according_to_sabrina": verified,
            "dl_profile": answer["scope"]["dl_profile"],
            "swrl_profile": answer["scope"]["swrl_profile"],
            "warnings": answer["warnings"],
            // Why a classification can come back unproved with no reason given.
            "unmapped_triples": answer["unmapped_triples"],
            "ill_formed_literals": answer["ill_formed_literals"],
            "reason": answer["reason"],
        },
    });
    if !imports.is_empty() {
        report["imports_not_followed"] = json!(imports);
    }
    Ok(report.to_string())
}

fn items(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

/// Run SABRINA on `input` within `[reasoner] classify_timeout_ms` and read its
/// answer. A run that was stopped is an answer too: an undecided one.
fn classify(dir: &std::path::Path, input: &std::path::Path) -> anyhow::Result<Value> {
    let binary = binary();
    let workers = std::thread::available_parallelism().map_or(1, usize::from);
    let (out, err) = (dir.join("stdout"), dir.join("stderr"));
    // Files and not pipes: a pipe nobody reads fills up and stops the writer.
    let mut child = Command::new(&binary)
        .args(["--workers", &workers.to_string(), "--classify"])
        .arg(input)
        .stdin(Stdio::null())
        .stdout(std::fs::File::create(&out)?)
        .stderr(std::fs::File::create(&err)?)
        .spawn()
        .with_context(|| {
            format!(
                "cannot run SABRINA as '{binary}'. Install it from \
                 https://github.com/TheHugoHypothesis/sabrina-reasoner/releases and put sabrina-query \
                 on the PATH, or name it in OO_SABRINA"
            )
        })?;
    let limit = crate::runtime::classify_timeout_ms();
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if limit.is_some_and(|ms| started.elapsed() > Duration::from_millis(ms)) {
            child.kill()?;
            child.wait()?;
            return Ok(json!({
                "verdict": "UNKNOWN",
                "reason": format!("stopped at the classify_timeout_ms ceiling ({} ms)", limit.unwrap_or_default()),
            }));
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let text = String::from_utf8_lossy(&std::fs::read(&out)?).into_owned();
    serde_json::from_str::<Value>(&text).ok().filter(|v| v["verdict"].is_string()).ok_or_else(|| {
        let said = std::fs::read(&err).unwrap_or_default();
        let said: String = String::from_utf8_lossy(&said).chars().take(500).collect();
        anyhow::anyhow!("SABRINA gave no answer that can be read ({status}): {}", said.trim())
    })
}
