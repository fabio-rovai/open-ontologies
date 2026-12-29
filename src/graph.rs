// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

use std::collections::BTreeSet;
use std::io::Cursor;
use std::path::Path;
use std::sync::Mutex;

use oxigraph::io::{JsonLdProfileSet, RdfFormat, RdfParser, RdfSerializer};
use oxigraph::model::*;
use oxigraph::sparql::QueryResults;
use oxigraph::store::Store;

use crate::truth_maintenance::{self as tms, Ledger, SourceQuad};

/// A document's quads and the namespace prefixes it declared, in order.
pub type ParsedDocument = (Vec<Quad>, Vec<(String, String)>);

/// How a document is serialised: one of the RDF formats Oxigraph parses, or
/// OWL 2 functional syntax, which is not RDF and is read by [`crate::ofn`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SourceFormat {
    Rdf(RdfFormat),
    OwlFunctional,
}

/// What a parse produced. `statements` counts parser events; `triples` counts
/// distinct triples, which is the size of the resulting graph. They differ
/// whenever the source repeats a statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValidationCounts {
    pub statements: usize,
    pub triples: usize,
}

/// The graphs one run may read.
///
/// Until #108 every verdict-producing path in this engine read the WHOLE
/// store and had no vocabulary for saying so. The reasoner read it through
/// [`GraphStore::all_triples`], which iterates every quad and drops the graph
/// name; the SHACL validator read it through
/// [`GraphStore::sparql_select_union`], which makes the default graph the
/// union of every graph. On a single-version store those are the same set and
/// the right one. On a store that keeps one entity's versions in one named
/// graph each, they are a union of states that held at no instant, and a
/// verdict over that union is neither what was true then nor what is true now.
///
/// The failure is invisible to every gate this project has, which is why it
/// needed a type rather than a flag. A derivation certificate is a claim about
/// the graph in `asserted.tsv`, and the Lean checker verifies exactly that
/// claim; if the triples in `asserted.tsv` were selected by a scope nobody
/// chose, the certificate is valid and the answer is wrong. Making the scope a
/// value means a run can RECORD what it read, and a reader can audit the scope
/// instead of assuming it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadScope {
    /// The default graph and every named graph. The historical behaviour, and
    /// what a store with no versioning means.
    AllGraphs,
    /// Exactly these graphs. `default_graph` says whether the store's default
    /// graph is one of them; `named` lists the named graphs, in the order they
    /// are to be read.
    Graphs {
        default_graph: bool,
        named: Vec<String>,
    },
}

impl ReadScope {
    /// The graph names this scope admits, for a certificate to record.
    ///
    /// A certificate that does not say which graphs it read cannot be checked
    /// against the store it claims to be about, so both reading paths report
    /// this: the one that excludes named graphs by name, and this one, which
    /// names the set it selected.
    pub fn graphs_read(&self) -> Vec<String> {
        match self {
            ReadScope::AllGraphs => vec!["(every graph in the store)".to_string()],
            ReadScope::Graphs { default_graph, named } => {
                let mut v = Vec::with_capacity(named.len() + 1);
                if *default_graph {
                    v.push("(default graph)".to_string());
                }
                v.extend(named.iter().cloned());
                v
            }
        }
    }

    /// True when this scope is the whole store.
    pub fn is_all_graphs(&self) -> bool {
        matches!(self, ReadScope::AllGraphs)
    }

    /// True when a quad in `graph_name` is one this scope reads.
    ///
    /// The same answer [`ReadScope::apply`] gives a query dataset, for callers
    /// that have to filter the quads themselves — a temporary store built for
    /// a `sh:sparql` constraint that reads `$shapesGraph`, say.
    fn admits(&self, graph_name: &GraphName) -> bool {
        match self {
            ReadScope::AllGraphs => true,
            ReadScope::Graphs {
                default_graph,
                named,
            } => match graph_name {
                GraphName::DefaultGraph => *default_graph,
                GraphName::NamedNode(n) => named.iter().any(|g| g == n.as_str()),
                GraphName::BlankNode(_) => false,
            },
        }
    }

    /// Point a prepared query's dataset at exactly this scope.
    ///
    /// Both halves matter. `set_default_graph` is what an UNGUARDED pattern
    /// reads, which is every pattern the SHACL validator emits. Restricting
    /// the available NAMED graphs to the same set is what stops a `GRAPH`
    /// block a caller wrote — in a `sh:sparql` constraint, say — from reaching
    /// a graph the scope excluded.
    fn apply(
        &self,
        dataset: &mut oxigraph::sparql::QueryDatasetSpecification,
    ) -> anyhow::Result<()> {
        match self {
            ReadScope::AllGraphs => dataset.set_default_graph_as_union(),
            ReadScope::Graphs {
                default_graph,
                named,
            } => {
                let mut names: Vec<GraphName> = Vec::with_capacity(named.len() + 1);
                if *default_graph {
                    names.push(GraphName::DefaultGraph);
                }
                let mut available: Vec<NamedOrBlankNode> = Vec::with_capacity(named.len());
                for g in named {
                    let node =
                        NamedNode::new(g).map_err(|e| anyhow::anyhow!("{g} is not an IRI: {e}"))?;
                    names.push(GraphName::NamedNode(node.clone()));
                    available.push(NamedOrBlankNode::NamedNode(node));
                }
                dataset.set_default_graph(names);
                dataset.set_available_named_graphs(available);
            }
        }
        Ok(())
    }
}

/// The graph the truth-maintenance ledger lived in before it moved to a graph
/// of its own. A store written by an older release can still hold it, so every
/// reader hides the old name as well as [`tms::LEDGER_GRAPH`]. This list used
/// to be written out three times — twice here and once in the SHACL
/// validator, which hid the legacy name while [`GraphStore::hide_ledger`] did
/// not — so the two partly-disagreeing policies are now one function.
const LEGACY_LEDGER_GRAPH: &str = "https://open-ontologies.org/provenance#ledger";

/// The named graph that records where each fact read from a document came
/// from: the quote, the document, the page and the span (see
/// [`crate::documents`]). The facts themselves are plain triples in the
/// default graph.
///
/// It is bookkeeping about the facts and not part of the graph they make, so
/// every reader that takes the whole store leaves it out: the reasoner, the
/// OWL 2 DL check, SHACL and the union a tool's own queries read. Left in, a
/// reified `rdf:subject` puts reserved vocabulary in an assertion, the OWL 2 DL
/// check then puts the store outside OWL 2 DL and withholds `consistent: true`,
/// and SHACL reads a source node as data. A query names it with `GRAPH` to read
/// it, and a dataset save keeps it.
pub const SOURCES_GRAPH: &str = "https://open-ontologies.org/graph/sources";

fn is_sources_graph(graph_name: &GraphName) -> bool {
    matches!(graph_name, GraphName::NamedNode(n) if n.as_str() == SOURCES_GRAPH)
}

fn is_sources_named_node(name: &NamedOrBlankNode) -> bool {
    matches!(name, NamedOrBlankNode::NamedNode(n) if n.as_str() == SOURCES_GRAPH)
}

fn is_ledger_iri(iri: &str) -> bool {
    iri == tms::LEDGER_GRAPH || iri == LEGACY_LEDGER_GRAPH
}

fn is_ledger_graph(graph_name: &GraphName) -> bool {
    matches!(graph_name, GraphName::NamedNode(n) if is_ledger_iri(n.as_str()))
}

fn is_ledger_named_node(name: &NamedOrBlankNode) -> bool {
    matches!(name, NamedOrBlankNode::NamedNode(n) if is_ledger_iri(n.as_str()))
}

/// Optional HTTP authentication for remote SPARQL endpoints.
///
/// Enterprise triple stores gate their SPARQL Protocol endpoints behind auth:
/// Stardog and Ontotext GraphDB accept HTTP Basic; token-secured deployments
/// accept a Bearer token. Open stores (Apache Jena/Fuseki, Eclipse RDF4J,
/// public Virtuoso) need none — leave this empty.
#[derive(Default, Clone)]
pub struct SparqlAuth {
    /// HTTP Basic credentials as (username, password).
    pub basic: Option<(String, String)>,
    /// Bearer token (takes precedence over `basic` if both are set).
    pub bearer: Option<String>,
}

impl SparqlAuth {
    /// Build from optional username/password/token (e.g. tool inputs).
    /// Returns a no-auth value when all are absent.
    pub fn from_parts(
        username: Option<String>,
        password: Option<String>,
        token: Option<String>,
    ) -> Self {
        let basic = match (username, password) {
            (Some(u), Some(p)) => Some((u, p)),
            (Some(u), None) => Some((u, String::new())),
            _ => None,
        };
        SparqlAuth { basic, bearer: token }
    }

    /// Apply the configured auth to a request builder.
    fn apply(&self, rb: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        if let Some(t) = &self.bearer {
            rb.bearer_auth(t)
        } else if let Some((u, p)) = &self.basic {
            rb.basic_auth(u, Some(p))
        } else {
            rb
        }
    }
}

/// What [`GraphStore::triples_outside`] returns: the triples, and the names of
/// the graphs they came from.
///
/// The second half is not decoration. A certificate that says which graphs its
/// assertions came from can be checked against the store; one that does not
/// cannot, and `asserted.tsv` has no column that says "derived". See TCB-8 in
/// `docs/trusted-computing-base.md`.
pub type AssertedTriples = (Vec<(String, String, String)>, Vec<String>);

/// In-memory RDF graph store backed by Oxigraph.
///
/// Oxigraph synchronises its own reads and transactions. A writer-only lock
/// advances a generation after each commit, so stale reasoning cannot publish.
/// Snapshot readers never acquire that lock.
pub struct GraphStore {
    store: Store,
    // Serialises writers only; snapshot readers never take this lock.
    revision: Mutex<u64>,
}

/// Why [`GraphStore::canonicalize_pair`] compared only ground triples.
///
/// Diff and drift attach this to their reports. It is returned alongside the
/// stores rather than logged so that a caller cannot present the cut as an
/// exact comparison without dropping a value it was handed.
#[derive(Debug, Clone)]
pub struct Approximation {
    /// The RDFC-1.0 budget error from the snapshot that exhausted it.
    pub reason: String,
    /// Quads mentioning a blank node that were left out of the old snapshot.
    pub omitted_old: usize,
    /// The same count for the new snapshot.
    pub omitted_new: usize,
}

impl Default for GraphStore {
    fn default() -> Self {
        Self::new()
    }
}

/// One state of a [`GraphStore`], from [`GraphStore::pin`]. Everything read
/// from it describes that state, whatever has been written to the store
/// since.
pub struct PinnedState {
    snapshot: oxigraph::store::StoreSnapshot,
}

impl PinnedState {
    /// [`GraphStore::serialize`], of this state.
    pub fn serialize(&self, format: &str) -> anyhow::Result<String> {
        GraphStore::serialize_quads(self.snapshot.iter(), format)
    }

    /// [`GraphStore::triple_count`], of this state.
    pub fn triple_count(&self) -> usize {
        GraphStore::visible_count(&self.snapshot)
    }
}

impl GraphStore {
    /// Explicit read/export view. Ordinary writes use indexed ledger records.
    pub fn ledger(&self) -> anyhow::Result<Option<Ledger>> {
        let snapshot = self.store.snapshot();
        let graph = NamedNode::new_unchecked(tms::LEDGER_GRAPH);
        tms::storage::decode(
            snapshot
                .quads_for_pattern(None, None, None, Some(graph.as_ref().into()))
                .collect::<Result<Vec<_>, _>>()?,
        )
    }

    fn transaction_ledger(
        txn: &oxigraph::store::Transaction<'_>,
    ) -> anyhow::Result<Option<Ledger>> {
        let graph = NamedNode::new_unchecked(tms::LEDGER_GRAPH);
        tms::storage::decode(
            txn.quads_for_pattern(None, None, None, Some(graph.as_ref().into()))
                .collect::<Result<Vec<_>, _>>()?,
        )
    }

