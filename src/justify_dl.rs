// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Justifications over the owl-dl tableau: which AXIOMS a DL entailment rests
//! on, as minimal sets.
//!
//! [`crate::justify`] answers the same question over the OWL 2 RL rule table,
//! where every conclusion has a derivation to walk. The tableau records no
//! rule applications, so nothing here walks a derivation: the tableau is a
//! black box that answers one question about one set of axioms, and every
//! justification is found by asking it about subsets (Kalyanpur, Parsia,
//! Horridge and Sirin, "Finding all justifications of OWL DL entailments",
//! ISWC 2007, describe the same black-box route).
//!
//! # What is explained
//!
//! Four targets, each an unsatisfiability the tableau can be asked about:
//!
//! * `<A> rdfs:subClassOf owl:Nothing`: `A` is unsatisfiable.
//! * `<A> rdfs:subClassOf <B>` between named classes: `A ⊓ ¬B` is.
//! * `<x> rdf:type <A>`: the ontology with `x : ¬A` added has no model, the
//!   standard reduction of an instance check to consistency. The extra
//!   assertion is part of every graph the tableau is asked about and is never
//!   a candidate.
//! * inconsistency: the ontology, individuals included, has no model.
//!
//! # The oracle has three answers, and the third is not an answer
//!
//! A tableau run is `Satisfiable`, `Unsatisfiable` or `Unknown`, and
//! `Unknown` means a budget ran out first. It is never read as entailed and
//! never as not entailed. A node of the hitting-set tree whose answer is
//! `Unknown` is neither expanded nor closed; a shrinking step whose answer is
//! `Unknown` keeps the element; a set whose sufficiency re-run is `Unknown` is
//! not returned at all; a set whose minimality re-run is `Unknown` is returned
//! with `minimality: "undecided"`. Every such call is counted, and the list is
//! called complete only when no bound fired and no call came back `Unknown`.
//!
//! # Where the answer comes from, and what checked it
//!
//! * **Sufficiency is re-run, and is NOT machine-checked.** Every returned
//!   set was given to the tableau again, alone with the declarations, and the
//!   tableau proved the target. There is no certificate for a closed tableau,
//!   so no checker stands behind that proof.
//! * **Minimality is re-run, and is NOT machine-checked.** For every element
//!   of every returned set the tableau is run again without it and must find
//!   a model.
//! * **Completeness of the LIST is an algorithm's claim.** Reiter's
//!   hitting-set tree is complete for a monotone oracle, and the tableau is
//!   monotone apart from its budgets: an axiom added can take models away and
//!   never add one. The search is bounded by `max_justifications`,
//!   `max_oracle_calls` and `max_seconds`, and says which bound fired.
//!
//! # The module
//!
//! Every justification of an entailment over a signature lies inside the
//! `⊤⊥*` locality module of that signature (Sattler, Schneider and
//! Zakharyaschev, "Which kind of module should I extract?", DL 2009, for the
//! iterated module; Cuenca Grau, Horrocks, Kazakov and Sattler, JAIR 31, 2008,
//! for the modules themselves), so the search runs over the module only. That
//! is a theorem about a complete reasoner. This tableau is not complete for
//! everything it reads (`constructs_not_modelled` says where), so the module
//! is CHECKED rather than trusted: it must entail the target on its own, and
//! when it does not, the search falls back to every axiom and says so.

use crate::graph::GraphStore;
use crate::module_extract::{AxiomReading, Locality};
use crate::projection_entailment::Spelled;
use crate::tableaux::{Concept, DlReasoner, Verdict};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::time::Instant;

const RDF_TYPE: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>";
const RDF_FIRST: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#first>";
const RDF_REST: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#rest>";
const RDF_NIL: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#nil>";
const RDFS_SUBCLASS: &str = "<http://www.w3.org/2000/01/rdf-schema#subClassOf>";
const RDFS_SUBPROP: &str = "<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>";
const OWL_NS: &str = "http://www.w3.org/2002/07/owl#";
const OWL_NOTHING: &str = "<http://www.w3.org/2002/07/owl#Nothing>";
const OWL_ONTOLOGY: &str = "<http://www.w3.org/2002/07/owl#Ontology>";
const OWL_EQUIV_CLASS: &str = "<http://www.w3.org/2002/07/owl#equivalentClass>";
const OWL_EQUIV_PROPERTY: &str = "<http://www.w3.org/2002/07/owl#equivalentProperty>";
const OWL_INTERSECTION: &str = "<http://www.w3.org/2002/07/owl#intersectionOf>";
const OWL_COMPLEMENT: &str = "<http://www.w3.org/2002/07/owl#complementOf>";
const OWL_DISJOINT_WITH: &str = "<http://www.w3.org/2002/07/owl#disjointWith>";
const OWL_ALL_DISJOINT_CLASSES: &str = "<http://www.w3.org/2002/07/owl#AllDisjointClasses>";
const OWL_MEMBERS: &str = "<http://www.w3.org/2002/07/owl#members>";

/// Types whose `rdf:type` triple declares a term rather than asserting that an
/// individual is in a class. An instance target naming one is refused.
const DECLARING_TYPES: &[&str] = &[
    "<http://www.w3.org/2002/07/owl#Class>",
    "<http://www.w3.org/2000/01/rdf-schema#Class>",
    "<http://www.w3.org/2002/07/owl#ObjectProperty>",
    "<http://www.w3.org/2002/07/owl#DatatypeProperty>",
    "<http://www.w3.org/2002/07/owl#AnnotationProperty>",
    "<http://www.w3.org/2002/07/owl#OntologyProperty>",
    "<http://www.w3.org/1999/02/22-rdf-syntax-ns#Property>",
    "<http://www.w3.org/2002/07/owl#NamedIndividual>",
    "<http://www.w3.org/2002/07/owl#Ontology>",
    "<http://www.w3.org/2000/01/rdf-schema#Datatype>",
    "<http://www.w3.org/2002/07/owl#Restriction>",
];

/// Whether the tableau reads an inclusion whose left side is a class
/// expression rather than a name. It does: `ProcessedTBox` absorbs such an
/// axiom or keeps it as `¬C ⊔ D` on every node
/// (`the_tableau_reads_a_gci_whose_left_side_is_complex` pins it). The
/// laconic split writes `B ⊓ C ⊑ A` for the reverse half of
/// `EquivalentClasses(A, ObjectIntersectionOf(B, C))` only because of this,
/// and keeps that half whole when it is false.
pub(crate) const TABLEAU_READS_COMPLEX_LEFT_SIDES: bool = true;

/// Justifications returned before the search gives up, as for the RL route.
pub const DEFAULT_MAX_JUSTIFICATIONS: usize = crate::justify::DEFAULT_MAX_JUSTIFICATIONS;
/// Tableau runs allowed before the search gives up, as for the RL route.
pub const DEFAULT_MAX_ORACLE_CALLS: usize = crate::justify::DEFAULT_MAX_ORACLE_CALLS;
/// Wall-clock seconds for one search. The hitting-set tree has no other
/// bound on time: one tableau run is bounded by the phase budget, and four
/// hundred of them are not.
pub const DEFAULT_MAX_SECONDS: u64 = 60;

/// The sentence that travels with every owl-dl answer here.
pub const ENGINE_CAVEAT: &str = "a justification is a statement about THIS tableau's reading of the axioms, as \
     loaded. An axiom using a construct listed under constructs_not_modelled was read without that \
     construct, so a set can be minimal for this tableau and not minimal in OWL 2, and a target this \
     tableau does not prove is not shown to be a non-entailment.";

/// What is being explained.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DlTarget {
    /// The class, by IRI in angle brackets, is unsatisfiable.
    Unsatisfiable(String),
    /// The first class is a subclass of the second.
    Subsumption(String, String),
    /// The individual is an instance of the class.
    Instance(String, String),
    /// The ontology, individuals included, has no model.
    Inconsistency,
}

impl DlTarget {
    /// Read a target from the inputs `onto_justify` takes.
    pub fn parse(triple: Option<&str>, inconsistency: bool) -> anyhow::Result<DlTarget> {
        if triple.is_some() == inconsistency {
            anyhow::bail!(
                "ask about exactly one of `triple` and `inconsistency`. Explaining everything at once \
                 is a different question with a different cost"
            );
        }
        let Some(text) = triple else {
            return Ok(DlTarget::Inconsistency);
        };
        let (s, p, o) = crate::provenance::parse_triple(text)?;
        let iri = |t: &str| {
            t.starts_with('<') && !t.contains(crate::projection_entailment::SKOLEM_PREFIX)
        };
        let refuse = || {
            anyhow::anyhow!(
                "owl-dl explains four shapes of target and this is none of them: \
                 `<A> rdfs:subClassOf owl:Nothing` (A is unsatisfiable), `<A> rdfs:subClassOf <B>` \
                 between two named classes (A ⊓ ¬B is unsatisfiable), `<x> rdf:type <A>` for a named \
                 individual and a named class (the ontology with x : ¬A added has no model), and \
                 `inconsistency: true` (the ontology, individuals included, has no model). Got {s} {p} {o}"
            )
        };
        if !iri(&s) || !iri(&o) {
            return Err(refuse());
        }
        match p.as_str() {
            RDFS_SUBCLASS if o == OWL_NOTHING => Ok(DlTarget::Unsatisfiable(s)),
            RDFS_SUBCLASS => Ok(DlTarget::Subsumption(s, o)),
            RDF_TYPE if !DECLARING_TYPES.contains(&o.as_str()) => Ok(DlTarget::Instance(s, o)),
            _ => Err(refuse()),
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            DlTarget::Unsatisfiable(_) => "unsatisfiable_class",
            DlTarget::Subsumption(..) => "subsumption",
            DlTarget::Instance(..) => "instance",
            DlTarget::Inconsistency => "inconsistency",
        }
    }

    fn json(&self) -> Value {
        let sub = "<http://www.w3.org/2000/01/rdf-schema#subClassOf>";
        match self {
            DlTarget::Unsatisfiable(a) => json!([a, sub, OWL_NOTHING]),
            DlTarget::Subsumption(a, b) => json!([a, sub, b]),
            DlTarget::Instance(x, a) => json!([x, RDF_TYPE, a]),
            DlTarget::Inconsistency => json!("inconsistency"),
        }
    }

    /// The names the target mentions, bare, as the module code spells them.
    fn signature(&self) -> BTreeSet<String> {
        let bare = |t: &str| t.trim_start_matches('<').trim_end_matches('>').to_string();
        let names: Vec<&String> = match self {
            DlTarget::Unsatisfiable(a) => vec![a],
            DlTarget::Subsumption(a, b) | DlTarget::Instance(a, b) => vec![a, b],
            DlTarget::Inconsistency => vec![],
        };
        names
            .into_iter()
            .map(|n| bare(n))
            .filter(|n| !n.starts_with(OWL_NS))
            .collect()
    }

