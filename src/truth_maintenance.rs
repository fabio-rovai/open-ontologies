// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Durable support for the existing materialisation path. The ledger and its
//! RDF consequences share ONE Oxigraph transaction, including on withdrawal.
//! Cycles are allowed in recorded rule instances, but only proofs grounded in
//! surviving assertions keep a conclusion alive. Reference counting alone
//! would incorrectly allow a cycle to support itself after its source is gone.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::path::Path;

use anyhow::{Context, Result, ensure};
use oxigraph::io::{RdfFormat, RdfParser};
use oxigraph::model::{GraphName, Literal, NamedNode, Quad, Term};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::reason::{DerivationGraph, Node, Spelled, SupportNode};

pub(crate) mod storage;
pub(crate) mod update;

/// Reserved graph holding the durable ledger. It is excluded from ontology
/// scans and triple-format exports, and retained in dataset backups.
pub const LEDGER_GRAPH: &str = "https://open-ontologies.org/graph/derivations";
const LEDGER_PREDICATE: &str = "https://open-ontologies.org/provenance#ledger";

/// The ledger format this build writes (#529, decision 0023). Version 2 adds
/// records whose conclusion is a [`SupportNode`] or whose premises include
/// one, which is how `prp-key` and `prp-spo2` are recorded. Every version 1
/// record is a version 2 record, read and grounded the same way.
pub const LEDGER_FORMAT: &str = "oo-derivation-ledger/2";
/// The format before #529, still read. Its `prp-key` and `prp-spo2` records
/// are one per instance, which is a sound way to hold the same support.
pub const LEDGER_FORMAT_V1: &str = "oo-derivation-ledger/1";

/// Whether this build reads a ledger written in `format`.
pub fn reads_ledger_format(format: &str) -> bool {
    format == LEDGER_FORMAT || format == LEDGER_FORMAT_V1
}

/// Graph identity is part of evidence identity. Equal triples in two source
/// graphs are two independent assertions and can be withdrawn separately.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct SourceQuad {
    pub triple: Spelled,
    /// N-Quads spelling, or the empty string for the default graph.
    pub graph: String,
}

impl SourceQuad {
    pub fn from_quad(q: &Quad) -> Self {
        Self {
            triple: (
                q.subject.to_string(),
                q.predicate.to_string(),
                q.object.to_string(),
            ),
            graph: if q.graph_name.is_default_graph() {
                String::new()
            } else {
                q.graph_name.to_string()
            },
        }
    }

    pub fn to_quad(&self) -> Result<Quad> {
        let (s, p, o) = &self.triple;
        let line = format!("{s} {p} {o} {} .", self.graph);
        let quads: Vec<_> = RdfParser::from_format(RdfFormat::NQuads)
            .for_reader(line.as_bytes())
            .collect::<std::result::Result<_, _>>()?;
        ensure!(
            quads.len() == 1,
            "a provenance fact must contain exactly one quad"
        );
        quads.into_iter().next().context("empty provenance fact")
    }

    pub fn id(&self) -> String {
        hash(self)
    }
}

/// Evidence refers to an assertion in a graph, not an invented attribution to
/// a reasoner run. Source authenticity is outside the derivation proof.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Evidence {
    pub id: String,
    pub source: SourceQuad,
    pub active: bool,
}

/// One hyperedge of the ledger: it concludes `conclusion` when every premise
/// and every support node holds.
///
/// A record of an expanded rule instance concludes a triple and reads triples,
/// and serialises exactly as it did in format /1. Since /2 a record can
/// conclude a [`SupportNode`] or read some (#529): `prp-key` and `prp-spo2`
/// are recorded that way, and [`crate::reason::expand_product`] turns one
/// grounded choice of them back into the instance the checker reads.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct RecordedDerivation {
    pub id: String,
    pub profile: String,
    pub rule: String,
    pub rule_pack_sha256: String,
    pub conclusion: Node,
    /// Premise order is the existing Lean certificate rule's order for an
    /// expanded instance, and the order `expand_product` reads for a product.
    pub premises: Vec<Spelled>,
    /// Support nodes read beside the premises. Empty, and not written, for an
    /// expanded instance.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub support: Vec<SupportNode>,
    pub enabled: bool,
}

