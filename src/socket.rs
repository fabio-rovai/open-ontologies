// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Unix domain socket adapter for the Tardygrada language.
//!
//! Speaks newline-delimited JSON over `SOCK_STREAM`.
//! Supported actions:
//!   - `ground`            — check if triples exist in the graph store
//!   - `check_consistency` — add triples to a copy of the graph and look for contradictions

use std::sync::Arc;

use oxigraph::model::{Literal, NamedNode, Term};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixListener;
use tokio_util::sync::CancellationToken;
use tracing::{error, info, warn};

use crate::graph::GraphStore;
use crate::reason::Reasoner;

// ── Wire types ───────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
struct Request {
    action: String,
    triples: Vec<Triple>,
}

#[derive(Debug, Deserialize)]
struct Triple {
    s: String,
    p: String,
    o: String,
}

#[derive(Debug, Serialize)]
struct GroundResult {
    status: &'static str,
    confidence: u32,
    evidence_count: u64,
}

#[derive(Debug, Serialize)]
struct GroundResponse {
    results: Vec<GroundResult>,
}

#[derive(Debug, Serialize)]
struct ConsistencyResponse {
    consistent: bool,
    contradiction_count: u64,
    explanation: String,
}

// ── Public entry point ───────────────────────────────────────────────

/// Start listening on the given unix socket path.
///
/// Each accepted connection is handled in a spawned task.  The listener
/// runs until the process is killed or the socket is removed.
pub async fn serve(socket_path: &str, graph: Arc<GraphStore>) -> anyhow::Result<()> {
    // A token nobody holds is never cancelled, so this keeps the historical
    // "accept forever" behaviour for existing callers.
    serve_with_shutdown(socket_path, graph, CancellationToken::new()).await
}

/// Same as [`serve`], but stops accepting when `shutdown` is cancelled and
/// unlinks the socket path on the way out.
///
/// Without this the accept loop is unconditionally infinite: the process can
/// only be killed, and the socket file it bound is left on disk afterwards, so
/// anything that treats the path's existence as liveness sees a server that is
/// no longer there. The next `serve` call papers over it by unlinking a stale
/// path at bind time, which hides the leak rather than avoiding it.
pub async fn serve_with_shutdown(
    socket_path: &str,
    graph: Arc<GraphStore>,
    shutdown: CancellationToken,
) -> anyhow::Result<()> {
    // Clean up stale socket file if it exists.
    let _ = std::fs::remove_file(socket_path);

    let listener = UnixListener::bind(socket_path)?;
    info!("Unix socket listening on {socket_path}");

    loop {
        tokio::select! {
            _ = shutdown.cancelled() => {
                info!("Shutdown requested — no longer accepting on {socket_path}");
                break;
            }
            accepted = listener.accept() => match accepted {
                Ok((stream, _addr)) => {
                    let g = graph.clone();
                    tokio::spawn(async move {
                        if let Err(e) = handle_connection(stream, &g).await {
                            warn!("Connection error: {e}");
                        }
                    });
                }
                Err(e) => {
                    error!("Accept error: {e}");
                }
            }
        }
    }

    // Release the bound address before unlinking, then remove the path so the
    // next bind starts clean and nothing mistakes the file for a live server.
    drop(listener);
    let _ = std::fs::remove_file(socket_path);
    Ok(())
}

// ── Per-connection handler ───────────────────────────────────────────

async fn handle_connection(
    stream: tokio::net::UnixStream,
    graph: &Arc<GraphStore>,
) -> anyhow::Result<()> {
    let (reader, mut writer) = stream.into_split();
    let mut lines = BufReader::new(reader).lines();

    while let Some(line) = lines.next_line().await? {
        let line = line.trim().to_string();
        if line.is_empty() {
            continue;
        }

        let response = match serde_json::from_str::<Request>(&line) {
            Ok(req) => dispatch(graph, &req),
            Err(e) => serde_json::json!({"error": format!("bad request: {e}")}),
        };

        let mut out = serde_json::to_string(&response)?;
        out.push('\n');
        writer.write_all(out.as_bytes()).await?;
    }

    Ok(())
}

// ── Dispatch ─────────────────────────────────────────────────────────

fn dispatch(graph: &Arc<GraphStore>, req: &Request) -> serde_json::Value {
    match req.action.as_str() {
        "ground" => handle_ground(graph, &req.triples),
        "check_consistency" => handle_check_consistency(graph, &req.triples),
        other => serde_json::json!({"error": format!("unknown action: {other}")}),
    }
}

