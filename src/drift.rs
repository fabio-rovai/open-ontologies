// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

use crate::graph::GraphStore;
use crate::state::StateDb;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

/// Drift detection between two ontology versions with self-calibrating confidence.
pub struct DriftDetector {
    db: StateDb,
}

impl DriftDetector {
    pub fn new(db: StateDb) -> Self {
        Self { db }
    }

    /// Detect drift between two Turtle strings.
    ///
    /// Each snapshot is canonicalised via RDFC 1.0 (W3C Recommendation, 21 May 2024,
    /// SHA-256) before vocabulary extraction. The earlier per-callsite "filter `_:`
    /// IRIs out of SPARQL results" (PR #14, @rustforrecess) protected the rename
    /// detector from spurious bnode noise on reparse — canonicalisation preserves the
    /// same protection (identical graphs reparse to identical canonical IDs) while
    /// keeping anonymous restriction classes / quoted axioms visible in the diff
    /// instead of dropping them entirely.
    ///
    /// A snapshot that exhausts the RDFC-1.0 budget is not canonicalised; both
    /// are cut to their ground triples and the report says so with `exact:
    /// false`, `approximate_reason`, `omitted_v1` and `omitted_v2` (issue #293).
    pub fn detect(&self, v1_turtle: &str, v2_turtle: &str) -> anyhow::Result<String> {
        let raw1 = GraphStore::new();
        let raw2 = GraphStore::new();
        raw1.load_turtle(v1_turtle, None)?;
        raw2.load_turtle(v2_turtle, None)?;
        let (store1, store2, approximation) = GraphStore::canonicalize_pair(&raw1, &raw2)?;
        let store1 = Arc::new(store1);
        let store2 = Arc::new(store2);

        let v1_vocab = self.extract_vocabulary(&store1);
        let v2_vocab = self.extract_vocabulary(&store2);

        let v1_iris: HashSet<&str> = v1_vocab.keys().map(|s| s.as_str()).collect();
        let v2_iris: HashSet<&str> = v2_vocab.keys().map(|s| s.as_str()).collect();

        let added: Vec<String> = v2_iris.difference(&v1_iris).map(|s| s.to_string()).collect();
        let removed: Vec<String> = v1_iris.difference(&v2_iris).map(|s| s.to_string()).collect();

        // Find likely renames
        let weights = self.get_learned_weights();
        let mut likely_renames = Vec::new();

        for r in &removed {
            for a in &added {
                let signals = self.compute_signals(r, a, &v1_vocab, &v2_vocab, &store1, &store2);
                let confidence = self.score_confidence(&signals, &weights);
                if confidence > 0.3 {
                    likely_renames.push(serde_json::json!({
                        "from": r,
                        "to": a,
                        "confidence": confidence,
                        "predicted": "rename",
                        "signals": signals,
                    }));
                }
            }
        }

        // Sort by confidence descending
        likely_renames.sort_by(|a, b| {
            let ca = a["confidence"].as_f64().unwrap_or(0.0);
            let cb = b["confidence"].as_f64().unwrap_or(0.0);
            cb.partial_cmp(&ca).unwrap_or(std::cmp::Ordering::Equal)
        });

        // Drift velocity: (added + removed) / (total_v1 + total_v2)
        let total = v1_iris.len() + v2_iris.len();
        let drift_velocity = if total > 0 {
            (added.len() + removed.len()) as f64 / total as f64
        } else {
            0.0
        };

        let mut result = serde_json::json!({
            "added": added,
            "removed": removed,
            "likely_renames": likely_renames,
            "drift_velocity": drift_velocity,
            "v1_count": v1_iris.len(),
            "v2_count": v2_iris.len(),
            "exact": approximation.is_none(),
        });
        if let Some(a) = approximation {
            result["approximate_reason"] = serde_json::json!(format!(
                "blank-node triples were not compared, so anonymous classes and the \
                 signals that run through them are missing: {}",
                a.reason
            ));
            result["omitted_v1"] = serde_json::json!(a.omitted_old);
            result["omitted_v2"] = serde_json::json!(a.omitted_new);
        }

        Ok(result.to_string())
    }