impl RecordedDerivation {
    /// Everything this record reads, each node once.
    fn reads(&self) -> HashSet<Node> {
        self.premises
            .iter()
            .cloned()
            .map(Node::Triple)
            .chain(self.support.iter().cloned().map(Node::Support))
            .collect()
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Change {
    pub revision: u64,
    pub operation: String,
    pub withdrawn_evidence: Vec<String>,
    pub withdrawn_facts: Vec<Spelled>,
}

/// Read/export view of the per-record RDF ledger in the data transaction.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Ledger {
    pub format: String,
    pub revision: u64,
    pub evidence: BTreeMap<String, Evidence>,
    pub derivations: BTreeMap<String, RecordedDerivation>,
    pub materializations: BTreeSet<SourceQuad>,
    pub history: Vec<Change>,
    /// Completeness is relative to the latest captured profile, not full OWL.
    pub fixpoint_reached: bool,
    #[serde(default)]
    pub last_profile: Option<String>,
}

impl Default for Ledger {
    fn default() -> Self {
        Self {
            format: LEDGER_FORMAT.into(),
            revision: 0,
            evidence: BTreeMap::new(),
            derivations: BTreeMap::new(),
            materializations: BTreeSet::new(),
            history: Vec::new(),
            fixpoint_reached: false,
            last_profile: None,
        }
    }
}

impl Ledger {
    pub fn decode(q: &Quad) -> Result<Self> {
        ensure!(
            is_internal(q)
                && q.subject.to_string() == format!("<{LEDGER_GRAPH}>")
                && q.predicate.as_str() == LEDGER_PREDICATE,
            "invalid derivation ledger record"
        );
        let Term::Literal(literal) = &q.object else {
            anyhow::bail!("derivation ledger is not a literal");
        };
        let ledger: Self = serde_json::from_str(literal.value())?;
        ensure!(
            reads_ledger_format(&ledger.format),
            "unsupported derivation ledger format {:?}",
            ledger.format
        );
        Ok(ledger)
    }

    pub fn as_quad(&self) -> Result<Quad> {
        Ok(Quad::new(
            NamedNode::new(LEDGER_GRAPH)?,
            NamedNode::new(LEDGER_PREDICATE)?,
            Literal::new_simple_literal(serde_json::to_string(self)?),
            NamedNode::new(LEDGER_GRAPH)?,
        ))
    }

    /// Whether this physical quad is an inference with no independent source
    /// assertion at the same location. Used by the existing certificate reader.
    pub fn derived_only(&self, q: &Quad) -> bool {
        let source = SourceQuad::from_quad(q);
        self.materializations.contains(&source)
            && !self.evidence.get(&source.id()).is_some_and(|e| e.active)
    }

    /// Reconcile evidence after a graph write, before publishing that write.
    /// Explicit loads may assert an already-materialised triple; that assertion
    /// is recorded independently and survives later rule invalidation.
    pub fn sync_sources(&mut self, quads: &[Quad], explicit: &[Quad]) -> Vec<String> {
        let previous: BTreeSet<_> = self
            .evidence
            .values()
            .filter(|e| e.active)
            .map(|e| e.source.clone())
            .collect();
        let current: BTreeSet<_> = quads
            .iter()
            .filter(|q| !is_internal(q))
            .map(SourceQuad::from_quad)
            .collect();
        let mut withdrawn = Vec::new();
        for evidence in self.evidence.values_mut() {
            if evidence.active && !current.contains(&evidence.source) {
                evidence.active = false;
                withdrawn.push(evidence.id.clone());
            }
        }
        let explicit: BTreeSet<_> = explicit
            .iter()
            .filter(|q| !is_internal(q))
            .map(SourceQuad::from_quad)
            .collect();
        for source in current {
            // Legacy inference graphs have no recoverable source attribution.
            // Never upgrade their untracked contents to asserted evidence.
            if source.graph == format!("<{}>", crate::reason::INFERRED_GRAPH)
                && !explicit.contains(&source)
            {
                continue;
            }
            if !self.materializations.contains(&source) || explicit.contains(&source) {
                let id = source.id();
                self.evidence.insert(
                    id.clone(),
                    Evidence {
                        id,
                        source,
                        active: true,
                    },
                );
            }
        }
        let active: BTreeSet<_> = self
            .evidence
            .values()
            .filter(|e| e.active)
            .map(|e| e.source.clone())
            .collect();
        if previous != active {
            self.fixpoint_reached = false;
        }
        withdrawn
    }