    /// The triples every graph the tableau is asked about carries for this
    /// target: `x : ¬A` for an instance check, nothing otherwise.
    fn extra_triples(&self) -> Vec<Spelled> {
        match self {
            DlTarget::Instance(x, a) => {
                let neg = "_:oojustifytarget".to_string();
                vec![
                    (neg.clone(), OWL_COMPLEMENT.to_string(), a.clone()),
                    (x.clone(), RDF_TYPE.to_string(), neg),
                ]
            }
            _ => Vec::new(),
        }
    }
}

/// Options for one search.
#[derive(Clone, Debug)]
pub struct DlJustifyOptions {
    pub max_justifications: usize,
    pub max_oracle_calls: usize,
    /// `None` or zero: no wall-clock bound on the search.
    pub max_seconds: Option<u64>,
    /// Split each axiom into the finer axioms listed in [`LACONIC_SPLITS`]
    /// before searching, and report justifications over the pieces.
    pub laconic: bool,
    /// Search the `⊤⊥*` module of the target's signature rather than every
    /// axiom. Off only to test that the two give the same answer.
    pub use_module: bool,
    /// The prefixes IRIs are shortened with in the functional-syntax
    /// rendering. Empty: derived from the graph (see [`derived_prefixes`]).
    pub prefixes: Vec<(String, String)>,
}

impl Default for DlJustifyOptions {
    fn default() -> Self {
        Self {
            max_justifications: DEFAULT_MAX_JUSTIFICATIONS,
            max_oracle_calls: DEFAULT_MAX_ORACLE_CALLS,
            max_seconds: Some(DEFAULT_MAX_SECONDS),
            laconic: false,
            use_module: true,
            prefixes: Vec::new(),
        }
    }
}

/// The splits `laconic` makes, in the words the tool description uses.
pub const LACONIC_SPLITS: &[&str] = &[
    "SubClassOf(C, ObjectIntersectionOf(B1 ... Bn)) becomes one SubClassOf(C, Bi) per conjunct, nested intersections flattened",
    "EquivalentClasses(A, B) becomes SubClassOf(A, B) and SubClassOf(B, A), each then split as above",
    "so EquivalentClasses(A, ObjectIntersectionOf(B, C)) becomes A ⊑ B, A ⊑ C and B ⊓ C ⊑ A",
    "owl:AllDisjointClasses over n classes becomes one owl:disjointWith per pair",
    "owl:equivalentProperty becomes two rdfs:subPropertyOf (EquivalentObjectProperties, and EquivalentDataProperties, which RDF spells the same way)",
];

// ───────────────────────────────────────────────────────────────────────────
// The candidates
// ───────────────────────────────────────────────────────────────────────────

/// One axiom of the ontology the search may remove.
pub(crate) struct SourceAxiom {
    pub(crate) triples: Vec<Spelled>,
    pub(crate) kind: &'static str,
}

/// One element the search removes: an axiom, or with `laconic` a piece of
/// one.
pub(crate) struct Candidate {
    pub(crate) triples: Vec<Spelled>,
    /// The index of the axiom in `Prepared::sources` it is, or was cut from.
    pub(crate) source: usize,
    /// How it was cut, or `"whole"`.
    pub(crate) split: &'static str,
}

/// The ontology read once, for any number of searches over it.
pub(crate) struct Prepared {
    /// Declarations, annotations and the ontology header: in every graph the
    /// tableau is asked about, never removed.
    pub(crate) kept: Vec<Spelled>,
    pub(crate) sources: Vec<SourceAxiom>,
    pub(crate) candidates: Vec<Candidate>,
    pub(crate) laconic: bool,
    /// The candidates read as axioms, for the module.
    reading: AxiomReading,
    /// How many axioms were kept, for the report.
    pub(crate) kept_axioms: usize,
    /// The declarations, for rendering one axiom with its terms' kinds.
    declarations: Vec<Spelled>,
    pub(crate) prefixes: Vec<(String, String)>,
}

impl Prepared {
    pub(crate) fn new(
        triples: Vec<Spelled>,
        laconic: bool,
        prefixes: &[(String, String)],
    ) -> Prepared {
        let reading = AxiomReading::of(triples.clone());
        let ontologies: HashSet<&str> = triples
            .iter()
            .filter(|(_, p, o)| p == RDF_TYPE && o == OWL_ONTOLOGY)
            .map(|(s, _, _)| s.as_str())
            .collect();
        let mut kept: BTreeSet<Spelled> = BTreeSet::new();
        let mut kept_axioms = 0usize;
        let mut sources: Vec<SourceAxiom> = Vec::new();
        for i in 0..reading.len() {
            let header = ontologies.contains(reading.root(i).0.as_str());
            if header || reading.is_vacuous(i) {
                kept.extend(reading.triples(i).iter().cloned());
                kept_axioms += 1;
            } else {
                sources.push(SourceAxiom {
                    triples: reading.triples(i).to_vec(),
                    kind: reading.kind(i),
                });
            }
        }
        // A triple that is part of a kept axiom and of a candidate stays in
        // the candidate too, so removing the candidate removes nothing kept.
        let mut fresh = 0usize;
        let mut candidates: Vec<Candidate> = Vec::new();
        for (i, src) in sources.iter().enumerate() {
            if laconic {
                for (piece, split) in split_axiom(&src.triples, &mut fresh) {
                    candidates.push(Candidate {
                        triples: piece,
                        source: i,
                        split,
                    });
                }
            } else {
                candidates.push(Candidate {
                    triples: src.triples.clone(),
                    source: i,
                    split: "whole",
                });
            }
        }
        let groups: Vec<Vec<Spelled>> = candidates.iter().map(|c| c.triples.clone()).collect();
        let reading = AxiomReading::of_groups(&groups, &triples);
        let declarations: Vec<Spelled> = kept
            .iter()
            .filter(|(s, p, o)| {
                p == RDF_TYPE && s.starts_with('<') && DECLARING_TYPES.contains(&o.as_str())
            })
            .cloned()
            .collect();
        let prefixes = if prefixes.is_empty() {
            derived_prefixes(&triples)
        } else {
            prefixes.to_vec()
        };
        Prepared {
            kept: kept.into_iter().collect(),
            sources,
            candidates,
            laconic,
            reading,
            kept_axioms,
            declarations,
            prefixes,
        }
    }

    pub(crate) fn from_store(
        graph: &Arc<GraphStore>,
        laconic: bool,
        prefixes: &[(String, String)],
    ) -> anyhow::Result<Prepared> {
        Ok(Self::new(graph.all_triples()?, laconic, prefixes))
    }

    fn module(&self, target: &DlTarget) -> BTreeSet<usize> {
        self.reading
            .module_groups(&target.signature(), Locality::Star)
    }

    /// Every triple of the ontology the splits produce: the kept ones and
    /// every candidate's. With `laconic` off this is the ontology itself.
    #[cfg(test)]
    pub(crate) fn split_graph(&self) -> Vec<Spelled> {
        let mut all: BTreeSet<Spelled> = self.kept.iter().cloned().collect();
        for c in &self.candidates {
            all.extend(c.triples.iter().cloned());
        }
        all.into_iter().collect()
    }

    pub(crate) fn graph_of(&self, subset: &BTreeSet<usize>, extra: &[Spelled]) -> Vec<Spelled> {
        let mut seen: HashSet<&Spelled> = HashSet::new();
        let mut out: Vec<Spelled> = Vec::new();
        for t in self.kept.iter().chain(extra) {
            if seen.insert(t) {
                out.push(t.clone());
            }
        }
        for &i in subset {
            for t in &self.candidates[i].triples {
                if seen.insert(t) {
                    out.push(t.clone());
                }
            }
        }
        out
    }
}

// ───────────────────────────────────────────────────────────────────────────
// Laconic: the structural split
// ───────────────────────────────────────────────────────────────────────────

/// The triples of one axiom, by subject.
struct Local<'a> {
    rows: HashMap<&'a str, Vec<&'a Spelled>>,
}

impl<'a> Local<'a> {
    fn of(triples: &'a [Spelled]) -> Self {
        let mut rows: HashMap<&str, Vec<&Spelled>> = HashMap::new();
        for t in triples {
            rows.entry(t.0.as_str()).or_default().push(t);
        }
        Local { rows }
    }

    fn object(&self, s: &str, p: &str) -> Option<&'a str> {
        let mut found = self.rows.get(s)?.iter().filter(|t| t.1 == p);
        let first = found.next()?;
        // Two values for one position is a structure this file does not cut.
        if found.next().is_some() {
            return None;
        }
        Some(first.2.as_str())
    }

    fn list(&self, head: &str) -> Option<Vec<String>> {
        let mut out = Vec::new();
        let mut cur = head.to_string();
        let mut seen: HashSet<String> = HashSet::new();
        while cur != RDF_NIL {
            if !seen.insert(cur.clone()) || out.len() > 10_000 {
                return None;
            }
            out.push(self.object(&cur, RDF_FIRST)?.to_string());
            cur = self.object(&cur, RDF_REST)?.to_string();
        }
        Some(out)
    }

    /// The operands of `term` when it is an intersection, nested
    /// intersections flattened; `None` when it is not one.
    fn conjuncts(&self, term: &str, depth: usize) -> Option<Vec<String>> {
        if !term.starts_with("_:") || depth > 32 {
            return None;
        }
        // Only a node that is an intersection and nothing else: one carrying
        // a second constructor is not a shape to cut.
        let rows = self.rows.get(term)?;
        if rows
            .iter()
            .any(|t| t.1 != OWL_INTERSECTION && t.1 != RDF_TYPE)
        {
            return None;
        }
        let head = self.object(term, OWL_INTERSECTION)?;
        let items = self.list(head)?;
        let mut out = Vec::new();
        for item in items {
            match self.conjuncts(&item, depth + 1) {
                Some(inner) => out.extend(inner),
                None => out.push(item),
            }
        }
        Some(out)
    }

    /// `term` and the blank-node structure under it, copied with fresh
    /// blank-node labels, so that no two pieces share a node.
    fn copy(&self, term: &str, fresh: &mut usize) -> (String, Vec<Spelled>) {
        if !term.starts_with("_:") {
            return (term.to_string(), Vec::new());
        }
        let mut rename: HashMap<String, String> = HashMap::new();
        let mut order: Vec<String> = Vec::new();
        let mut stack = vec![term.to_string()];
        while let Some(b) = stack.pop() {
            if rename.contains_key(&b) {
                continue;
            }
            *fresh += 1;
            rename.insert(b.clone(), format!("_:oolac{fresh}"));
            order.push(b.clone());
            for t in self.rows.get(b.as_str()).map(Vec::as_slice).unwrap_or(&[]) {
                if t.2.starts_with("_:") {
                    stack.push(t.2.clone());
                }
            }
        }
        let name = |x: &str| rename.get(x).cloned().unwrap_or_else(|| x.to_string());
        let mut triples = Vec::new();
        for b in &order {
            for t in self.rows.get(b.as_str()).map(Vec::as_slice).unwrap_or(&[]) {
                triples.push((name(&t.0), t.1.clone(), name(&t.2)));
            }
        }
        (name(term), triples)
    }

    /// `lhs ⊑ rhs`, with `rhs` cut into its conjuncts when it is an
    /// intersection.
    fn subclass_pieces(
        &self,
        lhs: &str,
        rhs: &str,
        fresh: &mut usize,
    ) -> Vec<(Vec<Spelled>, &'static str)> {
        let parts: Vec<String> = match self.conjuncts(rhs, 0) {
            Some(cs) if cs.len() >= 2 => cs,
            _ => vec![rhs.to_string()],
        };
        let how = if parts.len() >= 2 {
            "conjunct"
        } else {
            "direction"
        };
        parts
            .iter()
            .map(|part| {
                let (l, mut triples) = self.copy(lhs, fresh);
                let (r, rt) = self.copy(part, fresh);
                triples.extend(rt);
                triples.push((l, RDFS_SUBCLASS.to_string(), r));
                (triples, how)
            })
            .collect()
    }
}