// ── IRI prefix expansion ────────────────────────────────────────────
//
// The bridge sends normalized names like "DoctorWho" or "locationCreated".
// The graph stores full IRIs like <http://example.org/DoctorWho>.
// Try common prefixes until we find a match.

/// Prefixes to try for subjects and objects.
const ENTITY_PREFIXES: &[&str] = &[
    "",
    "http://example.org/",
    "http://dbpedia.org/resource/",
    "urn:",
];

/// Prefixes to try for predicates.
const PREDICATE_PREFIXES: &[&str] = &[
    "",
    "http://schema.org/",
    "http://www.w3.org/1999/02/22-rdf-syntax-ns#",
    "http://xmlns.com/foaf/0.1/",
    "http://example.org/",
];

/// Try grounding a triple with various IRI prefix combinations.
/// Returns (evidence_count, contradiction_count) for the first combination
/// that yields evidence, or falls back to the best result found.
fn ground_with_prefixes(
    graph: &Arc<GraphStore>,
    s: &str,
    p: &str,
    o: &str,
) -> (u64, u64) {
    // If s/p/o already look like full IRIs, try them directly first
    let s_has_scheme = s.starts_with("http://") || s.starts_with("https://") || s.starts_with("urn:");
    let p_has_scheme = p.starts_with("http://") || p.starts_with("https://") || p.starts_with("urn:");
    let o_has_scheme = o.starts_with("http://") || o.starts_with("https://") || o.starts_with("urn:");

    let s_prefixes: &[&str] = if s_has_scheme { &[""] } else { ENTITY_PREFIXES };
    let p_prefixes: &[&str] = if p_has_scheme { &[""] } else { PREDICATE_PREFIXES };
    let o_prefixes: &[&str] = if o_has_scheme { &[""] } else { ENTITY_PREFIXES };

    let mut best_contra: u64 = 0;

    // The terms are built and written by the RDF library, never spliced from
    // the request, so a name holding `>` or a quote stays a name. A string that
    // is not an IRI matches nothing in that position.
    let count = |pattern: &str| run_count_query(graph, &format!("SELECT (COUNT(*) AS ?c) WHERE {{ {pattern} }}"));
    for sp in s_prefixes {
        let Ok(s) = NamedNode::new(format!("{sp}{s}")) else { continue };
        for pp in p_prefixes {
            let Ok(p) = NamedNode::new(format!("{pp}{p}")) else { continue };
            for op in o_prefixes {
                let full_o = format!("{op}{o}");
                let lit = Literal::new_simple_literal(&full_o);
                let iri = NamedNode::new(full_o).ok();

                // As an IRI object, and as a literal (for dates, strings, etc.)
                let as_iri = iri.as_ref().map_or(0, |o| count(&format!("{s} {p} {o}")));
                let evidence = as_iri + count(&format!("{s} {p} {lit}"));
                let contra = iri.as_ref().map_or(0, |o| {
                    count(&format!("{s} {p} ?val . FILTER(?val != {o} && ?val != {lit})"))
                });
                if evidence > 0 {
                    return (evidence, contra);
                }
                best_contra = best_contra.max(contra);
            }
        }
    }

    (0, best_contra)
}

// ── Ground ───────────────────────────────────────────────────────────

fn handle_ground(graph: &Arc<GraphStore>, triples: &[Triple]) -> serde_json::Value {
    let mut results = Vec::new();

    for t in triples {
        let (evidence_count, contra_count) = ground_with_prefixes(graph, &t.s, &t.p, &t.o);

        let (status, confidence) = if evidence_count > 0 && contra_count == 0 {
            ("grounded", std::cmp::min(50 + (evidence_count as u32) * 15, 100))
        } else if evidence_count > 0 && contra_count > 0 {
            // Evidence exists but so do contradictions — partial
            ("grounded", std::cmp::min(30 + (evidence_count as u32) * 10, 70))
        } else if contra_count > 0 {
            ("contradicted", 0)
        } else {
            ("unknown", 0)
        };

        results.push(GroundResult {
            status,
            confidence,
            evidence_count,
        });
    }

    serde_json::to_value(GroundResponse { results }).unwrap_or_default()
}

// ── Consistency check ────────────────────────────────────────────────