    pub fn record(&mut self, dag: &DerivationGraph, target: &str) {
        let pack = builtin_rule_pack_hash();
        if dag.fixpoint_reached {
            // A complete run replaces this profile's rule instances, including
            // alternative derivations that no longer apply. A partial run may
            // only add sound steps; it cannot retire unseen alternatives.
            for d in self
                .derivations
                .values_mut()
                .filter(|d| d.profile == dag.profile_used)
            {
                d.enabled = false;
            }
        }
        for instance in &dag.instances {
            let id = hash(&(
                &dag.profile_used,
                &pack,
                instance.rule,
                &instance.conclusion,
                &instance.premises,
            ));
            self.derivations.insert(
                id.clone(),
                RecordedDerivation {
                    id,
                    profile: dag.profile_used.clone(),
                    rule: instance.rule.into(),
                    rule_pack_sha256: pack.clone(),
                    conclusion: Node::Triple(instance.conclusion.clone()),
                    premises: instance.premises.clone(),
                    support: Vec::new(),
                    enabled: true,
                },
            );
        }
        // The product form (#529). The identity hashes the support as well,
        // so a record can never share an id with an expanded instance.
        for record in &dag.supports {
            let id = hash(&(
                &dag.profile_used,
                &pack,
                record.rule,
                &record.concludes,
                &record.premises,
                &record.support,
            ));
            self.derivations.insert(
                id.clone(),
                RecordedDerivation {
                    id,
                    profile: dag.profile_used.clone(),
                    rule: record.rule.into(),
                    rule_pack_sha256: pack.clone(),
                    conclusion: record.concludes.clone(),
                    premises: record.premises.clone(),
                    support: record.support.clone(),
                    enabled: true,
                },
            );
        }
        self.format = LEDGER_FORMAT.into();
        let asserted: HashSet<_> = dag.asserted.iter().cloned().collect();
        let conclusions: HashSet<_> = dag
            .instances
            .iter()
            .map(|d| &d.conclusion)
            .chain(dag.supports.iter().filter_map(|s| match &s.concludes {
                Node::Triple(t) => Some(t),
                Node::Support(_) => None,
            }))
            .collect();
        for conclusion in &dag.closure {
            let source = SourceQuad {
                triple: conclusion.clone(),
                graph: target.into(),
            };
            // An assertion in ANY source graph can also have a proof. Retain
            // its output location even when no physical copy is needed yet,
            // so withdrawing the assertion can reveal the surviving inference.
            // A conclusion whose predicate is not an IRI is a step through an
            // anonymous inverse, spelled with its blank node (#528). It stays
            // a premise in the hyperedges above and is never written out: no
            // RDF serialisation has a spelling for it.
            if !conclusion.1.starts_with('<') {
                continue;
            }
            if !asserted.contains(conclusion) || conclusions.contains(conclusion) {
                self.materializations.insert(source);
            }
        }
        self.fixpoint_reached = dag.fixpoint_reached;
        self.last_profile = Some(dag.profile_used.clone());
    }

    /// Least fixed point of the recorded hyperedges. Seed with evidence, never
    /// with existing inferred triples; this handles ungrounded recursive SCCs.
    ///
    /// The triples only. A [`SupportNode`] is grounded like a triple, by a
    /// record whose reads are all grounded, and is never an answer.
    pub fn grounded(&self) -> BTreeSet<Spelled> {
        self.grounding(false)
            .0
            .into_iter()
            .filter_map(|n| match n {
                Node::Triple(t) => Some(t),
                Node::Support(_) => None,
            })
            .collect()
    }

