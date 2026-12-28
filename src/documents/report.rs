// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The summary a reading opens with, and the report as text for a person.

use serde_json::Value;

use super::gates::{
    MISSING_FIELD, NOT_A_TERM, QUOTE_NOT_IN_DOCUMENT, VALUE_NOT_IN_QUOTE, WRONG_KIND,
};
use super::settle::{ENTITY, Merge, RELATION};
use super::store::{Conflict, RejectedView};

/// What one reading, or the whole store, comes to.
#[derive(Clone, Debug, Default)]
pub struct Tally {
    pub documents: usize,
    pub chunks: usize,
    pub already_read: usize,
    pub kept: usize,
    /// Facts read from the documents that a later change took out of the
    /// store, such as `apply`.
    pub removed: usize,
    pub rejected: Vec<RejectedView>,
    pub failed_chunks: usize,
    pub skipped: usize,
    pub pending_chunks: usize,
    pub conflicts: Vec<Conflict>,
    /// The merges the facts rest on.
    pub settled: Vec<Merge>,
    /// Groups the extractor proposed and the gate refused.
    pub refused_groups: usize,
    /// Why terms were not settled, when a settling reply could not be read or
    /// its request failed.
    pub not_settled: Vec<String>,
}

pub fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// `a`, `a and b`, `a, b and c`.
fn and_list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

/// The phrases rejections are counted under, in the order the gates run
/// after the shape check, which comes last because it says least.
const DROPPED: [(&str, &str); 5] = [
    (QUOTE_NOT_IN_DOCUMENT, "whose quote is not in the document"),
    (VALUE_NOT_IN_QUOTE, "whose value is not in the quote"),
    (NOT_A_TERM, "that use a term not in the ontology"),
    (WRONG_KIND, "whose property takes the other kind of object"),
    (MISSING_FIELD, "with a field missing or empty"),
];

/// Where a rejection reason is counted: its place in [`DROPPED`], or after
/// them all.
fn dropped_rank(reason: &str) -> usize {
    DROPPED
        .iter()
        .position(|(r, _)| reason.starts_with(r))
        .unwrap_or(DROPPED.len())
}

fn file_name(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string())
}

fn place(document: &str, page: Option<u32>) -> String {
    match page {
        Some(p) => format!("{}, page {p}", file_name(document)),
        None => file_name(document),
    }
}

/// One contradiction in a sentence: `Acme Ltd's chief executive is Jane Doe
/// (minutes.pdf, page 2) and John Roe (release.md)`.
pub fn conflict_phrase(c: &Conflict) -> String {
    let mut seen: Vec<String> = Vec::new();
    let mut parts: Vec<String> = Vec::new();
    for v in &c.values {
        let key = super::names::normalise_label(&v.value);
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        parts.push(format!("{} ({})", v.value, place(&v.document, v.page)));
    }
    format!("{}'s {} is {}", c.subject, c.predicate, and_list(&parts))
}

/// The contradictions sentence: none, one, or the first three of many.
pub fn conflicts_sentence(conflicts: &[Conflict]) -> String {
    match conflicts.len() {
        0 => "Found no contradictions.".to_string(),
        1 => format!("Found 1 contradiction: {}.", conflict_phrase(&conflicts[0])),
        n => {
            let shown: Vec<String> = conflicts.iter().take(3).map(conflict_phrase).collect();
            let more = if n > 3 {
                format!("; and {} more", n - 3)
            } else {
                String::new()
            };
            format!("Found {n} contradictions: {}{more}.", shown.join("; "))
        }
    }
}

/// The facts dropped, counted by reason: `Dropped 2 whose quote is not in the
/// document and 1 whose value is not in the quote.`
pub fn dropped_sentence(rejected: &[RejectedView]) -> String {
    let mut counts = [0usize; DROPPED.len() + 1];
    for r in rejected {
        counts[dropped_rank(&r.reason)] += 1;
    }
    let parts: Vec<String> = counts
        .iter()
        .enumerate()
        .filter(|(_, n)| **n > 0)
        .map(|(i, n)| {
            let phrase = DROPPED.get(i).map_or("for another reason", |(_, p)| p);
            format!("{n} {phrase}")
        })
        .collect();
    if parts.is_empty() {
        return "Dropped none.".to_string();
    }
    format!("Dropped {}.", and_list(&parts))
}

/// How many wordings and names were read as the same term, by group: `3
/// wordings as the same relation and 2 names as the same entity`. A group is
/// every merge onto one canonical term, which counts as a wording too.
fn settled_counts(merges: &[Merge], kind: &str) -> (usize, usize) {
    let mut groups: std::collections::BTreeMap<&str, std::collections::BTreeSet<String>> =
        std::collections::BTreeMap::new();
    for m in merges.iter().filter(|m| m.kind == kind) {
        let terms = groups.entry(m.canonical_iri.as_str()).or_default();
        terms.insert(super::names::normalise_label(&m.term));
        terms.insert(super::names::normalise_label(&m.canonical));
    }
    (groups.len(), groups.values().map(|terms| terms.len()).sum())
}