fn handle_check_consistency(
    graph: &Arc<GraphStore>,
    triples: &[Triple],
) -> serde_json::Value {
    // The check runs on a copy. It used to insert the triples into the live
    // graph and delete them afterwards, which deleted any of them the graph
    // already held and showed the rest to every other client meanwhile.
    let copy = match copy_with(graph, triples) {
        Ok(copy) => copy,
        Err(e) => {
            return serde_json::json!({
                "consistent": false,
                "contradiction_count": 0,
                "explanation": format!("failed to insert triples: {e}")
            });
        }
    };
    let graph = &copy;

    // Run OWL-RL reasoning (non-materialising probe)
    let reason_result = Reasoner::run(graph, "owl-rl", false);

    // Count contradictions: owl:sameAs loops, disjointWith violations, etc.
    let contra_query = "SELECT (COUNT(*) AS ?c) WHERE { \
        ?a <http://www.w3.org/2002/07/owl#differentFrom> ?b . \
        ?a <http://www.w3.org/2002/07/owl#sameAs> ?b . \
    }";
    let contradictions = run_count_query(graph, contra_query);

    // Also check for disjointWith violations
    let disjoint_query = "SELECT (COUNT(*) AS ?c) WHERE { \
        ?cls1 <http://www.w3.org/2002/07/owl#disjointWith> ?cls2 . \
        ?x a ?cls1 . \
        ?x a ?cls2 . \
    }";
    let disjoint_violations = run_count_query(graph, disjoint_query);

    let total_contradictions = contradictions + disjoint_violations;

    let explanation = if total_contradictions > 0 {
        let mut parts = Vec::new();
        if contradictions > 0 {
            parts.push(format!("{contradictions} sameAs/differentFrom conflict(s)"));
        }
        if disjoint_violations > 0 {
            parts.push(format!("{disjoint_violations} disjointWith violation(s)"));
        }
        parts.join("; ")
    } else {
        match reason_result {
            Ok(_) => String::new(),
            Err(e) => format!("reasoning error: {e}"),
        }
    };

    serde_json::to_value(ConsistencyResponse {
        consistent: total_contradictions == 0,
        contradiction_count: total_contradictions,
        explanation,
    })
    .unwrap_or_default()
}

// ── Helpers ──────────────────────────────────────────────────────────

/// A copy of the graph that also holds `triples`. An object that looks like an
/// IRI is read as one, and any other object as a literal.
fn copy_with(graph: &GraphStore, triples: &[Triple]) -> anyhow::Result<Arc<GraphStore>> {
    let mut nquads = graph.serialize("nquads")?;
    for t in triples {
        let (s, p) = (NamedNode::new(&t.s)?, NamedNode::new(&t.p)?);
        let o: Term = if ["http://", "https://", "urn:"].iter().any(|scheme| t.o.starts_with(scheme)) {
            NamedNode::new(&t.o)?.into()
        } else {
            Literal::new_simple_literal(&t.o).into()
        };
        nquads.push_str(&format!("{s} {p} {o} .\n"));
    }
    let copy = GraphStore::new();
    copy.load_nquads(&nquads)?;
    Ok(Arc::new(copy))
}

/// Run a SPARQL SELECT that returns a single `?c` count value.
fn run_count_query(graph: &Arc<GraphStore>, query: &str) -> u64 {
    match graph.sparql_select(query) {
        Ok(json_str) => {
            // sparql_select returns {"variables":["c"],"results":[{"c":"\"3\"^^…"}]}
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&json_str)
                && let Some(row) = v["results"].as_array().and_then(|a| a.first())
                && let Some(val) = row["c"].as_str() {
                    // Oxigraph wraps the value like  "\"3\"^^<…integer>"
                    return parse_sparql_integer(val);
            }
            0
        }
        Err(e) => {
            warn!("Count query failed: {e}");
            0
        }
    }
}

/// Parse a SPARQL integer result.  Oxigraph returns values like
/// `"3"^^<http://www.w3.org/2001/XMLSchema#integer>`.
fn parse_sparql_integer(raw: &str) -> u64 {
    // Strip surrounding quotes and datatype suffix
    let s = raw
        .trim_start_matches('"')
        .split('"')
        .next()
        .unwrap_or("0");
    s.parse::<u64>().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_sparql_integer_variants() {
        assert_eq!(parse_sparql_integer("\"3\"^^<http://www.w3.org/2001/XMLSchema#integer>"), 3);
        assert_eq!(parse_sparql_integer("\"0\"^^<http://www.w3.org/2001/XMLSchema#integer>"), 0);
        assert_eq!(parse_sparql_integer("\"42\""), 42);
        assert_eq!(parse_sparql_integer("bad"), 0);
    }
}