    /// The least fixed point over triples and support nodes alike, and, when
    /// `first` is asked for, the record that grounded each node first. Every
    /// read of that record was grounded before it, so following these records
    /// down from any node ends at evidence: they choose one well-founded proof.
    /// The order is the evidence sorted, then the records in id order, so the
    /// choice is the same on every run.
    fn grounding(&self, first: bool) -> (HashSet<Node>, HashMap<Node, &RecordedDerivation>) {
        let seeds: BTreeSet<&Spelled> = self
            .evidence
            .values()
            .filter(|e| e.active)
            .map(|e| &e.source.triple)
            .collect();
        let mut known: HashSet<Node> = seeds.iter().map(|t| Node::Triple((*t).clone())).collect();
        let mut queue: VecDeque<Node> = seeds.into_iter().map(|t| Node::Triple(t.clone())).collect();
        let mut by: HashMap<Node, &RecordedDerivation> = HashMap::new();
        let rules: Vec<_> = self.derivations.values().filter(|d| d.enabled).collect();
        let mut remaining = Vec::with_capacity(rules.len());
        let mut dependents: HashMap<Node, Vec<usize>> = HashMap::new();
        for (i, rule) in rules.iter().enumerate() {
            let reads = rule.reads();
            remaining.push(reads.len());
            let empty = reads.is_empty();
            for read in reads {
                dependents.entry(read).or_default().push(i);
            }
            if empty && known.insert(rule.conclusion.clone()) {
                if first {
                    by.insert(rule.conclusion.clone(), rule);
                }
                queue.push_back(rule.conclusion.clone());
            }
        }
        while let Some(fact) = queue.pop_front() {
            for &index in dependents.get(&fact).into_iter().flatten() {
                remaining[index] -= 1;
                if remaining[index] == 0 && known.insert(rules[index].conclusion.clone()) {
                    if first {
                        by.insert(rules[index].conclusion.clone(), rules[index]);
                    }
                    queue.push_back(rules[index].conclusion.clone());
                }
            }
        }
        (known, by)
    }

    /// One instance, in the checker's premise order, of a product-form record
    /// that concludes a triple: each support node expanded through the record
    /// that grounded it first. `None` when the record is not grounded.
    fn witness_of(
        record: &RecordedDerivation,
        known: &HashSet<Node>,
        first: &HashMap<Node, &RecordedDerivation>,
    ) -> Option<Vec<Spelled>> {
        if !record.reads().iter().all(|r| known.contains(r)) {
            return None;
        }
        crate::reason::expand_product(&record.rule, &record.premises, &record.support, &mut |node| {
            first
                .get(&Node::Support(node.clone()))
                .map(|r| (r.premises.clone(), r.support.clone()))
        })
    }

    /// Physical changes needed to align the RDF view with active support.
    pub fn projection(&self) -> Result<(Vec<Quad>, Vec<Quad>)> {
        let known = self.grounded();
        let asserted: HashSet<_> = self
            .evidence
            .values()
            .filter(|e| e.active)
            .map(|e| &e.source.triple)
            .collect();
        let mut insert = Vec::new();
        let mut remove = Vec::new();
        for source in &self.materializations {
            let asserted_here = self.evidence.get(&source.id()).is_some_and(|e| e.active);
            if known.contains(&source.triple) {
                // Do not create a redundant inference copy while an assertion
                // elsewhere already carries this fact. Withdrawal reveals the
                // recorded output location if an independent proof survives.
                if asserted_here || !asserted.contains(&source.triple) {
                    insert.push(source.to_quad()?);
                }
            } else if !asserted_here {
                remove.push(source.to_quad()?);
            }
        }
        Ok((insert, remove))
    }

    pub fn finish_change(
        &mut self,
        operation: &str,
        withdrawn_evidence: Vec<String>,
        before: &BTreeSet<Spelled>,
    ) -> Change {
        self.revision += 1;
        let after = self.grounded();
        let event = Change {
            revision: self.revision,
            operation: operation.into(),
            withdrawn_evidence,
            withdrawn_facts: before.difference(&after).cloned().collect(),
        };
        self.history.push(event.clone());
        event
    }

