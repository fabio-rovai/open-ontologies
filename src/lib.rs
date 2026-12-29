// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

pub mod align;
pub mod align_fuzzy;
pub mod anonymous_inverse;
pub mod automata;
pub mod batch;
pub mod connect;
pub mod daemon;
pub mod output;
// The pure core of the certificate boundary. PRIVATE on purpose: these are
// the definitions `reason` and `tableaux` call, not a public API, and
// `aeneas/oo-boundary` reaches the file itself with `#[path]` rather than
// through this crate. See `docs/aeneas-boundary.md`.
mod boundary_core;
pub mod borderline_loop;
pub mod buffer;
pub mod cache;
/// Compiled claim verification (Tardygrada Layer 3 hot path).
pub mod claimcheck;
pub mod civex;
#[cfg(feature = "causal-pywhy")]
pub mod civex_pywhy;
pub mod classify_el;
pub mod clinical;
pub mod coevolve;
pub mod communities;
pub mod config;
pub mod cq;
pub mod datatypes;
pub mod defects;
pub mod documents;
/// Explicit exceptions to a disjointness (`exceptFor`), compiled into
/// ordinary disjointness axioms before any reasoner reads them (#347).
pub mod exceptions;
pub mod dl_refute;
pub mod crosswalk;
pub mod matcert;
pub mod modules;
pub mod dlp;
pub mod drift;
pub mod dynamics;
pub mod dynamics_bcplus;
pub mod eval_alignment;
pub mod eval_rag;
pub mod extract_scaffold;
pub mod flora_pipeline;
pub mod pack;
pub mod support;
pub mod temporal;
pub mod trace_label;
pub mod policy;
/// Certified verdicts that cannot be spelled without the evidence. Every
/// module that prints a verdict word takes its vocabulary from here.
pub mod verdict;
pub mod closure_diff;
/// Deductive conservativity of an EXTENSION, under the rule table the engine
/// evaluates and never under a stronger reading than that.
pub mod conservativity;
/// Syntactic locality modules (`⊥`, `⊤`, `⊥⊤*`): a subset of the axioms with a
/// coverage theorem, as opposed to a slice with a measured loss.
pub mod module_extract;
pub mod projection_check;
pub mod projection_entailment;
pub mod shape_combinatorics;
// (re-exports keep the alphabetical ordering of the surrounding modules manageable)
#[cfg(feature = "embeddings")]
pub mod embed;
#[cfg(feature = "embeddings")]
pub mod embed_fingerprint;
#[cfg(feature = "embeddings")]
pub mod embed_remote;
pub mod enforce;
pub mod feedback;
pub mod graph;
#[cfg(feature = "embeddings")]
pub mod hnsw_index;
pub mod induce;
pub mod ingest;
pub mod inputs;
pub mod kgcl;
pub mod language;
pub mod lineage;
pub mod mapping;
pub mod marketplace;
/// ohi releases, searched and installed by reference with each file checked
/// against the sha256 in its release metadata: the third marketplace source.
pub mod ohi_source;
/// Tolerating a request that arrives before `initialize` instead of exiting.
/// Issue #260: one such request ended the process before the handshake was
/// answered, on rmcp 1.4.0 and on 1.8.0 alike.
pub mod mcp_handshake;
pub mod monitor;
/// OWL 2 Functional-Style Syntax read into the RDF graph the W3C mapping
/// assigns it, so `.ofn` files and the OFN-under-`.owl` corpora load.
pub mod nesting;
pub mod ofn;
/// OWL 2 functional syntax WRITTEN from an RDF graph: the inverse of [`ofn`],
/// with every triple that maps back to no axiom reported by name (issue #322).
pub mod ofn_writer;
pub mod ontology;
pub mod owl2_dl;
pub mod ossie;
pub mod plan;
pub mod plan_classical;
pub mod plan_pddl;
pub mod plan_validate;
#[cfg(feature = "plugins")]
pub mod plugins;
#[cfg(feature = "embeddings")]
pub mod poincare;
pub mod reason;
pub mod reason_incremental;
/// Run `oo-refute` over the refutation the producer wrote, and mint the token
/// only when it names the theorem.
pub mod refute;
/// Durable dependencies committed with materialised inferences.
pub mod truth_maintenance;
/// Provenance semirings over the derivation DAG: what algebraic expression
/// over the asserted triples a derived triple carries.
pub mod provenance;
/// Axiom pinpointing: the minimal sets of asserted triples responsible for a
/// conclusion, or for a clash. Built over `provenance`'s DAG index.
pub mod justify;
pub mod justify_dl;
pub mod dl_diagnose;
pub mod dl_report;
/// Weighted repair: the cheapest set of asserted axioms whose removal makes
/// every class coherent in the atomic named-class fragment, by implicit
/// hitting sets, with optimality optionally refuted by `oo-lrat`.
pub mod repair;
/// Standard rule syntaxes (SWRL, RIF Core) into the Horn rule table
/// `reason::run_horn` evaluates and `lean/`'s `oo-horn` checks.
pub mod rulesyntax;
pub mod registry;
pub mod repo;
pub mod canon;
pub mod runtime;
pub mod schema;
pub mod segment_retrieve;
pub mod server;
pub mod shacl;
pub mod shacl_report;
pub mod shacl_verified;
#[cfg(unix)]
pub mod socket;
#[cfg(windows)]
#[path = "socket_windows.rs"]
pub mod socket;
pub mod sql_sync;
pub mod sqlsource;
pub mod vocab_check;
pub mod state;
#[cfg(feature = "embeddings")]
pub mod structembed;
pub mod tableaux;
// The automata of the role inclusions, which the tableau reads property
// chains through. Private: only `tableaux` calls it.
mod role_automata;
pub mod toolfilter;
/// First-order export (TPTP FOF and ISO/IEC 24707 CLIF) over the translation
/// owl-lean's machine-checked adequacy theorem is about.
pub mod fol_model;
pub mod fol_solve;
pub mod tptp;
/// Propositional refutation with the solver's proof CHECKED, which is what
/// separates a certificate from two solvers agreeing.
pub mod sabrina;
pub mod sat;
/// Reading a prover's TSTP derivation and re-checking what can be re-checked.
/// Decision 0005's addendum says exactly what this earns and what it does not.
pub mod tstp;
#[cfg(feature = "turbovec")]
pub mod turbo_index;
#[cfg(feature = "embeddings")]
pub mod vecstore;
pub mod webhook;
pub mod xsd_regex;

/// Writing a file and forking a process must not overlap in one test binary,
/// and the library's own unit tests are one binary: every `#[test]` in `src/`
/// runs as a thread of the same process. `tests/common/mod.rs` explains the
/// ETXTBSY race this gate closes for the integration tests. The same race is
/// here because `closure_diff`'s tests write two scripts and exec them while
/// `verdict`'s tests fork `/bin/sh`, and a fork that lands during one of those
/// writes hands the child the write descriptor. Only the order in which
/// libtest started the tests kept them apart.
///
/// Hold it across the write AND across the spawn, as there.
#[cfg(test)]
pub(crate) fn exec_gate() -> std::sync::MutexGuard<'static, ()> {
    static GATE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    GATE.lock().unwrap_or_else(|e| e.into_inner())
}
