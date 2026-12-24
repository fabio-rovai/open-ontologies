// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Claim support: is a fact in the graph actually backed by the source it
//! cites, and does it cite one at all.
//!
//! Conformance and support are independent failures. `onto_vocab_check`
//! answers "is this expressible in the declared vocabulary", which a
//! perfectly-sourced fact can fail and a completely fabricated one can pass.
//! Support answers the other half: the graph says X and points at document D,
//! but does D say X? A graph can be flawless on both counts only if both are
//! checked, and most pipelines check neither.
//!
//! Two things happen here, split along the line the project always draws:
//!
//!   - what is computable is computed. Which claims cite no source at all is
//!     a query, not a judgement, and an unsourced-claim rate is a number you
//!     can put in a report today;
//!   - what needs reading is not guessed. For claims that do cite a source,
//!     the engine emits a verification TASK (the claim in words, the source,
//!     what to decide) and the connected model returns a verdict through
//!     `record_verdict`. No model client lives in here.
//!
//! Inspired by the ProVe line of work on reference verification for
//! knowledge graphs (Amaral et al., KCL), generalised: any provenance
//! predicate, any source, verdicts supplied by whoever is connected.

use crate::graph::GraphStore;
use crate::state::StateDb;
use std::sync::Arc;

pub struct SupportChecker {
    graph: Arc<GraphStore>,
    db: StateDb,
}

#[derive(serde::Serialize)]
pub struct SupportTask {
    /// Stable id for the claim, so a verdict can be recorded against it.
    pub claim_id: String,
    pub subject: String,
    pub predicate: String,
    pub object: String,
    /// The claim as a sentence, so the judgement does not require reading RDF.
    pub claim: String,
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_label: Option<String>,
}

const INSTRUCTION: &str = concat!(
    "For each task, decide whether the cited source supports the claim: ",
    "'supported' if the source states it, 'refuted' if the source states ",
    "something incompatible with it, 'unrelated' if the source is silent on ",
    "it. Read the source; do not decide from the claim's plausibility, which ",
    "is exactly the failure this check exists to catch. Record each decision ",
    "with onto_support_verdict. Claims listed under unsourced cite nothing at ",
    "all and need a source before they can be judged."
);

const PROV_DERIVED: &str = "http://www.w3.org/ns/prov#wasDerivedFrom";

fn strip(value: &str) -> String {
    let v = value.trim();
    if v.starts_with('<') && v.ends_with('>') {
        return v[1..v.len() - 1].to_string();
    }
    if let Some(body) = v.strip_prefix('"') {
        for cut in ["\"^^", "\"@", "\""] {
            if let Some(i) = body.find(cut) {
                return body[..i].to_string();
            }
        }
    }
    v.to_string()
}

fn local(iri: &str) -> &str {
    iri.rsplit(['#', '/']).next().unwrap_or(iri)
}

/// `hasGrowthCondition` reads as "has growth condition" in a sentence a
/// person or a model can judge without knowing the vocabulary.
fn humanise(predicate: &str) -> String {
    let name = local(predicate);
    let mut out = String::new();
    for (i, ch) in name.chars().enumerate() {
        if ch.is_uppercase() && i > 0 {
            out.push(' ');
            out.extend(ch.to_lowercase());
        } else {
            out.push(ch);
        }
    }
    out.replace('_', " ").to_lowercase()
}

impl SupportChecker {
    pub fn new(graph: Arc<GraphStore>, db: StateDb) -> Self {
        Self { graph, db }
    }