    /// Persisted explanation for a fact, including withdrawn sources. This
    /// complements the existing algebraic explanation without re-running it.
    ///
    /// The derivations listed are every record in the target's support,
    /// product-form records and the support nodes under them included (#529).
    /// For each grounded product-form record that concludes a triple,
    /// `witnesses` gives one concrete instance of its rule: every premise a
    /// triple, in the order the checker reads them, each support node expanded
    /// through the record that grounded it first. The key is absent when the
    /// support holds no such record.
    pub fn explain(&self, target: Option<&Spelled>) -> serde_json::Value {
        let (known_nodes, first) = self.grounding(true);
        let grounded_fact_count = known_nodes
            .iter()
            .filter(|n| matches!(n, Node::Triple(_)))
            .count();
        let mut concluding: HashMap<&Node, Vec<&RecordedDerivation>> = HashMap::new();
        for d in self.derivations.values() {
            concluding.entry(&d.conclusion).or_default().push(d);
        }
        let mut wanted: BTreeSet<Node> = BTreeSet::new();
        let mut queue = VecDeque::new();
        if let Some(t) = target {
            queue.push_back(Node::Triple(t.clone()));
        }
        while let Some(t) = queue.pop_front() {
            if !wanted.insert(t.clone()) {
                continue;
            }
            for d in concluding.get(&t).into_iter().flatten() {
                queue.extend(d.premises.iter().cloned().map(Node::Triple));
                queue.extend(d.support.iter().cloned().map(Node::Support));
            }
        }
        let evidence: Vec<_> = self
            .evidence
            .values()
            .filter(|e| target.is_none() || wanted.contains(&Node::Triple(e.source.triple.clone())))
            .collect();
        let derivations: Vec<_> = self
            .derivations
            .values()
            .filter(|d| target.is_none() || wanted.contains(&d.conclusion))
            .collect();
        let witnesses: Vec<_> = derivations
            .iter()
            .filter(|d| d.enabled && !d.support.is_empty())
            .filter_map(|d| {
                let Node::Triple(conclusion) = &d.conclusion else { return None };
                let premises = Self::witness_of(d, &known_nodes, &first)?;
                Some(serde_json::json!({
                    "rule": d.rule, "conclusion": conclusion, "premises": premises,
                    "record": d.id,
                }))
            })
            .collect();
        let state = target.map(|t| {
            let t_node = Node::Triple(t.clone());
            if self
                .evidence
                .values()
                .any(|e| e.active && &e.source.triple == t)
            {
                "asserted"
            } else if known_nodes.contains(&t_node) {
                "derived"
            } else if self
                .derivations
                .values()
                .any(|d| !d.enabled && d.conclusion == t_node)
            {
                "stale"
            } else {
                "retracted_or_untracked"
            }
        });
        let mut out = serde_json::json!({
            "revision": self.revision, "state": state, "evidence": evidence,
            "derivations": derivations, "history": self.history,
            "grounded_fact_count": grounded_fact_count,
            "fixpoint_reached": self.fixpoint_reached,
            "completeness_profile": self.last_profile,
            "semantics": "Durable support under the recorded rule versions. Source truth is not certified."
        });
        if !witnesses.is_empty() {
            out["witnesses"] = serde_json::json!(witnesses);
        }
        out
    }