/// The sentence a summary leads with when facts were settled under other
/// terms: `Treated 3 wordings as the same relation, listed below.`
pub fn settled_sentence(merges: &[Merge]) -> Option<String> {
    let part = |kind: &str, one: &str, many: &str, things: &str| {
        let (groups, wordings) = settled_counts(merges, kind);
        match groups {
            0 => None,
            1 => Some(format!("{wordings} {things} as the same {one}")),
            g => Some(format!("{wordings} {things} as {g} {many}")),
        }
    };
    let parts: Vec<String> = [
        part(RELATION, "relation", "relations", "wordings"),
        part(ENTITY, "entity", "entities", "names"),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!parts.is_empty()).then(|| format!("Treated {}, listed below.", and_list(&parts)))
}

/// One merge in words: `"named chief executive" as "chief executive"`.
pub fn merge_phrase(m: &Merge) -> String {
    let q = |s: &str| format!("\"{s}\"");
    if m.inverse {
        format!(
            "{} as the inverse of {} ({}, {})",
            q(&m.term),
            q(&m.canonical),
            m.kind,
            m.basis
        )
    } else {
        format!(
            "{} as {} ({}, {})",
            q(&m.term),
            q(&m.canonical),
            m.kind,
            m.basis
        )
    }
}

/// The plain summary a reading opens with.
pub fn summary(t: &Tally) -> String {
    let mut out: Vec<String> = Vec::new();
    if let Some(lead) = settled_sentence(&t.settled) {
        out.push(lead);
    }
    if t.refused_groups > 0 {
        out.push(format!(
            "Refused {} the extractor proposed, listed below.",
            plural(t.refused_groups, "group of terms", "groups of terms")
        ));
    }
    out.push(format!(
        "Read {} in {}.",
        plural(t.documents, "document", "documents"),
        plural(t.chunks, "chunk", "chunks")
    ));
    if t.already_read > 0 {
        out.push(format!(
            "{} already read and unchanged.",
            if t.already_read == 1 {
                "1 was".to_string()
            } else {
                format!("{} were", t.already_read)
            }
        ));
    }
    out.push(match t.kept {
        0 => "Kept no facts.".to_string(),
        1 => "Kept 1 fact, with the sentence it came from.".to_string(),
        n => format!("Kept {n} facts, each with the sentence it came from."),
    });
    if t.removed > 0 {
        out.push(format!(
            "{} read from them {} no longer in the store.",
            plural(t.removed, "fact", "facts"),
            if t.removed == 1 { "is" } else { "are" }
        ));
    }
    out.push(dropped_sentence(&t.rejected));
    if t.failed_chunks > 0 {
        out.push(format!(
            "The extractor failed on {}, listed below.",
            plural(t.failed_chunks, "chunk", "chunks")
        ));
    }
    if let Some(why) = t.not_settled.first() {
        let more = match t.not_settled.len() {
            1 => String::new(),
            n => format!(", and {} more", plural(n - 1, "request", "requests")),
        };
        out.push(format!(
            "Some terms were not settled: {}{more}.",
            why.trim_end_matches('.')
        ));
    }
    if t.pending_chunks > 0 {
        out.push(format!(
            "{} handed out {} no facts added yet.",
            plural(t.pending_chunks, "chunk", "chunks"),
            if t.pending_chunks == 1 { "has" } else { "have" }
        ));
    }
    if t.skipped > 0 {
        out.push(format!(
            "Skipped {}, listed below.",
            plural(t.skipped, "file", "files")
        ));
    }
    out.push(conflicts_sentence(&t.conflicts));
    out.join(" ")
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

fn page(v: &Value) -> Option<u32> {
    v.as_u64().map(|p| p as u32)
}

/// The report as text for a person: the summary, then each list that is not
/// empty.
pub fn human(report: &Value) -> String {
    let mut out = String::new();
    out.push_str(s(&report["summary"]));
    out.push('\n');
    if let Some(cs) = report["conflicts"].as_array().filter(|c| !c.is_empty()) {
        out.push_str("\nContradictions\n");
        for c in cs {
            out.push_str(&format!(
                "  {}'s {} ({})\n",
                s(&c["subject"]),
                s(&c["predicate"]),
                s(&c["basis"])
            ));
            for v in c["values"].as_array().into_iter().flatten() {
                out.push_str(&format!(
                    "    {}  {}\n      \"{}\"\n",
                    s(&v["value"]),
                    place(s(&v["document"]), page(&v["page"])),
                    s(&v["quote"])
                ));
            }
            for m in c["rests_on"].as_array().into_iter().flatten() {
                if let Ok(m) = serde_json::from_value::<Merge>(m.clone()) {
                    out.push_str(&format!("    rests on {}\n", merge_phrase(&m)));
                }
            }
        }
    }
    if let Some(ms) = report["settled"].as_array().filter(|m| !m.is_empty()) {
        out.push_str("\nTreated as the same\n");
        for m in ms {
            if let Ok(merge) = serde_json::from_value::<Merge>(m.clone()) {
                out.push_str(&format!(
                    "  {}, {}\n",
                    merge_phrase(&merge),
                    plural(m["facts"].as_u64().unwrap_or(0) as usize, "fact", "facts")
                ));
            }
        }
    }
    if let Some(rs) = report["settling"]["refused"]
        .as_array()
        .filter(|r| !r.is_empty())
    {
        out.push_str("\nGroups of terms refused\n");
        for r in rs {
            out.push_str(&format!(
                "  {} \"{}\": {}\n",
                s(&r["kind"]),
                s(&r["canonical"]),
                s(&r["reason"])
            ));
        }
    }
    if let Some(rs) = report["rejected"].as_array().filter(|r| !r.is_empty()) {
        out.push_str("\nDropped facts\n");
        for r in rs {
            let f = &r["fact"];
            out.push_str(&format!(
                "  {} (chunk {}): {}\n    {} / {} / {}: \"{}\"\n",
                place(s(&r["document"]), page(&r["page"])),
                s(&r["chunk_id"]),
                s(&r["reason"]),
                f["subject"].as_str().unwrap_or("?"),
                f["predicate"].as_str().unwrap_or("?"),
                f["object"].as_str().unwrap_or("?"),
                f["quote"].as_str().unwrap_or(""),
            ));
        }
    }
    if let Some(fs) = report["failed_chunks"].as_array().filter(|f| !f.is_empty()) {
        out.push_str("\nChunks the extractor failed on\n");
        for f in fs {
            out.push_str(&format!(
                "  {} (chunk {}): {}\n",
                place(s(&f["document"]), page(&f["page"])),
                s(&f["chunk_id"]),
                s(&f["reason"])
            ));
        }
    }
    if let Some(ps) = report["pending_chunks"]
        .as_array()
        .filter(|p| !p.is_empty())
    {
        out.push_str("\nChunks with no facts added yet\n");
        for p in ps {
            out.push_str(&format!(
                "  {} (chunk {})\n",
                file_name(s(&p["document"])),
                s(&p["chunk_id"])
            ));
        }
    }
    if let Some(ss) = report["skipped"].as_array().filter(|s| !s.is_empty()) {
        out.push_str("\nSkipped\n");
        for k in ss {
            out.push_str(&format!("  {}: {}\n", s(&k["path"]), s(&k["reason"])));
        }
    }
    if let Some(checks) = report["checks"].as_object().filter(|c| !c.is_empty()) {
        out.push_str("\nChecks\n");
        if let Some(sh) = checks.get("shacl") {
            out.push_str(&format!(
                "  SHACL: {}\n",
                if sh["conforms"] == Value::Bool(true) {
                    "conforms".to_string()
                } else {
                    format!("{} violation(s)", sh["violation_count"])
                }
            ));
            for v in sh["violations"].as_array().into_iter().flatten() {
                out.push_str(&format!(
                    "    {}: {}\n",
                    s(&v["focus_node"]),
                    s(&v["message"])
                ));
                for src in v["sources"].as_array().into_iter().flatten() {
                    out.push_str(&format!(
                        "      {}: \"{}\"\n",
                        place(s(&src["document"]), page(&src["page"])),
                        s(&src["quote"])
                    ));
                }
            }
        }
        if let Some(dl) = checks.get("owl_dl") {
            let verdict = match &dl["consistent"] {
                Value::Bool(true) => "consistent".to_string(),
                Value::Bool(false) => "inconsistent".to_string(),
                _ => "not determined".to_string(),
            };
            out.push_str(&format!("  OWL 2 DL: {verdict}\n"));
            for n in dl["named"].as_array().into_iter().flatten() {
                for src in n["sources"].as_array().into_iter().flatten() {
                    out.push_str(&format!(
                        "    {}: \"{}\"\n",
                        place(s(&src["document"]), page(&src["page"])),
                        s(&src["quote"])
                    ));
                }
            }
        }
    }
    if let Some(ds) = report["documents"].as_array().filter(|d| !d.is_empty()) {
        out.push_str("\nDocuments\n");
        for d in ds {
            let chunks = d["chunks"].as_u64().unwrap_or(0) as usize;
            let reason = d["reason"]
                .as_str()
                .map(|r| format!(": {r}"))
                .unwrap_or_default();
            out.push_str(&format!(
                "  {}  {}, {}{reason}\n",
                s(&d["path"]),
                s(&d["status"]),
                plural(chunks, "chunk", "chunks")
            ));
        }
    }
    if let Some(o) = report["out"].as_str() {
        out.push_str(&format!("\nWrote the graph to {o}.\n"));
    }
    if let Some(st) = report["store"].as_str() {
        out.push_str(&format!("\nStore: {st}\n"));
    }
    out
}