    /// Constant-size optimistic guard. Every public writer advances it only
    /// after committing; a failed transaction does not invalidate a snapshot.
    pub(crate) fn reasoning_token(&self) -> anyhow::Result<u64> {
        Ok(*self.revision.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// Capture graph locations in the read phase of an explicitly tracked run.
    pub(crate) fn reasoning_sources(&self) -> anyhow::Result<Vec<Quad>> {
        self.store
            .snapshot()
            .iter()
            .filter_map(|q| match q {
                Ok(q) if tms::is_internal(&q) => None,
                other => Some(other),
            })
            .collect::<Result<Vec<_>, _>>()
            .map_err(Into::into)
    }

    pub(crate) fn commit_reasoning(
        &self,
        dag: &crate::reason::DerivationGraph,
        target: crate::reason::InferenceTarget,
        source_token: u64,
        sources: &[Quad],
    ) -> anyhow::Result<serde_json::Value> {
        let mut revision = self.revision.lock().unwrap_or_else(|e| e.into_inner());
        anyhow::ensure!(
            *revision == source_token,
            "source dataset changed during reasoning; retry against the current snapshot"
        );
        let mut txn = self.store.start_transaction()?;
        let before = Self::transaction_ledger(&txn)?.unwrap_or_default();
        let mut ledger = before.clone();
        let known = ledger.grounded();
        let withdrawn = ledger.sync_sources(sources, &[]);
        let target = if target == crate::reason::InferenceTarget::Inferred {
            format!("<{}>", crate::reason::INFERRED_GRAPH)
        } else {
            String::new()
        };
        ledger.record(dag, &target);
        let grounded = ledger.grounded();
        anyhow::ensure!(
            dag.closure.iter().all(|fact| grounded.contains(fact)),
            "reasoning used facts without durable assertion support; run full reasoning from the source assertions"
        );
        let event = ledger.finish_change("reason", withdrawn, &known);
        // Old single-literal backups are migrated only on explicit restore or
        // tracked reasoning, never on an ordinary one-triple write.
        if tms::storage::header(&txn)?.is_none() && !before.evidence.is_empty() {
            txn.clear_graph(&NamedNode::new_unchecked(tms::LEDGER_GRAPH))?;
            tms::storage::publish(&mut txn, &Ledger::default(), &ledger)?;
        } else {
            tms::storage::publish(&mut txn, &before, &ledger)?;
        }
        tms::storage::project(&mut txn, &ledger)?;
        txn.commit()?;
        *revision += 1;
        Ok(serde_json::json!({
            "supported": true, "revision": event.revision,
            "evidence": ledger.evidence.len(), "derivations": ledger.derivations.len(),
            "fixpoint_reached": dag.fixpoint_reached,
            "rule_pack_sha256": tms::builtin_rule_pack_hash(), "withdrawn_facts": event.withdrawn_facts,
        }))
    }

    /// Legacy materialisation adds RDF without claiming durable provenance.
    /// Concurrent source writes retain the historical snapshot semantics; only
    /// tracked publication requires the source generation to remain unchanged.
    pub(crate) fn commit_materialization(
        &self,
        triples: &[crate::reason::Spelled],
        target: crate::reason::InferenceTarget,
    ) -> anyhow::Result<()> {
        let mut revision = self.revision.lock().unwrap_or_else(|e| e.into_inner());
        let mut txn = self.store.start_transaction()?;
        let graph = if target == crate::reason::InferenceTarget::Inferred {
            format!("<{}>", crate::reason::INFERRED_GRAPH)
        } else {
            String::new()
        };
        let text = triples
            .iter()
            .map(|(s, p, o)| format!("{s} {p} {o} {graph} .\n"))
            .collect::<String>();
        for q in RdfParser::from_format(RdfFormat::NQuads).for_reader(text.as_bytes()) {
            txn.insert(&q?);
        }
        if !triples.is_empty() {
            tms::storage::mark_incomplete(&mut txn)?;
        }
        txn.commit()?;
        *revision += 1;
        Ok(())
    }

    /// Explicit assertion withdrawal opts into dependency-based retraction.
    pub fn retract_assertions(
        &self,
        triples: &[crate::reason::Spelled],
    ) -> anyhow::Result<serde_json::Value> {
        let mut revision = self.revision.lock().unwrap_or_else(|e| e.into_inner());
        let mut txn = self.store.start_transaction()?;
        let ledger = tms::storage::component(&txn, triples)?;
        let mut deleted = Vec::new();
        for triple in triples.iter().collect::<BTreeSet<_>>() {
            let q = SourceQuad {
                triple: triple.clone(),
                graph: String::new(),
            }
            .to_quad()?;
            for q in txn.quads_for_pattern(
                Some(q.subject.as_ref()),
                Some(q.predicate.as_ref()),
                Some(q.object.as_ref()),
                None,
            ) {
                let q = q?;
                if !tms::is_internal(&q) && !ledger.as_ref().is_some_and(|l| l.derived_only(&q)) {
                    deleted.push(q);
                }
            }
        }
        for q in &deleted {
            txn.remove(q);
        }
        let (event, _) =
            tms::storage::apply_delta(&mut txn, &[], &deleted, true, "retract_assertions")?;
        txn.commit()?;
        *revision += 1;
        Ok(serde_json::json!({"removed_assertions": deleted.len(), "invalidation": event}))
    }

    /// Explicit rule retirement shares the same transaction and projection.
    pub fn invalidate_rule(&self, rule: &str, pack_hash: &str) -> anyhow::Result<tms::Change> {
        let mut revision = self.revision.lock().unwrap_or_else(|e| e.into_inner());
        let mut txn = self.store.start_transaction()?;
        let event = tms::storage::invalidate(&mut txn, rule, pack_hash)?;
        txn.commit()?;
        *revision += 1;
        Ok(event)
    }

    fn union_without_ledger(
        &self,
        dataset: &mut oxigraph::sparql::QueryDatasetSpecification,
    ) -> anyhow::Result<()> {
        let mut names = vec![GraphName::DefaultGraph];
        for name in self.store.named_graphs() {
            let name = name?;
            if !is_ledger_named_node(&name) && !is_sources_named_node(&name) {
                names.push(name.into());
            }
        }
        dataset.set_default_graph(names);
        self.hide_ledger(dataset)
    }

    fn hide_ledger(
        &self,
        dataset: &mut oxigraph::sparql::QueryDatasetSpecification,
    ) -> anyhow::Result<()> {
        let names = if let Some(names) = dataset.available_named_graphs() {
            names.to_vec()
        } else {
            self.store.named_graphs().collect::<Result<Vec<_>, _>>()?
        };
        dataset.set_available_named_graphs(
            names
                .into_iter()
                .filter(|n| !is_ledger_named_node(n))
                .collect(),
        );
        if let Some(names) = dataset.default_graph_graphs() {
            dataset.set_default_graph(
                names
                    .iter()
                    .filter(|n| !is_ledger_graph(n))
                    .cloned()
                    .collect(),
            );
        }
        Ok(())
    }

    pub fn new() -> Self {
        Self {
            store: Store::new().expect("Failed to create Oxigraph store"),
            revision: Mutex::new(0),
        }
    }

    /// Open a RocksDB-backed persistent store at `path`, creating it if missing.
    ///
    /// Oxigraph allows only one read-write handle per directory; opening the
    /// same path from a second process will fail. Sandbox stores throughout
    /// the codebase keep using [`GraphStore::new`] — only the main graph
    /// should ever be persistent.
    pub fn open_persistent(path: &Path) -> anyhow::Result<Self> {
        std::fs::create_dir_all(path).map_err(|e| {
            anyhow::anyhow!(
                "failed to create persistent triplestore directory {}: {e}",
                path.display()
            )
        })?;
        let store = Store::open(path).map_err(|e| {
            anyhow::anyhow!(
                "failed to open persistent Oxigraph store at {}: {e}",
                path.display()
            )
        })?;
        let graph = NamedNode::new_unchecked(tms::LEDGER_GRAPH);
        let legacy = NamedNode::new_unchecked("https://open-ontologies.org/provenance#ledger");
        let mut txn = store.start_transaction()?;
        let old = txn
            .quads_for_pattern(
                None,
                Some(legacy.as_ref()),
                None,
                Some(graph.as_ref().into()),
            )
            .next()
            .transpose()?;
        if let Some(old) = old {
            let mut ledger = Ledger::decode(&old)?;
            txn.clear_graph(&graph)?;
            if ledger.history.is_empty() {
                ledger.finish_change("migrate", Vec::new(), &BTreeSet::new());
            }
            tms::storage::publish(&mut txn, &Ledger::default(), &ledger)?;
        }
        txn.commit()?;
        Ok(Self {
            store,
            revision: Mutex::new(0),
        })
    }

    /// Insert every quad a scope admits into `target`, the truth-maintenance
    /// ledger excluded, in one transaction and without collecting them first.
    ///
    /// This is the material a caller copies into a temporary store when it
    /// needs a second graph beside the data: SHACL `$shapesGraph`, which adds
    /// the shapes as a named graph. The quads alone do not carry the scope's
    /// meaning: a temporary store has no query dataset, so an unguarded
    /// pattern in it reads only its default graph and every named-graph triple
    /// becomes invisible. The caller must run its queries through
    /// [`sparql_select_scoped_on`](Self::sparql_select_scoped_on) or
    /// [`sparql_select_scoped_each_bound`](Self::sparql_select_scoped_each_bound),
    /// which give the temporary store the same dataset the scope gives this one.
    ///
    /// The quads used to be gathered into a `Vec` and inserted one transaction
    /// each, about 0.12 s for a 93,000-triple store, once for every SHACL-SPARQL
    /// constraint that read the shapes graph (#496).
    pub(crate) fn copy_scoped_quads_into(
        &self,
        scope: &ReadScope,
        target: &Store,
    ) -> anyhow::Result<()> {
        let mut transaction = target.start_transaction()?;
        for quad in self.store.iter() {
            let quad = quad?;
            let sources = scope.is_all_graphs() && is_sources_graph(&quad.graph_name);
            if scope.admits(&quad.graph_name) && !is_ledger_graph(&quad.graph_name) && !sources {
                transaction.insert(&quad);
            }
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn triple_count(&self) -> usize {
        Self::visible_count(&self.store.snapshot())
    }

    /// Pin the store's current state, so that more than one thing can be read
    /// from it and every one of them describes the same graph.
    ///
    /// Two reads of the live store can straddle a write. `onto_version` used
    /// to serialise the store and then count it, two reads, and a load that
    /// landed between them left a version listed with 2,000 triples that
    /// restored none (#530). The pin is a snapshot, so it holds no lock and
    /// writers carry on while it is read; see `read_one_state`.
    pub fn pin(&self) -> PinnedState {
        PinnedState {
            snapshot: self.store.snapshot(),
        }
    }

    /// The quads [`Self::triple_count`] reports: every quad in the snapshot
    /// except the derivation ledger's own records.
    fn visible_count(snapshot: &oxigraph::store::StoreSnapshot) -> usize {
        let graph = NamedNode::new_unchecked(tms::LEDGER_GRAPH);
        let header = NamedNode::new_unchecked("https://open-ontologies.org/provenance#header");
        let legacy = NamedNode::new_unchecked("https://open-ontologies.org/provenance#ledger");
        let records = snapshot
            .quads_for_pattern(
                None,
                Some(header.as_ref()),
                None,
                Some(graph.as_ref().into()),
            )
            .chain(snapshot.quads_for_pattern(
                None,
                Some(legacy.as_ref()),
                None,
                Some(graph.as_ref().into()),
            ))
            .collect::<Result<Vec<_>, _>>()
            .unwrap_or_default();
        snapshot
            .len()
            .unwrap_or(0)
            .saturating_sub(tms::storage::hidden_count(records).unwrap_or(0))
    }

    pub fn load_turtle(&self, ttl: &str, base_iri: Option<&str>) -> anyhow::Result<usize> {
        let reader = Cursor::new(ttl.as_bytes());
        let mut parser = RdfParser::from_format(RdfFormat::Turtle);
        if let Some(base) = base_iri {
            parser = parser.with_base_iri(base)?;
        }
        // Parse the whole document BEFORE touching the store. Streaming
        // inserts left every quad before the first syntax error in place, so
        // a failed load produced a silently partial graph that looked exactly
        // like a small one (issue #93). All or nothing.
        let quads: Vec<_> = parser
            .for_reader(reader)
            .collect::<Result<_, _>>()?;
        // Report triples actually added, not parse events. The store is a set, so
        // re-inserting a statement it already holds changes nothing and must not be
        // counted as a load.
        // One transaction for the whole document, so a concurrent reader
        // sees the store before this load or after it and never part way
        // through. Parsing already happened above, which made a load
        // all-or-nothing against a SYNTAX error (#93). It was not
        // all-or-nothing against a concurrent READ: the inserts ran one at a
        // time, so another session walking the store could capture a
        // half-loaded ontology, and a certified session would then write an
        // asserted.tsv describing it. Measured in
        // tests/store_atomicity_test.rs. serve-http and daemon share one
        // Arc<GraphStore> across every session, so the second party is not
        // hypothetical.
        self.store_parsed_quads(&quads, false)
    }

    /// Load RDF content in a specified format (Turtle, RDF/XML, etc.)
    pub fn load_content(&self, content: &str, format: RdfFormat) -> anyhow::Result<usize> {
        self.load_content_with_base(content, format, None)
    }

    /// Replace the active dataset with RDF content after parsing the entire input.
    /// A parse failure leaves the current dataset untouched.
    pub(crate) fn replace_content(
        &self,
        content: &str,
        format: RdfFormat,
    ) -> anyhow::Result<usize> {
        self.load_content_with_base_mode(content, format, None, true)
    }

    /// Replace the ontology and leave [`SOURCES_GRAPH`] as it is. No Turtle can
    /// carry that graph, so a proposal that lacks it doesn't ask for its removal.
    pub(crate) fn replace_ontology(&self, turtle: &str) -> anyhow::Result<usize> {
        let quads: Vec<_> = RdfParser::from_format(RdfFormat::Turtle)
            .for_reader(Cursor::new(turtle.as_bytes()))
            .collect::<Result<_, _>>()?;
        self.store_quads(&quads, true, true)
    }

    /// Load RDF content with an optional base IRI for resolving relative IRIs.
    pub fn load_content_with_base(
        &self,
        content: &str,
        format: RdfFormat,
        base_iri: Option<&str>,
    ) -> anyhow::Result<usize> {
        self.load_content_with_base_mode(content, format, base_iri, false)
    }

    fn load_content_with_base_mode(
        &self,
        content: &str,
        format: RdfFormat,
        base_iri: Option<&str>,
        replace: bool,
    ) -> anyhow::Result<usize> {
        crate::nesting::check_rdf(content, format)?;
        let reader = Cursor::new(content.as_bytes());
        let mut parser = RdfParser::from_format(format);
        if let Some(base) = base_iri {
            parser = parser.with_base_iri(base)?;
        }
        // All or nothing: see load_turtle (issue #93).
        let quads: Vec<_> = parser.for_reader(reader).collect::<Result<_, _>>()?;
        self.store_parsed_quads(&quads, replace)
    }

    pub fn load_file(&self, path: &str) -> anyhow::Result<usize> {
        self.load_file_mode(path, false)
    }

    /// Replace the active dataset only after the entire source parses.
    pub(crate) fn replace_file(&self, path: &str) -> anyhow::Result<usize> {
        self.load_file_mode(path, true)
    }

    /// Replace from a cache or eviction snapshot without partial publication.
    pub(crate) fn replace_nquads(&self, content: &str) -> anyhow::Result<usize> {
        self.load_content_with_base_mode(content, RdfFormat::NQuads, None, true)
    }


    fn load_file_mode(&self, path: &str, replace: bool) -> anyhow::Result<usize> {
        let content = std::fs::read_to_string(path)?;
        // All or nothing: see load_turtle (issue #93).
        let quads = Self::parse_document(path, &content)?;
        self.store_parsed_quads(&quads, replace)
    }

    /// A file's quads, as parsed and never stored, with the namespace
    /// prefixes it declared, in the order it declared them.
    ///
    /// A store holds no prefixes, and it also normalises some literals, so a
    /// writer that must give back exactly the document's graph, abbreviated
    /// with the document's own names, reads the document here. The OWL
    /// functional-syntax writer (issue #322) is that writer.
    pub fn read_file_with_prefixes(
        path: &str,
    ) -> anyhow::Result<ParsedDocument> {
        let content = std::fs::read_to_string(path)?;
        Self::parse_document_with_prefixes(path, &content)
    }

    /// Parse a whole document, whatever it is serialised as, into quads.
    ///
    /// Every path that reads a FILE goes through here (`load_file`,
    /// `replace_file`, `validate_file`, `content_as_turtle`), so a format this
    /// engine learns to read is learned once and reaches the CLI, `batch`, the
    /// MCP tools and the compile cache together. Before the OWL functional
    /// syntax reader existed each of those called the RDF parser directly, and
    /// adding a format meant finding all of them.
    fn parse_document(path: &str, content: &str) -> anyhow::Result<Vec<Quad>> {
        Ok(Self::parse_document_with_prefixes(path, content)?.0)
    }

    /// [`Self::parse_document`], keeping the prefixes the parser saw.
    fn parse_document_with_prefixes(
        path: &str,
        content: &str,
    ) -> anyhow::Result<ParsedDocument> {
        Self::parse_document_with_base_and_prefixes(path, content, Self::file_base_iri(path))
    }

    /// [`Self::parse_document`] with an explicit base IRI for relative IRIs.
    fn parse_document_with_base(
        path: &str,
        content: &str,
        base: Option<String>,
    ) -> anyhow::Result<Vec<Quad>> {
        Ok(Self::parse_document_with_base_and_prefixes(path, content, base)?.0)
    }

    fn parse_document_with_base_and_prefixes(
        path: &str,
        content: &str,
        base: Option<String>,
    ) -> anyhow::Result<ParsedDocument> {
        match Self::detect_source_format(path, content) {
            SourceFormat::OwlFunctional => Ok((
                crate::ofn::parse(content)?
                    .into_iter()
                    .map(|t| t.in_graph(GraphName::DefaultGraph))
                    .collect(),
                crate::ofn::declared_prefixes(content),
            )),
            SourceFormat::Rdf(format) => {
                // A document's own location is its default base, per RFC 3986.
                // Without it, any file using relative IRIs fails to parse at
                // all, which is most published RDF/XML: LUBM's generated data
                // would not load a single triple before this. OFN needs none:
                // its grammar admits only absolute IRIs.
                crate::nesting::check_rdf(content, format)?;
                let mut parser = RdfParser::from_format(format);
                if let Some(base) = base {
                    parser = parser.with_base_iri(base)?;
                }
                let mut reader = parser.for_reader(Cursor::new(content.as_bytes()));
                let mut quads = Vec::new();
                for quad in &mut reader {
                    quads.push(quad?);
                }
                let prefixes = reader
                    .prefixes()
                    .map(|(name, iri)| (name.to_string(), iri.to_string()))
                    .collect();
                Ok((quads, prefixes))
            }
        }
    }

    fn store_parsed_quads(&self, quads: &[Quad], replace: bool) -> anyhow::Result<usize> {
        self.store_quads(quads, replace, false)
    }

    fn store_quads(
        &self,
        quads: &[Quad],
        replace: bool,
        keep_sources: bool,
    ) -> anyhow::Result<usize> {
        let mut revision = self.revision.lock().unwrap_or_else(|e| e.into_inner());
        let mut delta = 0isize;
        let mut txn = self.store.start_transaction()?;
        let imported: Vec<_> = quads
            .iter()
            .filter(|q| tms::is_internal(q))
            .cloned()
            .collect();
        if !imported.is_empty() {
            anyhow::ensure!(
                replace || txn.is_empty()?,
                "cannot merge a derivation ledger into a dataset; restore a complete dataset instead"
            );
            tms::storage::decode(imported.clone())?
                .ok_or_else(|| anyhow::anyhow!("missing derivation ledger header"))?;
        }
        if replace {
            let kept: Vec<Quad> = if keep_sources {
                let sources = NamedNodeRef::new_unchecked(SOURCES_GRAPH);
                txn.quads_for_pattern(None, None, None, Some(sources.into()))
                    .collect::<Result<_, _>>()?
            } else {
                Vec::new()
            };
            txn.clear()?;
            for quad in &kept {
                txn.insert(quad);
            }
        }
        for quad in quads {
            if !txn.contains(quad)? {
                txn.insert(quad);
                if !tms::is_internal(quad) {
                    delta += 1;
                }
            }
        }
        if imported.is_empty() {
            let (_, projection_delta) =
                tms::storage::apply_delta(&mut txn, quads, &[], true, "load")?;
            delta += projection_delta;
        } else if tms::storage::header(&txn)?.is_none() {
            let mut ledger = tms::storage::decode(imported)?.expect("validated ledger");
            txn.clear_graph(&NamedNode::new_unchecked(tms::LEDGER_GRAPH))?;
            let before = Ledger::default();
            if ledger.history.is_empty() {
                ledger.finish_change("restore", Vec::new(), &BTreeSet::new());
            }
            tms::storage::publish(&mut txn, &before, &ledger)?;
        }
        txn.commit()?;
        *revision += 1;
        Ok(delta.max(0) as usize)
    }

    pub fn save_file(&self, path: &str, format: &str) -> anyhow::Result<()> {
        let content = self.serialize(format)?;
        std::fs::write(path, content)?;
        Ok(())
    }

    pub fn validate_turtle(ttl: &str) -> anyhow::Result<ValidationCounts> {
        let reader = Cursor::new(ttl.as_bytes());
        let parser = RdfParser::from_format(RdfFormat::Turtle).for_reader(reader);
        Self::count_parsed(parser)
    }

    /// Read a file and hand back Turtle, whatever it was serialised as.
    ///
    /// `validate` has always sniffed the format; `lint` read the bytes and
    /// handed them to a Turtle parser, so it failed on every RDF/XML document
    /// with a parse error from the wrong parser. Since OBO Foundry publishes
    /// RDF/XML, that made `lint` unusable on 62 of the 64 real ontologies in a
    /// census of the most-declared vocabularies in the public metabolomics
    /// record. Both commands now share this.
    pub fn read_as_turtle(path: &str) -> anyhow::Result<String> {
        let content = std::fs::read_to_string(path)?;
        Self::content_as_turtle(path, content)
    }

    /// As `read_as_turtle`, but relative IRIs resolve against `base_path`
    /// rather than `path`. A diff reads both sides against the old file, so
    /// `<#Dog>` names the same IRI in both versions instead of two.
    pub fn read_as_turtle_against(path: &str, base_path: &str) -> anyhow::Result<String> {
        let content = std::fs::read_to_string(path)?;
        Self::convert_to_turtle(path, content, Self::file_base_iri(base_path))
    }

    /// As `read_as_turtle`, for content already in hand (stdin, for instance).
    pub fn content_as_turtle(path_hint: &str, content: String) -> anyhow::Result<String> {
        Self::convert_to_turtle(path_hint, content, Self::file_base_iri(path_hint))
    }

    fn convert_to_turtle(
        path_hint: &str,
        content: String,
        base: Option<String>,
    ) -> anyhow::Result<String> {
        let format = Self::detect_source_format(path_hint, &content);
        if format == SourceFormat::Rdf(RdfFormat::Turtle) {
            if let Some(base) = base {
                // Keep the default base on the first source line so downstream
                // parsers report the document's original line numbers. A later
                // @base still overrides it; only first-line columns gain the prefix.
                return Ok(format!("@base <{base}> . {content}"));
            }
            return Ok(content);
        }
        let store = Self::new();
        {
            let inner = &store.store;
            let quads = Self::parse_document_with_base(path_hint, &content, base)?;
            for quad in &quads {
                inner.insert(quad)?;
            }
        }
        store.serialize("turtle")
    }

    pub fn validate_file(path: &str) -> anyhow::Result<ValidationCounts> {
        let content = std::fs::read_to_string(path)?;
        if let SourceFormat::Rdf(format) = Self::detect_source_format(path, &content) {
            crate::nesting::check_rdf(&content, format)?;
            let reader = Cursor::new(content.as_bytes());
            let mut parser = RdfParser::from_format(format);
            if let Some(base) = Self::file_base_iri(path) {
                parser = parser.with_base_iri(base)?;
            }
            return Self::count_parsed(parser.for_reader(reader));
        }
        Self::count_ofn(&content)
    }

    /// Validate text handed over without a file name: the CLI's `validate -`
    /// and `onto_validate` with `inline: true`. Both used to go straight to
    /// the Turtle parser, which is right for everything they were written for
    /// and wrong for an OWL functional-syntax document, which no Turtle parser
    /// can read. With no extension to go on, the content decides.
    pub fn validate_text(content: &str) -> anyhow::Result<ValidationCounts> {
        if crate::ofn::looks_like_ofn(content) {
            return Self::count_ofn(content);
        }
        Self::validate_turtle(content)
    }

    fn count_ofn(content: &str) -> anyhow::Result<ValidationCounts> {
        Self::count_parsed(
            crate::ofn::parse(content)?
                .into_iter()
                .map(|t| Ok::<_, oxigraph::io::RdfParseError>(t.in_graph(GraphName::DefaultGraph))),
        )
    }

    /// A local document's default base is its encoded file URL. Building this
    /// by concatenation treats filename characters such as spaces, `#` and `%`
    /// as URI syntax instead of part of the path.
    fn file_base_iri(path: &str) -> Option<String> {
        let absolute = std::fs::canonicalize(path).ok()?;
        reqwest::Url::from_file_path(absolute).ok().map(Into::into)
    }

    /// Count what a parser produced, distinguishing statements from triples.
    ///
    /// An RDF graph is a set, so a statement repeated in the source contributes
    /// one triple and not two. Reporting the parse-event count as a triple count
    /// overstates any generated document that repeats a statement, which real
    /// serialisers do constantly: emitting `?lib a :Library` once per record is
    /// ordinary practice and inflated one 16.7 MB file by 6.7 per cent.
    fn count_parsed<I>(parser: I) -> anyhow::Result<ValidationCounts>
    where
        I: IntoIterator<Item = Result<Quad, oxigraph::io::RdfParseError>>,
    {
        let mut statements = 0usize;
        let mut seen = std::collections::HashSet::new();
        for quad in parser {
            let quad = quad?;
            statements += 1;
            seen.insert(quad);
        }
        Ok(ValidationCounts {
            statements,
            triples: seen.len(),
        })
    }

    /// Run a SELECT over the store's default graph.
    ///
    /// **Which of the two you want depends on who wrote the query.** A query
    /// someone typed belongs here: they chose the dataset by writing `GRAPH`
    /// or not writing it, and widening it under them would change the meaning
    /// of what they wrote. A query this codebase authored to ask a question
    /// about the store belongs in [`Self::sparql_select_union`], because the
    /// answer to "what does this store declare" or "which instances are
    /// there" must not depend on the file format the triples arrived in.
    ///
    /// Getting that backwards does not look like a bug. It looks like a clean
    /// report over a store that holds nothing, which is how it survived in
    /// four separate tools at once (#108). `tests/serialisation_invariance_test.rs`
    /// is where a tool's answer is pinned against both serialisations.
    pub fn sparql_select(&self, query: &str) -> anyhow::Result<String> {
        self.select_with_dataset(query, false)
    }

    /// Run a SELECT whose default graph is the union of every graph in the
    /// store, named graphs included.
    ///
    /// The plain `sparql_select` leaves the evaluator on its default dataset
    /// specification, which is the store's default graph alone. That is the
    /// right dataset for a query someone wrote, since a caller who wants a
    /// named graph writes `GRAPH`. It is the wrong one for a tool that asks a
    /// question about the store rather than about a graph, because the answer
    /// then depends on which serialisation the data arrived in: the same
    /// triples loaded from Turtle are visible and loaded from TriG are not.
    ///
    /// `GRAPH ?g` still ranges over the named graphs here, so a query written
    /// against the plain form keeps its meaning under this one.
    pub fn sparql_select_union(&self, query: &str) -> anyhow::Result<String> {
        self.select_with_dataset(query, true)
    }

    /// Run a SELECT over the union dataset and return its RDF terms without
    /// serialising them to display strings. Callers that consume lexical values
    /// (for example, labels used as embedding input) must not parse RDF syntax
    /// back out of `Term::to_string()`.
    pub fn sparql_select_union_terms(
        &self,
        query: &str,
    ) -> anyhow::Result<Vec<std::collections::HashMap<String, Term>>> {
        let store = &self.store;
        let mut prepared = crate::nesting::parse_query(query)?;
        self.union_without_ledger(prepared.dataset_mut())?;
        let QueryResults::Solutions(solutions) = prepared.on_store(store).execute()? else {
            anyhow::bail!("term selection needs a SELECT query");
        };

        let vars: Vec<String> = solutions
            .variables()
            .iter()
            .map(|v| v.as_str().to_string())
            .collect();
        let mut rows = Vec::new();
        for solution in solutions {
            let solution = solution?;
            let mut row = std::collections::HashMap::new();
            for var in &vars {
                if let Some(term) = solution.get(var.as_str()) {
                    row.insert(var.clone(), term.clone());
                }
            }
            rows.push(row);
        }
        Ok(rows)
    }

    /// Run a SELECT over the union dataset and hand each solution to `visit`
    /// as it is produced, without collecting the result first.
    ///
    /// The dataset is the one [`Self::sparql_select_union`] reads. This is the
    /// path for a tool that must read every row of a query whose answer grows
    /// with the graph, such as one row per triple, and keeps only a count or
    /// a short list from it: the collecting forms hold the whole answer in
    /// memory at once, which is what tempted a tool to cap the query instead
    /// and report on part of the graph (#526).
    pub fn sparql_select_union_each(
        &self,
        query: &str,
        mut visit: impl FnMut(&oxigraph::sparql::QuerySolution) -> anyhow::Result<()>,
    ) -> anyhow::Result<()> {
        let mut prepared = crate::nesting::parse_query(query)?;
        self.union_without_ledger(prepared.dataset_mut())?;
        let QueryResults::Solutions(solutions) = prepared.on_store(&self.store).execute()? else {
            anyhow::bail!("visiting solutions needs a SELECT query");
        };
        for solution in solutions {
            visit(&solution?)?;
        }
        Ok(())
    }

    /// Run a SELECT once per term, with `var` pre-bound to that term, over the
    /// union dataset. Returns the solutions per term, in the order given.
    ///
    /// Pre-binding is SPARQL substitution, the mechanism SHACL-SPARQL
    /// specifies for `$this` (section 5.3.2): the term is in scope everywhere
    /// in the query, inside `FILTER (NOT) EXISTS` and inside subqueries. A
    /// `VALUES` join is not the same thing — a subquery is evaluated bottom-up
    /// with no outer variable in scope — so a constraint wrapped that way ran
    /// with `$this` unbound, asked whether ANY node matched, and one clean
    /// record hid every dirty one (#132).
    ///
    /// This is the path for a focus node that `VALUES` cannot name: a blank
    /// node. The SHACL validator pre-binds an IRI focus node with a VALUES
    /// join instead (a term in VALUES also reaches nested groups and `BIND`),
    /// and refuses the constructs only substitution could reach — a sub-SELECT
    /// that uses `$this`, MINUS, SERVICE, `VALUES` over `$this`, `AS ?this` —
    /// rather than evaluate them with a different meaning (see
    /// `prebinding_violation`). Both paths keep `$shapesGraph` pre-bound; only
    /// the blank one substitutes.
    ///
    /// The query is parsed once; each term gets its own substitution and
    /// execution. The pre-bound variable is present in every returned row
    /// whether or not the author projected it.
    pub fn sparql_select_union_prebound(
        &self,
        query: &str,
        var: &str,
        terms: &[Term],
    ) -> anyhow::Result<Vec<Vec<std::collections::HashMap<String, String>>>> {
        let store = &self.store;
        let mut prepared = crate::nesting::parse_query(query)?;
        self.union_without_ledger(prepared.dataset_mut())?;
        let variable = Variable::new(var)?;
        let mut out = Vec::with_capacity(terms.len());
        for term in terms {
            let bound = prepared
                .clone()
                .substitute_variable(variable.clone(), term.clone());
            let QueryResults::Solutions(solutions) = bound.on_store(store).execute()? else {
                anyhow::bail!("pre-bound evaluation needs a SELECT query");
            };
            let vars: Vec<String> = solutions
                .variables()
                .iter()
                .map(|v| v.as_str().to_string())
                .collect();
            let mut rows = Vec::new();
            for solution in solutions {
                let solution = solution?;
                let mut row = std::collections::HashMap::new();
                for v in &vars {
                    if let Some(t) = solution.get(v.as_str()) {
                        row.insert(v.clone(), t.to_string());
                    }
                }
                row.entry(var.to_string())
                    .or_insert_with(|| term.to_string());
                rows.push(row);
            }
            out.push(rows);
        }
        Ok(out)
    }

    fn select_with_dataset(
        &self,
        query: &str,
        union_default_graph: bool,
    ) -> anyhow::Result<String> {
        let store = &self.store;
        let mut prepared = crate::nesting::parse_query(query)?;
        if union_default_graph {
            self.union_without_ledger(prepared.dataset_mut())?;
        }
        self.hide_ledger(prepared.dataset_mut())?;
        Self::render(prepared.on_store(store).execute()?)
    }

    /// The JSON every SELECT path in this module returns, so a scoped run and
    /// an unscoped one differ in the dataset they read and in nothing else.
    fn render(results: QueryResults) -> anyhow::Result<String> {
        match results {
            QueryResults::Solutions(solutions) => {
                let vars: Vec<String> = solutions
                    .variables()
                    .iter()
                    .map(|v| v.as_str().to_string())
                    .collect();
                let mut rows: Vec<serde_json::Value> = Vec::new();
                for solution in solutions {
                    let solution = solution?;
                    let mut row = serde_json::Map::new();
                    for var in &vars {
                        if let Some(term) = solution.get(var.as_str()) {
                            row.insert(var.clone(), serde_json::Value::String(term.to_string()));
                        }
                    }
                    rows.push(serde_json::Value::Object(row));
                }
                Ok(serde_json::json!({"variables": vars, "results": rows}).to_string())
            }
            QueryResults::Boolean(b) => Ok(serde_json::json!({"result": b}).to_string()),
            QueryResults::Graph(triples) => {
                let mut result = Vec::new();
                for triple in triples {
                    let triple = triple?;
                    result.push(serde_json::json!({
                        "subject": triple.subject.to_string(),
                        "predicate": triple.predicate.to_string(),
                        "object": triple.object.to_string(),
                    }));
                }
                Ok(serde_json::json!({"triples": result}).to_string())
            }
        }
    }

    /// Run a SPARQL UPDATE (INSERT/DELETE) against the store.
    /// Returns the number of new triples (delta).
    pub fn sparql_update(&self, update: &str) -> anyhow::Result<usize> {
        self.sparql_update_with_retraction(update, false)
    }

    /// Opt in to dependency-based retraction. The default SPARQL interface
    /// retains its historical DELETE behaviour and leaves inferred RDF in place.
    pub fn sparql_update_with_retraction(
        &self,
        update: &str,
        retract: bool,
    ) -> anyhow::Result<usize> {
        crate::nesting::check_sparql(update)?;
        let mut revision = self.revision.lock().unwrap_or_else(|e| e.into_inner());
        let mut txn = self.store.start_transaction()?;
        let delta = tms::update::execute(&mut txn, update, retract)?;
        txn.commit()?;
        *revision += 1;
        Ok(delta.max(0) as usize)
    }

    /// Canonicalise the store's blank nodes via RDFC 1.0 (W3C Recommendation,
    /// 21 May 2024) using SHA-256, returning a NEW `GraphStore` whose blank
    /// nodes have deterministic `_:c14n<n>` identifiers derived from the graph
    /// structure.
    ///
    /// This is the principled successor to per-callsite "filter `_:` IRIs out
    /// of the SPARQL result set" — for any operation that depends on stable
    /// identity across reparses (drift detection, hashing, signature
    /// comparison), canonicalisation preserves the semantic content of
    /// anonymous restriction classes / quoted axioms instead of dropping them.
    ///
    /// **Warning:** per the W3C spec, canonical IDs are a function of the
    /// whole graph. Mutating one quad can shift many bnode IDs, so this
    /// is poorly suited to producing minimal-diff outputs over arbitrary
    /// edits. For drift detection specifically, the existing rename-pairing
    /// logic in `drift.rs::detect()` will re-match shifted IDs via the
    /// label/domain/range/hierarchy/individual signal ensemble, so the
    /// net result is more informative than the previous "filter and forget"
    /// approach (PR #14, @rustforrecess) that dropped bnode content entirely.
    ///
    /// The work is bounded by [`crate::canon::DEFAULT_CALL_BUDGET`] and a
    /// poisoned graph is an `Err`, never a hang. oxrdf's `Dataset::canonicalize`
    /// sets no such bound, and through it a 7-node blank-node clique took 17 to
    /// 23 seconds to diff against itself and an 8-node clique did not finish in
    /// three minutes (issue #293). `crate::canon` is the same Recommendation,
    /// gated on the W3C suite in `tests/w3c-rdfc10/` label map included, so the
    /// labels an ordinary graph receives do not change.
    pub fn canonicalize_blank_nodes(&self) -> anyhow::Result<GraphStore> {
        let quads = self.store.iter().collect::<Result<Vec<Quad>, _>>()?
            .into_iter().filter(|q| !tms::is_internal(q)).collect::<Vec<_>>();
        let canonical = crate::canon::canonical_quads(
            &quads,
            crate::canon::DEFAULT_CALL_BUDGET,
            crate::canon::HashAlgorithm::Sha256,
        )?;
        let new_gs = GraphStore::new();
        for quad in &canonical {
            new_gs.store.insert(quad)?;
        }
        Ok(new_gs)
    }

    /// Canonicalise two snapshots for comparison, or, when either exhausts the
    /// RDFC-1.0 budget, cut BOTH to the quads that mention no blank node.
    ///
    /// This is for commands that compare snapshots (diff, drift) and must
    /// answer on any input, a poisoned one included. Dropping every quad that
    /// mentions a blank node is the one cut that is still sound for what
    /// remains: ground quads need no labels, so a change among them is a real
    /// change and an absence is a real absence. Both sides are cut, because
    /// canonical labels on one side against nothing on the other would report
    /// every blank-node triple of the exact side as a change nobody made. What
    /// the cut loses is every statement about anonymous structure, and the
    /// returned [`Approximation`] says so with the reason and the counts.
    pub fn canonicalize_pair(
        old: &GraphStore,
        new: &GraphStore,
    ) -> anyhow::Result<(GraphStore, GraphStore, Option<Approximation>)> {
        let budget_error = |e: anyhow::Error| match e.downcast::<crate::canon::CanonError>() {
            Ok(canon) => Ok(canon.to_string()),
            Err(other) => Err(other),
        };
        let reason = match old.canonicalize_blank_nodes() {
            Ok(old_canon) => match new.canonicalize_blank_nodes() {
                Ok(new_canon) => return Ok((old_canon, new_canon, None)),
                Err(e) => budget_error(e)?,
            },
            Err(e) => budget_error(e)?,
        };
        let (old_ground, omitted_old) = old.ground_quads()?;
        let (new_ground, omitted_new) = new.ground_quads()?;
        Ok((old_ground, new_ground, Some(Approximation { reason, omitted_old, omitted_new })))
    }

    /// A new store holding only the quads that mention no blank node, and the
    /// number of quads left out.
    pub fn ground_quads(&self) -> anyhow::Result<(GraphStore, usize)> {
        let ground = GraphStore::new();
        let mut omitted = 0;
        for quad in self.store.iter() {
            let quad = quad?;
            if tms::is_internal(&quad) { continue; }
            let mentions_blank = quad.subject.is_blank_node()
                || quad.object.is_blank_node()
                || quad.graph_name.is_blank_node();
            if mentions_blank {
                omitted += 1;
            } else {
                ground.store.insert(&quad)?;
            }
        }
        Ok((ground, omitted))
    }

    pub fn serialize(&self, format: &str) -> anyhow::Result<String> {
        Self::serialize_quads(self.store.iter(), format)
    }

    /// [`Self::serialize`] over the default graph and the named graphs in
    /// `named` alone. With `named` empty and a triple format it is the default
    /// graph as written; with a dataset format the named graphs keep their
    /// names.
    pub fn serialize_selected(&self, named: &[&str], format: &str) -> anyhow::Result<String> {
        Self::serialize_quads(
            self.store.iter().filter(|q| match q {
                Ok(q) => match &q.graph_name {
                    GraphName::DefaultGraph => true,
                    GraphName::NamedNode(n) => named.contains(&n.as_str()),
                    GraphName::BlankNode(_) => false,
                },
                Err(_) => true,
            }),
            format,
        )
    }

    /// [`Self::serialize`] over the quads given, which are every quad of one
    /// state of the store: the live store's, or a [`PinnedState`]'s.
    fn serialize_quads(
        quads: impl Iterator<Item = Result<Quad, oxigraph::store::StorageError>>,
        format: &str,
    ) -> anyhow::Result<String> {
        let rdf_format = Self::parse_format(format)?;
        // Dataset formats carry the graph name; every other format is a single
        // RDF graph. `serialize_triple` drops the graph name, flattening a quad
        // from a named graph into the default graph. That is the only thing a
        // triple format can do, but for the dataset formats it silently
        // discarded the named-graph structure that temporal assertions live in
        // (issue #95): a TriG save/reload round trip lost every
        // `validFrom`/`validTo` binding. `serialize_quad` keeps the graph name,
        // and for the triple formats we keep flattening. `supports_datasets`
        // owns the list upstream, so a format added later (JSON-LD is already
        // in it) is classified correctly rather than silently flattened.
        //
        // The inference graph is the one exception to that flattening. Merging
        // materialised triples into the default graph is what let `save`
        // publish `<ex:ghost> a <ex:Person>` as though a person had written it
        // (flaw hunt D2, 30 Aug 2026). A triple format cannot say "this one was
        // derived", so the only statement it can make honestly is the asserted
        // one; the dataset formats keep the graph name and lose nothing.
        let carries_graph_name = rdf_format.supports_datasets();
        let inferred_graph = GraphName::NamedNode(NamedNode::new(crate::reason::INFERRED_GRAPH)?);
        let mut buf = Vec::new();
        let mut serializer = RdfSerializer::from_format(rdf_format).for_writer(&mut buf);
        for quad in quads {
            let quad = quad?;
            if !carries_graph_name && tms::is_internal(&quad) {
                continue;
            }
            if carries_graph_name {
                serializer.serialize_quad(quad.as_ref())?;
            } else {
                // The document sources graph is left out for the same reason:
                // flattened, its records of where each fact was read would
                // become statements about the world, `rdf:subject` and all.
                if quad.graph_name == inferred_graph || is_sources_graph(&quad.graph_name) {
                    continue;
                }
                serializer.serialize_triple(quad.as_ref())?;
            }
        }
        // `finish()` writes the final terminator (e.g. the trailing `.` on the
        // last Turtle triple, or `</rdf:RDF>` for RDF/XML). Dropping the
        // serializer skips this step, which produced truncated, unparseable
        // output — see `convert` → `drift` round-trip on the Pizza ontology.
        serializer.finish()?;
        Ok(String::from_utf8(buf)?)
    }

    pub fn get_stats(&self) -> anyhow::Result<String> {
        let store = &self.store;
        let total = self.triple_count();

        // Count classes: explicit type declarations + implicit (subClassOf subjects/objects,
        // domain/range targets, equivalentClass). Filters out blank nodes and OWL/RDF builtins,
        // and datatypes: a datatype property's `rdfs:range xsd:decimal` names a datatype, not a
        // class, and counting it reported 4 classes for an ontology that declares 2 (#443). XSD
        // datatypes, the RDF datatypes and anything declared `rdfs:Datatype` are left out.
        let class_query = "SELECT (COUNT(DISTINCT ?c) AS ?count) WHERE {
            { ?c a <http://www.w3.org/2002/07/owl#Class> }
            UNION { ?c a <http://www.w3.org/2000/01/rdf-schema#Class> }
            UNION { ?c <http://www.w3.org/2000/01/rdf-schema#subClassOf> ?p }
            UNION { ?p <http://www.w3.org/2000/01/rdf-schema#subClassOf> ?c }
            UNION { ?p <http://www.w3.org/2000/01/rdf-schema#domain> ?c }
            UNION { ?p <http://www.w3.org/2000/01/rdf-schema#range> ?c }
            UNION { ?c <http://www.w3.org/2002/07/owl#equivalentClass> ?p }
            FILTER(isIRI(?c)
                && ?c != <http://www.w3.org/2002/07/owl#Thing>
                && ?c != <http://www.w3.org/2002/07/owl#Nothing>
                && ?c != <http://www.w3.org/2000/01/rdf-schema#Resource>
                && ?c != <http://www.w3.org/2000/01/rdf-schema#Literal>
                && ?c != <http://www.w3.org/2000/01/rdf-schema#Class>
                && ?c != <http://www.w3.org/2002/07/owl#Class>
                && !STRSTARTS(STR(?c), \"http://www.w3.org/2001/XMLSchema#\")
                && ?c NOT IN (
                    <http://www.w3.org/1999/02/22-rdf-syntax-ns#langString>,
                    <http://www.w3.org/1999/02/22-rdf-syntax-ns#dirLangString>,
                    <http://www.w3.org/1999/02/22-rdf-syntax-ns#PlainLiteral>,
                    <http://www.w3.org/1999/02/22-rdf-syntax-ns#XMLLiteral>,
                    <http://www.w3.org/1999/02/22-rdf-syntax-ns#HTML>,
                    <http://www.w3.org/1999/02/22-rdf-syntax-ns#JSON>))
            FILTER NOT EXISTS { ?c a <http://www.w3.org/2000/01/rdf-schema#Datatype> }
        }";
        // Count properties: explicit type + implicit (subPropertyOf, domain/range subjects)
        let prop_query = "SELECT (COUNT(DISTINCT ?p) AS ?count) WHERE {
            { ?p a <http://www.w3.org/2002/07/owl#ObjectProperty> }
            UNION { ?p a <http://www.w3.org/2002/07/owl#DatatypeProperty> }
            UNION { ?p a <http://www.w3.org/1999/02/22-rdf-syntax-ns#Property> }
            UNION { ?p <http://www.w3.org/2000/01/rdf-schema#subPropertyOf> ?q }
            UNION { ?q <http://www.w3.org/2000/01/rdf-schema#subPropertyOf> ?p }
            UNION { ?p <http://www.w3.org/2000/01/rdf-schema#domain> ?c }
            UNION { ?p <http://www.w3.org/2000/01/rdf-schema#range> ?c }
            FILTER(isIRI(?p)
                && !STRSTARTS(STR(?p), \"http://www.w3.org/1999/02/22-rdf-syntax-ns#\")
                && !STRSTARTS(STR(?p), \"http://www.w3.org/2000/01/rdf-schema#\")
                && !STRSTARTS(STR(?p), \"http://www.w3.org/2002/07/owl#\"))
        }";
        let individual_query = "SELECT (COUNT(DISTINCT ?i) AS ?count) WHERE {
            ?i a ?c .
            FILTER(?c = <http://www.w3.org/2002/07/owl#NamedIndividual>
                || ?c = <http://www.w3.org/2002/07/owl#Thing>
                || (!STRSTARTS(STR(?c), \"http://www.w3.org/1999/02/22-rdf-syntax-ns#\")
                    && !STRSTARTS(STR(?c), \"http://www.w3.org/2000/01/rdf-schema#\")
                    && !STRSTARTS(STR(?c), \"http://www.w3.org/2002/07/owl#\")))
        }";

        let count_from_query = |q: &str| -> usize {
            let Ok(prepared) = crate::nesting::parse_query(q) else { return 0 };
            let Ok(QueryResults::Solutions(solutions)) = prepared
                .on_store(store)
                .execute()
            else { return 0 };
            let Some(Ok(row)) = solutions.into_iter().next() else { return 0 };
            let Some(Term::Literal(lit)) = row.get("count") else { return 0 };
            lit.value().parse().unwrap_or(0)
        };

        // Typed subsets: object vs datatype properties. The broad `prop_query`
        // above also counts rdf:Property and implicit (subPropertyOf/domain/range)
        // properties, so object + data need not sum to `properties` — but
        // reporting the real datatype-property count is more honest than the
        // previous hardcoded 0 (which showed e.g. Schema.org / FOAF as having no
        // properties even though they declare hundreds).
        let obj_prop_query = "SELECT (COUNT(DISTINCT ?p) AS ?count) WHERE {
            ?p a <http://www.w3.org/2002/07/owl#ObjectProperty> .
            FILTER(isIRI(?p)
                && !STRSTARTS(STR(?p), \"http://www.w3.org/1999/02/22-rdf-syntax-ns#\")
                && !STRSTARTS(STR(?p), \"http://www.w3.org/2000/01/rdf-schema#\")
                && !STRSTARTS(STR(?p), \"http://www.w3.org/2002/07/owl#\"))
        }";
        let data_prop_query = "SELECT (COUNT(DISTINCT ?p) AS ?count) WHERE {
            ?p a <http://www.w3.org/2002/07/owl#DatatypeProperty> .
            FILTER(isIRI(?p)
                && !STRSTARTS(STR(?p), \"http://www.w3.org/1999/02/22-rdf-syntax-ns#\")
                && !STRSTARTS(STR(?p), \"http://www.w3.org/2000/01/rdf-schema#\")
                && !STRSTARTS(STR(?p), \"http://www.w3.org/2002/07/owl#\"))
        }";

        let classes = count_from_query(class_query);
        let props = count_from_query(prop_query);
        let object_props = count_from_query(obj_prop_query);
        let data_props = count_from_query(data_prop_query);
        let individuals = count_from_query(individual_query);

        Ok(serde_json::json!({
            "triples": total,
            "classes": classes,
            "object_properties": object_props,
            "data_properties": data_props,
            "properties": props,
            "individuals": individuals
        })
        .to_string())
    }

    pub fn clear(&self) -> anyhow::Result<()> {
        let mut revision = self.revision.lock().unwrap_or_else(|e| e.into_inner());
        self.store.clear()?;
        *revision += 1;
        Ok(())
    }

    pub fn load_ntriples(&self, content: &str) -> anyhow::Result<usize> {
        self.load_lines(content, RdfFormat::NTriples)
    }

    /// Load N-Quads, keeping every graph name.
    ///
    /// The line-based sibling of [`load_ntriples`](Self::load_ntriples), for
    /// the paths that round-trip a whole dataset rather than one graph — the
    /// compile cache above all, where N-Triples silently flattened everything
    /// it was asked to hold.
    pub fn load_nquads(&self, content: &str) -> anyhow::Result<usize> {
        self.load_lines(content, RdfFormat::NQuads)
    }

    fn load_lines(&self, content: &str, format: RdfFormat) -> anyhow::Result<usize> {
        let reader = Cursor::new(content.as_bytes());
        let parser = RdfParser::from_format(format).for_reader(reader);
        let quads = parser.collect::<Result<Vec<_>, _>>()?;
        let count = quads.len();
        self.store_parsed_quads(&quads, false)?;
        Ok(count)
    }

    pub fn snapshot(&self, format: &str) -> anyhow::Result<String> {
        self.serialize(format)
    }

    pub async fn fetch_url(url: &str) -> anyhow::Result<String> {
        let resp = reqwest::get(url).await?;
        if !resp.status().is_success() {
            anyhow::bail!("HTTP {}: {}", resp.status(), url);
        }
        Ok(resp.text().await?)
    }

    /// Run a SPARQL query against an open (unauthenticated) endpoint.
    pub async fn fetch_sparql(endpoint: &str, query: &str) -> anyhow::Result<String> {
        Self::fetch_sparql_auth(endpoint, query, &SparqlAuth::default()).await
    }

    /// Run a SPARQL query against an endpoint, with optional HTTP auth.
    ///
    /// Works against any SPARQL 1.1 Protocol endpoint: Apache Jena/Fuseki and
    /// Eclipse RDF4J (no auth), Stardog and Ontotext GraphDB (Basic/Bearer).
    /// Amazon Neptune with IAM auth requires SigV4 request signing, which this
    /// path does not perform; use an unsigned/IAM-disabled endpoint or a signing
    /// proxy in front of Neptune.
    pub async fn fetch_sparql_auth(
        endpoint: &str,
        query: &str,
        auth: &SparqlAuth,
    ) -> anyhow::Result<String> {
        let client = reqwest::Client::new();
        let rb = client
            .post(endpoint)
            .header("Content-Type", "application/sparql-query")
            .header("Accept", "text/turtle")
            .body(query.to_string());
        let resp = auth.apply(rb).send().await?;
        if !resp.status().is_success() {
            anyhow::bail!("SPARQL endpoint returned HTTP {}", resp.status());
        }
        Ok(resp.text().await?)
    }

    /// Push triples to an open (unauthenticated) endpoint, default graph.
    pub async fn push_sparql(endpoint: &str, content: &str) -> anyhow::Result<String> {
        Self::push_sparql_auth(endpoint, content, None, &SparqlAuth::default()).await
    }

    /// Push triples to an endpoint via SPARQL 1.1 Update, with optional named
    /// graph and HTTP auth.
    pub async fn push_sparql_auth(
        endpoint: &str,
        content: &str,
        graph: Option<&str>,
        auth: &SparqlAuth,
    ) -> anyhow::Result<String> {
        let update = match graph {
            Some(g) => {
                // The graph name is spliced into a SPARQL 1.1 Update sent verbatim to
                // the remote endpoint, which parses it with no store in between. A
                // value like `x> {} }; DROP ALL ; INSERT DATA { GRAPH <x` would close
                // the GRAPH IRI and append arbitrary destructive operations. Validate
                // it as an absolute IRI first; NamedNode::new rejects '>', whitespace,
                // braces and quotes, so a value that survives cannot break out.
                NamedNode::new(g).map_err(|e| {
                    anyhow::anyhow!("graph is not a valid absolute IRI: {e}")
                })?;
                format!("INSERT DATA {{ GRAPH <{g}> {{ {content} }} }}")
            }
            None => format!("INSERT DATA {{ {content} }}"),
        };
        let client = reqwest::Client::new();
        let rb = client
            .post(endpoint)
            .header("Content-Type", "application/sparql-update")
            .body(update);
        let resp = auth.apply(rb).send().await?;
        if !resp.status().is_success() {
            anyhow::bail!("SPARQL update returned HTTP {}", resp.status());
        }
        Ok(format!("Pushed to {}: HTTP {}", endpoint, resp.status()))
    }

    /// The statements `subject` is the subject of, each spelled `<s> <p> o`
    /// with the object in N-Triples, read across every graph but the internal
    /// ledger and the inference graph (#464). A string that is not an IRI has
    /// no statements.
    ///
    /// This is what a lock on `subject` covers, so what it reads is chosen for
    /// that:
    ///
    /// * A blank-node object is spelled as the structure it heads,
    ///   `[ <p> o ; ... ]` with its statements sorted, recursively, and never
    ///   by its label. A label is local to one store, so the same restriction
    ///   parsed twice would otherwise be two different statements. That is
    ///   exact for the tree-shaped blank nodes Turtle writes (restrictions,
    ///   lists, nested class expressions). It is NOT a canonicalisation of an
    ///   arbitrary blank-node graph: a blank node reached twice is spelled out
    ///   twice, one already on the path is spelled `[ cycle ]`, and nesting
    ///   past [`Self::STRUCTURE_DEPTH`] is spelled `[ ... ]`, so two structures
    ///   that differ only below that depth read the same.
    /// * Statements in which `subject` is only the object or the predicate
    ///   (`ex:B rdfs:subClassOf ex:A`, a restriction on another class whose
    ///   filler is `ex:A`, an `owl:Axiom` whose `owl:annotatedSource` is
    ///   `ex:A`) are not read. They are other terms' statements.
    /// * The inference graph is not read. What is there was derived, not
    ///   stated, and a proposed graph never carries it, so reading it would
    ///   report every materialised conclusion as a change.
    pub fn subject_statements(&self, subject: &str) -> anyhow::Result<BTreeSet<String>> {
        let Ok(node) = NamedNode::new(subject) else {
            return Ok(BTreeSet::new());
        };
        let snapshot = self.store.snapshot();
        let inferred = NamedNode::new_unchecked(crate::reason::INFERRED_GRAPH);
        let skip = |q: &Quad| {
            tms::is_internal(q)
                || matches!(&q.graph_name, GraphName::NamedNode(n) if *n == inferred)
        };
        let mut out = BTreeSet::new();
        for quad in snapshot.quads_for_pattern(Some(node.as_ref().into()), None, None, None) {
            let quad = quad?;
            if skip(&quad) {
                continue;
            }
            let object = Self::spell_object(&snapshot, &quad.object, &skip, &mut Vec::new())?;
            out.insert(format!("{} {} {object}", quad.subject, quad.predicate));
        }
        Ok(out)
    }

    /// How deep [`subject_statements`](Self::subject_statements) follows
    /// nested blank nodes before it stops spelling them out.
    pub const STRUCTURE_DEPTH: usize = 256;

    /// An object in N-Triples, or, for a blank node, the structure it heads.
    fn spell_object(
        snapshot: &oxigraph::store::StoreSnapshot,
        object: &Term,
        skip: &dyn Fn(&Quad) -> bool,
        path: &mut Vec<BlankNode>,
    ) -> anyhow::Result<String> {
        let Term::BlankNode(b) = object else {
            return Ok(object.to_string());
        };
        if path.contains(b) {
            return Ok("[ cycle ]".to_string());
        }
        if path.len() >= Self::STRUCTURE_DEPTH {
            return Ok("[ ... ]".to_string());
        }
        path.push(b.clone());
        let mut parts = Vec::new();
        for quad in snapshot.quads_for_pattern(Some(b.as_ref().into()), None, None, None) {
            let quad = quad?;
            if skip(&quad) {
                continue;
            }
            let inner = Self::spell_object(snapshot, &quad.object, skip, path)?;
            parts.push(format!("{} {inner}", quad.predicate));
        }
        path.pop();
        parts.sort();
        parts.dedup();
        Ok(format!("[ {} ]", parts.join(" ; ")))
    }

    /// Extract all triples as (subject, predicate, object) string tuples.
    ///
    /// Reads EVERY graph but [`SOURCES_GRAPH`], which records where document
    /// facts came from and is no part of the graph, and drops the graph name.
    /// That is the right answer for
    /// a single-version store and the wrong one for a store that keeps several
    /// versions of the same entity in several named graphs, where the union is
    /// a state that held at no instant.
    ///
    /// A caller that is going to treat what it gets back as ASSERTED wants one
    /// of the two narrower forms instead, because this method cannot tell an
    /// assertion from a triple some earlier run of the reasoner parked in a
    /// named graph, and the certificate layer's soundness theorem is
    /// conditional on the assertions:
    /// [`triples_outside`](Self::triples_outside) excludes named graphs by
    /// name, and [`triples_in_scope`](Self::triples_in_scope) reads a stated
    /// set. This one is what [`ReadScope::AllGraphs`] means and is kept
    /// unchanged so a run that asks for every graph gets byte-identical input
    /// to the one it always got.
    pub fn all_triples(&self) -> anyhow::Result<Vec<(String, String, String)>> {
        let store = &self.store;
        let mut triples = Vec::new();
        for quad in store.iter() {
            let quad = quad?;
            if tms::is_internal(&quad) || is_sources_graph(&quad.graph_name) { continue; }
            let s = quad.subject.to_string();
            let p = quad.predicate.to_string();
            let o = quad.object.to_string();
            triples.push((s, p, o));
        }
        Ok(triples)
    }

    /// The triples of exactly the graphs a scope names, in the spelling
    /// [`all_triples`](Self::all_triples) yields.
    ///
    /// The default graph comes first when it is in scope, then each named
    /// graph in the order the scope lists them, so the line order of a
    /// certificate written from this is a function of the scope and the store
    /// rather than of iteration order.
    ///
    /// A named graph the scope lists and the store does not hold contributes
    /// nothing and is NOT an error: a snapshot names the graphs that were in
    /// scope, and a graph can be in scope and empty.
    pub fn triples_in_scope(&self, scope: &ReadScope) -> anyhow::Result<AssertedTriples> {
        let ReadScope::Graphs {
            default_graph,
            named,
        } = scope
        else {
            // `AllGraphs` is every graph the caller may read, and that is still
            // not every graph in the store: the inference graph is where this
            // engine parks its OWN conclusions, and reading them back makes run
            // N's conclusions run N+1's axioms with nothing in `asserted.tsv`
            // saying they were derived. TCB-8.
            //
            // This used to be `all_triples()`, which is byte-identical to the
            // historical behaviour and reintroduced that defect the moment a
            // store held a previous materialisation.
            // `tcb_8_across_runs_only_the_default_graph_leaks` caught it.
            return self.triples_outside(&[crate::reason::INFERRED_GRAPH]);
        };
        // One transaction for the WHOLE scope, not one per graph. A scoped run
        // reads several named graphs and its certificate asserts they were
        // read together; reading them under separate transactions would let a
        // write land between two of them and produce an asserted set that
        // existed at no instant, which is the defect this closes arriving one
        // level down.
        self.read_one_state(|txn| {
        let ledger_node = NamedNode::new(tms::LEDGER_GRAPH)?;
        let ledger = txn.quads_for_pattern(None, None, None, Some(ledger_node.as_ref().into()))
            .collect::<Result<Vec<_>, _>>()?;
        let ledger = tms::storage::decode(ledger)?;
        let mut triples = Vec::new();
        // The names actually read, in the order read, so a certificate records
        // what it was built from rather than what was asked for. The two differ
        // whenever a named graph in scope holds nothing.
        let mut read: Vec<String> = Vec::new();
        // Returns how many it took, so the caller can record the graph only
        // when it actually contributed. Counting inside avoids reading
        // `triples.len()` while the closure still holds it mutably.
        let mut take = |g: GraphNameRef<'_>| -> anyhow::Result<usize> {
            let mut n = 0usize;
            for quad in txn.quads_for_pattern(None, None, None, Some(g)) {
                let q = quad?;
                if tms::is_internal(&q) || ledger.as_ref().is_some_and(|l| l.derived_only(&q)) { continue; }
                triples.push((
                    q.subject.to_string(),
                    q.predicate.to_string(),
                    q.object.to_string(),
                ));
                n += 1;
            }
            Ok(n)
        };
        if *default_graph && take(GraphNameRef::DefaultGraph)? > 0 {
            read.push("<default>".to_string());
        }
        for g in named {
            let node = NamedNode::new(g).map_err(|e| anyhow::anyhow!("{g} is not an IRI: {e}"))?;
            if take(GraphNameRef::NamedNode(node.as_ref()))? > 0 {
                read.push(g.clone());
            }
        }
        Ok((triples, read))
        })
    }

    /// Give a prepared query the dataset a scope describes, plus named graphs
    /// that exist only in the caller's store.
    ///
    /// `extra_named_graphs` are added to the AVAILABLE named graphs and never
    /// to the default graph. That is the whole point of a copy: when the SHACL
    /// validator moves the in-scope quads and the shapes graph into a
    /// temporary store, `GRAPH $shapesGraph` must resolve and the shapes
    /// triples must not leak into an unguarded data pattern.
    fn apply_scope_to_dataset(
        &self,
        dataset: &mut oxigraph::sparql::QueryDatasetSpecification,
        scope: &ReadScope,
        extra_named_graphs: &[&str],
    ) -> anyhow::Result<()> {
        match scope {
            ReadScope::AllGraphs => self.union_without_ledger(dataset)?,
            ReadScope::Graphs { .. } => {
                scope.apply(dataset)?;
                self.hide_ledger(dataset)?;
            }
        }
        if !extra_named_graphs.is_empty() {
            let mut available: Vec<NamedOrBlankNode> = dataset
                .available_named_graphs()
                .map(|names| names.to_vec())
                .unwrap_or_default();
            for graph in extra_named_graphs {
                let node = NamedOrBlankNode::NamedNode(NamedNode::new(*graph)?);
                if !available.contains(&node) {
                    available.push(node);
                }
            }
            dataset.set_available_named_graphs(available);
        }
        Ok(())
    }

    /// Run a SELECT over exactly the graphs a scope names.
    ///
    /// [`ReadScope::AllGraphs`] is [`sparql_select_union`](Self::sparql_select_union)
    /// unchanged. A stated set of graphs becomes the query's default graph, so
    /// an UNGUARDED pattern sees the union of those graphs and nothing else,
    /// and the same set is the only one a `GRAPH` block can reach: without
    /// [`set_available_named_graphs`] a `sh:sparql` constraint could name an
    /// out-of-scope graph and read it, which is the escape `Temporal::query_at`
    /// closes with `FROM NAMED` for the same reason.
    ///
    /// [`set_available_named_graphs`]: https://docs.rs/spareval
    pub fn sparql_select_scoped(&self, query: &str, scope: &ReadScope) -> anyhow::Result<String> {
        let mut prepared = crate::nesting::parse_query(query)?;
        self.apply_scope_to_dataset(prepared.dataset_mut(), scope, &[])?;
        Self::render(prepared.on_store(&self.store).execute()?)
    }

    /// [`sparql_select_scoped`](Self::sparql_select_scoped) over a store the
    /// caller fills, so the shapes graph can sit beside the data as a named
    /// graph.
    ///
    /// The dataset is applied to `store` itself, not to [`GraphStore`], and
    /// `extra_named_graphs` names graphs that store holds and the scope does
    /// not — see [`apply_scope_to_dataset`](Self::apply_scope_to_dataset).
    /// Running the same query on the copy WITHOUT this method reproduces the
    /// defect it exists to close: an unguarded pattern reads only the copy's
    /// default graph, the named-graph triples disappear, and a constraint over
    /// them reports clean.
    pub fn sparql_select_scoped_on(
        &self,
        store: &Store,
        query: &str,
        scope: &ReadScope,
        extra_named_graphs: &[&str],
    ) -> anyhow::Result<String> {
        let mut prepared = crate::nesting::parse_query(query)?;
        self.apply_scope_to_dataset(prepared.dataset_mut(), scope, extra_named_graphs)?;
        Self::render(prepared.on_store(store).execute()?)
    }

    /// The ASK counterpart of
    /// [`sparql_select_scoped_on`](Self::sparql_select_scoped_on).
    pub fn sparql_ask_scoped_on(
        &self,
        store: &Store,
        query: &str,
        scope: &ReadScope,
        extra_named_graphs: &[&str],
    ) -> anyhow::Result<bool> {
        let mut prepared = crate::nesting::parse_query(query)?;
        self.apply_scope_to_dataset(prepared.dataset_mut(), scope, extra_named_graphs)?;
        let QueryResults::Boolean(value) = prepared.on_store(store).execute()? else {
            anyhow::bail!("scoped ASK evaluation needs an ASK query");
        };
        Ok(value)
    }

    /// [`sparql_select_scoped_bound`](Self::sparql_select_scoped_bound) over a
    /// caller-filled store, for the one focus node a `VALUES` clause cannot
    /// name: a blank node.
    pub fn sparql_select_scoped_on_bound(
        &self,
        store: &Store,
        query: &str,
        bindings: &[(String, Term)],
        scope: &ReadScope,
        extra_named_graphs: &[&str],
    ) -> anyhow::Result<Vec<std::collections::HashMap<String, String>>> {
        let mut prepared = crate::nesting::parse_query(query)?;
        self.apply_scope_to_dataset(prepared.dataset_mut(), scope, extra_named_graphs)?;
        for (var, term) in bindings {
            prepared = prepared.substitute_variable(Variable::new(var)?, term.clone());
        }
        let QueryResults::Solutions(solutions) = prepared.on_store(store).execute()? else {
            anyhow::bail!("pre-bound evaluation needs a SELECT query");
        };
        let vars: Vec<String> = solutions
            .variables()
            .iter()
            .map(|v| v.as_str().to_string())
            .collect();
        let mut rows = Vec::new();
        for solution in solutions {
            let solution = solution?;
            let mut row = std::collections::HashMap::new();
            for v in &vars {
                if let Some(t) = solution.get(v.as_str()) {
                    row.insert(v.clone(), t.to_string());
                }
            }
            rows.push(row);
        }
        Ok(rows)
    }

    /// Run one SELECT once for each of `terms`, with `var` substituted by that
    /// term and every pair in `constants` substituted as well, over the dataset
    /// a scope describes: on `store` when one is given, with
    /// `extra_named_graphs` as on
    /// [`sparql_select_scoped_on`](Self::sparql_select_scoped_on), and on this
    /// store otherwise.
    ///
    /// The query is parsed and given its dataset once, and each run starts
    /// from a copy of that prepared query, so a SHACL-SPARQL constraint costs
    /// one parse however many focus nodes it checks (#496), and the rows come
    /// from the solutions directly rather than through JSON.
    ///
    /// Every term is carried by substitution, not written into the query
    /// text, so a blank node is bound like any other (#495, #497). The pinned
    /// Oxigraph fork plans the query from the variables it substitutes, so a
    /// nested group sees them, and binds a variable the SELECT does not
    /// project.
    #[allow(clippy::too_many_arguments)]
    pub fn sparql_select_scoped_each_bound(
        &self,
        store: Option<&Store>,
        query: &str,
        constants: &[(String, Term)],
        var: &str,
        terms: &[Term],
        scope: &ReadScope,
        extra_named_graphs: &[&str],
    ) -> anyhow::Result<Vec<Vec<std::collections::HashMap<String, String>>>> {
        let mut prepared = crate::nesting::parse_query(query)?;
        self.apply_scope_to_dataset(prepared.dataset_mut(), scope, extra_named_graphs)?;
        for (name, term) in constants {
            prepared = prepared.substitute_variable(Variable::new(name)?, term.clone());
        }
        let variable = Variable::new(var)?;
        let store = store.unwrap_or(&self.store);
        let mut out = Vec::with_capacity(terms.len());
        for term in terms {
            let bound = prepared
                .clone()
                .substitute_variable(variable.clone(), term.clone());
            let QueryResults::Solutions(solutions) = bound.on_store(store).execute()? else {
                anyhow::bail!("pre-bound evaluation needs a SELECT query");
            };
            let vars: Vec<String> = solutions
                .variables()
                .iter()
                .map(|v| v.as_str().to_string())
                .collect();
            let mut rows = Vec::new();
            for solution in solutions {
                let solution = solution?;
                let mut row = std::collections::HashMap::new();
                for v in &vars {
                    if let Some(t) = solution.get(v.as_str()) {
                        row.insert(v.clone(), t.to_string());
                    }
                }
                rows.push(row);
            }
            out.push(rows);
        }
        Ok(out)
    }

    /// [`sparql_select_union_prebound`](Self::sparql_select_union_prebound),
    /// restricted to the graphs a scope names.
    pub fn sparql_select_scoped_prebound(
        &self,
        query: &str,
        var: &str,
        terms: &[Term],
        scope: &ReadScope,
    ) -> anyhow::Result<Vec<Vec<std::collections::HashMap<String, String>>>> {
        let store = &self.store;
        let mut prepared = crate::nesting::parse_query(query)?;
        self.apply_scope_to_dataset(prepared.dataset_mut(), scope, &[])?;
        let variable = Variable::new(var)?;
        let mut out = Vec::with_capacity(terms.len());
        for term in terms {
            let bound = prepared
                .clone()
                .substitute_variable(variable.clone(), term.clone());
            let QueryResults::Solutions(solutions) = bound.on_store(store).execute()? else {
                anyhow::bail!("pre-bound evaluation needs a SELECT query");
            };
            let vars: Vec<String> = solutions
                .variables()
                .iter()
                .map(|v| v.as_str().to_string())
                .collect();
            let mut rows = Vec::new();
            for solution in solutions {
                let solution = solution?;
                let mut row = std::collections::HashMap::new();
                for v in &vars {
                    if let Some(t) = solution.get(v.as_str()) {
                        row.insert(v.clone(), t.to_string());
                    }
                }
                row.entry(var.to_string())
                    .or_insert_with(|| term.to_string());
                rows.push(row);
            }
            out.push(rows);
        }
        Ok(out)
    }

    /// Run a SELECT once with several variables pre-bound to terms, over the
    /// scoped dataset.
    ///
    /// SHACL-SPARQL custom constraint components bind the focus node (`$this`),
    /// the value node (`$value`) and every parameter (`$lang`, `$test1`, …)
    /// before the validator query runs. Pre-binding is substitution, so each
    /// term is in scope inside `FILTER (NOT) EXISTS` and inside subqueries; a
    /// `VALUES` join would not be, because it is evaluated bottom-up.
    pub fn sparql_select_scoped_bound(
        &self,
        query: &str,
        bindings: &[(String, Term)],
        scope: &ReadScope,
    ) -> anyhow::Result<Vec<std::collections::HashMap<String, String>>> {
        let store = &self.store;
        let mut prepared = crate::nesting::parse_query(query)?;
        self.apply_scope_to_dataset(prepared.dataset_mut(), scope, &[])?;
        for (var, term) in bindings {
            prepared = prepared.substitute_variable(Variable::new(var)?, term.clone());
        }
        let QueryResults::Solutions(solutions) = prepared.on_store(store).execute()? else {
            anyhow::bail!("pre-bound evaluation needs a SELECT query");
        };
        let vars: Vec<String> = solutions
            .variables()
            .iter()
            .map(|v| v.as_str().to_string())
            .collect();
        let mut rows = Vec::new();
        for solution in solutions {
            let solution = solution?;
            let mut row = std::collections::HashMap::new();
            for v in &vars {
                if let Some(t) = solution.get(v.as_str()) {
                    row.insert(v.clone(), t.to_string());
                }
            }
            rows.push(row);
        }
        Ok(rows)
    }

    /// Run an ASK with several variables pre-bound to terms, over the scoped
    /// dataset. SHACL-SPARQL reads an ASK validator's `false` as a violation.
    pub fn sparql_ask_scoped_bound(
        &self,
        query: &str,
        bindings: &[(String, Term)],
        scope: &ReadScope,
    ) -> anyhow::Result<bool> {
        let store = &self.store;
        let mut prepared = crate::nesting::parse_query(query)?;
        self.apply_scope_to_dataset(prepared.dataset_mut(), scope, &[])?;
        for (var, term) in bindings {
            prepared = prepared.substitute_variable(Variable::new(var)?, term.clone());
        }
        let QueryResults::Boolean(value) = prepared.on_store(store).execute()? else {
            anyhow::bail!("pre-bound evaluation needs an ASK query");
        };
        Ok(value)
    }

    /// Read the store inside ONE transaction, so a concurrent write cannot be
    /// observed half applied.
    ///
    /// Oxigraph 0.5 gives transactions the "repeatable read" isolation level:
    /// the state a reader sees does not change for the duration. Without one,
    /// `iter()` walks a store another thread may be writing to, and a
    /// certified run can then record an `asserted.tsv` describing a graph that
    /// existed at no instant. `tests/store_atomicity_test.rs` measures exactly
    /// that: a reader caught a one-quad-at-a-time write half done 620 times,
    /// and saw only the before and after states once the write was
    /// transactional.
    ///
    /// This matters for TCB-6 and TCB-7, which say `asserted.tsv` IS the graph
    /// reasoned over. The Lean checker cannot see a torn read: the file would
    /// be internally consistent and would prove things about a graph nobody
    /// ever had. `serve-http` and `daemon` share one `Arc<GraphStore>` across
    /// every session, so the two writers are not hypothetical.
    ///
    /// This used to open a TRANSACTION, which was atomic and cost more than it
    /// needed to. On the in-memory backend, which is what `GraphStore::new`
    /// builds and what `serve-http` and `daemon` share, an open read
    /// transaction blocks every writer until it commits: `Store::insert` opens
    /// a transaction of its own and `MemoryStorage::start_transaction` waits.
    /// A selection over a large graph therefore stopped every writer for the
    /// length of the read. Measured in `tests/transaction_isolation_test.rs`.
    ///
    /// It now takes a SNAPSHOT, which pins the same one state and holds no
    /// lock, so writers proceed while the read runs. `Store::snapshot` is not
    /// in Oxigraph 0.5.9; it is the patch this repository carries and is
    /// pinned by revision in `Cargo.toml`. See decision 0010 for why neither
    /// the transaction nor the copy it was weighed against was good enough.
    fn read_one_state<T>(
        &self,
        f: impl FnOnce(&oxigraph::store::StoreSnapshot) -> anyhow::Result<T>,
    ) -> anyhow::Result<T> {
        f(&self.store.snapshot())
    }

    /// Every triple in the store EXCEPT those in the named graphs listed, in
    /// the same spelling [`all_triples`](Self::all_triples) yields, together
    /// with the names of the graphs that were read.
    ///
    /// See [`AssertedTriples`] for the pair it returns.
    ///
    /// This exists for the certified reasoning paths and it closes a real
    /// defect. `onto_reason` with `inference_graph: true` parks its conclusions
    /// in `https://open-ontologies.org/graph/inferred` so that nothing
    /// downstream reads an inference as an assertion, but the reasoner is
    /// itself downstream: `all_triples` reads every named graph, so a second
    /// certified run listed the first run's conclusions in `asserted.tsv` as
    /// axioms, with no column saying they were derived. The separation
    /// protected `save` and not the certificate. See TCB-8 in
    /// `docs/trusted-computing-base.md`.
    ///
    /// The graph names are returned because a certificate that says which
    /// graphs it read is checkable against the store, and one that does not is
    /// not. `<default>` is the unnamed graph.
    pub fn triples_outside(&self, excluded: &[&str]) -> anyhow::Result<AssertedTriples> {
        self.read_one_state(|txn| {
        let ledger_node = NamedNode::new(tms::LEDGER_GRAPH)?;
        let ledger = txn.quads_for_pattern(None, None, None, Some(ledger_node.as_ref().into()))
            .collect::<Result<Vec<_>, _>>()?;
        let ledger = tms::storage::decode(ledger)?;
        let mut triples = Vec::new();
        let mut read: BTreeSet<String> = BTreeSet::new();
        for quad in txn.iter() {
            let quad = quad?;
            let Some(name) = Self::read_outside(&quad, ledger.as_ref(), excluded) else { continue };
            read.insert(name);
            triples.push((
                quad.subject.to_string(),
                quad.predicate.to_string(),
                quad.object.to_string(),
            ));
        }
            Ok((triples, read.into_iter().collect()))
        })
    }

    /// Whether [`triples_outside`](Self::triples_outside) reads `quad`, and if
    /// so the name of its graph. One function for both readers below, so the
    /// index lookup cannot come to disagree with the scan about what is read.
    fn read_outside(quad: &Quad, ledger: Option<&Ledger>, excluded: &[&str]) -> Option<String> {
        if tms::is_internal(quad)
            || is_sources_graph(&quad.graph_name)
            || ledger.is_some_and(|l| l.derived_only(quad))
        {
            return None;
        }
        let name = match &quad.graph_name {
            GraphName::DefaultGraph => "<default>".to_string(),
            GraphName::NamedNode(n) => n.as_str().to_string(),
            GraphName::BlankNode(b) => format!("_:{}", b.as_str()),
        };
        (!excluded.iter().any(|e| *e == name)).then_some(name)
    }

    /// The triples [`triples_outside`](Self::triples_outside) reads for
    /// `excluded` that match one of `patterns`, found through the store's
    /// indexes instead of a scan of every quad (#559).
    ///
    /// For a caller that needs a few of the triples a reasoning run reads and
    /// must agree with that run about which ones are there: the incremental
    /// reasoner asks which blank nodes `onto_reason` would name without
    /// reading the whole store. Each pattern is subject, predicate and object
    /// in N-Triples spelling, `None` matching anything; a subject or predicate
    /// that cannot stand in that position matches nothing.
    pub fn triples_outside_matching(
        &self,
        excluded: &[&str],
        patterns: &[(Option<&str>, Option<&str>, Option<&str>)],
    ) -> anyhow::Result<Vec<(String, String, String)>> {
        let term = |s: &str| -> anyhow::Result<Term> {
            s.parse::<Term>()
                .map_err(|e| anyhow::anyhow!("{s} is not an N-Triples term: {e}"))
        };
        self.read_one_state(|txn| {
            let ledger_node = NamedNode::new(tms::LEDGER_GRAPH)?;
            let ledger = txn
                .quads_for_pattern(None, None, None, Some(ledger_node.as_ref().into()))
                .collect::<Result<Vec<_>, _>>()?;
            let ledger = tms::storage::decode(ledger)?;
            let mut seen: std::collections::HashSet<Quad> = std::collections::HashSet::new();
            let mut triples = Vec::new();
            for (s, p, o) in patterns {
                let subject: Option<NamedOrBlankNode> = match s.map(term).transpose()? {
                    None => None,
                    Some(Term::NamedNode(n)) => Some(n.into()),
                    Some(Term::BlankNode(b)) => Some(b.into()),
                    Some(_) => continue,
                };
                let predicate: Option<NamedNode> = match p.map(term).transpose()? {
                    None => None,
                    Some(Term::NamedNode(n)) => Some(n),
                    Some(_) => continue,
                };
                let object = o.map(term).transpose()?;
                for quad in txn.quads_for_pattern(
                    subject.as_ref().map(|s| s.as_ref()),
                    predicate.as_ref().map(|p| p.as_ref()),
                    object.as_ref().map(|o| o.as_ref()),
                    None,
                ) {
                    let quad = quad?;
                    if Self::read_outside(&quad, ledger.as_ref(), excluded).is_some()
                        && seen.insert(quad.clone())
                    {
                        triples.push((
                            quad.subject.to_string(),
                            quad.predicate.to_string(),
                            quad.object.to_string(),
                        ));
                    }
                }
            }
            Ok(triples)
        })
    }

    /// Copy one named graph of this store into a fresh store's DEFAULT graph,
    /// by model term.
    ///
    /// This is the only route by which a projection can be a subset of the
    /// source in the strong sense, blank nodes included. Serialising a slice to
    /// Turtle and re-parsing it mints fresh blank node labels, and every
    /// blank-node-bearing triple then looks like an addition rather than a
    /// copy, which turns a faithful slice into a monotonicity alarm.
    ///
    /// [`canonicalize_blank_nodes`](Self::canonicalize_blank_nodes) is NOT the
    /// alternative and reaching for it is the trap this method exists to close:
    /// RDFC-1.0 labels are a function of the WHOLE graph, so the same blank
    /// node canonicalises differently in a slice than in the source precisely
    /// because the slice has fewer triples around it.
    pub fn graph_store(&self, graph_iri: &str) -> anyhow::Result<GraphStore> {
        let name = NamedNode::new(graph_iri)
            .map_err(|e| anyhow::anyhow!("{graph_iri} is not an IRI: {e}"))?;
        let out = GraphStore::new();
        for quad in self
            .store
            .quads_for_pattern(None, None, None, Some(GraphNameRef::NamedNode(name.as_ref())))
        {
            let q = quad?;
            out.store.insert(&Quad::new(
                q.subject.clone(),
                q.predicate.clone(),
                q.object.clone(),
                GraphName::DefaultGraph,
            ))?;
        }
        Ok(out)
    }

    /// Triples of one named graph, in the same spelling [`all_triples`] yields.
    ///
    /// [`all_triples`]: Self::all_triples
    pub fn graph_triples(&self, graph_iri: &str) -> anyhow::Result<Vec<(String, String, String)>> {
        let name = NamedNode::new(graph_iri)
            .map_err(|e| anyhow::anyhow!("{graph_iri} is not an IRI: {e}"))?;
        let mut triples = Vec::new();
        for quad in self
            .store
            .quads_for_pattern(None, None, None, Some(GraphNameRef::NamedNode(name.as_ref())))
        {
            let q = quad?;
            triples.push((
                q.subject.to_string(),
                q.predicate.to_string(),
                q.object.to_string(),
            ));
        }
        Ok(triples)
    }

    /// The names of the named graphs this store holds, sorted.
    pub fn named_graph_iris(&self) -> anyhow::Result<Vec<String>> {
        let mut names: BTreeSet<String> = BTreeSet::new();
        for quad in self.store.iter() {
            let q = quad?;
            if tms::is_internal(&q) { continue; }
            if let GraphName::NamedNode(n) = &q.graph_name {
                names.insert(n.as_str().to_string());
            }
        }
        Ok(names.into_iter().collect())
    }

    /// How many triples sit in [`crate::reason::INFERRED_GRAPH`].
    ///
    /// Non-zero means an earlier `reason` run materialised into this store, so
    /// "what this graph asserts" is no longer "what a person wrote". Any tool
    /// that reads the store as a set of assertions has to be able to say that
    /// rather than quietly treat the engine's own output as an axiom.
    pub fn materialised_inference_count(&self) -> anyhow::Result<usize> {
        Ok(self.graph_triples(crate::reason::INFERRED_GRAPH)?.len())
    }

    /// Every quad as `(subject, predicate, object, graph)` strings, the graph
    /// being `""` for the default graph.
    pub fn all_quads(&self) -> anyhow::Result<Vec<(String, String, String, String)>> {
        let mut out = Vec::new();
        for quad in self.store.iter() {
            let q = quad?;
            if tms::is_internal(&q) { continue; }
            out.push((
                q.subject.to_string(),
                q.predicate.to_string(),
                q.object.to_string(),
                match &q.graph_name {
                    GraphName::DefaultGraph => String::new(),
                    GraphName::NamedNode(n) => n.to_string(),
                    GraphName::BlankNode(b) => b.to_string(),
                },
            ))
        }
        Ok(out)
    }

    /// Round-trip triples through a STORE, in order, keeping duplicates.
    ///
    /// Parsing alone is not enough, and this is measured rather than assumed:
    /// A caller that compares its own spelling of a term against what a
    /// certificate holds pushes the term through a store first, so the two are
    /// spelled by the same code. Until #335 that was what made them match:
    /// Oxigraph 0.5.9's parser kept `"01"^^xsd:integer` and its store gave it
    /// back as `"1"^^xsd:integer`. The pinned store keeps literals as written,
    /// so the round trip no longer respells a literal, and `"01"` and `"1"`
    /// are two terms on both sides; it still refuses what no serialiser can
    /// write, and it keeps the comparison honest if the store changes again.
    ///
    /// Each triple gets its own named graph, because a store is a SET: two
    /// identical inputs would otherwise collapse to one and the caller's
    /// pairing between what it wrote and what came back would shift silently.
    ///
    /// A triple no RDF serialiser can write, such as one with a literal
    /// subject, comes back as `None` in its own position rather than shifting
    /// the others.
    pub fn canonicalise_triples(
        triples: &[(String, String, String)],
    ) -> anyhow::Result<Vec<Option<(String, String, String)>>> {
        let store = GraphStore::new();
        let batch: String = triples
            .iter()
            .enumerate()
            .map(|(i, (s, p, o))| format!("{s} {p} {o} <urn:oo:canon:{i}> .\n"))
            .collect();
        if store.load_nquads(&batch).is_err() {
            // One bad line poisons the batch, so fall back to per-line and let
            // only the bad line fail.
            let retry = GraphStore::new();
            for (i, (s, p, o)) in triples.iter().enumerate() {
                let _ = retry.load_nquads(&format!("{s} {p} {o} <urn:oo:canon:{i}> .\n"));
            }
            return Self::collect_canonical(&retry, triples.len());
        }
        Self::collect_canonical(&store, triples.len())
    }

    fn collect_canonical(
        store: &GraphStore,
        n: usize,
    ) -> anyhow::Result<Vec<Option<(String, String, String)>>> {
        let mut out = vec![None; n];
        for (s, p, o, g) in store.all_quads()? {
            let Some(idx) = g
                .strip_prefix("<urn:oo:canon:")
                .and_then(|x| x.strip_suffix('>'))
                .and_then(|x| x.parse::<usize>().ok())
            else {
                continue;
            };
            if idx < out.len() {
                out[idx] = Some((s, p, o));
            }
        }
        Ok(out)
    }

    /// The serialisation of a document, deciding between the RDF formats
    /// Oxigraph parses and the one this crate parses itself.
    ///
    /// OWL functional syntax wins on content before anything else is
    /// consulted, because the extension it most often travels under is `.owl`,
    /// and `.owl` means RDF/XML to [`Self::detect_format`]. The ORE 2015
    /// reasoner-competition corpus is 1,920 such files and every one of them
    /// reached the RDF/XML parser and died on its first line. `.ofn` is the
    /// one extension that names the syntax, so it is honoured even when the
    /// content does not sniff, which sends a malformed `.ofn` file to the
    /// reader that can say what is wrong with it.
    fn detect_source_format(path: &str, content: &str) -> SourceFormat {
        if crate::ofn::looks_like_ofn(content) || path.to_ascii_lowercase().ends_with(".ofn") {
            return SourceFormat::OwlFunctional;
        }
        SourceFormat::Rdf(Self::detect_format_sniffed(path, content))
    }

    fn detect_format(path: &str) -> RdfFormat {
        if path.ends_with(".ttl") || path.ends_with(".turtle") {
            RdfFormat::Turtle
        } else if path.ends_with(".nt") || path.ends_with(".ntriples") {
            RdfFormat::NTriples
        } else if path.ends_with(".rdf") || path.ends_with(".xml") || path.ends_with(".owl") {
            RdfFormat::RdfXml
        } else if path.ends_with(".nq") {
            RdfFormat::NQuads
        } else if path.ends_with(".trig") {
            RdfFormat::TriG
        } else if path.ends_with(".jsonld") || path.ends_with(".json") {
            RdfFormat::JsonLd {
                profile: JsonLdProfileSet::empty(),
            }
        } else {
            RdfFormat::Turtle
        }
    }

    /// Format detection that consults the file body, not just the extension.
    ///
    /// `.owl` is ambiguous in the wild: the extension says "an OWL ontology"
    /// and says nothing about the serialisation. Both RDF/XML and Turtle are
    /// routinely published as `.owl`, so trusting the extension alone makes a
    /// perfectly valid file fail to parse. Sniff the first non-blank,
    /// non-comment line and let the content decide.
    fn detect_format_sniffed(path: &str, content: &str) -> RdfFormat {
        let ext_format = Self::detect_format(path);

        let head = content
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty() && !l.starts_with('#'))
            .unwrap_or("");

        // XML declaration or an opening tag means RDF/XML regardless of name.
        if head.starts_with("<?xml") || head.starts_with("<rdf:") || head.starts_with("<RDF") {
            return RdfFormat::RdfXml;
        }

        // Turtle/TriG directives. `<` alone is not a signal: it also opens an
        // N-Triples subject IRI, so only treat explicit directives as proof.
        let is_turtle_directive = head.starts_with("@prefix")
            || head.starts_with("@base")
            || head.to_uppercase().starts_with("PREFIX ")
            || head.to_uppercase().starts_with("BASE ");

        if is_turtle_directive && matches!(ext_format, RdfFormat::RdfXml) {
            return RdfFormat::Turtle;
        }

        // A JSON body is proof of JSON-LD in a way `{` alone is not: TriG also
        // opens its default graph block with `{`, and Turtle admits `[` as a
        // blank-node subject. Requiring a JSON-LD keyword alongside the opening
        // brace keeps those two out while still rescuing the common case of a
        // JSON-LD document published under `.owl`, `.rdf` or no extension at
        // all, which would otherwise reach the Turtle parser and die there.
        let opens_json = head.starts_with('{') || head.starts_with('[');
        let has_jsonld_keyword = content.contains("\"@context\"")
            || content.contains("\"@id\"")
            || content.contains("\"@graph\"");
        if opens_json && has_jsonld_keyword {
            return RdfFormat::JsonLd {
                profile: JsonLdProfileSet::empty(),
            };
        }

        ext_format
    }

    /// Parse RDF text and return the triples in DOCUMENT ORDER, in the same
    /// spelling [`all_triples`](Self::all_triples) yields, without inserting
    /// anything into a store.
    ///
    /// The store is a set, so loading a goal document and reading it back
    /// loses both the order and the duplicates, and a caller that needs to
    /// pair each parsed triple with the line the caller wrote cannot do it
    /// that way. This runs the SAME parser the store runs, which is the only
    /// thing that makes a caller's spelling of a term comparable with the
    /// interner's, and keeps the pairing.
    pub fn parse_triples_ordered(
        text: &str,
        format: &str,
    ) -> anyhow::Result<Vec<(String, String, String)>> {
        let rdf_format = Self::parse_format(format)?;
        crate::nesting::check_rdf(text, rdf_format)?;
        let reader = Cursor::new(text.as_bytes());
        let quads: Vec<Quad> = RdfParser::from_format(rdf_format)
            .for_reader(reader)
            .collect::<Result<_, _>>()?;
        Ok(quads
            .into_iter()
            .map(|q| {
                (
                    q.subject.to_string(),
                    q.predicate.to_string(),
                    q.object.to_string(),
                )
            })
            .collect())
    }

    fn parse_format(name: &str) -> anyhow::Result<RdfFormat> {
        match name.to_lowercase().as_str() {
            "turtle" | "ttl" => Ok(RdfFormat::Turtle),
            "ntriples" | "nt" => Ok(RdfFormat::NTriples),
            "rdfxml" | "rdf" | "xml" | "owl" => Ok(RdfFormat::RdfXml),
            "nquads" | "nq" => Ok(RdfFormat::NQuads),
            "trig" => Ok(RdfFormat::TriG),
            // "json-ld" is the spelling in the W3C media type registration and
            // in most other tooling, so rejecting it turns a correct format
            // name into an error.
            "jsonld" | "json-ld" | "json" => Ok(RdfFormat::JsonLd {
                profile: JsonLdProfileSet::empty(),
            }),
            _ => anyhow::bail!(
                "Unknown format: {}. Supported: turtle, ntriples, rdfxml, nquads, trig, jsonld",
                name
            ),
        }
    }
}

#[cfg(test)]
mod publication_tests {
    use super::*;
    use crate::reason::{InferenceTarget, Reasoner};
    use std::sync::Arc;

    #[test]
    fn stale_tracked_reasoning_cannot_publish_after_a_source_write() {
        let g = Arc::new(GraphStore::new());
        g.load_turtle("<http://e/A> <http://www.w3.org/2000/01/rdf-schema#subClassOf> <http://e/B> . <http://e/x> a <http://e/A> .", None).unwrap();
        let token = g.reasoning_token().unwrap();
        let sources = g.reasoning_sources().unwrap();
        let dag = Reasoner::derivation_graph(&g, "rdfs").unwrap();
        g.load_turtle("<http://e/new> <http://e/p> <http://e/o> .", None)
            .unwrap();
        let before = g.snapshot("nquads").unwrap();
        assert!(
            g.commit_reasoning(&dag, InferenceTarget::DefaultGraph, token, &sources)
                .is_err()
        );
        assert_eq!(g.snapshot("nquads").unwrap(), before);
    }

    #[test]
    fn untracked_materialisation_preserves_a_concurrent_write_for_both_targets() {
        for target in [InferenceTarget::DefaultGraph, InferenceTarget::Inferred] {
            let g = Arc::new(GraphStore::new());
            g.load_turtle("<http://e/A> <http://www.w3.org/2000/01/rdf-schema#subClassOf> <http://e/B> . <http://e/x> a <http://e/A> .", None).unwrap();
            let dag = Reasoner::derivation_graph(&g, "rdfs").unwrap();
            // Schedule a writer after the read phase and before publication,
            // rather than relying on a sleep to land inside a reasoning run.
            let writer = Arc::clone(&g);
            std::thread::spawn(move || {
                writer
                    .sparql_update("INSERT DATA { <http://e/new> <http://e/p> <http://e/o> }")
                    .unwrap();
            })
            .join()
            .unwrap();
            let inferred = dag
                .closure
                .iter()
                .filter(|t| !dag.asserted.contains(t))
                .cloned()
                .collect::<Vec<_>>();
            g.commit_materialization(&inferred, target).unwrap();
            let snapshot = g.snapshot("nquads").unwrap();
            assert!(snapshot.contains("<http://e/new> <http://e/p> <http://e/o>"));
            let conclusion = Quad::new(
                NamedNode::new_unchecked("http://e/x"),
                NamedNode::new_unchecked("http://www.w3.org/1999/02/22-rdf-syntax-ns#type"),
                NamedNode::new_unchecked("http://e/B"),
                if target == InferenceTarget::Inferred {
                    NamedNode::new_unchecked(crate::reason::INFERRED_GRAPH).into()
                } else {
                    GraphName::DefaultGraph
                },
            );
            assert!(g.store.contains(&conclusion).unwrap());
            assert!(g.ledger().unwrap().is_none());
        }
    }

    #[test]
    fn untracked_publication_marks_an_existing_ledger_incomplete() {
        let g = Arc::new(GraphStore::new());
        g.load_turtle("<http://e/A> <http://www.w3.org/2000/01/rdf-schema#subClassOf> <http://e/B> . <http://e/x> a <http://e/A> .", None).unwrap();
        let token = g.reasoning_token().unwrap();
        let sources = g.reasoning_sources().unwrap();
        let dag = Reasoner::derivation_graph(&g, "rdfs").unwrap();
        g.commit_reasoning(&dag, InferenceTarget::DefaultGraph, token, &sources)
            .unwrap();
        assert!(g.ledger().unwrap().unwrap().fixpoint_reached);
        let before = g.ledger().unwrap().unwrap();
        g.commit_materialization(
            &[(
                "<http://e/x>".into(),
                "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>".into(),
                "<http://e/B>".into(),
            )],
            InferenceTarget::DefaultGraph,
        )
        .unwrap();
        let after = g.ledger().unwrap().unwrap();
        assert!(!after.fixpoint_reached);
        assert_eq!(after.derivations, before.derivations);
    }

    #[test]
    fn a_failed_write_does_not_advance_the_publication_guard() {
        let g = GraphStore::new();
        let token = g.reasoning_token().unwrap();
        assert!(
            g.sparql_update("INSERT DATA { <http://e/s> <http://e/p> <http://e/o> }; INVALID")
                .is_err()
        );
        assert_eq!(g.reasoning_token().unwrap(), token);
        assert_eq!(g.triple_count(), 0);
    }
}

/// The temporary-dataset path SHACL uses for `$shapesGraph` (review of PR #4,
/// O2). The SHACL entry point cannot ask for a scope that excludes the default
/// graph — `ScopeRequest` always includes it — so the composite case is pinned
/// here, where a `ReadScope` can be built directly.
#[cfg(test)]
mod scoped_dataset_tests {
    use super::*;
    use oxigraph::sparql::SparqlEvaluator;
    use std::sync::Arc;

    const G1: &str = "http://ex.org/g1";

    fn store_with_a_named_graph() -> Arc<GraphStore> {
        let g = Arc::new(GraphStore::new());
        g.load_content(
            "@prefix ex: <http://ex.org/> .\n\
             ex:g1 { ex:A ex:value 42 . }\n\
             ex:defaultOnly ex:marker true .\n",
            RdfFormat::TriG,
        )
        .expect("TriG parses");
        g
    }

    #[test]
    fn a_scope_without_the_default_graph_keeps_its_dataset() {
        let g = store_with_a_named_graph();
        let scope = ReadScope::Graphs {
            default_graph: false,
            named: vec![G1.to_string()],
        };

        // The copied material is exactly the scope's: the named-graph quad,
        // and none of the default graph's.
        let copied = Store::new().expect("a temporary store");
        g.copy_scoped_quads_into(&scope, &copied).expect("copy the scope");
        let quads: Vec<Quad> = copied.iter().collect::<Result<_, _>>().expect("read the copy");
        assert_eq!(quads.len(), 1);
        assert_eq!(
            quads[0].graph_name,
            GraphName::NamedNode(NamedNode::new(G1).expect("a valid IRI"))
        );

        // A temporary store has no query dataset, so an unguarded pattern
        // reads only its default graph and finds nothing. This is the false
        // clean the old SHACL path produced: the quads were copied, the
        // scope's meaning was not.
        let temp = Store::new().expect("a temporary store");
        for quad in &quads {
            temp.insert(quad).expect("insert");
        }
        let query = "SELECT ?s WHERE { ?s <http://ex.org/value> 42 }";
        let prepared = SparqlEvaluator::new().parse_query(query).expect("query parses");
        let QueryResults::Solutions(solutions) = prepared.on_store(&temp).execute().expect("execute")
        else {
            panic!("SELECT");
        };
        assert_eq!(solutions.count(), 0);

        // Given the scope's dataset, the same pattern sees the named graph.
        let json = g
            .sparql_select_scoped_on(&temp, query, &scope, &[])
            .expect("scoped select");
        assert!(json.contains("http://ex.org/A"), "{json}");

        // An extra named graph (the shapes graph) resolves under GRAPH and
        // stays out of the default union: a shapes triple must not leak into
        // an unguarded data pattern.
        let shapes_graph = NamedNode::new("urn:test:shapes").expect("a valid IRI");
        let temp_with_shapes = Store::new().expect("a temporary store");
        for quad in &quads {
            temp_with_shapes.insert(quad).expect("insert");
        }
        temp_with_shapes
            .insert(&Quad::new(
                NamedNode::new("http://ex.org/Shape").expect("a valid IRI"),
                NamedNode::new("http://ex.org/probe").expect("a valid IRI"),
                Literal::new_simple_literal("yes"),
                GraphName::NamedNode(shapes_graph.clone()),
            ))
            .expect("insert");
        let in_graph = g
            .sparql_select_scoped_on(
                &temp_with_shapes,
                "SELECT ?s WHERE { GRAPH <urn:test:shapes> { ?s ?p ?o } }",
                &scope,
                &["urn:test:shapes"],
            )
            .expect("scoped select");
        assert!(in_graph.contains("http://ex.org/Shape"), "{in_graph}");
        let not_in_union = g
            .sparql_select_scoped_on(
                &temp_with_shapes,
                "SELECT ?s WHERE { ?s <http://ex.org/probe> ?o }",
                &scope,
                &["urn:test:shapes"],
            )
            .expect("scoped select");
        assert!(!not_in_union.contains("http://ex.org/Shape"), "{not_in_union}");
    }
}