/// Cut one axiom, given as its triples, into the pieces of [`LACONIC_SPLITS`].
/// An axiom that is none of those shapes comes back whole.
fn split_axiom(triples: &[Spelled], fresh: &mut usize) -> Vec<(Vec<Spelled>, &'static str)> {
    let whole = || vec![(triples.to_vec(), "whole")];
    let local = Local::of(triples);
    // The root is the one triple whose subject no other triple of the axiom
    // points at, and which is not a structural triple of a blank node.
    let pointed: HashSet<&str> = triples.iter().map(|t| t.2.as_str()).collect();
    let roots: Vec<&Spelled> = triples
        .iter()
        .filter(|t| !(t.0.starts_with("_:") && pointed.contains(t.0.as_str())))
        .filter(|t| !t.0.starts_with("_:") || t.1 == RDF_TYPE)
        .collect();
    let [root] = roots.as_slice() else {
        return whole();
    };
    let (s, p, o) = (root.0.as_str(), root.1.as_str(), root.2.as_str());
    match p {
        RDFS_SUBCLASS => match local.conjuncts(o, 0) {
            Some(cs) if cs.len() >= 2 => local.subclass_pieces(s, o, fresh),
            _ => whole(),
        },
        OWL_EQUIV_CLASS if s != o => {
            let mut out = local.subclass_pieces(s, o, fresh);
            if o.starts_with("_:") && !TABLEAU_READS_COMPLEX_LEFT_SIDES {
                // The reverse half would be a GCI the tableau could not
                // read; the axiom stays whole instead.
                return whole();
            }
            out.extend(local.subclass_pieces(o, s, fresh));
            out
        }
        RDF_TYPE if o == OWL_ALL_DISJOINT_CLASSES && s.starts_with("_:") => {
            let Some(members) = local.object(s, OWL_MEMBERS).and_then(|h| local.list(h)) else {
                return whole();
            };
            if members.len() < 2 {
                return whole();
            }
            let mut out = Vec::new();
            for i in 0..members.len() {
                for j in i + 1..members.len() {
                    let (a, mut t) = local.copy(&members[i], fresh);
                    let (b, tb) = local.copy(&members[j], fresh);
                    t.extend(tb);
                    t.push((a, OWL_DISJOINT_WITH.to_string(), b));
                    out.push((t, "pairwise disjointness"));
                }
            }
            out
        }
        OWL_EQUIV_PROPERTY if s != o => {
            let mut out = Vec::new();
            for (a, b) in [(s, o), (o, s)] {
                let (x, mut t) = local.copy(a, fresh);
                let (y, ty) = local.copy(b, fresh);
                t.extend(ty);
                t.push((x, RDFS_SUBPROP.to_string(), y));
                out.push((t, "direction"));
            }
            out
        }
        _ => whole(),
    }
}

// ───────────────────────────────────────────────────────────────────────────
// The oracle
// ───────────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    Entailed,
    NotEntailed,
    /// A budget ran out first; the name of the budget.
    Undecided(&'static str),
}

/// The tableau's answer about the target over one graph.
fn decide(
    triples: Vec<Spelled>,
    target: &DlTarget,
    global: Option<Instant>,
) -> anyhow::Result<Answer> {
    let r = DlReasoner::from_triples(triples)?;
    let (verdict, why) = match target {
        DlTarget::Unsatisfiable(a) => {
            r.decide_concept_why(&r.class_concept(a).unwrap_or(Concept::Top), global)
        }
        DlTarget::Subsumption(a, b) => {
            // A name the subset never mentions is fresh: it may be read as
            // anything, so on either side it costs nothing to satisfy.
            let pa = r.class_concept(a).unwrap_or(Concept::Top);
            let nb = r
                .class_concept(b)
                .map(|c| c.negate())
                .unwrap_or(Concept::Top);
            let mut both = vec![pa, nb];
            both.sort();
            r.decide_concept_why(&Concept::And(both), global)
        }
        DlTarget::Instance(..) | DlTarget::Inconsistency => {
            r.decide_ontology_consistency_why(global)
        }
    };
    Ok(match verdict {
        Verdict::Unsatisfiable => Answer::Entailed,
        Verdict::Satisfiable => Answer::NotEntailed,
        Verdict::Unknown => Answer::Undecided(why.unwrap_or("node_or_depth_cap")),
    })
}

/// A stand-in for the tableau, for testing the search alone: the answer for a
/// set of candidate ids.
pub(crate) type FakeOracle<'a> = &'a dyn Fn(&BTreeSet<usize>) -> Answer;

/// One search's view of the tableau: counts every call and every `Unknown`.
struct Oracle<'a> {
    prep: &'a Prepared,
    fake: Option<FakeOracle<'a>>,
    target: &'a DlTarget,
    extra: Vec<Spelled>,
    deadline: Option<Instant>,
    calls: usize,
    undecided: usize,
    undecided_by: BTreeMap<&'static str, usize>,
    deadline_fired: bool,
    /// Answers already given during the search. The final re-check pass
    /// never reads it: a re-check is a fresh run.
    cache: HashMap<BTreeSet<usize>, Answer>,
}

impl<'a> Oracle<'a> {
    fn new(prep: &'a Prepared, target: &'a DlTarget, deadline: Option<Instant>) -> Self {
        Self {
            prep,
            fake: None,
            target,
            extra: target.extra_triples(),
            deadline,
            calls: 0,
            undecided: 0,
            undecided_by: BTreeMap::new(),
            deadline_fired: false,
            cache: HashMap::new(),
        }
    }

    fn run(&mut self, subset: &BTreeSet<usize>, global: Option<Instant>) -> anyhow::Result<Answer> {
        self.calls += 1;
        let answer = match self.fake {
            Some(f) => f(subset),
            None => decide(self.prep.graph_of(subset, &self.extra), self.target, global)?,
        };
        if let Answer::Undecided(why) = answer {
            self.undecided += 1;
            *self.undecided_by.entry(why).or_default() += 1;
            if why == "caller_deadline" {
                self.deadline_fired = true;
            }
        }
        Ok(answer)
    }

    /// The search's question, under the search's deadline.
    fn ask(&mut self, subset: &BTreeSet<usize>) -> anyhow::Result<Answer> {
        if let Some(a) = self.cache.get(subset) {
            return Ok(*a);
        }
        let a = self.run(subset, self.deadline)?;
        self.cache.insert(subset.clone(), a);
        Ok(a)
    }

    /// A fresh run for the re-check pass, under the phase budget only.
    fn recheck(&mut self, subset: &BTreeSet<usize>) -> anyhow::Result<Answer> {
        self.run(subset, None)
    }
}

// ───────────────────────────────────────────────────────────────────────────
// One justification, then all of them
// ───────────────────────────────────────────────────────────────────────────

/// QuickXplain (Junker, AAAI 2004): a minimal subset of `background ∪ c`
/// that entails the target, given that the whole does and `background`
/// alone, when `check` is false, does not. `None` when an answer came back
/// `Unknown`, because the recursion reads every answer as one of two.
fn quickxplain(
    o: &mut Oracle<'_>,
    background: &BTreeSet<usize>,
    check: bool,
    c: &[usize],
) -> anyhow::Result<Option<BTreeSet<usize>>> {
    if check {
        match o.ask(background)? {
            Answer::Entailed => return Ok(Some(BTreeSet::new())),
            Answer::NotEntailed => {}
            Answer::Undecided(_) => return Ok(None),
        }
    }
    if c.len() <= 1 {
        return Ok(Some(c.iter().copied().collect()));
    }
    let (c1, c2) = c.split_at(c.len() / 2);
    let mut b1 = background.clone();
    b1.extend(c1.iter().copied());
    let Some(d2) = quickxplain(o, &b1, true, c2)? else {
        return Ok(None);
    };
    let mut b2 = background.clone();
    b2.extend(d2.iter().copied());
    let Some(d1) = quickxplain(o, &b2, !d2.is_empty(), c1)? else {
        return Ok(None);
    };
    Ok(Some(d1.union(&d2).copied().collect()))
}

/// Shrink a set that entails the target to one that is minimal as far as
/// the tableau could tell. QuickXplain first; if any of its answers was
/// `Unknown`, one element at a time, keeping every element whose removal
/// came back `Unknown`. The flag says whether every answer was decided.
fn shrink(o: &mut Oracle<'_>, set: &BTreeSet<usize>) -> anyhow::Result<(BTreeSet<usize>, bool)> {
    let items: Vec<usize> = set.iter().copied().collect();
    if let Some(found) = quickxplain(o, &BTreeSet::new(), false, &items)? {
        return Ok((found, true));
    }
    let mut cur = set.clone();
    let mut decided = true;
    for e in set {
        let mut trial = cur.clone();
        trial.remove(e);
        match o.ask(&trial)? {
            Answer::Entailed => cur = trial,
            Answer::NotEntailed => {}
            Answer::Undecided(_) => decided = false,
        }
    }
    Ok((cur, decided))
}

struct Search {
    found: Vec<BTreeSet<usize>>,
    truncated_by: Option<&'static str>,
    nodes_expanded: usize,
    reused: usize,
    closed_by_known: usize,
    undecided_nodes: usize,
}