    /// Detect drift and convert to a KGCL change report (high-level semantic format).
    /// `rename_threshold` controls when a likely_rename becomes an obsoletion-with-replacement
    /// (default 0.7 is a reasonable starting point).
    pub fn detect_kgcl(
        &self,
        v1_turtle: &str,
        v2_turtle: &str,
        rename_threshold: f64,
    ) -> anyhow::Result<crate::kgcl::KgclReport> {
        let json_str = self.detect(v1_turtle, v2_turtle)?;
        let json: serde_json::Value = serde_json::from_str(&json_str)?;
        Ok(crate::kgcl::drift_to_kgcl(&json, rename_threshold))
    }

    /// Record feedback for a rename prediction.
    #[allow(clippy::too_many_arguments)]
    pub fn record_feedback(
        &self,
        from_iri: &str,
        to_iri: &str,
        predicted: &str,
        confidence: f64,
        actual: &str,
        signal_domain_range: bool,
        signal_label_sim: f64,
        signal_hierarchy: bool,
        signal_individuals: bool,
    ) {
        let conn = self.db.conn();
        let id = format!("{}_{}", from_iri, to_iri);
        let _ = conn.execute(
            "INSERT OR REPLACE INTO drift_feedback \
             (id, from_iri, to_iri, predicted, confidence, actual, \
              signal_domain_range, signal_label_sim, signal_hierarchy, signal_individuals) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            rusqlite::params![
                id, from_iri, to_iri, predicted, confidence, actual,
                signal_domain_range as i32, signal_label_sim,
                signal_hierarchy as i32, signal_individuals as i32,
            ],
        );
    }

    /// Get learned weights from feedback. Returns 4 weights for: domain_range, label_sim, hierarchy, individuals.
    pub fn get_learned_weights(&self) -> Vec<f64> {
        let conn = self.db.conn();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM drift_feedback", [], |r| r.get(0))
            .unwrap_or(0);

        if count < 10 {
            // Not enough data — use equal weights
            return vec![0.25, 0.25, 0.25, 0.25];
        }

        // Simple weight learning: for each signal, compute correlation with correct predictions
        let mut stmt = conn
            .prepare(
                "SELECT signal_domain_range, signal_label_sim, signal_hierarchy, signal_individuals, \
                 CASE WHEN predicted = actual THEN 1.0 ELSE 0.0 END as correct \
                 FROM drift_feedback",
            )
            .unwrap();

        let rows: Vec<(f64, f64, f64, f64, f64)> = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, i32>(0)? as f64,
                    row.get::<_, f64>(1)?,
                    row.get::<_, i32>(2)? as f64,
                    row.get::<_, i32>(3)? as f64,
                    row.get::<_, f64>(4)?,
                ))
            })
            .unwrap()
            .filter_map(|r| r.ok())
            .collect();

        if rows.is_empty() {
            return vec![0.25, 0.25, 0.25, 0.25];
        }

        // Compute correlation of each signal with correctness
        let _n = rows.len() as f64;
        let mut weights = vec![0.0f64; 4];
        for row in &rows {
            weights[0] += row.0 * row.4;
            weights[1] += row.1 * row.4;
            weights[2] += row.2 * row.4;
            weights[3] += row.3 * row.4;
        }

        // Normalize
        let total: f64 = weights.iter().sum();
        if total > 0.0 {
            for w in &mut weights {
                *w /= total;
            }
        } else {
            weights = vec![0.25, 0.25, 0.25, 0.25];
        }

        weights
    }

    fn extract_vocabulary(&self, store: &GraphStore) -> HashMap<String, VocabEntry> {
        let mut vocab = HashMap::new();

        // Blank nodes are canonicalised upstream in `detect()` via RDFC 1.0, so
        // they carry deterministic `_:c14n<n>` identifiers stable across reparses.
        // They participate in the vocab diff like any other node — the previous
        // `_:`-prefix filter (PR #14) is no longer needed.

        // Classes
        let class_query = "SELECT DISTINCT ?c WHERE { ?c a <http://www.w3.org/2002/07/owl#Class> }";
        if let Ok(json) = store.sparql_select(class_query) {
            for iri in parse_iris(&json, "c") {
                vocab.entry(iri.clone()).or_insert_with(|| VocabEntry {
                    iri,
                    kind: "class".to_string(),
                    labels: BTreeMap::new(),
                    domain: BTreeSet::new(),
                    range: BTreeSet::new(),
                });
            }
        }

        // Properties
        let prop_query = "SELECT DISTINCT ?p WHERE { \
            { ?p a <http://www.w3.org/2002/07/owl#ObjectProperty> } UNION \
            { ?p a <http://www.w3.org/2002/07/owl#DatatypeProperty> } \
        }";
        if let Ok(json) = store.sparql_select(prop_query) {
            for iri in parse_iris(&json, "p") {
                vocab.entry(iri.clone()).or_insert_with(|| VocabEntry {
                    iri,
                    kind: "property".to_string(),
                    labels: BTreeMap::new(),
                    domain: BTreeSet::new(),
                    range: BTreeSet::new(),
                });
            }
        }

        // Labels
        let label_query = "SELECT ?s ?l WHERE { ?s <http://www.w3.org/2000/01/rdf-schema#label> ?l }";
        if let Ok(json) = store.sparql_select(label_query)
            && let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&json)
                && let Some(results) = parsed["results"].as_array() {
                    for row in results {
                        if let (Some(s), Some(l)) = (row["s"].as_str(), row["l"].as_str()) {
                            let s = s.trim_matches(|c| c == '<' || c == '>');
                            // The lexical value: a tagged label arrives as
                            // `"Dog"@en` (#406).
                            let l = crate::language::parse_literal(l);
                            if let Some(entry) = vocab.get_mut(s) {
                                let lang = l.lang.unwrap_or_default().to_lowercase();
                                entry.labels.entry(lang).or_default().insert(l.text);
                            }
                        }
                    }
                }

        // Domain/Range. A UNION, because after one OPTIONAL has bound ?p a
        // second only extends those rows and drops range-only properties.
        let dr_query = "SELECT ?p ?d ?r WHERE { \
            { ?p <http://www.w3.org/2000/01/rdf-schema#domain> ?d } UNION \
            { ?p <http://www.w3.org/2000/01/rdf-schema#range> ?r } \
        }";
        if let Ok(json) = store.sparql_select(dr_query)
            && let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&json)
                && let Some(results) = parsed["results"].as_array() {
                    for row in results {
                        if let Some(p) = row["p"].as_str() {
                            let p = p.trim_matches(|c| c == '<' || c == '>');
                            if let Some(entry) = vocab.get_mut(p) {
                                if let Some(d) = row["d"].as_str() {
                                    entry.domain.insert(d.trim_matches(|c| c == '<' || c == '>').to_string());
                                }
                                if let Some(r) = row["r"].as_str() {
                                    entry.range.insert(r.trim_matches(|c| c == '<' || c == '>').to_string());
                                }
                            }
                        }
                    }
                }

        vocab
    }

    fn compute_signals(
        &self,
        removed: &str,
        added: &str,
        v1_vocab: &HashMap<String, VocabEntry>,
        v2_vocab: &HashMap<String, VocabEntry>,
        _store1: &GraphStore,
        _store2: &GraphStore,
    ) -> serde_json::Value {
        let v1_entry = v1_vocab.get(removed);
        let v2_entry = v2_vocab.get(added);

        // Signal 1: domain/range match
        let domain_range_match = match (v1_entry, v2_entry) {
            (Some(e1), Some(e2)) => e1.domain == e2.domain && e1.range == e2.range
                && (!e1.domain.is_empty() || !e1.range.is_empty()),
            _ => false,
        };

        // Signal 2: label similarity
        let label_sim = v1_entry
            .zip(v2_entry)
            .and_then(|(e1, e2)| label_similarity(&e1.labels, &e2.labels))
            // Fall back to IRI local name similarity
            .unwrap_or_else(|| jaro_winkler(local_name(removed), local_name(added)));

        // Signal 3: same kind (class<->class or property<->property)
        let same_kind = match (v1_entry, v2_entry) {
            (Some(e1), Some(e2)) => e1.kind == e2.kind,
            _ => false,
        };

        serde_json::json!({
            "domain_range_match": domain_range_match,
            "label_similarity": label_sim,
            "same_kind": same_kind,
            "hierarchy_match": false,
        })
    }

    fn score_confidence(&self, signals: &serde_json::Value, weights: &[f64]) -> f64 {
        let dr = if signals["domain_range_match"].as_bool().unwrap_or(false) { 1.0 } else { 0.0 };
        let ls = signals["label_similarity"].as_f64().unwrap_or(0.0);
        let sk = if signals["same_kind"].as_bool().unwrap_or(false) { 1.0 } else { 0.0 };
        let hm = if signals["hierarchy_match"].as_bool().unwrap_or(false) { 1.0 } else { 0.0 };

        let w = if weights.len() >= 4 {
            weights
        } else {
            &[0.25, 0.25, 0.25, 0.25]
        };

        dr * w[0] + ls * w[1] + sk * w[2] + hm * w[3]
    }
}