    /// Build verification tasks, and report what cites nothing.
    ///
    /// Every claim and every source link in the graph is read, so the totals
    /// and the rate are over the whole graph; only the `tasks` and
    /// `unsourced` lists stop at `limit`. Both queries used to end in
    /// `LIMIT 5000`, which reported a graph of 6,000 claims as 5,000 and, past
    /// 5,000 source links, listed claims that cite a source as citing none
    /// (#526). The rows are visited as the store produces them rather than
    /// collected, so reading all of them costs the source map and the two
    /// short lists in memory, not the whole answer.
    ///
    /// Every query here is an internally-authored question about the whole
    /// store (which claims cite no source, the source-of map, labels), so it
    /// reads the union of all graphs, not the default graph alone. See
    /// GraphStore::sparql_select.
    pub fn check(&self, prov_predicate: Option<&str>, limit: usize) -> anyhow::Result<String> {
        let prov = prov_predicate.unwrap_or(PROV_DERIVED);

        // Subjects that cite a source, and what they cite.
        let mut source_of: std::collections::BTreeMap<String, (String, Option<String>)> =
            std::collections::BTreeMap::new();
        self.graph.sparql_select_union_each(
            &format!(
                "SELECT ?s ?src ?srcLabel WHERE {{ ?s <{prov}> ?src . \
                 OPTIONAL {{ ?src <http://www.w3.org/2000/01/rdf-schema#label> ?srcLabel }} }}"
            ),
            |row| {
                if let (Some(s), Some(src)) = (value(row, "s"), value(row, "src")) {
                    source_of
                        .entry(s)
                        .or_insert_with(|| (src, value(row, "srcLabel")));
                }
                Ok(())
            },
        )?;

        // The claims themselves: assertions about named things, excluding
        // schema triples and the provenance links.
        let claims_query = format!(
            "SELECT ?s ?p ?o WHERE {{ ?s ?p ?o . \
             FILTER(isIRI(?s)) \
             FILTER(?p != <{prov}>) \
             FILTER(?p != <http://www.w3.org/2000/01/rdf-schema#label>) \
             FILTER(?p != <http://www.w3.org/2000/01/rdf-schema#subClassOf>) \
             FILTER(?p != <http://www.w3.org/2000/01/rdf-schema#domain>) \
             FILTER(?p != <http://www.w3.org/2000/01/rdf-schema#range>) \
             FILTER(?p != <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> \
                    || (isIRI(?o) && ?o != <http://www.w3.org/2002/07/owl#Class> \
                        && ?o != <http://www.w3.org/2002/07/owl#ObjectProperty> \
                        && ?o != <http://www.w3.org/2002/07/owl#DatatypeProperty>)) \
             }}"
        );

        let judged = self.judged_ids()?;
        // The claims that will be shown, each as (claim_id, s, p, o), with the
        // source for a task. Sentences are written once the labels of just
        // these are known.
        let mut task_claims = Vec::new();
        let mut unsourced_claims = Vec::new();
        let mut total = 0usize;
        let mut unsourced_total = 0usize;

        self.graph.sparql_select_union_each(&claims_query, |row| {
            let (Some(s), Some(p), Some(o)) = (value(row, "s"), value(row, "p"), value(row, "o"))
            else {
                return Ok(());
            };
            total += 1;
            match source_of.get(&s) {
                None => {
                    unsourced_total += 1;
                    if unsourced_claims.len() < limit {
                        unsourced_claims.push((claim_id(&s, &p, &o), s, p, o));
                    }
                }
                Some(source) => {
                    if task_claims.len() < limit {
                        let id = claim_id(&s, &p, &o);
                        if !judged.contains(&id) {
                            task_claims.push(((id, s, p, o), source.clone()));
                        }
                    }
                }
            }
            Ok(())
        })?;

        let mut shown = std::collections::BTreeSet::new();
        for (_, s, _, o) in task_claims.iter().map(|(c, _)| c).chain(&unsourced_claims) {
            shown.insert(s.clone());
            if o.starts_with("http") {
                shown.insert(o.clone());
            }
        }
        let labels = self.labels_of(&shown)?;
        let show = |iri: &str| -> String {
            labels.get(iri).cloned().unwrap_or_else(|| local(iri).to_string())
        };
        let sentence = |s: &str, p: &str, o: &str| -> String {
            let object_text = if o.starts_with("http") { show(o) } else { o.to_string() };
            format!("{} {} {}.", show(s), humanise(p), object_text)
        };

        let tasks: Vec<SupportTask> = task_claims
            .into_iter()
            .map(|((claim_id, s, p, o), (src, src_label))| SupportTask {
                claim: sentence(&s, &p, &o),
                claim_id,
                subject: s,
                predicate: p,
                object: o,
                source: src,
                source_label: src_label,
            })
            .collect();
        let unsourced: Vec<serde_json::Value> = unsourced_claims
            .iter()
            .map(|(claim_id, s, p, o)| {
                serde_json::json!({
                    "claim_id": claim_id,
                    "claim": sentence(s, p, o),
                })
            })
            .collect();

        Ok(serde_json::json!({
            "ok": true,
            "claims_total": total,
            "unsourced_total": unsourced_total,
            "unsourced_rate": if total > 0 {
                (unsourced_total as f64 / total as f64 * 1000.0).round() / 1000.0
            } else { 0.0 },
            "already_judged": judged.len(),
            "tasks": tasks,
            "unsourced": unsourced,
            "instruction": INSTRUCTION,
        })
        .to_string())
    }

    /// Record a verdict for one claim, with no judge and no source copy named.
    pub fn record_verdict(
        &self,
        claim_id: &str,
        verdict: &str,
        note: Option<&str>,
    ) -> anyhow::Result<String> {
        self.record_judged_verdict(claim_id, verdict, note, None, None)
    }