/// Reiter's hitting-set tree (Reiter, AIJ 32, 1987) over `space`. A node is a
/// set `H` of removed candidates. If `space \ H` entails the target there is
/// a justification disjoint from `H`, and every other one contains one of
/// its elements, so the node branches on them. If it does not, `H` hits
/// every justification and the node is closed, as is every node above it.
/// If the tableau could not say, the node is neither and the list cannot be
/// called complete.
fn hitting_set_tree(
    o: &mut Oracle<'_>,
    space: &BTreeSet<usize>,
    seed: BTreeSet<usize>,
    opts: &DlJustifyOptions,
) -> anyhow::Result<Search> {
    let mut s = Search {
        found: vec![seed.clone()],
        truncated_by: None,
        nodes_expanded: 0,
        reused: 0,
        closed_by_known: 0,
        undecided_nodes: 0,
    };
    let mut visited: HashSet<BTreeSet<usize>> = HashSet::new();
    let mut closed: Vec<BTreeSet<usize>> = Vec::new();
    let mut queue: VecDeque<BTreeSet<usize>> = seed.iter().map(|e| BTreeSet::from([*e])).collect();
    while let Some(h) = queue.pop_front() {
        if s.found.len() >= opts.max_justifications {
            s.truncated_by = Some("max_justifications");
            break;
        }
        if o.calls >= opts.max_oracle_calls {
            s.truncated_by = Some("max_oracle_calls");
            break;
        }
        if o.deadline_fired || o.deadline.is_some_and(|d| Instant::now() >= d) {
            s.truncated_by = Some("max_seconds");
            break;
        }
        if !visited.insert(h.clone()) {
            continue;
        }
        // A node above a closed one is closed: removing more can only take
        // the target away.
        if closed.iter().any(|c| c.is_subset(&h)) {
            s.closed_by_known += 1;
            continue;
        }
        s.nodes_expanded += 1;
        // A justification already found that `H` misses is still there.
        if let Some(j) = s.found.iter().find(|j| j.is_disjoint(&h)).cloned() {
            s.reused += 1;
            for e in &j {
                let mut next = h.clone();
                next.insert(*e);
                queue.push_back(next);
            }
            continue;
        }
        let rest: BTreeSet<usize> = space.difference(&h).copied().collect();
        match o.ask(&rest)? {
            Answer::NotEntailed => closed.push(h),
            Answer::Undecided(_) => s.undecided_nodes += 1,
            Answer::Entailed => {
                let (j, _) = shrink(o, &rest)?;
                if !s.found.contains(&j) {
                    s.found.push(j.clone());
                }
                for e in &j {
                    let mut next = h.clone();
                    next.insert(*e);
                    queue.push_back(next);
                }
            }
        }
    }
    if s.truncated_by.is_none() && o.deadline_fired {
        s.truncated_by = Some("max_seconds");
    }
    Ok(s)
}

// ───────────────────────────────────────────────────────────────────────────
// The re-check, and what a search returns
// ───────────────────────────────────────────────────────────────────────────

pub(crate) const SUFFICIENCY_RERUN: &str = "re_run_and_entailed";
pub(crate) const MINIMALITY_VERIFIED: &str =
    "verified_by_re_running_the_tableau_without_each_element";
pub(crate) const MINIMALITY_UNDECIDED: &str = "undecided";
pub(crate) const MINIMALITY_FAILED: &str = "FAILED: the target survived removing an element";

/// One justification, with what its re-check showed.
#[derive(Clone, Debug)]
pub(crate) struct Checked {
    pub(crate) set: BTreeSet<usize>,
    pub(crate) minimality: &'static str,
}

/// The outcome of one search, before it is written out.
pub(crate) struct Outcome {
    /// `entailed`, `not_entailed`, `undecided` or `ontology_inconsistent`.
    pub(crate) status: &'static str,
    pub(crate) undecided_by: Option<&'static str>,
    pub(crate) justifications: Vec<Checked>,
    /// Sets whose sufficiency re-run came back `Unknown`, withheld.
    pub(crate) withheld: usize,
    /// Sets whose sufficiency re-run came back not entailed: a defect.
    pub(crate) not_sufficient: Vec<BTreeSet<usize>>,
    pub(crate) truncated_by: Option<&'static str>,
    pub(crate) complete: bool,
    pub(crate) oracle_calls: usize,
    pub(crate) undecided_calls: usize,
    pub(crate) undecided_by_budget: BTreeMap<&'static str, usize>,
    pub(crate) module_axioms: Option<usize>,
    pub(crate) module_entails: Option<bool>,
    pub(crate) searched_axioms: usize,
    pub(crate) nodes_expanded: usize,
    pub(crate) reused: usize,
    pub(crate) closed_by_known: usize,
    pub(crate) undecided_nodes: usize,
    pub(crate) seconds: f64,
}

impl Outcome {
    fn early(
        status: &'static str,
        why: Option<&'static str>,
        o: &Oracle<'_>,
        started: Instant,
    ) -> Outcome {
        Outcome {
            status,
            undecided_by: why,
            justifications: Vec::new(),
            withheld: 0,
            not_sufficient: Vec::new(),
            truncated_by: None,
            complete: false,
            oracle_calls: o.calls,
            undecided_calls: o.undecided,
            undecided_by_budget: o.undecided_by.clone(),
            module_axioms: None,
            module_entails: None,
            searched_axioms: 0,
            nodes_expanded: 0,
            reused: 0,
            closed_by_known: 0,
            undecided_nodes: 0,
            seconds: started.elapsed().as_secs_f64(),
        }
    }

    /// Whether every justification in the list was decided to be minimal and
    /// the list itself is complete.
    pub(crate) fn settled(&self) -> bool {
        self.complete
            && self
                .justifications
                .iter()
                .all(|j| j.minimality == MINIMALITY_VERIFIED)
    }
}

/// Search for every justification of `target` in `prep`.
///
/// `consistency` is the caller's verdict on the whole ontology when it has
/// one, so a caller that asks about many classes of one ontology checks it
/// once; with `None` it is checked here for every target but inconsistency.
pub(crate) fn search(
    prep: &Prepared,
    target: &DlTarget,
    opts: &DlJustifyOptions,
    consistency: Option<Answer>,
) -> anyhow::Result<Outcome> {
    search_with(prep, target, opts, consistency, None)
}

/// `search`, with the tableau replaced by `fake` when one is given.
pub(crate) fn search_with(
    prep: &Prepared,
    target: &DlTarget,
    opts: &DlJustifyOptions,
    consistency: Option<Answer>,
    fake: Option<FakeOracle<'_>>,
) -> anyhow::Result<Outcome> {
    let started = Instant::now();
    let deadline = opts
        .max_seconds
        .filter(|s| *s > 0)
        .map(|s| started + std::time::Duration::from_secs(s));
    let all: BTreeSet<usize> = (0..prep.candidates.len()).collect();

    // An inconsistent ontology entails every axiom, and explaining one of
    // them is explaining the inconsistency.
    let mut pre_calls = 0usize;
    let mut pre_undecided: BTreeMap<&'static str, usize> = BTreeMap::new();
    if *target != DlTarget::Inconsistency {
        let verdict = match consistency {
            Some(a) => a,
            None => {
                let mut c = Oracle::new(prep, &DlTarget::Inconsistency, deadline);
                let a = c.ask(&all)?;
                pre_calls = c.calls;
                pre_undecided = c.undecided_by;
                a
            }
        };
        if verdict == Answer::Entailed {
            let o = Oracle::new(prep, target, deadline);
            let mut out = Outcome::early("ontology_inconsistent", None, &o, started);
            out.oracle_calls = pre_calls;
            return Ok(out);
        }
    }

    let mut o = Oracle::new(prep, target, deadline);
    o.fake = fake;
    o.calls = pre_calls;
    for (k, v) in &pre_undecided {
        *o.undecided_by.entry(k).or_default() += v;
        o.undecided += v;
    }
    match o.ask(&all)? {
        Answer::NotEntailed => return Ok(Outcome::early("not_entailed", None, &o, started)),
        Answer::Undecided(why) => return Ok(Outcome::early("undecided", Some(why), &o, started)),
        Answer::Entailed => {}
    }

    let mut module_axioms = None;
    let mut module_entails = None;
    let mut space = all.clone();
    if opts.use_module {
        let module = prep.module(target);
        module_axioms = Some(module.len());
        let a = if module.len() == all.len() {
            Answer::Entailed
        } else {
            o.ask(&module)?
        };
        module_entails = Some(a == Answer::Entailed);
        if a == Answer::Entailed {
            space = module;
        }
    }

    let empty = BTreeSet::new();
    let search = if o.ask(&empty)? == Answer::Entailed {
        // A tautology: the empty set is its only justification.
        Search {
            found: vec![empty],
            truncated_by: None,
            nodes_expanded: 0,
            reused: 0,
            closed_by_known: 0,
            undecided_nodes: 0,
        }
    } else {
        let (seed, _) = shrink(&mut o, &space)?;
        hitting_set_tree(&mut o, &space, seed, opts)?
    };

    // ── The re-check: every set, and every set less one element ──────────
    let mut justifications = Vec::new();
    let mut withheld = 0usize;
    let mut not_sufficient = Vec::new();
    let mut sets = search.found.clone();
    sets.sort_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.iter().cmp(b.iter())));
    for j in sets {
        match o.recheck(&j)? {
            Answer::Undecided(_) => {
                withheld += 1;
                continue;
            }
            Answer::NotEntailed => {
                not_sufficient.push(j);
                continue;
            }
            Answer::Entailed => {}
        }
        let mut failed = false;
        let mut undecided = false;
        for e in &j {
            let mut less = j.clone();
            less.remove(e);
            match o.recheck(&less)? {
                Answer::NotEntailed => {}
                Answer::Entailed => failed = true,
                Answer::Undecided(_) => undecided = true,
            }
        }
        let minimality = if failed {
            MINIMALITY_FAILED
        } else if undecided {
            MINIMALITY_UNDECIDED
        } else {
            MINIMALITY_VERIFIED
        };
        justifications.push(Checked { set: j, minimality });
    }

    Ok(Outcome {
        status: "entailed",
        undecided_by: None,
        // A set that failed its minimality re-run means the tableau answered
        // one question two ways, and Reiter's argument needs a monotone oracle.
        complete: search.truncated_by.is_none()
            && o.undecided == 0
            && not_sufficient.is_empty()
            && justifications
                .iter()
                .all(|j| j.minimality != MINIMALITY_FAILED),
        justifications,
        withheld,
        not_sufficient,
        truncated_by: search.truncated_by,
        oracle_calls: o.calls,
        undecided_calls: o.undecided,
        undecided_by_budget: o.undecided_by.clone(),
        module_axioms,
        module_entails,
        searched_axioms: space.len(),
        nodes_expanded: search.nodes_expanded,
        reused: search.reused,
        closed_by_known: search.closed_by_known,
        undecided_nodes: search.undecided_nodes,
        seconds: started.elapsed().as_secs_f64(),
    })
}