#[allow(dead_code)]
struct VocabEntry {
    iri: String,
    kind: String,
    /// Every `rdfs:label`, by lower-case language tag, `""` for untagged.
    labels: BTreeMap<String, BTreeSet<String>>,
    domain: BTreeSet<String>,
    range: BTreeSet<String>,
}

fn parse_iris(json: &str, var: &str) -> Vec<String> {
    serde_json::from_str::<serde_json::Value>(json)
        .ok()
        .and_then(|v| v["results"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|r| {
            r[var].as_str().map(|s| s.trim_matches(|c| c == '<' || c == '>').to_string())
        })
        .collect()
}

fn local_name(iri: &str) -> &str {
    iri.rsplit_once('#')
        .or_else(|| iri.rsplit_once('/'))
        .map(|(_, name)| name)
        .unwrap_or(iri)
}

/// How alike the labels of two terms are, or `None` when either has none.
///
/// Labels are compared within a language, the best pair of each, and the
/// languages both terms have are averaged. So a translation that only one of
/// them carries says nothing, and one look-alike translation does not outweigh
/// the others. With no language in common, the best pair of any two is taken.
fn label_similarity(
    a: &BTreeMap<String, BTreeSet<String>>,
    b: &BTreeMap<String, BTreeSet<String>>,
) -> Option<f64> {
    let best = |x: &BTreeSet<String>, y: &BTreeSet<String>| {
        x.iter()
            .flat_map(|l1| y.iter().map(move |l2| jaro_winkler(l1, l2)))
            .reduce(f64::max)
    };
    let shared: Vec<f64> = a
        .iter()
        .filter_map(|(lang, labels)| best(labels, b.get(lang)?))
        .collect();
    if !shared.is_empty() {
        return Some(shared.iter().sum::<f64>() / shared.len() as f64);
    }
    a.values()
        .flat_map(|x| b.values().filter_map(move |y| best(x, y)))
        .reduce(f64::max)
}

/// Jaro-Winkler string similarity (public for testing).
pub fn jaro_winkler(s1: &str, s2: &str) -> f64 {
    if s1 == s2 {
        return 1.0;
    }
    if s1.is_empty() || s2.is_empty() {
        return 0.0;
    }

    let jaro = jaro_similarity(s1, s2);

    // Winkler prefix bonus
    let prefix_len = s1
        .chars()
        .zip(s2.chars())
        .take(4)
        .take_while(|(a, b)| a == b)
        .count() as f64;

    jaro + prefix_len * 0.1 * (1.0 - jaro)
}

fn jaro_similarity(s1: &str, s2: &str) -> f64 {
    let s1_chars: Vec<char> = s1.chars().collect();
    let s2_chars: Vec<char> = s2.chars().collect();
    let s1_len = s1_chars.len();
    let s2_len = s2_chars.len();

    if s1_len == 0 && s2_len == 0 {
        return 1.0;
    }

    let match_distance = (s1_len.max(s2_len) / 2).saturating_sub(1);

    let mut s1_matched = vec![false; s1_len];
    let mut s2_matched = vec![false; s2_len];

    let mut matches = 0.0;
    let mut transpositions = 0.0;

    for i in 0..s1_len {
        let start = i.saturating_sub(match_distance);
        let end = (i + match_distance + 1).min(s2_len);

        for j in start..end {
            if s2_matched[j] || s1_chars[i] != s2_chars[j] {
                continue;
            }
            s1_matched[i] = true;
            s2_matched[j] = true;
            matches += 1.0;
            break;
        }
    }

    if matches == 0.0 {
        return 0.0;
    }

    let mut k = 0;
    for i in 0..s1_len {
        if !s1_matched[i] {
            continue;
        }
        while !s2_matched[k] {
            k += 1;
        }
        if s1_chars[i] != s2_chars[k] {
            transpositions += 1.0;
        }
        k += 1;
    }

    (matches / s1_len as f64
        + matches / s2_len as f64
        + (matches - transpositions / 2.0) / matches)
        / 3.0
}