    /// Record a verdict for one claim, with who judged it and the SHA-256 of
    /// the copy of the source they read (#568).
    ///
    /// The engine reads no source document, so it cannot hash one: the hash is
    /// the caller's, checked for shape and recorded as given. A verdict that
    /// replaces an earlier one replaces it whole, judge and copy included.
    pub fn record_judged_verdict(
        &self,
        claim_id: &str,
        verdict: &str,
        note: Option<&str>,
        judge: Option<&str>,
        source_sha256: Option<&str>,
    ) -> anyhow::Result<String> {
        let verdict = verdict.trim().to_lowercase();
        if !["supported", "refuted", "unrelated"].contains(&verdict.as_str()) {
            return Ok(serde_json::json!({
                "error": "verdict must be one of: supported, refuted, unrelated"
            })
            .to_string());
        }
        let judge = match judge.map(str::trim) {
            Some("") => {
                return Ok(serde_json::json!({
                    "error": "judge, when given, must name who judged: a person or a model id"
                })
                .to_string());
            }
            other => other,
        };
        let source_sha256 = match source_sha256.map(|h| h.trim().to_ascii_lowercase()) {
            Some(h) if h.len() != 64 || !h.bytes().all(|b| b.is_ascii_hexdigit()) => {
                return Ok(serde_json::json!({
                    "error": "source_sha256, when given, must be the SHA-256 of the copy of the \
                              source that was read: 64 hexadecimal characters"
                })
                .to_string());
            }
            other => other,
        };
        let conn = self.db.conn();
        conn.execute(
            "INSERT OR REPLACE INTO support_verdicts \
             (claim_id, verdict, note, timestamp, judge, source_sha256) \
             VALUES (?1, ?2, ?3, datetime('now'), ?4, ?5)",
            rusqlite::params![claim_id, verdict, note, judge, source_sha256],
        )?;
        Ok(serde_json::json!({
            "ok": true,
            "claim_id": claim_id,
            "verdict": verdict,
            "judge": judge,
            "source_sha256": source_sha256,
        })
        .to_string())
    }

    /// The two-axis picture: how much of the graph is sourced, and of the
    /// claims judged so far, how many the sources actually bear out.
    pub fn report(&self, prov_predicate: Option<&str>) -> anyhow::Result<String> {
        let check: serde_json::Value = serde_json::from_str(&self.check(prov_predicate, 0)?)?;
        let conn = self.db.conn();
        let mut stmt =
            conn.prepare("SELECT verdict, COUNT(*) FROM support_verdicts GROUP BY verdict")?;
        let mut counts = std::collections::BTreeMap::new();
        let rows = stmt.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
        })?;
        for row in rows {
            let (verdict, n) = row?;
            counts.insert(verdict, n);
        }
        let judged: i64 = counts.values().sum();
        let supported = *counts.get("supported").unwrap_or(&0);
        let (without_judge, without_source): (i64, i64) = conn.query_row(
            "SELECT COALESCE(SUM(judge IS NULL), 0), COALESCE(SUM(source_sha256 IS NULL), 0) \
             FROM support_verdicts",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;

        Ok(serde_json::json!({
            "ok": true,
            "claims_total": check.get("claims_total"),
            "unsourced_total": check.get("unsourced_total"),
            "unsourced_rate": check.get("unsourced_rate"),
            "verdicts": counts,
            "judged": judged,
            "verdicts_without_judge": without_judge,
            "verdicts_without_source_sha256": without_source,
            "support_rate": if judged > 0 {
                (supported as f64 / judged as f64 * 1000.0).round() / 1000.0
            } else { 0.0 },
            "note": "unsourced_rate is computed from the graph. support_rate covers only \
                     the claims judged so far, so read it alongside judged, not alone. \
                     verdicts_without_judge and verdicts_without_source_sha256 count the \
                     verdicts that name no judge or no copy of the source, which cannot be \
                     traced to who decided or to what they read.",
        })
        .to_string())
    }

    fn judged_ids(&self) -> anyhow::Result<std::collections::BTreeSet<String>> {
        let conn = self.db.conn();
        let mut stmt = conn.prepare("SELECT claim_id FROM support_verdicts")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    /// The first label of each IRI in `wanted`, read from every label in the
    /// graph. This used to read the first 20,000 labels into a map, so on a
    /// larger graph a claim could be shown by its local name although it had
    /// a label; keeping only the labels asked for makes reading all of them
    /// cheap.
    fn labels_of(
        &self,
        wanted: &std::collections::BTreeSet<String>,
    ) -> anyhow::Result<std::collections::HashMap<String, String>> {
        let mut out = std::collections::HashMap::new();
        if wanted.is_empty() {
            return Ok(out);
        }
        self.graph.sparql_select_union_each(
            "SELECT ?s ?l WHERE { ?s <http://www.w3.org/2000/01/rdf-schema#label> ?l }",
            |row| {
                if let Some(s) = value(row, "s")
                    && wanted.contains(&s)
                    && let Some(l) = value(row, "l")
                {
                    out.entry(s).or_insert(l);
                }
                Ok(())
            },
        )?;
        Ok(out)
    }
}

/// One variable of a solution, spelled as the checker has always spelled it:
/// the term's N-Triples form with its brackets or quotes taken off. Claim ids
/// are a hash of this spelling and verdicts are stored against them, so it
/// must not change.
fn value(row: &oxigraph::sparql::QuerySolution, var: &str) -> Option<String> {
    row.get(var).map(|term| strip(&term.to_string()))
}

/// A short, stable id for a triple, so verdicts survive reloads and reorders.
fn claim_id(s: &str, p: &str, o: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(s.as_bytes());
    h.update(b"\x1f");
    h.update(p.as_bytes());
    h.update(b"\x1f");
    h.update(o.as_bytes());
    format!("{:x}", h.finalize())[..16].to_string()
}