// ───────────────────────────────────────────────────────────────────────────
// Writing it out
// ───────────────────────────────────────────────────────────────────────────

/// Prefixes for a graph whose document's prefixes are not at hand (a store
/// keeps none): the namespace most of its non-builtin IRIs share, as the
/// empty prefix. The five OFN predefines are always added by the writer.
pub fn derived_prefixes(triples: &[Spelled]) -> Vec<(String, String)> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for (s, p, o) in triples {
        for t in [s, p, o] {
            let Some(iri) = t.strip_prefix('<').and_then(|x| x.strip_suffix('>')) else {
                continue;
            };
            if [
                "http://www.w3.org/1999/02/22-rdf-syntax-ns#",
                "http://www.w3.org/2000/01/rdf-schema#",
                OWL_NS,
                "http://www.w3.org/2001/XMLSchema#",
            ]
            .iter()
            .any(|ns| iri.starts_with(ns))
            {
                continue;
            }
            if let Some(cut) = iri.rfind(['#', '/']) {
                *counts.entry(iri[..=cut].to_string()).or_default() += 1;
            }
        }
    }
    counts
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
        .map(|(ns, _)| vec![(String::new(), ns)])
        .unwrap_or_default()
}

/// Parse triples in the store's spelling into Oxigraph's model.
fn oxi_triples(triples: &[Spelled]) -> Vec<oxigraph::model::Triple> {
    use oxigraph::io::{RdfFormat, RdfParser};
    let mut nt = String::new();
    for (s, p, o) in triples {
        nt.push_str(&format!("{s} {p} {o} .\n"));
    }
    RdfParser::from_format(RdfFormat::NTriples)
        .for_reader(nt.as_bytes())
        .filter_map(Result::ok)
        .map(oxigraph::model::Triple::from)
        .collect()
}

/// One axiom in functional syntax, or `None` when the writer could not
/// write it as one axiom (the triples are then the only rendering).
pub(crate) fn ofn_of(
    triples: &[Spelled],
    declarations: &[Spelled],
    prefixes: &[(String, String)],
) -> Option<String> {
    let mentioned: HashSet<&str> = triples
        .iter()
        .flat_map(|t| [t.0.as_str(), t.2.as_str(), t.1.as_str()])
        .collect();
    let mut all: Vec<Spelled> = triples.to_vec();
    all.extend(
        declarations
            .iter()
            .filter(|d| mentioned.contains(d.0.as_str()))
            .cloned(),
    );
    let out = crate::ofn_writer::write_ofn(&oxi_triples(&all), prefixes).ok()?;
    if !out.not_exported.is_empty() {
        return None;
    }
    let lines: Vec<&str> = out
        .text
        .lines()
        .map(str::trim)
        .filter(|l| {
            !l.is_empty()
                && !l.starts_with("Prefix(")
                && !l.starts_with("Ontology(")
                && !l.starts_with("Declaration(")
                && *l != ")"
        })
        .collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

fn triples_json(triples: &[Spelled]) -> Value {
    json!(
        triples
            .iter()
            .map(|(s, p, o)| json!([s, p, o]))
            .collect::<Vec<_>>()
    )
}

/// Renders candidates once each.
pub(crate) struct Renderer<'a> {
    prep: &'a Prepared,
    cache: HashMap<usize, Value>,
    source_cache: HashMap<usize, Option<String>>,
}

impl<'a> Renderer<'a> {
    pub(crate) fn new(prep: &'a Prepared) -> Self {
        Self {
            prep,
            cache: HashMap::new(),
            source_cache: HashMap::new(),
        }
    }

    fn source_ofn(&mut self, i: usize) -> Option<String> {
        let prep = self.prep;
        self.source_cache
            .entry(i)
            .or_insert_with(|| ofn_of(&prep.sources[i].triples, &prep.declarations, &prep.prefixes))
            .clone()
    }

    pub(crate) fn candidate(&mut self, i: usize) -> Value {
        if let Some(v) = self.cache.get(&i) {
            return v.clone();
        }
        let prep = self.prep;
        let c = &prep.candidates[i];
        let mut v = json!({
            "ofn": ofn_of(&c.triples, &prep.declarations, &prep.prefixes),
            "kind": prep.sources[c.source].kind,
            "triples": triples_json(&c.triples),
        });
        if prep.laconic {
            v["from_axiom"] = json!({
                "index": c.source,
                "split": c.split,
                "ofn": self.source_ofn(c.source),
                "triples": triples_json(&prep.sources[c.source].triples),
            });
        }
        self.cache.insert(i, v.clone());
        v
    }

    pub(crate) fn justification(&mut self, j: &Checked) -> Value {
        let triples: Vec<Spelled> = j
            .set
            .iter()
            .flat_map(|&i| self.prep.candidates[i].triples.iter().cloned())
            .collect();
        json!({
            "size": j.set.len(),
            "axioms": j.set.iter().map(|&i| self.candidate(i)).collect::<Vec<_>>(),
            "triples": triples_json(&triples),
            "sufficiency": SUFFICIENCY_RERUN,
            "minimality": j.minimality,
            "removal_checks": j.set.len(),
        })
    }
}

pub(crate) fn prefixes_json(prefixes: &[(String, String)]) -> Value {
    let mut m = serde_json::Map::new();
    for (k, v) in prefixes {
        m.insert(k.clone(), json!(v));
    }
    Value::Object(m)
}

/// Write one search out, under the field names the RL route uses where the
/// idea is the same.
pub(crate) fn report(
    prep: &Prepared,
    target: &DlTarget,
    out: &Outcome,
    opts: &DlJustifyOptions,
    unmodelled: &[(String, u64)],
) -> Value {
    let mut r = Renderer::new(prep);
    let justifications: Vec<Value> = out
        .justifications
        .iter()
        .map(|j| r.justification(j))
        .collect();
    let mut v = json!({
        "profile_used": "owl-dl",
        "target": target.json(),
        "target_kind": target.kind(),
        "status": out.status,
        "means": ENGINE_CAVEAT,
        "total_axioms": prep.sources.len(),
        "kept_axioms": prep.kept_axioms,
        "kept_means": "declarations, annotations and the ontology header are in every graph the tableau \
                       is asked about and are never removed, so they never appear in a justification",
        "laconic": prep.laconic,
        "candidates": prep.candidates.len(),
        "justifications": justifications,
        "justification_count": out.justifications.len(),
        "oracle_calls": out.oracle_calls,
        "undecided_calls": out.undecided_calls,
        "undecided_by_budget": out.undecided_by_budget,
        "nodes_expanded": out.nodes_expanded,
        "nodes_answered_without_a_re_run": out.reused,
        "nodes_closed_by_a_known_hitting_set": out.closed_by_known,
        "nodes_undecided": out.undecided_nodes,
        "seconds": out.seconds,
        "bounds": {
            "max_justifications": opts.max_justifications,
            "max_oracle_calls": opts.max_oracle_calls,
            "max_seconds": opts.max_seconds.filter(|s| *s > 0),
        },
        "prefixes": prefixes_json(&prep.prefixes),
        "constructs_not_modelled": unmodelled
            .iter()
            .map(|(k, n)| json!({"construct": k, "occurrences": n}))
            .collect::<Vec<_>>(),
        "oracle": "one tableau run over the kept axioms plus a subset of the candidates. A run that \
                   ran out of a budget is Unknown and is never read as either answer. oracle_calls \
                   counts runs actually made and can exceed max_oracle_calls, which is checked between \
                   nodes and does not stop the re-check pass",
    });
    if prep.laconic {
        v["laconic_splits"] = json!(LACONIC_SPLITS);
        v["laconic_means"] = json!(
            "the structural part of laconic justifications in the sense of Horridge, Parsia and Sattler \
             (2008): each axiom was cut into the finer axioms listed under laconic_splits, which together \
             say exactly what it said, and the justifications are over those pieces, each with the axiom \
             it came from. Nothing is weakened inside a restriction or a filler"
        );
    }
    match out.status {
        "not_entailed" => {
            v["note"] = json!(
                "the tableau finds a model of the whole graph where the target fails, so there is nothing \
                 to explain. Where constructs_not_modelled is not empty that model is of a weaker reading"
            );
            return v;
        }
        "undecided" => {
            v["undecided_by"] = json!(out.undecided_by);
            v["note"] = json!(
                "the tableau ran out of a budget on the whole graph before it decided the target, so \
                 nothing is known either way and no search was made. undecided_by names the budget"
            );
            return v;
        }
        "ontology_inconsistent" => {
            v["note"] = json!(
                "the ontology is inconsistent, so it entails every axiom and this target says nothing of \
                 its own. Ask with inconsistency: true for the axioms responsible"
            );
            return v;
        }
        _ => {}
    }
    v["module"] = json!({
        "locality": Locality::Star.symbol(),
        "used": out.module_axioms.is_some(),
        "module_axioms": out.module_axioms,
        "module_entails_the_target": out.module_entails,
        "searched_axioms": out.searched_axioms,
        "means": "every justification of an entailment over a signature lies inside the ⊤⊥* locality \
                  module of that signature, a theorem about a complete reasoner. It is checked here \
                  rather than assumed: the module must entail the target on its own, and when it does \
                  not the search runs over every candidate instead",
    });
    if out.module_entails == Some(false) {
        v["module"]["fallback"] = json!(
            "the module did NOT entail the target although the whole graph does, so the search ran over \
             every candidate. That is either a construct the tableau reads differently from OWL 2 or a \
             defect in the module; please report it"
        );
    }
    v["withheld_sufficiency_undecided"] = json!(out.withheld);
    v["sufficiency_means"] = json!(
        "Sufficiency is RE-RUN and is NOT machine-checked: each set was given to the tableau again with \
         the kept axioms, and the tableau proved the target. No checker reads a closed tableau. A set \
         whose re-run came back Unknown is withheld and counted, never returned"
    );
    v["minimality_means"] = json!(
        "Minimality is RE-RUN and is NOT machine-checked: for every element the tableau was run without \
         it and had to find a model. `undecided` means one of those runs ran out of a budget"
    );
    if !out.not_sufficient.is_empty() {
        v["not_sufficient_on_re_run"] = json!(
            out.not_sufficient
                .iter()
                .map(|s| s.iter().map(|&i| r.candidate(i)).collect::<Vec<_>>())
                .collect::<Vec<_>>()
        );
        v["not_sufficient_means"] = json!(
            "a set the search found entailing came back not entailed when re-run. That is a defect in \
             this tool or a non-monotone corner of the tableau, and the list must not be trusted; please \
             report it"
        );
    }
    v["truncated"] = json!(out.truncated_by.is_some());
    v["complete"] = json!(out.complete);
    if let Some(bound) = out.truncated_by {
        let value = match bound {
            "max_justifications" => json!(opts.max_justifications),
            "max_oracle_calls" => json!(opts.max_oracle_calls),
            _ => json!(opts.max_seconds),
        };
        v["truncation"] = json!({
            "bound": bound,
            "value": value,
            "means": "the hitting-set tree stopped at a bound rather than because it had closed, so \
                      there may be justifications this list does not contain. Raise the bound to continue",
        });
    }
    v["completeness_means"] = json!(if out.complete {
        "Completeness of the LIST is an ALGORITHM'S CLAIM: the hitting-set tree closed with no bound \
         fired and every tableau run decided, and Reiter's construction is complete for a monotone \
         oracle. The tableau is monotone apart from its budgets, and none of them fired"
    } else {
        "the list is NOT claimed complete: a bound fired, at least one tableau run came back Unknown \
         (undecided_calls), and an Unknown node of the hitting-set tree is neither expanded nor closed, \
         or a set failed a re-run, which means the tableau answered one question two ways"
    });
    v
}