    /// Export a proof forest in the EXISTING oo-cert format. Grounding order
    /// selects one valid proof per conclusion without pretending the complete
    /// dependency graph is acyclic. All alternatives remain in ledger.json.
    /// Semantic soundness is checked by oo-cert, not by hashes in this module.
    ///
    /// A support node (#529) is grounded in the same order and writes no step.
    /// The record that grounds it first is its witness, and a product-form
    /// step is written expanded through those witnesses, so `oo-cert` reads a
    /// whole `prp-key` or `prp-spo2` instance as it always has.
    pub fn export_certificate(&self, directory: &Path) -> Result<serde_json::Value> {
        std::fs::create_dir_all(directory)?;
        let pack = builtin_rule_pack_hash();
        let mut known: BTreeSet<_> = self
            .evidence
            .values()
            .filter(|e| e.active)
            .map(|e| e.source.triple.clone())
            .collect();
        // The ledger is in the store's spelling, and a step through an
        // anonymous inverse is `:a _:x :b` there. The certificate names those
        // nodes the way a profile run does, so every line is an RDF triple the
        // checker reads unchanged (#528).
        let evidence: Vec<_> = known.iter().cloned().collect();
        let inverses = crate::anonymous_inverse::AnonymousInverses::of(&evidence);
        let asserted = crate::reason::asserted_bytes(&inverses.name_all(evidence))?;
        let mut steps = Vec::new();
        let mut witnessed: HashMap<&SupportNode, &RecordedDerivation> = HashMap::new();
        loop {
            let mut progress = false;
            for rule in self.derivations.values().filter(|d| d.enabled) {
                let concluded = match &rule.conclusion {
                    Node::Triple(t) => known.contains(t),
                    Node::Support(n) => witnessed.contains_key(n),
                };
                if concluded
                    || !rule.premises.iter().all(|p| known.contains(p))
                    || !rule.support.iter().all(|n| witnessed.contains_key(n))
                {
                    continue;
                }
                ensure!(
                    rule.rule_pack_sha256 == pack,
                    "rule pack differs from this binary; replay with the recorded engine version"
                );
                let conclusion = match &rule.conclusion {
                    Node::Triple(t) => t,
                    Node::Support(n) => {
                        witnessed.insert(n, rule);
                        progress = true;
                        continue;
                    }
                };
                let premises: std::borrow::Cow<'_, [Spelled]> = if rule.support.is_empty() {
                    std::borrow::Cow::Borrowed(&rule.premises)
                } else {
                    std::borrow::Cow::Owned(
                        crate::reason::expand_product(
                            &rule.rule,
                            &rule.premises,
                            &rule.support,
                            &mut |n| witnessed.get(n).map(|w| (w.premises.clone(), w.support.clone())),
                        )
                        .with_context(|| {
                            format!("a {} record of the ledger does not expand to an instance", rule.rule)
                        })?,
                    )
                };
                ensure!(
                    !rule.rule.contains(['\t', '\n', '\r']),
                    "invalid rule identifier"
                );
                steps.extend_from_slice(rule.rule.as_bytes());
                for (s, p, o) in std::iter::once(conclusion).chain(premises.iter()) {
                    crate::boundary_core::push_triple_fields_bytes(
                        &mut steps,
                        inverses.name(s).as_bytes(),
                        inverses.name(p).as_bytes(),
                        inverses.name(o).as_bytes(),
                    )
                    .map_err(|position| {
                        anyhow::anyhow!("unwritable certificate term: {position:?}")
                    })?;
                }
                steps.push(b'\n');
                known.insert(conclusion.clone());
                progress = true;
            }
            if !progress {
                break;
            }
        }
        let ledger = serde_json::to_vec_pretty(self)?;
        std::fs::write(directory.join("asserted.tsv"), &asserted)?;
        std::fs::write(directory.join("derivations.tsv"), &steps)?;
        std::fs::write(directory.join("ledger.json"), &ledger)?;
        let map_path = directory.join(crate::anonymous_inverse::MAP_FILE);
        let _ = std::fs::remove_file(&map_path);
        if !inverses.is_empty() {
            std::fs::write(&map_path, inverses.to_tsv())?;
        }
        let manifest = serde_json::json!({
            "format": "oo-durable-proof/1", "revision": self.revision,
            "asserted_sha256": bytes_hash(&asserted),
            "derivations_sha256": bytes_hash(&steps),
            "ledger_sha256": bytes_hash(&ledger),
            "rule_pack_sha256": builtin_rule_pack_hash(),
            "fixpoint_reached": self.fixpoint_reached,
            "completeness_profile": self.last_profile,
            "anonymous_inverses_named": inverses.named(),
            "verdict": "not_checked",
            "check": "oo-cert asserted.tsv derivations.tsv",
            "limits": "Semantic soundness requires oo-cert. Hashes establish byte identity only. Source truth, completeness and absence of remaining support have no machine-checked theorem here."
        });
        std::fs::write(
            directory.join("manifest.json"),
            serde_json::to_vec_pretty(&manifest)?,
        )?;
        Ok(manifest)
    }
}

pub fn is_internal(q: &Quad) -> bool {
    matches!(&q.graph_name, GraphName::NamedNode(n) if n.as_str() == LEDGER_GRAPH)
}

/// Pin to the rule implementation, including list rules and premise order.
/// A profile name alone cannot distinguish a rule upgrade.
pub fn builtin_rule_pack_hash() -> String {
    static HASH: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
        let mut hash = Sha256::new();
        // Git's Windows checkout conversion must not give the same rule
        // implementation a different identity after a cross-platform restore.
        hash.update(include_str!("reason.rs").replace("\r\n", "\n").as_bytes());
        hash.update(
            include_str!("reason_incremental.rs")
                .replace("\r\n", "\n")
                .as_bytes(),
        );
        format!("{:x}", hash.finalize())
    });
    HASH.clone()
}

pub fn bytes_hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn hash(value: &impl Serialize) -> String {
    // These inputs contain only strings, tuples and fixed structs. Encoding is
    // unambiguous for escaped literals and independent of randomized hash maps.
    bytes_hash(
        &serde_json::to_vec(value).expect("provenance identifiers contain serializable values"),
    )
}