/// `onto_justify` with `profile: "owl-dl"`.
pub fn justify(
    graph: &Arc<GraphStore>,
    triple: Option<&str>,
    inconsistency: bool,
    opts: &DlJustifyOptions,
) -> anyhow::Result<Value> {
    let target = DlTarget::parse(triple, inconsistency)?;
    let prep = Prepared::from_store(graph, opts.laconic, &opts.prefixes)?;
    let unmodelled = DlReasoner::from_graph(graph)?.constructs_not_modelled(graph);
    let out = search(&prep, &target, opts, None)?;
    Ok(report(&prep, &target, &out, opts, &unmodelled))
}

/// For a laconic piece cut from a larger axiom, `   (from <that axiom>)`.
pub(crate) fn piece_of(a: &Value) -> String {
    let from = &a["from_axiom"];
    if from.is_null() || from["split"] == "whole" {
        return String::new();
    }
    match from["ofn"].as_str() {
        Some(o) => format!("   (from {o})"),
        None => format!("   (from axiom {})", from["index"]),
    }
}

/// The human rendering of an `onto_justify` answer, either route, for the
/// CLI on a terminal.
pub fn render_human(v: &Value) -> String {
    let mut s = String::new();
    let profile = v["profile_used"].as_str().unwrap_or("?");
    let target = match &v["target"] {
        Value::String(t) => t.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" "),
        Value::Null => "the inconsistency".to_string(),
        other => other.to_string(),
    };
    let status = v["status"]
        .as_str()
        .map(str::to_string)
        .or_else(|| {
            v["reached"].as_bool().map(|r| {
                if r {
                    "reached".into()
                } else {
                    "not reached".into()
                }
            })
        })
        .unwrap_or_else(|| "?".into());
    s.push_str(&format!("justify ({profile}): {target}\n{status}"));
    if let Some(n) = v["justification_count"].as_u64() {
        s.push_str(&format!(
            ", {n} justification(s){}",
            if v["complete"] == true {
                ", list complete"
            } else {
                ", list NOT complete"
            }
        ));
    }
    s.push('\n');
    if let Some(why) = v["undecided_by"].as_str() {
        s.push_str(&format!("stopped by: {why}\n"));
    }
    for (n, j) in v["justifications"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let minimal = j["minimality"].as_str().unwrap_or("");
        s.push_str(&format!(
            "  {}.{}\n",
            n + 1,
            if minimal == MINIMALITY_UNDECIDED {
                " (minimality undecided)"
            } else {
                ""
            }
        ));
        match j["axioms"].as_array() {
            Some(axioms) => {
                for a in axioms {
                    let line = a["ofn"]
                        .as_str()
                        .map(str::to_string)
                        .unwrap_or_else(|| a["triples"].to_string());
                    s.push_str(&format!("     {line}{}\n", piece_of(a)));
                }
            }
            None => {
                for t in j["triples"].as_array().into_iter().flatten() {
                    let parts: Vec<&str> = t
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .collect();
                    s.push_str(&format!("     {} .\n", parts.join(" ")));
                }
            }
        }
    }
    if let Some(note) = v["note"].as_str() {
        s.push_str(&format!("{note}\n"));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    pub(crate) const FIXTURES: &[(&str, &str)] = &[
        (
            "root-two-derived",
            include_str!("../tests/fixtures/dl-justify/root-two-derived.ttl"),
        ),
        (
            "two-roots",
            include_str!("../tests/fixtures/dl-justify/two-roots.ttl"),
        ),
        (
            "two-justifications",
            include_str!("../tests/fixtures/dl-justify/two-justifications.ttl"),
        ),
        (
            "laconic-smaller",
            include_str!("../tests/fixtures/dl-justify/laconic-smaller.ttl"),
        ),
        (
            "inconsistent-abox",
            include_str!("../tests/fixtures/dl-justify/inconsistent-abox.ttl"),
        ),
        (
            "dl-only",
            include_str!("../tests/fixtures/dl-justify/dl-only.ttl"),
        ),
        (
            "subsumption",
            include_str!("../tests/fixtures/dl-justify/subsumption.ttl"),
        ),
        (
            "script-label",
            include_str!("../tests/fixtures/dl-justify/script-label.ttl"),
        ),
    ];

    fn fixture(name: &str) -> &'static str {
        FIXTURES
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, t)| *t)
            .unwrap()
    }

    fn store(ttl: &str) -> Arc<GraphStore> {
        let g = GraphStore::new();
        g.load_turtle(ttl, None).expect("the fixture must parse");
        Arc::new(g)
    }

    fn prep(ttl: &str, laconic: bool) -> Prepared {
        Prepared::from_store(&store(ttl), laconic, &[]).unwrap()
    }

    fn unsat(iri: &str) -> DlTarget {
        DlTarget::Unsatisfiable(format!("<{iri}>"))
    }

    fn opts() -> DlJustifyOptions {
        DlJustifyOptions {
            max_seconds: None,
            ..Default::default()
        }
    }

    /// Each justification as the set of `"s p o"` lines of its candidates.
    fn lines(p: &Prepared, out: &Outcome) -> BTreeSet<BTreeSet<String>> {
        out.justifications
            .iter()
            .map(|j| {
                j.set
                    .iter()
                    .flat_map(|&i| p.candidates[i].triples.iter())
                    .map(|(s, pr, o)| format!("{s} {pr} {o}"))
                    .collect()
            })
            .collect()
    }

    fn line(s: &str, p: &str, o: &str) -> String {
        format!("{s} {p} {o}")
    }

    /// The whole ontology's unsatisfiable classes, from one classification.
    fn unsatisfiable_of(ttl: &str) -> BTreeSet<String> {
        let c = DlReasoner::from_graph(&store(ttl))
            .unwrap()
            .classification_by_name(None);
        assert!(c.complete);
        c.unsatisfiable
    }

    #[test]
    fn the_tableau_reads_a_gci_whose_left_side_is_complex() {
        // X ⊑ B, X ⊑ C, (B ⊓ C) ⊑ D, D ⊑ ⊥: X is empty only if the GCI with
        // the intersection on its left is read.
        let ex = |n: &str| format!("<http://example.org/gci#{n}>");
        let ttl = format!(
            "{x} <{s}> {b} , {c} .\n[ <{i}> ( {b} {c} ) ] <{s}> {d} .\n{d} <{s}> <{n}> .\n",
            x = ex("X"),
            b = ex("B"),
            c = ex("C"),
            d = ex("D"),
            s = "http://www.w3.org/2000/01/rdf-schema#subClassOf",
            i = "http://www.w3.org/2002/07/owl#intersectionOf",
            n = "http://www.w3.org/2002/07/owl#Nothing",
        );
        let r = DlReasoner::from_graph(&store(&ttl)).unwrap();
        let x = r.class_concept(&ex("X")).unwrap();
        assert_eq!(r.decide_concept_why(&x, None).0, Verdict::Unsatisfiable);
        const { assert!(TABLEAU_READS_COMPLEX_LEFT_SIDES) };
    }

    #[test]
    fn two_justifications_are_both_found_and_both_are_exact() {
        let p = prep(fixture("two-justifications"), false);
        let ns = "http://example.org/tj#";
        let out = search(&p, &unsat(&format!("{ns}A")), &opts(), None).unwrap();
        assert_eq!(out.status, "entailed");
        assert!(out.complete, "{:?}", out.undecided_by_budget);
        let (a, b, c, e, f) = (
            format!("<{ns}A>"),
            format!("<{ns}B>"),
            format!("<{ns}C>"),
            format!("<{ns}E>"),
            format!("<{ns}F>"),
        );
        let want: BTreeSet<BTreeSet<String>> = [
            [
                line(&a, RDFS_SUBCLASS, &b),
                line(&a, RDFS_SUBCLASS, &c),
                line(&b, OWL_DISJOINT_WITH, &c),
            ]
            .into_iter()
            .collect(),
            [
                line(&a, RDFS_SUBCLASS, &e),
                line(&a, RDFS_SUBCLASS, &f),
                line(&e, OWL_DISJOINT_WITH, &f),
            ]
            .into_iter()
            .collect(),
        ]
        .into_iter()
        .collect();
        assert_eq!(lines(&p, &out), want);
        assert!(
            out.justifications
                .iter()
                .all(|j| j.minimality == MINIMALITY_VERIFIED)
        );
    }

    #[test]
    fn a_derived_class_justification_strictly_contains_the_root_one() {
        let p = prep(fixture("root-two-derived"), false);
        let ns = "http://example.org/rtd#";
        let root = search(&p, &unsat(&format!("{ns}A")), &opts(), None).unwrap();
        let derived = search(&p, &unsat(&format!("{ns}D")), &opts(), None).unwrap();
        assert_eq!(root.justifications.len(), 1);
        assert_eq!(derived.justifications.len(), 1);
        let (r, d) = (&root.justifications[0].set, &derived.justifications[0].set);
        assert!(r.is_subset(d) && r.len() + 1 == d.len(), "{r:?} {d:?}");
        // F is satisfiable: nothing to explain, and nothing searched.
        let f = search(&p, &unsat(&format!("{ns}F")), &opts(), None).unwrap();
        assert_eq!(f.status, "not_entailed");
        assert!(f.justifications.is_empty());
    }

    /// Every target each fixture entails that the tests ask about: each
    /// unsatisfiable class, the inconsistency, a subsumption and an instance.
    fn targets_of(name: &str, ttl: &str) -> Vec<DlTarget> {
        let mut t: Vec<DlTarget> = unsatisfiable_of(ttl)
            .into_iter()
            .map(DlTarget::Unsatisfiable)
            .collect();
        match name {
            "inconsistent-abox" => t.push(DlTarget::Inconsistency),
            "subsumption" => {
                let ns = "http://example.org/sub#";
                t.push(DlTarget::Subsumption(
                    format!("<{ns}Sedan>"),
                    format!("<{ns}Car>"),
                ));
                t.push(DlTarget::Instance(format!("<{ns}s>"), format!("<{ns}Car>")));
            }
            "laconic-smaller" => {
                let ns = "http://example.org/lac#";
                t.push(DlTarget::Subsumption(
                    format!("<{ns}K>"),
                    format!("<{ns}G>"),
                ));
            }
            _ => {}
        }
        t
    }

    #[test]
    fn the_module_search_and_the_whole_search_agree_on_every_fixture() {
        let mut smaller = 0usize;
        let mut asked = 0usize;
        for (name, ttl) in FIXTURES {
            for laconic in [false, true] {
                let p = prep(ttl, laconic);
                for target in targets_of(name, ttl) {
                    let with = search(&p, &target, &opts(), None).unwrap();
                    let without = search(
                        &p,
                        &target,
                        &DlJustifyOptions {
                            use_module: false,
                            ..opts()
                        },
                        None,
                    )
                    .unwrap();
                    assert_eq!(with.status, without.status, "{name} {target:?}");
                    if with.status != "entailed" {
                        continue;
                    }
                    asked += 1;
                    assert_eq!(
                        with.module_entails,
                        Some(true),
                        "{name} {target:?}: the module must entail"
                    );
                    assert!(with.complete && without.complete, "{name} {target:?}");
                    let a: BTreeSet<&BTreeSet<usize>> =
                        with.justifications.iter().map(|j| &j.set).collect();
                    let b: BTreeSet<&BTreeSet<usize>> =
                        without.justifications.iter().map(|j| &j.set).collect();
                    assert_eq!(a, b, "{name} laconic={laconic} {target:?}");
                    if with.searched_axioms < p.candidates.len() {
                        smaller += 1;
                    }
                }
            }
        }
        assert!(asked >= 20, "only {asked} searches were made");
        assert!(
            smaller >= asked / 2,
            "the module was smaller than the ontology in only {smaller} of {asked}"
        );
    }

    #[test]
    fn the_laconic_split_says_exactly_what_the_ontology_said() {
        for (name, ttl) in FIXTURES {
            let g = store(ttl);
            let before = DlReasoner::from_graph(&g)
                .unwrap()
                .classification_by_name(None);
            let p = prep(ttl, true);
            let after = DlReasoner::from_triples(p.split_graph())
                .unwrap()
                .classification_by_name(None);
            assert!(before.complete && after.complete, "{name}");
            assert_eq!(before.unsatisfiable, after.unsatisfiable, "{name}");
            assert_eq!(before.subsumptions, after.subsumptions, "{name}");
        }
        // And it did split where there was something to split.
        for name in ["laconic-smaller", "subsumption"] {
            let p = prep(fixture(name), true);
            assert!(p.candidates.len() > p.sources.len(), "{name}");
            assert!(p.candidates.iter().all(|c| c.source < p.sources.len()));
        }
    }

    #[test]
    fn laconic_blames_less_than_the_whole_axiom() {
        let ns = "http://example.org/lac#";
        let target = unsat(&format!("{ns}A"));
        let plain_p = prep(fixture("laconic-smaller"), false);
        let plain = search(&plain_p, &target, &opts(), None).unwrap();
        let lac_p = prep(fixture("laconic-smaller"), true);
        let lac = search(&lac_p, &target, &opts(), None).unwrap();
        assert!(plain.complete && lac.complete);
        assert_eq!(plain.justifications.len(), 2);
        assert_eq!(lac.justifications.len(), 2);
        let triples = |p: &Prepared, o: &Outcome| -> usize {
            o.justifications
                .iter()
                .map(|j| {
                    j.set
                        .iter()
                        .map(|&i| p.candidates[i].triples.len())
                        .sum::<usize>()
                })
                .min()
                .unwrap()
        };
        assert!(triples(&lac_p, &lac) < triples(&plain_p, &plain));
        // The laconic justification is A ⊑ B, A ⊑ C and one disjointness,
        // and A ⊑ D is in neither.
        let a_d = line(&format!("<{ns}A>"), RDFS_SUBCLASS, &format!("<{ns}D>"));
        for j in lines(&lac_p, &lac) {
            assert_eq!(j.len(), 3, "{j:?}");
            assert!(!j.contains(&a_d), "{j:?}");
            assert!(j.contains(&line(
                &format!("<{ns}A>"),
                RDFS_SUBCLASS,
                &format!("<{ns}B>")
            )));
        }
        // Each piece names the axiom it came from, and the two pieces of the
        // intersection axiom name the same one.
        let j = &lac.justifications[0];
        let sources: BTreeSet<usize> = j.set.iter().map(|&i| lac_p.candidates[i].source).collect();
        assert_eq!(
            sources.len(),
            2,
            "two pieces of one axiom and one other axiom"
        );
    }

    #[test]
    fn an_inconsistent_abox_has_both_of_its_justifications() {
        let p = prep(fixture("inconsistent-abox"), false);
        let out = search(&p, &DlTarget::Inconsistency, &opts(), None).unwrap();
        assert_eq!(out.status, "entailed");
        assert!(out.complete);
        let ns = "http://example.org/abox#";
        let n = |x: &str| format!("<{ns}{x}>");
        let got = lines(&p, &out);
        let alice: BTreeSet<String> = [
            line(&n("alice"), RDF_TYPE, &n("Person")),
            line(&n("alice"), RDF_TYPE, &n("Robot")),
            line(&n("Person"), OWL_DISJOINT_WITH, &n("Robot")),
        ]
        .into_iter()
        .collect();
        let bob: BTreeSet<String> = [
            line(&n("bob"), &n("hasMother"), &n("m1")),
            line(&n("bob"), &n("hasMother"), &n("m2")),
            line(
                &n("hasMother"),
                RDF_TYPE,
                "<http://www.w3.org/2002/07/owl#FunctionalProperty>",
            ),
            line(
                &n("m1"),
                "<http://www.w3.org/2002/07/owl#differentFrom>",
                &n("m2"),
            ),
        ]
        .into_iter()
        .collect();
        assert_eq!(got, [alice, bob].into_iter().collect(), "{got:#?}");
        // A class target over an inconsistent ontology is not explained as
        // if the ontology were fine.
        let cls = search(&p, &unsat(&format!("{ns}Person")), &opts(), None).unwrap();
        assert_eq!(cls.status, "ontology_inconsistent");
    }

    #[test]
    fn number_and_existential_restrictions_need_the_tableau() {
        let ttl = fixture("dl-only");
        let ns = "http://example.org/dl#";
        let p = prep(ttl, false);
        let bike = search(&p, &unsat(&format!("{ns}Bicycle")), &opts(), None).unwrap();
        assert_eq!(bike.status, "entailed");
        assert_eq!(bike.justifications.len(), 1);
        let kinds: Vec<&str> = bike.justifications[0]
            .set
            .iter()
            .map(|&i| p.sources[p.candidates[i].source].kind)
            .collect();
        assert_eq!(kinds, vec!["sub_class_of", "sub_class_of"]);
        let frame = search(&p, &unsat(&format!("{ns}Frame")), &opts(), None).unwrap();
        assert_eq!(frame.justifications.len(), 1);
        assert_eq!(frame.justifications[0].set.len(), 3);
        // The rule table reaches neither.
        let g = store(ttl);
        for class in ["Bicycle", "Frame"] {
            let rl = crate::justify::justify(
                &g,
                Some(&format!("<{ns}{class}> {RDFS_SUBCLASS} {OWL_NOTHING}")),
                false,
                None,
                &crate::justify::JustifyOptions {
                    profile: "owl-rl".into(),
                    ..Default::default()
                },
            )
            .unwrap();
            assert_eq!(rl["reached"], false, "{class}: {rl}");
        }
    }

    #[test]
    fn subsumption_and_instance_targets_rest_on_the_definition() {
        let ns = "http://example.org/sub#";
        let n = |x: &str| format!("<{ns}{x}>");
        let p = prep(fixture("subsumption"), false);
        let sub = search(
            &p,
            &DlTarget::Subsumption(n("Sedan"), n("Car")),
            &opts(),
            None,
        )
        .unwrap();
        assert_eq!(sub.status, "entailed");
        assert_eq!(sub.justifications.len(), 1);
        assert_eq!(sub.justifications[0].set.len(), 3);
        let inst = search(&p, &DlTarget::Instance(n("s"), n("Car")), &opts(), None).unwrap();
        assert_eq!(inst.status, "entailed");
        assert_eq!(inst.justifications.len(), 1);
        let j = &inst.justifications[0].set;
        assert_eq!(j.len(), 4);
        assert!(sub.justifications[0].set.is_subset(j));
        // The other direction does not hold.
        let back = search(
            &p,
            &DlTarget::Subsumption(n("Car"), n("Sedan")),
            &opts(),
            None,
        )
        .unwrap();
        assert_eq!(back.status, "not_entailed");
        // Laconic: the definition is cut, and only the reverse half (the GCI)
        // and the two facts about Sedan are needed.
        let lp = prep(fixture("subsumption"), true);
        let lsub = search(
            &lp,
            &DlTarget::Subsumption(n("Sedan"), n("Car")),
            &opts(),
            None,
        )
        .unwrap();
        assert_eq!(lsub.justifications.len(), 1);
        let splits: BTreeSet<&str> = lsub.justifications[0]
            .set
            .iter()
            .map(|&i| lp.candidates[i].split)
            .collect();
        assert!(splits.contains("direction"), "{splits:?}");
    }

    #[test]
    fn targets_outside_the_four_shapes_are_refused() {
        let s = "<http://example.org/a>";
        for bad in [
            format!("{s} <http://example.org/p> <http://example.org/b>"),
            format!("{s} {RDF_TYPE} <http://www.w3.org/2002/07/owl#Class>"),
            format!("{s} {RDFS_SUBCLASS} \"lit\""),
            format!("_:b {RDFS_SUBCLASS} {OWL_NOTHING}"),
        ] {
            let err = DlTarget::parse(Some(&bad), false).unwrap_err().to_string();
            assert!(err.contains("four shapes"), "{bad}: {err}");
        }
        assert!(DlTarget::parse(None, false).is_err());
        assert!(
            DlTarget::parse(Some(&format!("{s} {RDFS_SUBCLASS} {OWL_NOTHING}")), true).is_err()
        );
        assert_eq!(
            DlTarget::parse(Some(&format!("{s} {RDFS_SUBCLASS} {OWL_NOTHING}")), false).unwrap(),
            DlTarget::Unsatisfiable(s.into())
        );
    }

    #[test]
    fn a_justification_is_written_in_functional_syntax_with_the_prefixes() {
        let g = store(fixture("root-two-derived"));
        let v = justify(
            &g,
            Some(&format!(
                "<http://example.org/rtd#D> {RDFS_SUBCLASS} {OWL_NOTHING}"
            )),
            false,
            &DlJustifyOptions {
                prefixes: vec![("ex".into(), "http://example.org/rtd#".into())],
                ..opts()
            },
        )
        .unwrap();
        let ofn: BTreeSet<String> = v["justifications"][0]["axioms"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["ofn"].as_str().unwrap().to_string())
            .collect();
        let want: BTreeSet<String> = [
            "SubClassOf(ex:D ex:A)",
            "SubClassOf(ex:A ex:B)",
            "SubClassOf(ex:A ex:C)",
            "DisjointClasses(ex:B ex:C)",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        assert_eq!(ofn, want, "{v:#}");
        assert_eq!(v["justifications"][0]["sufficiency"], SUFFICIENCY_RERUN);
        assert_eq!(v["justifications"][0]["minimality"], MINIMALITY_VERIFIED);
        assert_eq!(v["complete"], true);
        assert!(
            v["module"]["module_axioms"].as_u64().unwrap() < v["total_axioms"].as_u64().unwrap()
        );
    }

    // ── The search alone, against a stand-in for the tableau ──────────────

    /// A graph of `n` axioms, so a `Prepared` has `n` candidates for a fake
    /// oracle to answer about.
    fn n_candidates(n: usize) -> Prepared {
        let ttl: String = (0..n)
            .map(|i| {
                format!(
                    "<http://example.org/f#C{i}> {RDFS_SUBCLASS} <http://example.org/f#D{i}> .\n"
                )
            })
            .collect();
        let p = prep(&ttl, false);
        assert_eq!(p.candidates.len(), n);
        p
    }

    fn fake_opts() -> DlJustifyOptions {
        DlJustifyOptions {
            use_module: false,
            max_justifications: 64,
            max_oracle_calls: 100_000,
            ..opts()
        }
    }

    fn entails(minimal: &[BTreeSet<usize>], set: &BTreeSet<usize>) -> Answer {
        if minimal.iter().any(|m| m.is_subset(set)) {
            Answer::Entailed
        } else {
            Answer::NotEntailed
        }
    }

    #[test]
    fn an_undecided_node_is_neither_expanded_nor_closed_and_the_list_is_not_complete() {
        let p = n_candidates(4);
        let m = vec![BTreeSet::from([0, 1]), BTreeSet::from([2, 3])];
        let unknown: Vec<BTreeSet<usize>> =
            vec![BTreeSet::from([1, 2, 3]), BTreeSet::from([0, 2, 3])];
        let oracle = |s: &BTreeSet<usize>| {
            if unknown.contains(s) {
                Answer::Undecided("step_budget")
            } else {
                entails(&m, s)
            }
        };
        let out = search_with(
            &p,
            &DlTarget::Inconsistency,
            &fake_opts(),
            None,
            Some(&oracle),
        )
        .unwrap();
        assert!(!out.complete);
        assert!(out.undecided_nodes >= 1);
        assert!(out.undecided_calls >= 1);
        // Whatever was found is still exactly right.
        for j in &out.justifications {
            assert!(m.contains(&j.set));
            assert_eq!(j.minimality, MINIMALITY_VERIFIED);
        }
        // With no Unknown the same search finds both and is complete.
        let plain = |s: &BTreeSet<usize>| entails(&m, s);
        let all = search_with(
            &p,
            &DlTarget::Inconsistency,
            &fake_opts(),
            None,
            Some(&plain),
        )
        .unwrap();
        assert!(all.complete);
        assert_eq!(all.justifications.len(), 2);
    }

    #[test]
    fn a_set_whose_sufficiency_re_run_is_undecided_is_withheld() {
        let p = n_candidates(3);
        let m = vec![BTreeSet::from([0, 1])];
        let seen: RefCell<HashMap<BTreeSet<usize>, usize>> = RefCell::new(HashMap::new());
        // The search asks about each set once (it caches); the re-check is the
        // second time a set is asked about.
        let oracle = |s: &BTreeSet<usize>| {
            let mut seen = seen.borrow_mut();
            let n = seen.entry(s.clone()).or_default();
            *n += 1;
            if *n > 1 && *s == m[0] {
                Answer::Undecided("phase_time_budget")
            } else {
                entails(&m, s)
            }
        };
        let out = search_with(
            &p,
            &DlTarget::Inconsistency,
            &fake_opts(),
            None,
            Some(&oracle),
        )
        .unwrap();
        assert!(out.justifications.is_empty(), "{:?}", out.justifications);
        assert_eq!(out.withheld, 1);
        assert!(!out.complete);
    }

    #[test]
    fn a_set_whose_minimality_re_run_is_undecided_is_returned_as_undecided() {
        let p = n_candidates(3);
        let m = vec![BTreeSet::from([0, 1])];
        let less = BTreeSet::from([0]);
        // {0} alone is never decided, in the search or in the re-check.
        let oracle = |s: &BTreeSet<usize>| {
            if *s == less {
                Answer::Undecided("step_budget")
            } else {
                entails(&m, s)
            }
        };
        let out = search_with(
            &p,
            &DlTarget::Inconsistency,
            &fake_opts(),
            None,
            Some(&oracle),
        )
        .unwrap();
        assert_eq!(out.justifications.len(), 1);
        assert_eq!(out.justifications[0].set, m[0]);
        assert_eq!(out.justifications[0].minimality, MINIMALITY_UNDECIDED);
        assert!(!out.complete);
        assert!(
            out.undecided_by_budget
                .get("step_budget")
                .is_some_and(|n| *n >= 1)
        );
    }

    #[test]
    fn a_set_that_survives_removing_an_element_on_re_run_is_marked_failed() {
        let p = n_candidates(3);
        let m = vec![BTreeSet::from([0, 1])];
        let less = BTreeSet::from([0]);
        let seen: RefCell<HashMap<BTreeSet<usize>, usize>> = RefCell::new(HashMap::new());
        // {0} alone is not entailed when the search asks and is entailed when
        // the re-check asks: an oracle that answers one question two ways.
        let oracle = |s: &BTreeSet<usize>| {
            let mut seen = seen.borrow_mut();
            let n = seen.entry(s.clone()).or_default();
            *n += 1;
            if *s == less {
                if *n == 1 {
                    Answer::NotEntailed
                } else {
                    Answer::Entailed
                }
            } else {
                entails(&m, s)
            }
        };
        let out = search_with(
            &p,
            &DlTarget::Inconsistency,
            &fake_opts(),
            None,
            Some(&oracle),
        )
        .unwrap();
        assert_eq!(out.justifications.len(), 1, "{:?}", out.justifications);
        assert_eq!(out.justifications[0].set, m[0]);
        assert_eq!(out.justifications[0].minimality, MINIMALITY_FAILED);
        assert!(!out.complete);
    }

    #[test]
    fn an_undecided_answer_on_the_whole_graph_is_undecided_and_never_searched() {
        let p = n_candidates(3);
        let oracle = |_: &BTreeSet<usize>| Answer::Undecided("step_budget");
        let out = search_with(
            &p,
            &DlTarget::Inconsistency,
            &fake_opts(),
            None,
            Some(&oracle),
        )
        .unwrap();
        assert_eq!(out.status, "undecided");
        assert_eq!(out.undecided_by, Some("step_budget"));
        assert!(out.justifications.is_empty());
        assert_eq!(out.oracle_calls, 1);
    }

    #[test]
    fn each_bound_fires_under_its_own_name() {
        let p = n_candidates(6);
        // Every pair of the six: fifteen justifications.
        let mut m = Vec::new();
        for i in 0..6 {
            for j in i + 1..6 {
                m.push(BTreeSet::from([i, j]));
            }
        }
        let oracle = |s: &BTreeSet<usize>| entails(&m, s);
        let few = DlJustifyOptions {
            max_justifications: 3,
            ..fake_opts()
        };
        let out = search_with(&p, &DlTarget::Inconsistency, &few, None, Some(&oracle)).unwrap();
        assert_eq!(out.truncated_by, Some("max_justifications"));
        assert!(!out.complete);
        assert_eq!(out.justifications.len(), 3);
        let cheap = DlJustifyOptions {
            max_oracle_calls: 10,
            ..fake_opts()
        };
        let out = search_with(&p, &DlTarget::Inconsistency, &cheap, None, Some(&oracle)).unwrap();
        assert_eq!(out.truncated_by, Some("max_oracle_calls"));
        let all = search_with(
            &p,
            &DlTarget::Inconsistency,
            &fake_opts(),
            None,
            Some(&oracle),
        )
        .unwrap();
        assert!(all.complete);
        assert_eq!(all.justifications.len(), 15);
    }

    proptest::proptest! {
        #![proptest_config(proptest::prelude::ProptestConfig::with_cases(96))]
        /// Against a monotone oracle with any set of minimal sets, the search
        /// returns exactly those sets and calls the list complete.
        #[test]
        fn the_tree_finds_every_justification_of_a_monotone_oracle(
            raw in proptest::collection::vec(proptest::collection::btree_set(0usize..7, 0..4), 1..6)
        ) {
            let p = n_candidates(7);
            let sets: Vec<BTreeSet<usize>> = raw.clone();
            // The minimal ones: drop every set that strictly contains another.
            let mut m: Vec<BTreeSet<usize>> = Vec::new();
            for s in &sets {
                if !sets.iter().any(|t| t != s && t.is_subset(s)) && !m.contains(s) {
                    m.push(s.clone());
                }
            }
            let oracle = |s: &BTreeSet<usize>| entails(&m, s);
            let out = search_with(&p, &DlTarget::Inconsistency, &fake_opts(), None, Some(&oracle)).unwrap();
            proptest::prop_assert!(out.complete);
            let got: BTreeSet<BTreeSet<usize>> = out.justifications.iter().map(|j| j.set.clone()).collect();
            let want: BTreeSet<BTreeSet<usize>> = m.iter().cloned().collect();
            proptest::prop_assert_eq!(got, want);
            proptest::prop_assert!(out.justifications.iter().all(|j| j.minimality == MINIMALITY_VERIFIED));
        }
    }
}
