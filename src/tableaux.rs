// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! SHOIQ Tableaux Reasoner with Agent-Based Classification
//!
//! A native Rust implementation of a tableaux decision procedure for
//! the SHOIQ Description Logic: ALC extended with transitive roles, role
//! hierarchies, inverse roles, nominals and qualified number restrictions,
//! the tableau of Horrocks and Sattler (JAR 39, 2007). It also reads self
//! restrictions, reflexive, irreflexive and asymmetric properties, disjoint
//! object properties and negative object property assertions, with the SROIQ
//! rules of Horrocks, Kutz and Sattler (KR 2006). It reads property chains
//! through the automata of the same paper, one for each role at or above the
//! head of a chain (`crate::role_automata`). It also reads data properties
//! and the OWL 2 datatype map (Section 4 of the Structural Specification), a
//! data value being a leaf node under its subject, with the datatype clash of
//! Horrocks and Sattler (IJCAI 2001) and the checker of Motik and Horrocks
//! (ISWC 2008). `xsd:pattern`, the string datatypes defined by a pattern and
//! `rdf:langRange` are read with automata over character sets
//! (`crate::automata`), exactly where HermiT reads them as XML Schema 1.1 and
//! RFC 4647 do, and otherwise by what both readings allow, reported. It
//! applies `owl:hasKey` under the OWL 2 Direct Semantics (Section 2.3.5), to
//! named individuals only, for a key on a named class, its complement or
//! `owl:Thing` over simple properties, with data properties through the
//! datatype checker. A key on a class expression, on a non-simple property or
//! on `owl:topObjectProperty` is reported instead, so this is still a strict
//! fragment of OWL 2 DL.
//! `owl:oneOf` over individuals and an object `owl:hasValue` are read as
//! nominals.
//!
//! ## Description Logic Coverage
//!
//! | DL     | OWL Construct              | Status |
//! |--------|----------------------------|--------|
//! | ¬A     | complementOf               | ✅     |
//! | C ⊓ D  | intersectionOf             | ✅     |
//! | C ⊔ D  | unionOf                    | ✅     |
//! | ∃R.C   | someValuesFrom             | ✅     |
//! | ∀R.C   | allValuesFrom              | ✅     |
//! | ≥n R.C | minQualifiedCardinality    | ✅     |
//! | ≤n R.C | maxQualifiedCardinality    | ✅     |
//! | R ⊑ S  | subPropertyOf              | ✅     |
//! | Trans   | TransitiveProperty         | ✅     |
//! | R⁻     | inverseOf                  | ✅     |
//! | Sym     | SymmetricProperty          | ✅     |
//! | Fun     | FunctionalProperty         | ✅     |
//! | InvFun | InverseFunctionalProperty  | ✅     |
//! | ABox   | NamedIndividual            | ✅     |
//! | {a}    | oneOf, object hasValue     | ✅     |
//! | a = b  | sameAs                     | ✅     |
//! | a ≠ b  | differentFrom, AllDifferent | ✅    |
//! | ∃R.Self | hasSelf                   | ✅     |
//! | Ref    | ReflexiveProperty          | ✅     |
//! | Irr    | IrreflexiveProperty        | ✅     |
//! | Asy    | AsymmetricProperty         | ✅     |
//! | Dis    | propertyDisjointWith (object properties) | ✅ |
//! | Dis    | AllDisjointProperties (object properties) | ✅ |
//! | ¬R(a,b) | NegativePropertyAssertion (object)       | ✅ |
//! | R ∘ S ⊑ T | propertyChainAxiom       | ✅     |
//! | ∃U.D   | data restrictions (someValuesFrom, allValuesFrom, cardinalities, withRestrictions) | ✅ |
//! | ∃U.{v} | data hasValue              | ✅     |
//! | {v, w} | oneOf over literals        | ✅     |
//! | D ≡ E  | datatype definitions       | ✅     |
//! | Dis    | propertyDisjointWith (data properties) | ✅ |
//! | ¬U(a,v) | NegativePropertyAssertion (data)      | ✅ |
//! | U(a,v) | data property assertions   | ✅     |
//! | pattern | xsd:pattern               | ✅     |
//! | pattern | string datatypes defined by a pattern | ⚠ |
//! | lang   | rdf:langRange              | ✅     |
//! | Key    | hasKey (named class, its complement or owl:Thing; simple properties) | ✅ |
//! | Key    | hasKey (class expression, non-simple property, owl:topObjectProperty) | ❌ |
//!
//! The tableau does not read the ❌ row, and it reads the ⚠ row only
//! approximately, since HermiT reads those types its own way: by a set of
//! values that holds every value they name and one that holds only values
//! they name. Each is reported in
//! `constructs_not_modelled` (`DlReasoner::constructs_not_modelled`), which is
//! how a reader learns that an answer did not take it into account. That
//! reporting is the whole point: `owl:AsymmetricProperty` used to be in
//! neither the table nor that list, so an ontology using it got a clean
//! verdict and no warning. When the property hierarchy is not regular, or the
//! automata would exceed their budget, it leaves the chains out and lists
//! them, with the reason. The keys in the ❌ row stay listed because HermiT is
//! incomplete on all three, so there is no oracle to test a rule for them
//! against.
//!
//! The key rule keeps the search finite. It creates no node. Each merge
//! removes one named individual's node and no rule makes a named node, so
//! there are fewer merges than individuals. Each named node gets at most one
//! `A ⊔ ¬A` per key, and the data branch fires once per pair of values,
//! which each of its alternatives settles. The argument of Horrocks and
//! Sattler bounds the rest, and the depth cap stays as the backstop.
//!
//! A ✅ in this table is a claim about behaviour and has been wrong. `Fun` and
//! `InvFun` carried one for a long time while the rule that enforces them could
//! not fire: functionality is encoded as `≤1 R.⊤`, `add_label` refuses to store
//! `⊤`, and the ≤-rule counted successors by testing whether the label set
//! contains the filler, which for `⊤` is false on every node. Both now go
//! through the `MaxCard` path with `Top` special-cased at the counting step, and
//! `tests/tableaux_role_characteristics_test.rs` pins the negative — an
//! inconsistent ontology that used to come back consistent — rather than only a
//! positive.
//!
//! ## Architecture
//!
//! Uses agent-based decomposition for classification:
//! - **Satisfiability Agent**: Parallel sat testing via rayon worker pool
//! - **Subsumption Agent**: Parallel pairwise subsumption with told-subsumer pruning
//! - **Explanation Agent**: Clash tracing and justification extraction
//! - **ABox Agent**: Individual consistency checking and type inference

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

use rayon::prelude::*;

use crate::datatypes::{self, Answer, ValueSet};
use crate::graph::GraphStore;

// ── Well-known IRIs (with <> brackets, matching Oxigraph output) ────────

const RDF_TYPE: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>";
const RDF_FIRST: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#first>";
const RDF_REST: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#rest>";
const RDF_NIL: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#nil>";
const RDFS_SUBCLASS: &str = "<http://www.w3.org/2000/01/rdf-schema#subClassOf>";
const RDFS_DOMAIN: &str = "<http://www.w3.org/2000/01/rdf-schema#domain>";
const RDFS_RANGE: &str = "<http://www.w3.org/2000/01/rdf-schema#range>";
const RDFS_SUBPROP: &str = "<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>";
const OWL_CLASS: &str = "<http://www.w3.org/2002/07/owl#Class>";
const OWL_THING: &str = "<http://www.w3.org/2002/07/owl#Thing>";
const OWL_NOTHING: &str = "<http://www.w3.org/2002/07/owl#Nothing>";
const OWL_RESTRICTION: &str = "<http://www.w3.org/2002/07/owl#Restriction>";
const OWL_ON_PROPERTY: &str = "<http://www.w3.org/2002/07/owl#onProperty>";
const OWL_SOME_VALUES: &str = "<http://www.w3.org/2002/07/owl#someValuesFrom>";
const OWL_ALL_VALUES: &str = "<http://www.w3.org/2002/07/owl#allValuesFrom>";
const OWL_HAS_VALUE: &str = "<http://www.w3.org/2002/07/owl#hasValue>";
const OWL_HAS_SELF: &str = "<http://www.w3.org/2002/07/owl#hasSelf>";
const XSD_BOOLEAN: &str = "<http://www.w3.org/2001/XMLSchema#boolean>";
const OWL_COMPLEMENT: &str = "<http://www.w3.org/2002/07/owl#complementOf>";
const OWL_INTERSECTION: &str = "<http://www.w3.org/2002/07/owl#intersectionOf>";
const OWL_UNION: &str = "<http://www.w3.org/2002/07/owl#unionOf>";
const OWL_EQUIV_CLASS: &str = "<http://www.w3.org/2002/07/owl#equivalentClass>";
const OWL_DISJOINT_WITH: &str = "<http://www.w3.org/2002/07/owl#disjointWith>";
const OWL_ALL_DISJOINT_CLASSES: &str = "<http://www.w3.org/2002/07/owl#AllDisjointClasses>";
const OWL_MEMBERS: &str = "<http://www.w3.org/2002/07/owl#members>";
const OWL_DISJOINT_UNION_OF: &str = "<http://www.w3.org/2002/07/owl#disjointUnionOf>";
const OWL_EQUIV_PROPERTY: &str = "<http://www.w3.org/2002/07/owl#equivalentProperty>";
const OWL_TRANSITIVE: &str = "<http://www.w3.org/2002/07/owl#TransitiveProperty>";
const OWL_SYMMETRIC: &str = "<http://www.w3.org/2002/07/owl#SymmetricProperty>";
const OWL_REFLEXIVE: &str = "<http://www.w3.org/2002/07/owl#ReflexiveProperty>";
const OWL_IRREFLEXIVE: &str = "<http://www.w3.org/2002/07/owl#IrreflexiveProperty>";
const OWL_ASYMMETRIC: &str = "<http://www.w3.org/2002/07/owl#AsymmetricProperty>";
const OWL_PROPERTY_DISJOINT_WITH: &str = "<http://www.w3.org/2002/07/owl#propertyDisjointWith>";
const OWL_ALL_DISJOINT_PROPERTIES: &str = "<http://www.w3.org/2002/07/owl#AllDisjointProperties>";
const OWL_PROPERTY_CHAIN: &str = "<http://www.w3.org/2002/07/owl#propertyChainAxiom>";
const OWL_ANNOTATION_PROPERTY: &str = "<http://www.w3.org/2002/07/owl#AnnotationProperty>";
const OWL_DATATYPE_PROPERTY: &str = "<http://www.w3.org/2002/07/owl#DatatypeProperty>";
const OWL_NEGATIVE_PROPERTY_ASSERTION: &str =
    "<http://www.w3.org/2002/07/owl#NegativePropertyAssertion>";
const OWL_SOURCE_INDIVIDUAL: &str = "<http://www.w3.org/2002/07/owl#sourceIndividual>";
const OWL_ASSERTION_PROPERTY: &str = "<http://www.w3.org/2002/07/owl#assertionProperty>";
const OWL_TARGET_INDIVIDUAL: &str = "<http://www.w3.org/2002/07/owl#targetIndividual>";
const OWL_INVERSE_OF: &str = "<http://www.w3.org/2002/07/owl#inverseOf>";
const OWL_FUNCTIONAL: &str = "<http://www.w3.org/2002/07/owl#FunctionalProperty>";
const OWL_INV_FUNCTIONAL: &str = "<http://www.w3.org/2002/07/owl#InverseFunctionalProperty>";
const OWL_OBJECT_PROPERTY: &str = "<http://www.w3.org/2002/07/owl#ObjectProperty>";
const OWL_NAMED_INDIVIDUAL: &str = "<http://www.w3.org/2002/07/owl#NamedIndividual>";
const OWL_MIN_CARD: &str = "<http://www.w3.org/2002/07/owl#minCardinality>";
const OWL_MAX_CARD: &str = "<http://www.w3.org/2002/07/owl#maxCardinality>";
const OWL_EXACT_CARD: &str = "<http://www.w3.org/2002/07/owl#cardinality>";
const OWL_EXACT_QCARD: &str = "<http://www.w3.org/2002/07/owl#qualifiedCardinality>";
const OWL_MIN_QCARD: &str = "<http://www.w3.org/2002/07/owl#minQualifiedCardinality>";
const OWL_MAX_QCARD: &str = "<http://www.w3.org/2002/07/owl#maxQualifiedCardinality>";
const OWL_ON_CLASS: &str = "<http://www.w3.org/2002/07/owl#onClass>";
const OWL_ON_DATA_RANGE: &str = "<http://www.w3.org/2002/07/owl#onDataRange>";
const OWL_BOTTOM_OBJECT: &str = "<http://www.w3.org/2002/07/owl#bottomObjectProperty>";
const OWL_BOTTOM_DATA: &str = "<http://www.w3.org/2002/07/owl#bottomDataProperty>";
const OWL_TOP_OBJECT: &str = "<http://www.w3.org/2002/07/owl#topObjectProperty>";
const OWL_ONE_OF: &str = "<http://www.w3.org/2002/07/owl#oneOf>";
const OWL_SAME_AS: &str = "<http://www.w3.org/2002/07/owl#sameAs>";
const OWL_DIFFERENT_FROM: &str = "<http://www.w3.org/2002/07/owl#differentFrom>";
const OWL_ALL_DIFFERENT: &str = "<http://www.w3.org/2002/07/owl#AllDifferent>";
const OWL_DISTINCT_MEMBERS: &str = "<http://www.w3.org/2002/07/owl#distinctMembers>";
const RDFS_DATATYPE: &str = "<http://www.w3.org/2000/01/rdf-schema#Datatype>";
const RDFS_LITERAL: &str = "<http://www.w3.org/2000/01/rdf-schema#Literal>";
const RDF_LANG_STRING: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#langString>";
const RDF_PLAIN_LITERAL: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#PlainLiteral>";
const OWL_ON_DATATYPE: &str = "<http://www.w3.org/2002/07/owl#onDatatype>";
const OWL_WITH_RESTRICTIONS: &str = "<http://www.w3.org/2002/07/owl#withRestrictions>";
const OWL_DATATYPE_COMPLEMENT_OF: &str = "<http://www.w3.org/2002/07/owl#datatypeComplementOf>";
const OWL_ON_PROPERTIES: &str = "<http://www.w3.org/2002/07/owl#onProperties>";
const OWL_TARGET_VALUE: &str = "<http://www.w3.org/2002/07/owl#targetValue>";
const OWL_TOP_DATA_PROPERTY: &str = "<http://www.w3.org/2002/07/owl#topDataProperty>";
const OWL_HAS_KEY: &str = "<http://www.w3.org/2002/07/owl#hasKey>";
const XSD_LENGTH_FACETS: [&str; 3] = [
    "<http://www.w3.org/2001/XMLSchema#length>",
    "<http://www.w3.org/2001/XMLSchema#minLength>",
    "<http://www.w3.org/2001/XMLSchema#maxLength>",
];

/// The name of the atom that stands for the nominal `{a}`.
///
/// Its own name, not the individual's IRI: an IRI can name a class and an
/// individual at once (OWL 2 punning), and the two are different entities.
/// The braces keep it apart from every IRI, blank node and literal, so no
/// output that lists named classes can ever report one.
fn nominal_name(individual: &str) -> String {
    format!("{{{individual}}}")
}

/// The universal role and the empty roles are each their own inverse.
fn own_inverse(iri: &str) -> bool {
    matches!(iri, OWL_TOP_OBJECT | OWL_BOTTOM_OBJECT | OWL_BOTTOM_DATA)
}

// Tableaux safety limits live in `crate::runtime` (initialised from
// `[reasoner] tableaux_max_depth` / `tableaux_max_nodes` in config.toml).

// ── Concept (Negation Normal Form) ──────────────────────────────────────

/// A data range on a data node (design, "Representation"): the interned
/// atom `{data:<canonical text>}` of one range, and whether the label is its
/// complement within `rdfs:Literal`. The two readings of each range are in
/// `ProcessedTBox::data_sets`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DRange {
    pub id: u32,
    pub neg: bool,
}

/// Description Logic concept in NNF (Negation Normal Form).
/// All negations pushed to atomic level. Covers SHOIQ. A nominal `{a}` is an
/// `Atom` with its own name (see `nominal_name`) that the tableau's o-rule
/// and NN-rule treat as one element, so `owl:oneOf` is a `⊔` of them and an
/// object `owl:hasValue` is `∃R.{a}`. A data restriction is the same concept
/// on a data role with a `DataRange` filler, so a data `owl:hasValue` is
/// `∃R.{v}` with the data range `{v}`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Concept {
    Top,
    Bottom,
    Atom(u32),
    NegAtom(u32),
    And(Vec<Concept>),
    Or(Vec<Concept>),
    Exists(u32, Box<Concept>),         // ∃R.C
    ForAll(u32, Box<Concept>),         // ∀R.C
    MinCard(u32, u32, Box<Concept>),   // ≥n R.C  (role, n, filler)
    MaxCard(u32, u32, Box<Concept>),   // ≤n R.C  (role, n, filler)
    /// `∃R.Self`: the element is its own `R`-successor (`owl:hasSelf true`).
    SelfRole(u32),
    /// `¬∃R.Self`: the element is not its own `R`-successor.
    NotSelfRole(u32),
    /// `∀B(q).C` (Horrocks, Kutz and Sattler, KR 2006): the automaton
    /// `ProcessedTBox::automata[a]` in state `q`, carrying `C`. The tableau
    /// makes it from `∀R.C` on a role with an automaton and moves it along
    /// edges. No axiom holds one, so the parser, `negate`, the certificate
    /// writers and the EL classifier never meet it.
    ForAllPath(u32, u32, Box<Concept>),
    /// A data range, on a data node only (Horrocks and Sattler, IJCAI 2001).
    /// Every data restriction is an existing concept on a data role with
    /// this as its filler.
    DataRange(DRange),
}

impl Concept {
    /// Push negation inward to produce NNF.
    pub fn negate(&self) -> Concept {
        match self {
            Concept::Top => Concept::Bottom,
            Concept::Bottom => Concept::Top,
            Concept::Atom(a) => Concept::NegAtom(*a),
            Concept::NegAtom(a) => Concept::Atom(*a),
            Concept::And(cs) => {
                let mut parts: Vec<_> = cs.iter().map(|c| c.negate()).collect();
                parts.sort();
                Concept::Or(parts)
            }
            Concept::Or(cs) => {
                let mut parts: Vec<_> = cs.iter().map(|c| c.negate()).collect();
                parts.sort();
                Concept::And(parts)
            }
            Concept::Exists(r, c) => Concept::ForAll(*r, Box::new(c.negate())),
            Concept::ForAll(r, c) => Concept::Exists(*r, Box::new(c.negate())),
            // ¬(≥n R.C) = ≤(n-1) R.C
            Concept::MinCard(r, n, c) => {
                if *n == 0 {
                    Concept::Bottom // ≥0 is always true, ¬⊤ = ⊥
                } else {
                    Concept::MaxCard(*r, n - 1, c.clone())
                }
            }
            // ¬(≤n R.C) = ≥(n+1) R.C
            // The complement of <=u32::MAX requires one more than this
            // representation can hold. Saturate so the bounded tableau treats
            // it as an unachievable-large minimum (and returns Unknown at its
            // node cap) instead of panicking in debug or wrapping to >=0 in
            // release builds.
            Concept::MaxCard(r, n, c) => {
                Concept::MinCard(*r, n.saturating_add(1), c.clone())
            }
            Concept::SelfRole(r) => Concept::NotSelfRole(*r),
            Concept::NotSelfRole(r) => Concept::SelfRole(*r),
            Concept::ForAllPath(..) => unreachable!("a path label is made by the tableau and never negated"),
            Concept::DataRange(d) => Concept::DataRange(DRange { id: d.id, neg: !d.neg }),
        }
    }
}

/// Pre-NNF concept used during OWL parsing.
#[derive(Clone, Debug)]
enum RawConcept {
    Top,
    Bottom,
    Named(u32),
    Not(Box<RawConcept>),
    And(Vec<RawConcept>),
    Or(Vec<RawConcept>),
    Exists(u32, Box<RawConcept>),
    ForAll(u32, Box<RawConcept>),
    MinCard(u32, u32, Box<RawConcept>),
    MaxCard(u32, u32, Box<RawConcept>),
    SelfRole(u32),
    Data(u32),
}

impl RawConcept {
    fn to_nnf(&self) -> Concept {
        match self {
            RawConcept::Top => Concept::Top,
            RawConcept::Bottom => Concept::Bottom,
            RawConcept::Named(id) => Concept::Atom(*id),
            RawConcept::Not(inner) => inner.to_nnf().negate(),
            RawConcept::And(cs) => {
                let mut parts: Vec<_> = cs.iter().map(|c| c.to_nnf()).collect();
                parts.sort();
                match parts.len() {
                    0 => Concept::Top,
                    1 => parts.remove(0),
                    _ => Concept::And(parts),
                }
            }
            RawConcept::Or(cs) => {
                let mut parts: Vec<_> = cs.iter().map(|c| c.to_nnf()).collect();
                parts.sort();
                match parts.len() {
                    0 => Concept::Bottom,
                    1 => parts.remove(0),
                    _ => Concept::Or(parts),
                }
            }
            RawConcept::Exists(r, c) => Concept::Exists(*r, Box::new(c.to_nnf())),
            RawConcept::ForAll(r, c) => Concept::ForAll(*r, Box::new(c.to_nnf())),
            RawConcept::MinCard(r, n, c) => Concept::MinCard(*r, *n, Box::new(c.to_nnf())),
            RawConcept::MaxCard(r, n, c) => Concept::MaxCard(*r, *n, Box::new(c.to_nnf())),
            RawConcept::SelfRole(r) => Concept::SelfRole(*r),
            RawConcept::Data(id) => Concept::DataRange(DRange { id: *id, neg: false }),
        }
    }
}

// ── String Interner ─────────────────────────────────────────────────────

#[derive(Clone)]
pub struct Interner {
    to_id: HashMap<String, u32>,
    to_str: Vec<String>,
}

impl Interner {
    fn new() -> Self {
        Self {
            to_id: HashMap::new(),
            to_str: Vec::new(),
        }
    }

    pub(crate) fn intern(&mut self, s: &str) -> u32 {
        if let Some(&id) = self.to_id.get(s) {
            return id;
        }
        let id = self.to_str.len() as u32;
        self.to_str.push(s.to_string());
        self.to_id.insert(s.to_string(), id);
        id
    }

    pub fn resolve(&self, id: u32) -> &str {
        &self.to_str[id as usize]
    }
}

// ── Triple Index ────────────────────────────────────────────────────────

/// A by-subject view of a graph, with the one RDF list reader this crate has.
///
/// `pub(crate)` rather than private because `rulesyntax.rs` reads SWRL atom
/// lists, which are `rdf:List`s exactly as `owl:intersectionOf`'s operand list
/// is. A second traversal of `rdf:first`/`rdf:rest` would be a second thing to
/// keep right; there is one, and `walk_list_checked` is it.
pub(crate) struct TripleIndex {
    /// Ordered, not hashed. Every pass of the parser walks this map, and the
    /// order it walks in is the order IRIs are interned, which fixes the
    /// numeric ids concepts are sorted by, which fixes the order the tableau
    /// tries disjuncts in. With a `HashMap` that order changed from run to run
    /// of one input, and once backjumping and early disjointness made the
    /// search order matter, so did the number of steps a run took (#161).
    by_subject: std::collections::BTreeMap<String, Vec<(String, String)>>,
}

/// Why a traversal of an `rdf:List` did not reach `rdf:nil`.
///
/// `walk_list` drops this, which is right for the DL parser: a malformed
/// `owl:intersectionOf` list yields a shorter conjunction, the reasoner derives
/// less, and deriving less is the sound direction. It is NOT right for a rule
/// importer, where a truncated body is a DIFFERENT RULE that fires more often
/// than the one the user wrote. So the defect is returned and the caller
/// decides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ListDefect {
    /// A cell with no `rdf:first`. Its position in the list is lost.
    NoFirst(String),
    /// A cell with no `rdf:rest`, so the list never reaches `rdf:nil`.
    Unterminated(String),
    /// Still walking after `MAX_LIST_CELLS` cells: a cycle, or a list longer
    /// than anything this reads.
    TooLong,
}

impl ListDefect {
    pub(crate) fn describe(&self) -> String {
        match self {
            ListDefect::NoFirst(cell) => {
                format!("the list cell {cell} has no rdf:first, so an element is missing")
            }
            ListDefect::Unterminated(cell) => format!(
                "the list cell {cell} has no rdf:rest, so the list never reaches rdf:nil and its \
                 remaining elements are unknown"
            ),
            ListDefect::TooLong => format!(
                "the list did not reach rdf:nil within {MAX_LIST_CELLS} cells, which means a \
                 cycle through rdf:rest or a list longer than this reads"
            ),
        }
    }
}

/// The cell budget both list readers share.
pub(crate) const MAX_LIST_CELLS: usize = 1000;

impl TripleIndex {
    pub(crate) fn new(triples: &[(String, String, String)]) -> Self {
        let mut by_subject: std::collections::BTreeMap<String, Vec<(String, String)>> =
            std::collections::BTreeMap::new();
        for (s, p, o) in triples {
            by_subject
                .entry(s.clone())
                .or_default()
                .push((p.clone(), o.clone()));
        }
        // The store's own iteration order is not part of the ontology either.
        for pairs in by_subject.values_mut() {
            pairs.sort_unstable();
        }
        Self { by_subject }
    }

    pub(crate) fn objects(&self, subject: &str, predicate: &str) -> Vec<String> {
        self.by_subject
            .get(subject)
            .map(|pairs| {
                pairs
                    .iter()
                    .filter(|(p, _)| p == predicate)
                    .map(|(_, o)| o.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(crate) fn object(&self, subject: &str, predicate: &str) -> Option<String> {
        self.objects(subject, predicate).into_iter().next()
    }

    /// Walk an `rdf:List`, reporting the FIRST thing that stopped it reaching
    /// `rdf:nil` cleanly. The items are gathered exactly as `walk_list` has
    /// always gathered them, so the two readings differ only in what they SAY,
    /// never in what they collect.
    pub(crate) fn walk_list_checked(&self, head: &str) -> (Vec<String>, Option<ListDefect>) {
        let mut items = Vec::new();
        let mut defect: Option<ListDefect> = None;
        let mut current = head.to_string();
        for _ in 0..MAX_LIST_CELLS {
            if current == RDF_NIL {
                return (items, defect);
            }
            match self.object(&current, RDF_FIRST) {
                Some(first) => items.push(first),
                // Skipped, not fatal: that is what this reader has always done.
                None => {
                    defect.get_or_insert_with(|| ListDefect::NoFirst(current.clone()));
                }
            }
            match self.object(&current, RDF_REST) {
                Some(rest) => current = rest,
                None => {
                    defect.get_or_insert(ListDefect::Unterminated(current));
                    return (items, defect);
                }
            }
        }
        (items, Some(defect.unwrap_or(ListDefect::TooLong)))
    }

    /// The DL parser's reading: take what there is and say nothing about a
    /// malformed tail. A short `owl:intersectionOf` list yields a smaller
    /// conjunction and the reasoner derives less, which is the sound direction
    /// there. Behaviour is unchanged.
    fn walk_list(&self, head: &str) -> Vec<String> {
        self.walk_list_checked(head).0
    }
}

// ── OWL Parser ──────────────────────────────────────────────────────────

/// What the whole graph says about its literals, read once before any
/// constant is, for the readings that depend on more than the constant
/// (design, "Outside the map, and where HermiT reads differently").
#[derive(Default)]
struct LiteralCensus {
    /// The store spellings of each value met as a literal anywhere.
    spellings: HashMap<crate::datatypes::Value, BTreeSet<String>>,
    /// Some `xsd:length`, `xsd:minLength` or `xsd:maxLength` facet exists.
    length_facets: bool,
    /// Some data range is the whole of `rdf:PlainLiteral` or a restriction
    /// of it with no `xsd:pattern` or `rdf:langRange` facet. HermiT finds no
    /// value on a data node that holds such a range with a pattern or
    /// language range, or with the complement of one, where the
    /// specification finds some, so `data_range` reports those ranges.
    whole_plain: bool,
    /// Both `"0.0"^^xsd:double` and `"-0.0"^^xsd:double` occur.
    double_zeros: bool,
    /// The octets some `xsd:hexBinary` and some `xsd:base64Binary` share.
    shared_octets: HashSet<Vec<u8>>,
    /// The objects of `owl:targetValue`.
    npa_targets: BTreeSet<String>,
}

impl LiteralCensus {
    fn of(index: &TripleIndex) -> Self {
        use crate::datatypes::{Read, Value, read_literal, split_literal};
        let mut c = LiteralCensus::default();
        let (mut hex, mut b64) = (HashSet::new(), HashSet::new());
        let (mut pos, mut neg) = (false, false);
        // Whether a datatype restriction has a pattern or language range.
        let text_facets = |node: &str| {
            index.object(node, OWL_WITH_RESTRICTIONS).is_some_and(|head| {
                index.walk_list(&head).iter().any(|item| {
                    index.by_subject.get(item).is_some_and(|ps| {
                        ps.iter().any(|(p, _)| {
                            matches!(
                                crate::datatypes::Facet::from_iri(p),
                                Some(crate::datatypes::Facet::Pattern | crate::datatypes::Facet::LangRange)
                            )
                        })
                    })
                })
            })
        };
        for (s, pairs) in &index.by_subject {
            for (p, o) in pairs {
                if XSD_LENGTH_FACETS.contains(&p.as_str()) {
                    c.length_facets = true;
                }
                // Named anywhere but as the base of a restriction with a
                // pattern or language range, it is counted as a whole range.
                if o == RDF_PLAIN_LITERAL && (p != OWL_ON_DATATYPE || !text_facets(s)) {
                    c.whole_plain = true;
                }
                if p == OWL_TARGET_VALUE {
                    c.npa_targets.insert(o.clone());
                }
                // A facet value is a bound, compared by the order of its
                // value space, never by identity, so it is no constant here.
                if crate::datatypes::Facet::from_iri(p).is_some() {
                    continue;
                }
                let Some((lex, dt, lang)) = split_literal(o) else { continue };
                let Read::Value(_, v) = read_literal(&lex, dt.as_deref(), lang.as_deref()) else { continue };
                match &v {
                    Value::Hex(x) => {
                        hex.insert(x.clone());
                    }
                    Value::Base64(x) => {
                        b64.insert(x.clone());
                    }
                    Value::Double(0) => pos = true,
                    Value::Double(0x8000_0000_0000_0000) => neg = true,
                    _ => {}
                }
                c.spellings.entry(v).or_default().insert(o.clone());
            }
        }
        c.double_zeros = pos && neg;
        c.shared_octets = hex.intersection(&b64).cloned().collect();
        c
    }
}

struct OwlParser {
    index: TripleIndex,
    interner: Interner,
    /// Every role's inverse, both directions, from `owl:inverseOf` between two
    /// IRIs and from the anonymous inverse expressions `role_of` reads.
    inverse: HashMap<u32, u32>,
    /// Each object cardinality restriction read, by its node, with the role it
    /// counts. Keyed by node so a restriction referred to twice counts once.
    cardinalities: std::collections::BTreeMap<String, u32>,
    /// Each individual a nominal names, with the atom that stands for `{a}`.
    nominals: std::collections::BTreeMap<u32, u32>,
    /// Whether a self restriction was read, by `parse_restriction` or from a
    /// reflexive or irreflexive property. `ProcessedTBox::edge_constraints`
    /// reads it, so an ontology without one pays nothing for `edge_clash`.
    self_restrictions: bool,
    /// Every data role (design, "Data properties").
    data_roles: HashSet<u32>,
    /// The data roles that are data properties by their typing:
    /// `owl:DatatypeProperty` (asserted, or inferred from use by `owl2_dl`,
    /// whose reading the differential also gives HermiT), a datatype range,
    /// or `owl:bottomDataProperty`. Their literal assertions are data values;
    /// the OWL API reads the others' as annotations.
    typed_data: HashSet<u32>,
    /// Each data range read, by the atom of its canonical text.
    data_ranges: BTreeMap<u32, crate::datatypes::DataRange>,
    /// The constructs read approximately or not at all, with their counts.
    data_notes: BTreeMap<&'static str, u64>,
    census: LiteralCensus,
    /// The datatype definitions being expanded, which stops a cycle.
    expanding: crate::nesting::ExpressionPath,
}

/// The name minted for the inverse of a role that has no named inverse.
///
/// An IRI under a scheme no ontology uses, so it can never collide with a
/// declared property, and readable in an output that names it.
fn minted_inverse_name(role: &str) -> String {
    format!("<urn:x-oo:inverse-of:{}>", role.trim_start_matches('<').trim_end_matches('>'))
}

impl OwlParser {
    fn new(triples: Vec<(String, String, String)>) -> Self {
        let index = TripleIndex::new(&triples);
        let census = LiteralCensus::of(&index);
        Self {
            index,
            interner: Interner::new(),
            inverse: HashMap::new(),
            cardinalities: std::collections::BTreeMap::new(),
            nominals: std::collections::BTreeMap::new(),
            self_restrictions: false,
            data_roles: HashSet::new(),
            typed_data: HashSet::new(),
            data_ranges: BTreeMap::new(),
            data_notes: BTreeMap::new(),
            census,
            expanding: Default::default(),
        }
    }

    fn note(&mut self, what: &'static str) {
        *self.data_notes.entry(what).or_default() += 1;
    }

    /// Start reading the blank node `node`, or note that it is not read.
    fn enter(&mut self, node: &str) -> bool {
        let entered = self.expanding.enter(node);
        if !entered {
            self.note("expression that contains itself, or is nested or shared past the limit");
        }
        entered
    }

    fn is_datatype(&self, node: &str) -> bool {
        self.index.by_subject.get(node).is_some_and(|ps| ps.iter().any(|(p, o)| p == RDF_TYPE && o == RDFS_DATATYPE))
    }

    /// Whether `node` is declared an annotation property and neither an object
    /// nor a data property. Its domain and range are then
    /// `AnnotationPropertyDomain` and `AnnotationPropertyRange`, which the
    /// Direct Semantics gives no meaning. MITRE D3FEND's `attack-id`, with a
    /// class for its domain and `xsd:string` for its range, was read as a data
    /// property, and the ontology as inconsistent (#610).
    fn is_annotation_only(&self, node: &str) -> bool {
        self.index.by_subject.get(node).is_some_and(|ps| {
            let is = |t: &str| ps.iter().any(|(p, o)| p == RDF_TYPE && o == t);
            is(OWL_ANNOTATION_PROPERTY) && !is(OWL_DATATYPE_PROPERTY) && !is(OWL_OBJECT_PROPERTY)
        })
    }

    /// Whether `node` is a data range by its form (Mapping to RDF Graphs,
    /// Table 12), which is how the OWL API tells a data restriction.
    fn is_data_range(&self, node: &str) -> bool {
        if node.starts_with('<') {
            return crate::datatypes::Dt::from_iri(node).is_some()
                || node == RDF_LANG_STRING
                || node.starts_with("<http://www.w3.org/2001/XMLSchema#")
                || self.is_datatype(node);
        }
        self.is_datatype(node)
            || self.index.object(node, OWL_ON_DATATYPE).is_some()
            || self.index.object(node, OWL_DATATYPE_COMPLEMENT_OF).is_some()
            || self
                .index
                .object(node, OWL_ONE_OF)
                .is_some_and(|h| self.index.walk_list(&h).first().is_some_and(|m| m.starts_with('"')))
    }

    /// The atom for the nominal `{a}`, `a` an individual's IRI or blank node.
    fn nominal(&mut self, individual: &str) -> u32 {
        let ind = self.interner.intern(individual);
        if let Some(&atom) = self.nominals.get(&ind) {
            return atom;
        }
        let atom = self.interner.intern(&nominal_name(individual));
        self.nominals.insert(ind, atom);
        atom
    }

    /// The role a property node denotes, reading `[ owl:inverseOf p ]` as the
    /// inverse of `p`.
    ///
    /// The inverse of a role is ONE role however many blank nodes write it.
    /// Interning each blank node as a role of its own, and relying on the
    /// generic `owl:inverseOf` collector to link it back, linked only one of
    /// them: that collector keeps a single inverse per role, so with two
    /// `[ owl:inverseOf hasChild ]` nodes `hasChild`'s inverse was whichever came
    /// last, and a `∀` through the other never reached a parent.
    fn role_of(&mut self, node: &str) -> u32 {
        if node.starts_with("_:")
            && let Some(of) = self.index.object(node, OWL_INVERSE_OF)
            && of != node
        {
            let r = self.role_of(&of);
            return self.inverse_of(r);
        }
        self.interner.intern(node)
    }

    /// `r`'s inverse, minting a name for it when the ontology names none.
    fn inverse_of(&mut self, r: u32) -> u32 {
        if let Some(&inv) = self.inverse.get(&r) {
            return inv;
        }
        if own_inverse(self.interner.resolve(r)) {
            self.inverse.insert(r, r);
            return r;
        }
        let name = minted_inverse_name(self.interner.resolve(r));
        let inv = self.interner.intern(&name);
        self.inverse.insert(r, inv);
        self.inverse.insert(inv, r);
        inv
    }

    fn parse(mut self) -> ParseResult {
        let mut axioms: Vec<(Concept, Concept)> = Vec::new();
        let mut named_classes: HashSet<u32> = HashSet::new();
        let mut transitive_roles: HashSet<u32> = HashSet::new();
        let mut sub_to_super: HashMap<u32, HashSet<u32>> = HashMap::new();
        let mut disjoint_pairs: Vec<(Concept, Concept)> = Vec::new();
        let mut inverse_roles: HashMap<u32, u32> = HashMap::new();
        let mut functional_roles: HashSet<u32> = HashSet::new();
        let mut inv_functional_roles: HashSet<u32> = HashSet::new();
        let mut object_properties: HashSet<u32> = HashSet::new();
        let mut disjoint_roles: Vec<(u32, u32)> = Vec::new();
        let mut asymmetric_roles: Vec<u32> = Vec::new();
        let mut chains: Vec<(Vec<u32>, u32)> = Vec::new();
        let mut chains_unread: u64 = 0;
        let mut data_disjoint: Vec<(u32, u32)> = Vec::new();
        let mut data_values: Vec<(u32, u32, u32)> = Vec::new();
        let mut individual_types: HashMap<u32, HashSet<u32>> = HashMap::new();
        let mut individual_anon_types: HashMap<u32, Vec<Concept>> = HashMap::new();
        let mut role_assertions: Vec<(u32, u32, u32)> = Vec::new();
        let mut data_assertions: Vec<(u32, u32, u32)> = Vec::new();
        let mut role_domains: Vec<(u32, Concept)> = Vec::new();
        let mut role_ranges: Vec<(u32, Concept)> = Vec::new();

        // Collect all subjects with their types for classification
        // Ordered for the same reason as `TripleIndex::by_subject`.
        let mut subject_types: std::collections::BTreeMap<String, Vec<String>> =
            std::collections::BTreeMap::new();
        for (s, pairs) in &self.index.by_subject {
            for (p, o) in pairs {
                if p == RDF_TYPE {
                    subject_types.entry(s.clone()).or_default().push(o.clone());
                }
            }
        }

        // Data roles (design, "Data properties"), before any class
        // expression is read, so a restriction knows its property's kind.
        // The OWL API reads a restriction with a data range filler, a literal
        // `owl:hasValue` or an `owl:onDataRange` as a data restriction
        // whatever its property's declaration.
        let declared: Vec<String> = subject_types
            .iter()
            .filter(|(_, types)| types.iter().any(|t| t == OWL_DATATYPE_PROPERTY))
            .map(|(s, _)| s.clone())
            .collect();
        for s in declared {
            let id = self.interner.intern(&s);
            self.data_roles.insert(id);
            self.typed_data.insert(id);
        }
        let bottom = self.interner.intern(OWL_BOTTOM_DATA);
        self.data_roles.insert(bottom);
        self.typed_data.insert(bottom);
        let mut by_use: Vec<String> = Vec::new();
        let mut by_range: Vec<String> = Vec::new();
        for (s, pairs) in &self.index.by_subject {
            for (p, o) in pairs {
                if p == OWL_ON_PROPERTY && o != OWL_TOP_DATA_PROPERTY {
                    let data = [OWL_SOME_VALUES, OWL_ALL_VALUES].iter().any(|q| self.index.object(s, q).is_some_and(|f| self.is_data_range(&f)))
                        || self.index.object(s, OWL_HAS_VALUE).is_some_and(|v| v.starts_with('"'))
                        || self.index.object(s, OWL_ON_DATA_RANGE).is_some();
                    if data {
                        by_use.push(o.clone());
                    }
                }
                if p == OWL_ASSERTION_PROPERTY && self.index.object(s, OWL_TARGET_VALUE).is_some() {
                    by_use.push(o.clone());
                }
                // A datatype range is what the OWL API reads a data property
                // from (`a_datatype_range_makes_an_undeclared_property_a_data_property`).
                // Not from an annotation property's, which is an annotation.
                if p == RDFS_RANGE && o != OWL_THING && self.is_data_range(o) && !self.is_annotation_only(s) {
                    by_range.push(s.clone());
                }
            }
        }
        for s in by_use {
            let id = self.interner.intern(&s);
            self.data_roles.insert(id);
        }
        for s in by_range {
            let id = self.interner.intern(&s);
            self.data_roles.insert(id);
            self.typed_data.insert(id);
        }

        // Collect class declarations
        // IRIs only, as in every other discovery pass below. An anonymous class
        // expression written as `<owl:Class><owl:oneOf …>` also carries
        // `rdf:type owl:Class`, and taking its blank node for a named class put
        // it in the satisfiability sweep and in the output: Pizza reported
        // `Country ⊑ _:…`, its own `owl:oneOf` enumeration.
        let class_subjects: Vec<String> = subject_types
            .iter()
            .filter(|(s, types)| s.starts_with('<') && types.iter().any(|t| t == OWL_CLASS))
            .map(|(s, _)| s.clone())
            .collect();
        for s in &class_subjects {
            let id = self.interner.intern(s);
            named_classes.insert(id);
        }

        // Collect object properties
        let obj_prop_subjects: Vec<String> = subject_types
            .iter()
            .filter(|(_, types)| types.iter().any(|t| t == OWL_OBJECT_PROPERTY))
            .map(|(s, _)| s.clone())
            .collect();
        for s in &obj_prop_subjects {
            object_properties.insert(self.interner.intern(s));
        }

        // Collect transitive roles
        let trans_subjects: Vec<String> = subject_types
            .iter()
            .filter(|(_, types)| types.iter().any(|t| t == OWL_TRANSITIVE))
            .map(|(s, _)| s.clone())
            .collect();
        for s in trans_subjects {
            transitive_roles.insert(self.interner.intern(&s));
        }

        // Collect symmetric roles → inverse of self
        let sym_subjects: Vec<String> = subject_types
            .iter()
            .filter(|(_, types)| types.iter().any(|t| t == OWL_SYMMETRIC))
            .map(|(s, _)| s.clone())
            .collect();
        // Every inverse a role is declared to have, itself included when it is
        // symmetric. `inverse_roles` keeps one per role; this keeps them all.
        let mut declared_inverses: HashMap<u32, BTreeSet<u32>> = HashMap::new();
        for s in sym_subjects {
            let id = self.interner.intern(&s);
            inverse_roles.insert(id, id); // symmetric = own inverse
            declared_inverses.entry(id).or_default().insert(id);
        }

        // Collect functional properties
        let func_subjects: Vec<String> = subject_types
            .iter()
            .filter(|(_, types)| types.iter().any(|t| t == OWL_FUNCTIONAL))
            .map(|(s, _)| s.clone())
            .collect();
        for s in func_subjects {
            functional_roles.insert(self.interner.intern(&s));
        }

        // Collect inverse-functional properties
        let inv_func_subjects: Vec<String> = subject_types
            .iter()
            .filter(|(_, types)| types.iter().any(|t| t == OWL_INV_FUNCTIONAL))
            .map(|(s, _)| s.clone())
            .collect();
        for s in inv_func_subjects {
            inv_functional_roles.insert(self.interner.intern(&s));
        }

        // Collect owl:inverseOf pairs (bidirectional)
        let inverse_pairs_raw: Vec<(String, String)> = self
            .index
            .by_subject
            .iter()
            .flat_map(|(s, pairs)| {
                pairs
                    .iter()
                    .filter(|(p, _)| p == OWL_INVERSE_OF)
                    .map(move |(_, o)| (s.clone(), o.clone()))
            })
            .collect();
        for (a_str, b_str) in inverse_pairs_raw {
            // A blank-node subject is an inverse-property EXPRESSION, read by
            // `role_of` where it is used, not a property of its own.
            if a_str.starts_with("_:") {
                continue;
            }
            let a = self.interner.intern(&a_str);
            let b = self.role_of(&b_str);
            inverse_roles.insert(a, b);
            inverse_roles.insert(b, a);
            declared_inverses.entry(a).or_default().insert(b);
            declared_inverses.entry(b).or_default().insert(a);
        }
        // An inverse `role_of` minted above for `[ owl:inverseOf r ]` is an
        // inverse too, and the loop below may overwrite it.
        for (&a, &b) in &self.inverse {
            declared_inverses.entry(a).or_default().insert(b);
        }
        // `role_of` consults `self.inverse`, so the declared pairs go in first.
        for (&a, &b) in &inverse_roles {
            self.inverse.insert(a, b);
        }

        // owl:{Transitive,Symmetric,Functional,InverseFunctional}Property and any
        // property named by owl:inverseOf are object properties by OWL semantics,
        // whether or not they are also explicitly typed owl:ObjectProperty. Without
        // this, a role declared only by its characteristic has its ABox role
        // assertions dropped at edge-building time and the characteristic is inert.
        for &r in transitive_roles
            .iter()
            .chain(functional_roles.iter())
            .chain(inv_functional_roles.iter())
        {
            if !self.data_roles.contains(&r) {
                object_properties.insert(r);
            }
        }
        for (&a, &b) in &inverse_roles {
            object_properties.insert(a);
            object_properties.insert(b);
        }

        // `Reflexive(r)` is `⊤ ⊑ ∃r.Self` and `Irreflexive(r)` is
        // `⊤ ⊑ ¬∃r.Self` (SROIQ; Horrocks, Kutz and Sattler, KR 2006). As
        // GCIs they sit on every node, which is what they say. This runs once
        // the declared inverses are in `self.inverse`, so `role_of` reads a
        // subject `[ owl:inverseOf r ]` as the inverse already declared.
        for (s, types) in &subject_types {
            let reflexive = types.iter().any(|t| t == OWL_REFLEXIVE);
            let irreflexive = types.iter().any(|t| t == OWL_IRREFLEXIVE);
            if !(reflexive || irreflexive) {
                continue;
            }
            let r = self.role_of(s);
            object_properties.insert(r);
            if reflexive {
                axioms.push((Concept::Top, Concept::SelfRole(r)));
            }
            if irreflexive {
                axioms.push((Concept::Top, Concept::NotSelfRole(r)));
            }
            self.self_restrictions = true;
        }

        // Disjoint properties, from `owl:propertyDisjointWith` and from each
        // pair of an `owl:AllDisjointProperties` list. A pair of data
        // properties is a data pair, which the datatype clash reads. This
        // runs here, before the ABox is read, so a role named only by these
        // axioms is an object property and its assertions are edges.
        let mut disjoint_nodes: Vec<(String, String)> = self
            .index
            .by_subject
            .iter()
            .flat_map(|(s, pairs)| {
                pairs
                    .iter()
                    .filter(|(p, _)| p == OWL_PROPERTY_DISJOINT_WITH)
                    .map(move |(_, o)| (s.clone(), o.clone()))
            })
            .collect();
        let all_disjoint: Vec<String> = subject_types
            .iter()
            .filter(|(_, types)| types.iter().any(|t| t == OWL_ALL_DISJOINT_PROPERTIES))
            .map(|(s, _)| s.clone())
            .collect();
        for x in all_disjoint {
            let Some(head) = self.index.object(&x, OWL_MEMBERS) else { continue };
            let members = self.index.walk_list(&head);
            for i in 0..members.len() {
                for j in i + 1..members.len() {
                    disjoint_nodes.push((members[i].clone(), members[j].clone()));
                }
            }
        }
        for (a, b) in disjoint_nodes {
            let (ra, rb) = (self.role_of(&a), self.role_of(&b));
            // Two data properties are a data pair, decided by the datatype
            // checker. One data and one object property is outside OWL 2 DL
            // (Section 9.2.3), which `owl2_dl` reports, and is left out.
            match (self.data_roles.contains(&ra), self.data_roles.contains(&rb)) {
                (true, true) => {
                    data_disjoint.push((ra, rb));
                    continue;
                }
                (false, false) => {}
                _ => continue,
            }
            object_properties.insert(ra);
            object_properties.insert(rb);
            disjoint_roles.push((ra, rb));
        }
        // `Asymmetric(r)` is `Disjoint(r, r⁻)` (SROIQ; Horrocks, Kutz and
        // Sattler, KR 2006). The pair is made in `ProcessedTBox::new`, which
        // gives every role an inverse, so no inverse is minted here: the
        // parse result's inverses are the ontology's own, and the EL
        // classifier reports those.
        for (s, types) in &subject_types {
            if types.iter().any(|t| t == OWL_ASYMMETRIC) {
                let r = self.role_of(s);
                object_properties.insert(r);
                asymmetric_roles.push(r);
            }
        }
        disjoint_roles.sort_unstable();
        disjoint_roles.dedup();
        asymmetric_roles.sort_unstable();
        asymmetric_roles.dedup();

        // Keys (OWL 2 Direct Semantics, Section 2.3.5). Read here, before the
        // ABox, beside the disjoint properties, so a property named only by
        // a key is a known property when its assertions are read. Whether
        // the tableau models a key is decided in `DlReasoner::from_graph`,
        // which knows the role hierarchy. A member is a data property when it
        // is a data role, which is how the rest of the tableau reads its
        // values.
        let key_nodes: Vec<(String, String)> = self
            .index
            .by_subject
            .iter()
            .flat_map(|(s, pairs)| {
                pairs.iter().filter(|(p, _)| p == OWL_HAS_KEY).map(move |(_, o)| (s.clone(), o.clone()))
            })
            .collect();
        let key_axioms = key_nodes.len() as u64;
        let mut keys: Vec<ParsedKey> = Vec::new();
        let mut keys_unreadable: u64 = 0;
        for (class_node, head) in key_nodes {
            let (members, defect) = self.index.walk_list_checked(&head);
            let readable = defect.is_none()
                && !members.is_empty()
                && members.iter().all(|m| {
                    !m.starts_with('"')
                        && m != OWL_TOP_DATA_PROPERTY
                        && (!m.starts_with("_:") || self.index.object(m, OWL_INVERSE_OF).is_some())
                });
            if !readable {
                keys_unreadable += 1;
                continue;
            }
            let class = self.parse_class_expr(&class_node).to_nnf();
            let mut key = ParsedKey { class, roles: Vec::new(), data: Vec::new() };
            for m in members {
                let r = self.role_of(&m);
                if self.data_roles.contains(&r) {
                    key.data.push(r);
                } else {
                    object_properties.insert(r);
                    key.roles.push(r);
                }
            }
            key.roles.sort_unstable();
            key.roles.dedup();
            key.data.sort_unstable();
            key.data.dedup();
            keys.push(key);
        }

        // Property chains, `S1 ∘ ... ∘ Sn ⊑ R` (SROIQ; Horrocks, Kutz and
        // Sattler, KR 2006), read as `(members, head)`. A member or the head
        // may be an inverse written as a blank node, which `role_of` reads.
        // A list that is empty or broken, or that names a literal or a data
        // property, is no chain: it is counted in `chains_unread`, which
        // `DlReasoner::constructs_not_modelled` reports, and nothing is read
        // from it. A one-member list is kept as written; `ProcessedTBox::new`
        // reads it as a sub-property, as HermiT does. No inverse chain is
        // added here, so the parse result holds the ontology's own axioms.
        let mut chain_nodes: Vec<(String, String)> = self
            .index
            .by_subject
            .iter()
            .flat_map(|(s, pairs)| {
                pairs
                    .iter()
                    .filter(|(p, _)| p == OWL_PROPERTY_CHAIN)
                    .map(move |(_, o)| (s.clone(), o.clone()))
            })
            .collect();
        // Sorted, so the roles are interned in the same order on every run.
        chain_nodes.sort();
        // Every data role, declared or by use, stays out of the automata.
        let data_role_names: HashSet<String> =
            self.data_roles.iter().map(|&r| self.interner.resolve(r).to_string()).collect();
        for (head, list) in chain_nodes {
            let (members, defect) = self.index.walk_list_checked(&list);
            let unreadable = |n: &String| n.starts_with('"') || data_role_names.contains(n);
            if members.is_empty() || defect.is_some() || unreadable(&head) || members.iter().any(unreadable) {
                chains_unread += 1;
                continue;
            }
            let h = self.role_of(&head);
            let w: Vec<u32> = members.iter().map(|m| self.role_of(m)).collect();
            object_properties.insert(h);
            object_properties.extend(w.iter().copied());
            chains.push((w, h));
        }
        chains.sort();
        chains.dedup();

        // Collect sub-property relations
        let subprop_pairs: Vec<(String, String)> = self
            .index
            .by_subject
            .iter()
            .flat_map(|(s, pairs)| {
                pairs
                    .iter()
                    .filter(|(p, _)| p == RDFS_SUBPROP)
                    .map(move |(_, o)| (s.clone(), o.clone()))
            })
            .collect();
        for (sub, sup) in subprop_pairs {
            let sub_id = self.role_of(&sub);
            let sup_id = self.role_of(&sup);
            sub_to_super.entry(sub_id).or_default().insert(sup_id);
        }
        // `owl:equivalentProperty` is `rdfs:subPropertyOf` both ways. It was not
        // read at all, so a role named only through its equivalent carried none
        // of the other's edges, domains or ranges.
        let equiv_props: Vec<(String, String)> = self
            .index
            .by_subject
            .iter()
            .flat_map(|(s, pairs)| {
                pairs
                    .iter()
                    .filter(|(p, _)| p == OWL_EQUIV_PROPERTY)
                    .map(move |(_, o)| (s.clone(), o.clone()))
            })
            .collect();
        for (a, b) in equiv_props {
            let a_id = self.role_of(&a);
            let b_id = self.role_of(&b);
            if a_id != b_id {
                sub_to_super.entry(a_id).or_default().insert(b_id);
                sub_to_super.entry(b_id).or_default().insert(a_id);
            }
        }
        inverse_roles.extend(self.inverse.iter().map(|(&a, &b)| (a, b)));
        // A role has one inverse in every model, so two roles declared inverse
        // to the same role are the same role, and a symmetric role is the same
        // role as any inverse it is declared to have. `inverse_roles` keeps one
        // inverse per role, so the others were dropped: with `r1 owl:inverseOf
        // r0` and `r0` symmetric, `r0` lost its symmetry, and an `r0` edge never
        // carried a `∀r0` back to where it started. Each further inverse is now
        // made equivalent to the one kept, which is what the semantics says.
        for (role, invs) in &declared_inverses {
            let kept = inverse_roles.get(role).copied().unwrap_or(*role);
            for &other in invs {
                if other != kept {
                    sub_to_super.entry(other).or_default().insert(kept);
                    sub_to_super.entry(kept).or_default().insert(other);
                }
            }
        }

        // Close the role hierarchy under inverses: `r ⊑ s` entails `r⁻ ⊑ s⁻`.
        //
        // In every model, `(x,y) ∈ r` implies `(x,y) ∈ s`, and `(y,x) ∈ r⁻` iff
        // `(x,y) ∈ r`, so `(y,x) ∈ r⁻` implies `(y,x) ∈ s⁻`. That is the whole
        // proof; the entailment is not subtle, it was simply never computed.
        //
        // What it was costing: each role's `rdfs:domain` and `rdfs:range` lists
        // are folded over its transitive SUPER-roles once, in `ProcessedTBox::new`,
        // and consulted per edge. A domain stated directly on `s` therefore already
        // reached an `r` edge. A domain stated on `s⁻` did not, because `r⁻` was
        // not known to be a sub-role of `s⁻`, so `s⁻`'s domain never folded into
        // `r⁻`'s list and the constraint never reached the two individuals the
        // edge actually binds. The same gap closed `successors()` off from
        // sub-role edges reached through an inverse.
        //
        // ONE pass suffices, and that is not an optimisation, it is the closure.
        // `inverse_roles` holds both directions of every `owl:inverseOf` pair and
        // maps a symmetric role to itself, so on a well-formed ontology it is an
        // involution: for any pair `(inv a, inv b)` this loop adds, applying the
        // rule again yields `(inv inv a, inv inv b) = (a, b)`, already present.
        // The result is closed after a single sweep, with no fixpoint to iterate
        // and no chance of divergence.
        //
        // The map holds ONE inverse per role, so an ontology declaring two
        // different inverses for the same property keeps only the last, and the
        // involution does not hold there. The others were made equivalent to
        // the one kept, just above, so no entailed inclusion is lost through
        // them. Nothing is OVER-closed, because every pair added here is
        // entailed by the pair it came from whatever else the map says.
        // `onto_defects` reports that ontology shape as `inverse_not_mutual`.
        //
        // Transitivity is deliberately left to the existing downstream closure:
        // it runs over this enlarged DIRECT relation, so `r ⊑ s ⊑ t` still yields
        // `r⁻ ⊑ t⁻` through `s⁻`.
        let inverse_subprops: Vec<(u32, u32)> = sub_to_super
            .iter()
            .flat_map(|(sub, sups)| sups.iter().map(move |sup| (*sub, *sup)))
            .filter_map(|(sub, sup)| {
                match (inverse_roles.get(&sub), inverse_roles.get(&sup)) {
                    (Some(&sub_inv), Some(&sup_inv)) if sub_inv != sup_inv => {
                        Some((sub_inv, sup_inv))
                    }
                    _ => None,
                }
            })
            .collect();
        for (sub_inv, sup_inv) in inverse_subprops {
            sub_to_super.entry(sub_inv).or_default().insert(sup_inv);
        }

        // Collect SubClassOf axioms
        let subclass_pairs: Vec<(String, String)> = self
            .index
            .by_subject
            .iter()
            .flat_map(|(s, pairs)| {
                pairs
                    .iter()
                    .filter(|(p, _)| p == RDFS_SUBCLASS)
                    .map(move |(_, o)| (s.clone(), o.clone()))
            })
            .collect();
        // A class is a class because axioms treat it as one, not because someone remembered
        // to type it `owl:Class`. Real ontologies routinely declare a class only through
        // rdfs:subClassOf / owl:equivalentClass / owl:disjointWith; gating discovery on the
        // explicit typing silently dropped such classes from the satisfiability sweep, so an
        // unsatisfiable class could be reported satisfiable by omission. Blank-node class
        // expressions are excluded: only IRIs name checkable classes.
        for (a, b) in &subclass_pairs {
            for side in [a, b] {
                if side.starts_with('<') && side != OWL_THING && side != OWL_NOTHING {
                    let id = self.interner.intern(side);
                    named_classes.insert(id);
                }
            }
        }
        for (sub_str, sup_str) in subclass_pairs {
            if self.is_datatype(&sub_str) {
                continue;
            }
            let sub = self.parse_class_expr(&sub_str);
            let sup = self.parse_class_expr(&sup_str);
            axioms.push((sub.to_nnf(), sup.to_nnf()));
        }

        // Collect EquivalentClass axioms (→ bidirectional SubClassOf)
        let mut definitions: HashMap<u32, Concept> = HashMap::new();
        let equiv_pairs: Vec<(String, String)> = self
            .index
            .by_subject
            .iter()
            .flat_map(|(s, pairs)| {
                pairs
                    .iter()
                    .filter(|(p, _)| p == OWL_EQUIV_CLASS)
                    .map(move |(_, o)| (s.clone(), o.clone()))
            })
            .collect();
        // `T owl:equivalentClass D` on a datatype is a datatype definition
        // (Section 9.4), read in `data_range` where `T` is used, not a class
        // axiom.
        let equiv_pairs: Vec<(String, String)> =
            equiv_pairs.into_iter().filter(|(a, _)| !self.is_datatype(a)).collect();
        for (a, b) in &equiv_pairs {
            for side in [a, b] {
                if side.starts_with('<') && side != OWL_THING && side != OWL_NOTHING {
                    let id = self.interner.intern(side);
                    named_classes.insert(id);
                }
            }
        }
        for (a_str, b_str) in equiv_pairs {
            let a = self.parse_class_expr(&a_str);
            let b = self.parse_class_expr(&b_str);
            let a_nnf = a.to_nnf();
            let b_nnf = b.to_nnf();
            // Keep the definition in structural form. Realization needs to know that a
            // named class IS a particular conjunction, which cannot be recovered from the
            // GCI encoding once negation has been pushed through it.
            if let Concept::Atom(id) = a_nnf {
                definitions.insert(id, b_nnf.clone());
            } else if let Concept::Atom(id) = b_nnf {
                definitions.insert(id, a_nnf.clone());
            }
            axioms.push((a_nnf.clone(), b_nnf.clone()));
            axioms.push((b_nnf, a_nnf));
        }

        // A NAMED class that carries owl:unionOf, owl:intersectionOf or
        // owl:complementOf is DEFINED by that expression, and the definition
        // used to be dropped on the floor.
        //
        // `parse_class_expr` reaches `try_parse_complex` only for blank nodes,
        // so the three set constructors were read out of anonymous class
        // expressions and nowhere else. A named IRI carrying one came back as an
        // opaque atom, the definition vanished, and nothing recorded the loss:
        // `unmodelled_constructs` returned empty and the table at the top of
        // this file claimed `unionOf ✅`. That is the UNSOUND direction. An
        // ontology inconsistent through such a definition was reported
        // consistent, and a class unsatisfiable through one was reported
        // satisfiable. Missing an entailment is incompleteness and this codebase
        // says where it is incomplete; calling a contradiction fine is telling
        // the reader something false.
        //
        // The OWL 2 Mapping to RDF Graphs settles the reading. The pattern
        // `*:x rdf:type owl:Class . *:x owl:unionOf T(SEQ CE1 ... CEn)` with
        // `*:x` an IRI maps to `EquivalentClasses(*:x ObjectUnionOf(...))`, so
        // both directions go in, exactly as the `owl:equivalentClass` pass above
        // does. A one-way `subClassOf` would lose the half that puts each
        // disjunct inside the union.
        //
        // The atom is kept as the head rather than being replaced by its
        // expansion, because the satisfiability sweep and the certificate layer
        // both address classes by name and a class rewritten into a disjunction
        // is no longer a name they can ask about.
        let mut defined_named: Vec<String> = self
            .index
            .by_subject
            .iter()
            .filter(|(s, pairs)| {
                s.starts_with('<')
                    && s.as_str() != OWL_THING
                    && s.as_str() != OWL_NOTHING
                    && pairs.iter().any(|(p, _)| {
                        p == OWL_UNION || p == OWL_INTERSECTION || p == OWL_COMPLEMENT || p == OWL_ONE_OF
                    })
            })
            .map(|(s, _)| s.clone())
            .collect();
        // `by_subject` is a HashMap, so its iteration order is not the file's.
        // Sorted for the same reason the node traversals are: the axiom list
        // reaches the tableau in this order and two runs over one ontology must
        // not differ.
        defined_named.sort();
        for subject in defined_named {
            let Some(raw) = self.try_parse_complex(&subject) else {
                continue;
            };
            // A named operand is a class, as the OWL API reads it, whether or
            // not it is declared. It used to be counted as no class at all, so
            // with `:Mortal owl:complementOf :Immortal` and nothing declaring
            // `:Immortal`, `:leo a :Immortal` was dropped from the individual's
            // types and `:leo a :Mortal , :Immortal` was found consistent.
            let mut operands: Vec<String> = self.index.objects(&subject, OWL_COMPLEMENT);
            for list in [OWL_UNION, OWL_INTERSECTION] {
                if let Some(head) = self.index.object(&subject, list) {
                    operands.extend(self.index.walk_list(&head));
                }
            }
            for operand in operands {
                if operand.starts_with('<') && operand != OWL_THING && operand != OWL_NOTHING {
                    named_classes.insert(self.interner.intern(&operand));
                }
            }
            let body = raw.to_nnf();
            let id = self.interner.intern(&subject);
            named_classes.insert(id);
            let head = Concept::Atom(id);
            // Realization needs the structural form, same as the equivalence
            // pass, and for the same reason: it cannot be recovered once
            // negation has been pushed through the GCI encoding.
            definitions.entry(id).or_insert_with(|| body.clone());
            axioms.push((head.clone(), body.clone()));
            axioms.push((body, head));
        }

        // Collect DisjointWith axioms
        let disjoint_raw: Vec<(String, String)> = self
            .index
            .by_subject
            .iter()
            .flat_map(|(s, pairs)| {
                pairs
                    .iter()
                    .filter(|(p, _)| p == OWL_DISJOINT_WITH)
                    .map(move |(_, o)| (s.clone(), o.clone()))
            })
            .collect();
        for (a, b) in &disjoint_raw {
            for side in [a, b] {
                if side.starts_with('<') && side != OWL_THING && side != OWL_NOTHING {
                    let id = self.interner.intern(side);
                    named_classes.insert(id);
                }
            }
        }
        for (a_str, b_str) in disjoint_raw {
            let a = self.parse_class_expr(&a_str).to_nnf();
            let b = self.parse_class_expr(&b_str).to_nnf();
            disjoint_pairs.push((a, b));
        }

        // `owl:AllDisjointClasses` with an `owl:members` list, which is how the
        // OWL 2 mapping writes `DisjointClasses` of three or more classes, and
        // `owl:disjointUnionOf`, which is `C ≡ C₁ ⊔ … ⊔ Cₙ` with the `Cᵢ`
        // pairwise disjoint. Neither was read. Only the binary `owl:disjointWith`
        // was, so an n-ary disjointness, the usual way an ontology says its
        // siblings do not overlap, was silently absent. Measured on ORE 2015
        // `ore_ont_16461`: the five affected joints of `Patient1` are in one
        // 40-member `DisjointClasses`, so they could be merged, `≥4
        // hasAffectedJoint.Joint` could not be proved, and `Patient1 ⊑
        // Systemic_JIA_Patient` (which HermiT finds) was missing from a run that
        // reported itself complete.
        let mut all_disjoint: Vec<String> = subject_types
            .iter()
            .filter(|(_, types)| types.iter().any(|t| t == OWL_ALL_DISJOINT_CLASSES))
            .map(|(s, _)| s.clone())
            .collect();
        all_disjoint.sort();
        for node in all_disjoint {
            let Some(head) = self.index.object(&node, OWL_MEMBERS) else { continue };
            let members: Vec<Concept> = self
                .index
                .walk_list(&head)
                .iter()
                .map(|m| {
                    if m.starts_with('<') && m != OWL_THING && m != OWL_NOTHING {
                        let id = self.interner.intern(m);
                        named_classes.insert(id);
                    }
                    self.parse_class_expr(m).to_nnf()
                })
                .collect();
            for i in 0..members.len() {
                for j in (i + 1)..members.len() {
                    disjoint_pairs.push((members[i].clone(), members[j].clone()));
                }
            }
        }
        let mut disjoint_unions: Vec<(String, String)> = self
            .index
            .by_subject
            .iter()
            .flat_map(|(s, pairs)| {
                pairs
                    .iter()
                    .filter(|(p, _)| p == OWL_DISJOINT_UNION_OF)
                    .map(move |(_, o)| (s.clone(), o.clone()))
            })
            .collect();
        disjoint_unions.sort();
        for (class, head) in disjoint_unions {
            let members_raw = self.index.walk_list(&head);
            let id = self.interner.intern(&class);
            named_classes.insert(id);
            let members: Vec<Concept> = members_raw
                .iter()
                .map(|m| {
                    if m.starts_with('<') && m != OWL_THING && m != OWL_NOTHING {
                        let mid = self.interner.intern(m);
                        named_classes.insert(mid);
                    }
                    self.parse_class_expr(m).to_nnf()
                })
                .collect();
            let union = match members.len() {
                0 => Concept::Bottom,
                1 => members[0].clone(),
                _ => {
                    let mut parts = members.clone();
                    parts.sort();
                    Concept::Or(parts)
                }
            };
            axioms.push((Concept::Atom(id), union.clone()));
            axioms.push((union, Concept::Atom(id)));
            for i in 0..members.len() {
                for j in (i + 1)..members.len() {
                    disjoint_pairs.push((members[i].clone(), members[j].clone()));
                }
            }
        }

        // Collect rdfs:domain / rdfs:range as GCIs.
        //
        // These are ordinary DL axioms and were previously not read at all, so every
        // incoherence arising from a property's domain or range colliding with a
        // disjointness axiom was reported satisfiable. Measured on the GCHQ-published
        // hqdm.owl: HermiT finds 39 unsatisfiable classes, this reasoner found 0,
        // because that file carries 265 domain and 260 range declarations and nothing
        // consumed them. The failure direction is the dangerous one - it answers
        // "satisfiable" when it cannot tell - so a coherence gate built on it passes
        // everything.
        //
        //   domain(p, D)  =>  exists p.Top  [=  D
        //   range(p, R)   =>  Top  [=  forall p.R
        //
        // A datatype range is a data range, read as one on the value's node;
        // `owl:Thing` is still skipped.
        let domain_range_raw: Vec<(String, String, bool)> = self
            .index
            .by_subject
            .iter()
            .flat_map(|(s, pairs)| {
                pairs.iter().filter_map(move |(p, o)| {
                    if p == RDFS_DOMAIN {
                        Some((s.clone(), o.clone(), true))
                    } else if p == RDFS_RANGE {
                        Some((s.clone(), o.clone(), false))
                    } else {
                        None
                    }
                })
            })
            .collect();
        for (prop_str, cls_str, is_domain) in domain_range_raw {
            if self.is_annotation_only(&prop_str) {
                continue;
            }
            let role = self.role_of(&prop_str);
            // `DataPropertyRange(p D)`: the range goes on the value's node,
            // where `add_role_edge` puts every range.
            if !is_domain && cls_str != OWL_THING && (self.data_roles.contains(&role) || self.is_data_range(&cls_str)) {
                // `rdfs:Literal` constrains nothing; a complement is a
                // negated label (`data_filler`).
                match self.data_filler(&cls_str).to_nnf() {
                    Concept::Top => {}
                    range => role_ranges.push((role, range)),
                }
                continue;
            }
            if cls_str.starts_with("<http://www.w3.org/2001/XMLSchema#")
                || cls_str == "<http://www.w3.org/2000/01/rdf-schema#Literal>"
                || cls_str == OWL_THING
            {
                continue;
            }
            let cls = self.parse_class_expr(&cls_str).to_nnf();
            if cls_str.starts_with('<') && cls_str != OWL_NOTHING {
                let id = self.interner.intern(&cls_str);
                named_classes.insert(id);
            }
            if is_domain {
                role_domains.push((role, cls));
            } else {
                role_ranges.push((role, cls));
            }
        }

        // Collect individuals and their types + role assertions.
        //
        // An individual is discovered two ways: the explicit `owl:NamedIndividual` typing,
        // or an rdf:type pointing at a known class. Instance data in the wild almost never
        // carries the explicit typing, and gating on it meant the ABox check received no
        // individuals at all, so a textbook inconsistency - one individual typed into two
        // disjoint classes - sailed through as consistent. Subjects that are themselves
        // schema declarations are excluded, so a class or property never doubles as an
        // individual by accident.
        let schema_markers: [&str; 10] = [
            OWL_CLASS,
            OWL_OBJECT_PROPERTY,
            OWL_TRANSITIVE,
            "<http://www.w3.org/2002/07/owl#DatatypeProperty>",
            OWL_ANNOTATION_PROPERTY,
            "<http://www.w3.org/2002/07/owl#FunctionalProperty>",
            "<http://www.w3.org/2002/07/owl#InverseFunctionalProperty>",
            "<http://www.w3.org/2002/07/owl#SymmetricProperty>",
            "<http://www.w3.org/2002/07/owl#Ontology>",
            "<http://www.w3.org/2000/01/rdf-schema#Class>",
        ];
        let mut individual_subjects: Vec<String> = Vec::new();
        for (subject, types) in &subject_types {
            // A subject declared `owl:NamedIndividual` is one, whatever else it
            // declares: under OWL 2 punning `:X a owl:Class ,
            // owl:NamedIndividual` names a class and an individual, and the
            // individual's types and edges are its own. Skipped as schema,
            // `:X a :X` was dropped, and with `C ≡ ∃r.X`, `a r X` and `a` typed
            // `¬C` the ontology came back consistent, `complete: true`, where
            // HermiT finds it inconsistent.
            let explicit = types.iter().any(|t| t == OWL_NAMED_INDIVIDUAL);
            if !explicit && types.iter().any(|t| schema_markers.contains(&t.as_str())) {
                continue;
            }
            let typed_by_known_class = types.iter().any(|t| {
                t.starts_with('<') && {
                    let id = self.interner.intern(t);
                    named_classes.contains(&id)
                }
            });
            // An individual typed only by an anonymous class expression is still an
            // individual, and its constraint still has to be checked.
            let typed_by_anon_class = types.iter().any(|t| t.starts_with("_:"));
            // So is one typed `owl:Nothing`, which is a contradiction on its own.
            // `owl:Nothing` is kept out of `named_classes`, so it counted as no
            // type at all and the individual was never looked at.
            let typed_nothing = types.iter().any(|t| t == OWL_NOTHING);
            if explicit || typed_by_known_class || typed_by_anon_class || typed_nothing {
                individual_subjects.push(subject.clone());
            }
        }

        // A subject that makes role assertions is an individual whether or not
        // anybody typed it.
        //
        // The loop above walks `subject_types`, which only has an entry for a
        // subject carrying an `rdf:type` at all, and then keeps it only if that
        // type is recognisable as a class. So an IRI that is never typed, or is
        // typed only by a vocabulary this reasoner does not treat as a class (a
        // `skos:Concept`, say), contributed NOTHING: not its edges, not itself.
        // Now that `add_role_edge` applies `rdfs:domain` and `rdfs:range` to
        // asserted edges, that is a false clean with a very short witness — an
        // individual with two role assertions whose domains are disjoint classes
        // is inconsistent on those two triples alone, and the check never saw
        // them. The object side of exactly this hole was already closed, in
        // `build_abox_tableau`, which builds a node for any individual named as
        // the OBJECT of a role assertion. This is the subject side.
        //
        // The filter is deliberately narrow, because the cost of being wrong
        // here is sweeping schema into the ABox:
        //   - An IRI, or a blank node. A blank node is an anonymous individual
        //     here (Section 5.6.2): a class expression or axiom in the RDF
        //     mapping has only reserved vocabulary as its predicates, never a
        //     declared object property or a typed data property, so a blank
        //     node with such a predicate is no parsed class expression.
        //   - Not already an individual, and not a declared class or property, so
        //     `:p a owl:ObjectProperty` can never double as an instance.
        //   - At least one predicate that is a DECLARED object property. That is
        //     the only reason this individual is wanted: it is the thing that
        //     produces an edge. A literal on a typed data property is one too,
        //     since it produces a data node. A subject carrying nothing but
        //     `rdfs:label` or a `rdfs:subClassOf` is schema and stays out.
        // `object_properties` is complete by this point: it is filled from the
        // explicit typing, from the characteristic types, from both sides of
        // every `owl:inverseOf` pair and from every role a disjointness names,
        // all above.
        let already: HashSet<&str> = individual_subjects.iter().map(|s| s.as_str()).collect();
        let mut untyped_role_subjects: Vec<String> = Vec::new();
        for (subject, pairs) in &self.index.by_subject {
            // A blank node with an object edge or a data value is an
            // anonymous individual, as HermiT reads it (see the rule above).
            // Left out, `[] :fp 1 , 2` on a functional `:fp` and `[] :r :b`
            // with `:r`'s domain `owl:Nothing` came back consistent and
            // complete (#581).
            let blank = subject.starts_with("_:");
            if !(subject.starts_with('<') || blank) || already.contains(subject.as_str()) {
                continue;
            }
            let id = self.interner.intern(subject);
            if named_classes.contains(&id) || object_properties.contains(&id) {
                continue;
            }
            if subject_types
                .get(subject)
                .is_some_and(|ts| ts.iter().any(|t| schema_markers.contains(&t.as_str())))
            {
                continue;
            }
            // An assertion on an empty property is one too, declared or not:
            // it is what makes the ontology inconsistent. So is a literal on
            // a typed data property, whose value is a node under its subject.
            let asserts_a_role = pairs.iter().any(|(p, o)| {
                let literal = o.starts_with('"');
                p != RDF_TYPE
                    && (object_properties.contains(&self.interner.intern(p))
                        || p == OWL_BOTTOM_OBJECT
                        || (literal && (p == OWL_BOTTOM_DATA || self.typed_data.contains(&self.interner.intern(p))))
                        || (!blank && p == OWL_BOTTOM_DATA))
            });
            if asserts_a_role {
                untyped_role_subjects.push(subject.clone());
            }
        }
        individual_subjects.extend(untyped_role_subjects);

        // `owl:sameAs`, `owl:differentFrom` and `owl:AllDifferent` over
        // individuals. Each side is an individual, read as the nominal it
        // names: `a = b` puts `{b}` on `a`, which the o-rule merges, and `a ≠
        // b` puts `¬{b}` on `a`. A literal on either side is not an
        // individual and the statement is left alone.
        let mut same_individuals: Vec<(u32, u32)> = Vec::new();
        let mut different_individuals: Vec<(u32, u32)> = Vec::new();
        let mut self_differences: u64 = 0;
        let mut equality_subjects: Vec<String> = Vec::new();
        let pairs_of = |p: &str| -> Vec<(String, String)> {
            self.index
                .by_subject
                .iter()
                .flat_map(|(s, pairs)| {
                    pairs.iter().filter(|(q, _)| q == p).map(move |(_, o)| (s.clone(), o.clone()))
                })
                .filter(|(s, o)| !s.starts_with('"') && !o.starts_with('"'))
                .collect()
        };
        let same_raw = pairs_of(OWL_SAME_AS);
        let mut different_raw = pairs_of(OWL_DIFFERENT_FROM);
        let mut all_different: Vec<String> = subject_types
            .iter()
            .filter(|(_, types)| types.iter().any(|t| t == OWL_ALL_DIFFERENT))
            .map(|(s, _)| s.clone())
            .collect();
        all_different.sort();
        for node in all_different {
            let Some(head) = self
                .index
                .object(&node, OWL_DISTINCT_MEMBERS)
                .or_else(|| self.index.object(&node, OWL_MEMBERS))
            else {
                continue;
            };
            // The members are a set, as the OWL 2 structural specification
            // and the OWL API read them: `( :a :b :a )` is `a ≠ b`, which
            // HermiT finds consistent. Paired by position, `a ≠ a` made it
            // inconsistent.
            let mut members: Vec<String> =
                self.index.walk_list(&head).into_iter().filter(|m| !m.starts_with('"')).collect();
            let listed = members.len();
            members.sort_unstable();
            members.dedup();
            if listed >= 2 && members.len() < 2 {
                self_differences += 1;
            }
            for i in 0..members.len() {
                for j in (i + 1)..members.len() {
                    different_raw.push((members[i].clone(), members[j].clone()));
                }
            }
        }
        for (a, b) in &same_raw {
            self.nominal(b);
            same_individuals.push((self.interner.intern(a), self.interner.intern(b)));
            equality_subjects.push(a.clone());
            equality_subjects.push(b.clone());
        }
        // `a owl:differentFrom a` has no reading both semantics agree on. The
        // RDF-Based Semantics makes it `a ≠ a`, which no interpretation meets;
        // the structural specification reads its individuals as the set `{a}`,
        // fewer than the two `DifferentIndividuals` takes, and HermiT (through
        // the OWL API) finds it consistent. It adds nothing here and is
        // reported, so no answer is claimed complete over it.
        let self_pairs = different_raw.iter().filter(|(a, b)| a == b).count() as u64;
        self_differences += self_pairs;
        different_raw.retain(|(a, b)| a != b);
        for (a, b) in &different_raw {
            self.nominal(b);
            different_individuals.push((self.interner.intern(a), self.interner.intern(b)));
            equality_subjects.push(a.clone());
            equality_subjects.push(b.clone());
        }

        // An individual a nominal or an equality names is an individual too,
        // and what the graph says about it has to be read: `{a} ⊑ C` with `a`
        // typed `¬C` is a contradiction on `a`'s own triples. A schema subject
        // is not read as one, as above; its nominal still denotes an element.
        let schema_subject = |s: &str| {
            subject_types.get(s).is_some_and(|ts| ts.iter().any(|t| schema_markers.contains(&t.as_str())))
        };
        let mut named_by_nominal: Vec<String> = self
            .nominals
            .keys()
            .map(|&i| self.interner.resolve(i).to_string())
            .chain(equality_subjects)
            .filter(|s| self.index.by_subject.contains_key(s) && !schema_subject(s))
            .collect();
        individual_subjects.append(&mut named_by_nominal);
        individual_subjects.sort_unstable();
        individual_subjects.dedup();
        // In rounds: an individual's anonymous type can name a nominal whose
        // individual nothing else made one, and that one is read next.
        let mut read: HashSet<String> = HashSet::new();
        let mut batch = individual_subjects;
        while !batch.is_empty() {
            for ind_str in &batch {
                read.insert(ind_str.clone());
                let ind_id = self.interner.intern(ind_str);
                let types = self.index.objects(ind_str, RDF_TYPE);
                for t in &types {
                    if t.starts_with("_:") {
                        // Anonymous class expression: parse it and attach the concept
                        // so the constraint reaches the tableau. A blank node is never a
                        // named class, so this is disjoint from the branch below.
                        let concept = self.parse_class_expr(t).to_nnf();
                        individual_anon_types.entry(ind_id).or_default().push(concept);
                        continue;
                    }
                    // `owl:Nothing` is not a named class, so the test below dropped
                    // it. It is `⊥` on the individual's node, which is a clash.
                    if t == OWL_NOTHING {
                        individual_anon_types.entry(ind_id).or_default().push(Concept::Bottom);
                        continue;
                    }
                    let t_id = self.interner.intern(t);
                    if named_classes.contains(&t_id) {
                        individual_types.entry(ind_id).or_default().insert(t_id);
                    }
                }
                // Role assertions
                if let Some(pairs) = self.index.by_subject.get(ind_str).cloned() {
                    for (p, o) in &pairs {
                        if p == RDF_TYPE {
                            continue;
                        }
                        let p_id = self.interner.intern(p);
                        let o_id = self.interner.intern(o);
                        let literal = o.starts_with('"');
                        if literal && self.data_roles.contains(&p_id) {
                            // A value of a typed data property is a data node,
                            // whether `owl2_dl` inferred the type or not: the
                            // differential gives HermiT the same declarations.
                            // A data role by a restriction alone, in a reading
                            // with no declaration for it, is an annotation to
                            // the OWL API, so it is left out of the tableau and
                            // reported.
                            if self.typed_data.contains(&p_id) {
                                let range = self.constant(o);
                                data_values.push((ind_id, p_id, range));
                            } else {
                                self.note("data property assertion on a property declared only by use");
                            }
                            data_assertions.push((ind_id, p_id, o_id));
                        } else if object_properties.contains(&p_id) || p == OWL_BOTTOM_OBJECT {
                            // The bottom object property needs no declaration:
                            // an edge on it puts `⊥` on its subject, through
                            // `add_role_edge`, as for any empty role.
                            if literal {
                                // A literal is no value of an object property
                                // (Section 9.6), and as a node it would be an
                                // element no rule compares.
                                self.note("literal value of an object property");
                                data_assertions.push((ind_id, p_id, o_id));
                            } else {
                                role_assertions.push((ind_id, p_id, o_id));
                            }
                        } else {
                            // Datatype assertions are kept apart from role assertions on purpose.
                            // They must not become tableau edges, since a literal is not a node,
                            // but realization needs them: owl:hasValue on a datatype property is
                            // how a defined class picks out individuals by a flag, and dropping
                            // these made every such class permanently empty.
                            data_assertions.push((ind_id, p_id, o_id));
                        }
                    }
                }
            }
            let mut next: Vec<String> = self
                .nominals
                .keys()
                .map(|&i| self.interner.resolve(i).to_string())
                .filter(|s| !read.contains(s) && self.index.by_subject.contains_key(s) && !schema_subject(s))
                .collect();
            next.sort_unstable();
            batch = next;
        }

        // Every individual is a nominal: `{a}` on its node, merged by the
        // o-rule with any node a nominal or an equality puts it on. Literals
        // that are nodes keep their own atom, since a data value is not one.
        let mut endpoints: Vec<String> = read.into_iter().collect();
        for &(a, _, b) in &role_assertions {
            endpoints.push(self.interner.resolve(a).to_string());
            endpoints.push(self.interner.resolve(b).to_string());
        }
        endpoints.sort_unstable();
        endpoints.dedup();
        for e in endpoints {
            if !e.starts_with('"') {
                self.nominal(&e);
            }
        }
        for &(a, _) in &same_individuals {
            let s = self.interner.resolve(a).to_string();
            self.nominal(&s);
        }
        for &(a, _) in &different_individuals {
            let s = self.interner.resolve(a).to_string();
            self.nominal(&s);
        }

        // A negative object property assertion `¬r(a, b)` is `a : ∀r.¬{b}`,
        // the standard reduction to nominals (SROIQ; Horrocks, Kutz and
        // Sattler, KR 2006). It holds through a transitive `r`, a sub-role,
        // an inverse and `owl:sameAs` with no rule of its own, because the
        // ∀-rule, the ∀+ rule and the o-rule already do. One with
        // `owl:targetValue` is read the same way, with a data range for the
        // nominal. The assertion's own blank node has no class for a type, so
        // it is not read as an individual above.
        let npa_nodes: Vec<String> = subject_types
            .iter()
            .filter(|(_, types)| types.iter().any(|t| t == OWL_NEGATIVE_PROPERTY_ASSERTION))
            .map(|(s, _)| s.clone())
            .collect();
        for x in npa_nodes {
            // `NegativeDataPropertyAssertion(p a v)` is `a : ∀p.¬{v}`, the
            // reduction R1 uses for objects with the data range `{v}` for the
            // nominal (Horrocks and Sattler, IJCAI 2001).
            if let (Some(src), Some(prop), Some(v)) = (
                self.index.object(&x, OWL_SOURCE_INDIVIDUAL),
                self.index.object(&x, OWL_ASSERTION_PROPERTY),
                self.index.object(&x, OWL_TARGET_VALUE),
            ) {
                let a = self.interner.intern(&src);
                let p = self.role_of(&prop);
                let id = self.constant(&v);
                individual_anon_types
                    .entry(a)
                    .or_default()
                    .push(Concept::ForAll(p, Box::new(Concept::DataRange(DRange { id, neg: true }))));
                continue;
            }
            let (Some(src), Some(prop), Some(tgt)) = (
                self.index.object(&x, OWL_SOURCE_INDIVIDUAL),
                self.index.object(&x, OWL_ASSERTION_PROPERTY),
                self.index.object(&x, OWL_TARGET_INDIVIDUAL),
            ) else {
                continue;
            };
            if src.starts_with('"') || tgt.starts_with('"') {
                continue;
            }
            let a = self.interner.intern(&src);
            let r = self.role_of(&prop);
            let nb = self.nominal(&tgt);
            object_properties.insert(r);
            individual_anon_types
                .entry(a)
                .or_default()
                .push(Concept::ForAll(r, Box::new(Concept::NegAtom(nb))));
        }

        // Anonymous inverse expressions met while parsing class expressions,
        // domains and ranges minted inverses after the role hierarchy was closed
        // under inverses above, so the minted ones join the map and the closure
        // runs again. It is idempotent on the pairs it has already added.
        inverse_roles.extend(self.inverse.iter().map(|(&a, &b)| (a, b)));
        let late_inverse_subprops: Vec<(u32, u32)> = sub_to_super
            .iter()
            .flat_map(|(sub, sups)| sups.iter().map(move |sup| (*sub, *sup)))
            .filter_map(|(sub, sup)| match (inverse_roles.get(&sub), inverse_roles.get(&sup)) {
                (Some(&sub_inv), Some(&sup_inv)) if sub_inv != sup_inv => Some((sub_inv, sup_inv)),
                _ => None,
            })
            .collect();
        for (sub_inv, sup_inv) in late_inverse_subprops {
            sub_to_super.entry(sub_inv).or_default().insert(sup_inv);
        }
        for &r in transitive_roles.clone().iter() {
            if let Some(&inv) = inverse_roles.get(&r) {
                transitive_roles.insert(inv);
            }
        }

        // Ensure owl:Thing and owl:Nothing are interned
        let thing_id = self.interner.intern(OWL_THING);
        let nothing_id = self.interner.intern(OWL_NOTHING);
        named_classes.insert(thing_id);

        let data_roles = self.data_roles.clone();
        let data_ranges = std::mem::take(&mut self.data_ranges);
        let data_notes = std::mem::take(&mut self.data_notes);
        ParseResult {
            nominals: self.nominals,
            same_individuals,
            different_individuals,
            self_differences,
            interner: self.interner,
            cardinality_roles: self.cardinalities.into_values().collect(),
            axioms,
            role_domains,
            role_ranges,
            named_classes,
            thing_id,
            nothing_id,
            transitive_roles,
            sub_to_super,
            disjoint_pairs,
            inverse_roles,
            functional_roles,
            inv_functional_roles,
            individual_types,
            individual_anon_types,
            role_assertions,
            data_assertions,
            definitions,
            self_restrictions: self.self_restrictions,
            disjoint_roles,
            asymmetric_roles,
            keys,
            key_axioms,
            keys_unreadable,
            chains,
            chains_unread,
            data_roles,
            data_ranges,
            data_values,
            data_disjoint,
            data_notes,
        }
    }

    fn parse_class_expr(&mut self, node: &str) -> RawConcept {
        if node == OWL_THING {
            return RawConcept::Top;
        }
        if node == OWL_NOTHING {
            return RawConcept::Bottom;
        }

        // Blank nodes: check for complex class expressions
        if node.starts_with("_:") {
            if !self.enter(node) {
                return self.opaque_restriction(node);
            }
            let complex = self.try_parse_complex(node);
            self.expanding.leave();
            if let Some(c) = complex {
                return c;
            }
        }

        // Named class
        let id = self.interner.intern(node);
        RawConcept::Named(id)
    }

    fn try_parse_complex(&mut self, node: &str) -> Option<RawConcept> {
        // Restriction
        if self
            .index
            .objects(node, RDF_TYPE)
            .iter()
            .any(|t| t == OWL_RESTRICTION)
        {
            return Some(self.parse_restriction(node));
        }
        // intersectionOf
        if let Some(list_head) = self.index.object(node, OWL_INTERSECTION) {
            let items = self.index.walk_list(&list_head);
            let concepts: Vec<_> = items.iter().map(|i| self.parse_class_expr(i)).collect();
            return Some(if concepts.is_empty() {
                RawConcept::Top
            } else {
                RawConcept::And(concepts)
            });
        }
        // unionOf
        if let Some(list_head) = self.index.object(node, OWL_UNION) {
            let items = self.index.walk_list(&list_head);
            let concepts: Vec<_> = items.iter().map(|i| self.parse_class_expr(i)).collect();
            return Some(if concepts.is_empty() {
                RawConcept::Bottom
            } else {
                RawConcept::Or(concepts)
            });
        }
        // complementOf
        if let Some(comp) = self.index.object(node, OWL_COMPLEMENT) {
            return Some(RawConcept::Not(Box::new(self.parse_class_expr(&comp))));
        }
        // oneOf over individuals: `{a₁} ⊔ … ⊔ {aₙ}`, and `⊥` when the list is
        // empty. An enumeration of data values is a data range, which
        // `data_range` reads, so it never reaches this; one used as a class is
        // outside OWL 2 DL and stays an opaque name.
        if let Some(list_head) = self.index.object(node, OWL_ONE_OF) {
            let items = self.index.walk_list(&list_head);
            if items.iter().any(|i| i.starts_with('"')) {
                return None;
            }
            let concepts: Vec<_> =
                items.iter().map(|i| RawConcept::Named(self.nominal(i))).collect();
            return Some(if concepts.is_empty() {
                RawConcept::Bottom
            } else {
                RawConcept::Or(concepts)
            });
        }
        None
    }

    /// A restriction this parser does not model, as an opaque atom named by its
    /// own blank node.
    ///
    /// This used to be `RawConcept::Top`, which is a sound weakening on the
    /// right of an inclusion and an unsound strengthening on the left. An
    /// `owl:equivalentClass` puts each side on the left once, so `Narcissist ≡
    /// ∃loves.Self` became `⊤ ⊑ Narcissist` and every class in the ontology was
    /// reported a subclass of `Narcissist`. A fresh name is sound in both
    /// places: every model of the ontology extends to a model of the rewritten
    /// one by giving the name the expression's extension, so whatever the
    /// rewritten ontology entails over the original names, the original
    /// entails. The same blank node always gets the same atom, which keeps the
    /// two directions of an equivalence talking about one thing.
    fn opaque_restriction(&mut self, node: &str) -> RawConcept {
        RawConcept::Named(self.interner.intern(node))
    }

    /// The range `{v}` of one literal, interned as `{data:{<spelling>}}`, so
    /// `owl:hasValue v` and `owl:oneOf ( v )` share it. Read once per
    /// spelling, with the two readings the design gives where the
    /// specification and HermiT differ.
    fn constant(&mut self, term: &str) -> u32 {
        let id = self.interner.intern(&format!("{{data:{{{term}}}}}"));
        if !self.data_ranges.contains_key(&id) {
            let range = self.read_constant(term);
            self.data_ranges.insert(id, range);
        }
        id
    }

    fn read_constant(&mut self, term: &str) -> crate::datatypes::DataRange {
        use crate::datatypes::{DataRange, Dt, Read, Value, ValueSet, hour_24, pattern_literal, read_literal, split_literal};
        let Some((lex, dt, lang)) = split_literal(term) else { return DataRange::unknown() };
        let v = match read_literal(&lex, dt.as_deref(), lang.as_deref()) {
            Read::Value(d, Value::Str(_)) if d.by_pattern() => match pattern_literal(d, &lex) {
                // Outside the type once its whitespace rule is applied: an
                // ill-typed literal, read as the arm below reads one.
                None => {
                    self.note("literal outside the lexical space of its datatype");
                    return DataRange::exact(ValueSet::empty());
                }
                Some((w, true)) => Value::Str(w),
                // HermiT keeps the spelling and reads the type through its
                // own automaton (`datatypes::pattern_type`), so `up` holds
                // the spelling and the value, and `lo` nothing.
                Some((w, false)) => {
                    self.note("literal of a string datatype defined by a pattern");
                    let up = ValueSet::of_value(&Value::Str(lex.clone())).union(&ValueSet::of_value(&Value::Str(w)));
                    return DataRange::Sets { up, lo: ValueSet::empty() };
                }
            },
            Read::Value(_, v) => v,
            Read::IllTyped => {
                // OWL 2 DL bars the literal (Structural Specification,
                // Section 5.7). The RDF-Based Semantics reads it as denoting
                // no data value (Section 4.2), so it is the empty set: a data
                // assertion with it cannot hold, and an enumeration gains
                // nothing from it. Reported, so no answer is claimed complete.
                self.note("literal outside the lexical space of its datatype");
                return DataRange::exact(ValueSet::empty());
            }
            Read::Foreign => {
                self.note("datatype outside the OWL 2 datatype map");
                return DataRange::unknown();
            }
        };
        // `up` holds both readings, `lo` neither.
        let both = |up: ValueSet| DataRange::Sets { up, lo: ValueSet::empty() };
        match &v {
            Value::Xml(_) => {
                self.note("rdf:XMLLiteral value");
                return both(ValueSet::of_type(Dt::XmlLiteral));
            }
            Value::DateTime { .. } if hour_24(&lex) => {
                self.note("hour 24 in an xsd:dateTime literal");
                return both(ValueSet::of_type(Dt::DateTime));
            }
            Value::Str(t) | Value::Lang(t, _) if self.census.length_facets && t.chars().any(|c| c as u32 > 0xFFFF) => {
                self.note("length of a string with a character outside the Basic Multilingual Plane");
                return both(ValueSet::of_type(Dt::PlainLiteral));
            }
            Value::Hex(o) | Value::Base64(o) if self.census.shared_octets.contains(o) => {
                self.note("xsd:hexBinary and xsd:base64Binary values with the same octets");
                let pair = ValueSet::of_value(&Value::Hex(o.clone())).union(&ValueSet::of_value(&Value::Base64(o.clone())));
                return both(pair);
            }
            // HermiT reads every `xsd:base64Binary` constant as the
            // `xsd:hexBinary` value with its octets (HermiT 1.4.3 types the
            // value `HEX_BINARY` when it parses it), so the constant is in a
            // hexBinary range and in no base64Binary range there.
            Value::Base64(o) => {
                self.note("xsd:base64Binary constant");
                let pair = ValueSet::of_value(&Value::Hex(o.clone())).union(&ValueSet::of_value(&v));
                return both(pair);
            }
            Value::Double(0 | 0x8000_0000_0000_0000) if self.census.double_zeros => {
                self.note("xsd:double constants +0 and -0");
                let zeros = ValueSet::of_value(&Value::Double(0)).union(&ValueSet::of_value(&Value::Double(0x8000_0000_0000_0000)));
                return both(zeros);
            }
            _ => {}
        }
        // HermiT compares the target of a negative data assertion with a
        // constant by its spelling, so `lo` drops the value when it is
        // spelled another way anywhere; the same spelling still meets the
        // label's complement and clashes in `clash_dep`.
        if self.census.npa_targets.contains(term) && self.census.spellings.get(&v).is_some_and(|s| s.len() > 1) {
            self.note("negative data assertion on a value spelled two ways");
            return both(ValueSet::of_value(&v));
        }
        DataRange::exact(ValueSet::of_value(&v))
    }

    /// A data range (Section 7) as canonical text and its reading. Two
    /// spellings of one range give one text: facet values are written by
    /// value, operands are sorted, and a datatype definition is replaced by
    /// its range (Section 9.4).
    fn data_range(&mut self, node: &str) -> (String, crate::datatypes::DataRange) {
        if !node.starts_with("_:") {
            return self.data_range_of(node);
        }
        if !self.enter(node) {
            return (format!("?{node}"), crate::datatypes::DataRange::unknown());
        }
        let out = self.data_range_of(node);
        self.expanding.leave();
        out
    }

    fn data_range_of(&mut self, node: &str) -> (String, crate::datatypes::DataRange) {
        use crate::datatypes::{DataRange, Dt, Facet, Read, Restricted, ValueSet, read_literal, restrict, split_literal};
        if node.starts_with('<') {
            if let Some(d) = Dt::from_iri(node) {
                if d.by_pattern() {
                    // Read by the specification and by HermiT, which reads
                    // these types through its own automata (`pattern_type`).
                    let Restricted::Approx { up, lo, note } = restrict(d, &[]) else {
                        unreachable!("restrict reads a type defined by a pattern two ways")
                    };
                    self.note(note);
                    return (node.to_string(), DataRange::Sets { up, lo });
                }
                return (node.to_string(), DataRange::exact(ValueSet::of_type(d)));
            }
            if self.is_datatype(node)
                && let Some(def) = self.index.object(node, OWL_EQUIV_CLASS)
                && self.expanding.enter(node)
            {
                let out = self.data_range(&def);
                self.expanding.leave();
                return out;
            }
            self.note("datatype outside the OWL 2 datatype map");
            return (format!("?{node}"), DataRange::unknown());
        }
        if let Some(dt_node) = self.index.object(node, OWL_ON_DATATYPE) {
            let (base_text, base) = self.data_range(&dt_node);
            let mut facets: Vec<(Facet, crate::datatypes::Value)> = Vec::new();
            let mut unread = false;
            if let Some(head) = self.index.object(node, OWL_WITH_RESTRICTIONS) {
                for item in self.index.walk_list(&head) {
                    for (p, o) in self.index.by_subject.get(&item).cloned().unwrap_or_default() {
                        let (Some(f), Some((lex, ldt, lang))) = (Facet::from_iri(&p), split_literal(&o)) else {
                            unread = true;
                            continue;
                        };
                        match read_literal(&lex, ldt.as_deref(), lang.as_deref()) {
                            Read::Value(_, v) => facets.push((f, v)),
                            _ => unread = true,
                        }
                    }
                }
            }
            facets.sort();
            let shown: Vec<String> = facets.iter().map(|(f, v)| format!("{f:?}={v:?}")).collect();
            let text = format!("{base_text}[{}]", shown.join(","));
            let Some(dt) = Dt::from_iri(&dt_node) else {
                self.note("datatype outside the OWL 2 datatype map");
                return (text, DataRange::unknown());
            };
            if unread {
                self.note("facet value outside the facet space");
                return (text, DataRange::unknown());
            }
            let range = match restrict(dt, &facets) {
                Restricted::Exact(s) => DataRange::exact(s),
                Restricted::Approx { up, lo, note } => {
                    self.note(note);
                    DataRange::Sets { up, lo }
                }
                Restricted::Unknown(note) => {
                    self.note(note);
                    DataRange::unknown()
                }
            };
            // In every case checked HermiT found fewer values here than the
            // specification, never more (`LiteralCensus::whole_plain`), so a
            // clash the specification finds HermiT finds too. The reading
            // stays the specification's, and the note keeps the other
            // answers from being claimed complete.
            if self.census.whole_plain
                && facets.iter().any(|(f, _)| matches!(f, Facet::Pattern | Facet::LangRange))
                && (dt == Dt::String || dt == Dt::PlainLiteral || dt.by_pattern())
            {
                self.note("pattern or language range beside rdf:PlainLiteral");
            }
            // The base carries the pattern-type approximation, if any.
            return (text, DataRange::And(vec![base, range]));
        }
        if let Some(head) = self.index.object(node, OWL_ONE_OF) {
            let mut members = self.index.walk_list(&head);
            members.sort();
            members.dedup();
            let parts: Vec<DataRange> = members
                .iter()
                .map(|m| {
                    let id = self.constant(m);
                    self.data_ranges[&id].clone()
                })
                .collect();
            return (format!("{{{}}}", members.join(",")), DataRange::Or(parts));
        }
        if let Some(inner) = self.index.object(node, OWL_DATATYPE_COMPLEMENT_OF) {
            let (t, d) = self.data_range(&inner);
            return (format!("not({t})"), DataRange::Not(Box::new(d)));
        }
        for (pred, and) in [(OWL_INTERSECTION, true), (OWL_UNION, false)] {
            if let Some(head) = self.index.object(node, pred) {
                let mut parts: Vec<(String, DataRange)> =
                    self.index.walk_list(&head).iter().map(|m| self.data_range(m)).collect();
                parts.sort_by(|a, b| a.0.cmp(&b.0));
                parts.dedup_by(|a, b| a.0 == b.0);
                let names: Vec<&str> = parts.iter().map(|p| p.0.as_str()).collect();
                let text = format!("{}({})", if and { "and" } else { "or" }, names.join(","));
                let ds = parts.into_iter().map(|p| p.1).collect();
                return (text, if and { DataRange::And(ds) } else { DataRange::Or(ds) });
            }
        }
        self.note("datatype outside the OWL 2 datatype map");
        (format!("?{node}"), DataRange::unknown())
    }

    /// The filler of a data restriction: `Top` for `rdfs:Literal`, else the
    /// range's atom.
    fn data_filler(&mut self, node: &str) -> RawConcept {
        if node == RDFS_LITERAL {
            return RawConcept::Top;
        }
        // A complement is its operand's label negated, so a range and its
        // complement on one data node clash in `clash_dep` whatever the
        // range's reading, an unknown one included: nothing is in a set and
        // in its complement (design, "Data nodes").
        if node.starts_with("_:")
            && let Some(inner) = self.index.object(node, OWL_DATATYPE_COMPLEMENT_OF)
        {
            return RawConcept::Not(Box::new(self.data_filler(&inner)));
        }
        let (text, range) = self.data_range(node);
        let id = self.interner.intern(&format!("{{data:{text}}}"));
        self.data_ranges.entry(id).or_insert(range);
        RawConcept::Data(id)
    }

    /// A restriction on a data role (Section 8.4), as the concept it is on
    /// an object role, with a data range filler.
    fn data_restriction(&mut self, node: &str, p: u32) -> RawConcept {
        if let Some(f) = self.index.object(node, OWL_SOME_VALUES) {
            return RawConcept::Exists(p, Box::new(self.data_filler(&f)));
        }
        if let Some(f) = self.index.object(node, OWL_ALL_VALUES) {
            return RawConcept::ForAll(p, Box::new(self.data_filler(&f)));
        }
        if let Some(v) = self.index.object(node, OWL_HAS_VALUE) {
            if !v.starts_with('"') {
                return self.opaque_restriction(node);
            }
            return RawConcept::Exists(p, Box::new(RawConcept::Data(self.constant(&v))));
        }
        let filler = match self.index.object(node, OWL_ON_DATA_RANGE) {
            Some(d) => self.data_filler(&d),
            None => RawConcept::Top,
        };
        let card = |s: &Self, q: &str, u: &str| s.index.object(node, q).or_else(|| s.index.object(node, u)).and_then(|v| parse_card_value(&v));
        if let Some(n) = card(self, OWL_MIN_QCARD, OWL_MIN_CARD) {
            return RawConcept::MinCard(p, n, Box::new(filler));
        }
        if let Some(n) = card(self, OWL_MAX_QCARD, OWL_MAX_CARD) {
            return RawConcept::MaxCard(p, n, Box::new(filler));
        }
        if let Some(n) = card(self, OWL_EXACT_QCARD, OWL_EXACT_CARD) {
            return RawConcept::And(vec![
                RawConcept::MinCard(p, n, Box::new(filler.clone())),
                RawConcept::MaxCard(p, n, Box::new(filler)),
            ]);
        }
        self.unread_restriction(node)
    }

    /// The opaque atom for a restriction no branch above read. A cardinality
    /// whose number was not read is noted: without the note a bound past `u32`
    /// was dropped and the report still said `complete`.
    fn unread_restriction(&mut self, node: &str) -> RawConcept {
        let cards = [OWL_MIN_QCARD, OWL_MIN_CARD, OWL_MAX_QCARD, OWL_MAX_CARD, OWL_EXACT_QCARD, OWL_EXACT_CARD];
        if cards.iter().any(|p| self.index.object(node, p).is_some()) {
            self.note("cardinality restriction whose number could not be read");
        }
        self.opaque_restriction(node)
    }

    fn parse_restriction(&mut self, node: &str) -> RawConcept {
        // `owl:onProperties`: OWL 2 defines no n-ary datatype (Section 7),
        // so the restriction stays an opaque atom and is reported.
        if self.index.object(node, OWL_ON_PROPERTIES).is_some() {
            self.note("data restriction on several properties");
            return self.opaque_restriction(node);
        }
        let prop = match self.index.object(node, OWL_ON_PROPERTY) {
            Some(p) => self.role_of(&p),
            None => return self.opaque_restriction(node),
        };
        if self.data_roles.contains(&prop) {
            return self.data_restriction(node, prop);
        }

        // someValuesFrom → ∃R.C
        if let Some(filler) = self.index.object(node, OWL_SOME_VALUES) {
            return RawConcept::Exists(prop, Box::new(self.parse_class_expr(&filler)));
        }
        // allValuesFrom → ∀R.C
        if let Some(filler) = self.index.object(node, OWL_ALL_VALUES) {
            return RawConcept::ForAll(prop, Box::new(self.parse_class_expr(&filler)));
        }
        // hasValue → ∃R.{a}. A data role never reaches this, so a literal
        // here is the value of an object role, which is outside OWL 2 DL: it
        // stays an atom named after the literal, which is reported.
        if let Some(value) = self.index.object(node, OWL_HAS_VALUE) {
            let val_id = if value.starts_with('"') {
                self.interner.intern(&value)
            } else {
                self.nominal(&value)
            };
            return RawConcept::Exists(prop, Box::new(RawConcept::Named(val_id)));
        }
        // `owl:hasSelf true` → ∃R.Self. Only the literal OWL 2 maps
        // (`"true"^^xsd:boolean`, Mapping Table 13). Any other value stays an
        // opaque atom, which `owl2_dl` reports as outside OWL 2 DL and
        // `DlReasoner::unmodelled_by` lists.
        if let Some(value) = self.index.object(node, OWL_HAS_SELF) {
            if value == format!("\"true\"^^{XSD_BOOLEAN}") {
                self.self_restrictions = true;
                return RawConcept::SelfRole(prop);
            }
            return self.opaque_restriction(node);
        }

        // Qualified cardinality restrictions
        let on_class = self.index.object(node, OWL_ON_CLASS);
        let filler = match on_class {
            Some(ref cls) => self.parse_class_expr(cls),
            None => RawConcept::Top,
        };

        // minQualifiedCardinality / minCardinality → ≥n R.C
        if let Some(val) = self
            .index
            .object(node, OWL_MIN_QCARD)
            .or_else(|| self.index.object(node, OWL_MIN_CARD))
            && let Some(n) = parse_card_value(&val) {
                self.cardinalities.insert(node.to_string(), prop);
                return RawConcept::MinCard(prop, n, Box::new(filler));
            }
        // maxQualifiedCardinality / maxCardinality → ≤n R.C
        if let Some(val) = self
            .index
            .object(node, OWL_MAX_QCARD)
            .or_else(|| self.index.object(node, OWL_MAX_CARD))
            && let Some(n) = parse_card_value(&val) {
                self.cardinalities.insert(node.to_string(), prop);
                return RawConcept::MaxCard(prop, n, Box::new(filler));
            }
        // qualifiedCardinality / cardinality → ≥n R.C ⊓ ≤n R.C
        //
        // The qualified form was missing while min and max both had it, so an
        // `owl:qualifiedCardinality` restriction fell through to Top: no
        // successor was ever generated and nothing downstream of it could
        // clash. That is how hqdm.owl's `defined_relationship` reads as
        // satisfiable — its =1 member_of_kind successor, which rdfs:range and
        // owl:onClass place in two disjoint classes, was never created.
        if let Some(val) = self
            .index
            .object(node, OWL_EXACT_QCARD)
            .or_else(|| self.index.object(node, OWL_EXACT_CARD))
            && let Some(n) = parse_card_value(&val) {
                self.cardinalities.insert(node.to_string(), prop);
                return RawConcept::And(vec![
                    RawConcept::MinCard(prop, n, Box::new(filler.clone())),
                    RawConcept::MaxCard(prop, n, Box::new(filler)),
                ]);
            }

        // A cardinality whose literal does not parse, or anything else this
        // reader does not know.
        self.unread_restriction(node)
    }
}

/// Parse cardinality value from OWL literal (e.g., "2"^^<xsd:nonNegativeInteger>).
fn parse_card_value(literal: &str) -> Option<u32> {
    if let Some(rest) = literal.strip_prefix('"')
        && let Some(end) = rest.find('"')
    {
        return rest[..end].parse().ok();
    }
    literal.parse().ok()
}

/// One `owl:hasKey` axiom as read, before `DlReasoner::from_graph` decides
/// whether the tableau models it. See `Key`.
#[derive(Debug, Clone)]
pub(crate) struct ParsedKey {
    /// The key class, in negation normal form.
    pub(crate) class: Concept,
    /// The object properties, an inverse as its own role, sorted.
    pub(crate) roles: Vec<u32>,
    /// The data properties, sorted.
    pub(crate) data: Vec<u32>,
}

pub(crate) struct ParseResult {
    pub(crate) interner: Interner,
    /// The role of each object cardinality restriction read, one entry per
    /// restriction. `owl:FunctionalProperty` and `owl:InverseFunctionalProperty`
    /// are in `functional_roles` and `inv_functional_roles` instead.
    pub(crate) cardinality_roles: Vec<u32>,
    pub(crate) axioms: Vec<(Concept, Concept)>,
    pub(crate) named_classes: HashSet<u32>,
    pub(crate) thing_id: u32,
    pub(crate) nothing_id: u32,
    pub(crate) transitive_roles: HashSet<u32>,
    pub(crate) sub_to_super: HashMap<u32, HashSet<u32>>,
    pub(crate) disjoint_pairs: Vec<(Concept, Concept)>,
    pub(crate) inverse_roles: HashMap<u32, u32>,
    pub(crate) functional_roles: HashSet<u32>,
    pub(crate) inv_functional_roles: HashSet<u32>,
    /// rdfs:domain / rdfs:range, kept as ROLE METADATA rather than GCIs.
    /// Encoding them as axioms puts a non-atomic left-hand side into the GCI
    /// list, which lands a disjunction on every node and multiplies branching.
    pub(crate) role_domains: Vec<(u32, Concept)>,
    pub(crate) role_ranges: Vec<(u32, Concept)>,
    pub(crate) individual_types: HashMap<u32, HashSet<u32>>,
    /// Individuals typed directly by an ANONYMOUS class expression
    /// (`:a rdf:type [ owl:Restriction … ]`, an intersection/union/complement).
    /// These carry no named-class id, so they cannot live in `individual_types`,
    /// but the constraint they impose is real and an inconsistency arising from
    /// it must be found rather than silently dropped.
    pub(crate) individual_anon_types: HashMap<u32, Vec<Concept>>,
    pub(crate) role_assertions: Vec<(u32, u32, u32)>,
    /// Datatype-property assertions, for realization only; never tableau edges.
    pub(crate) data_assertions: Vec<(u32, u32, u32)>,
    /// Named class → the concept it is defined as being equivalent to.
    pub(crate) definitions: HashMap<u32, Concept>,
    /// Every individual, with the atom that stands for its nominal `{a}`:
    /// the members of an `owl:oneOf`, the values of an object `owl:hasValue`,
    /// the sides of an `owl:sameAs` or `owl:differentFrom`, and every
    /// individual of the ABox.
    pub(crate) nominals: std::collections::BTreeMap<u32, u32>,
    /// `owl:sameAs` between individuals, as pairs of individual ids.
    pub(crate) same_individuals: Vec<(u32, u32)>,
    /// `owl:differentFrom`, and each pair of an `owl:AllDifferent`.
    pub(crate) different_individuals: Vec<(u32, u32)>,
    /// How many `owl:differentFrom` statements, or `owl:AllDifferent` lists,
    /// say an individual differs from itself and nothing else. See
    /// `DlReasoner::constructs_not_modelled`.
    pub(crate) self_differences: u64,
    /// Whether any `∃R.Self` or `¬∃R.Self` was read. See `OwlParser`.
    pub(crate) self_restrictions: bool,
    /// Pairs of disjoint object properties, from `owl:propertyDisjointWith`
    /// and `owl:AllDisjointProperties`.
    pub(crate) disjoint_roles: Vec<(u32, u32)>,
    /// The asymmetric object properties. `ProcessedTBox::new` reads each `r`
    /// as the disjoint pair `(r, r⁻)`.
    pub(crate) asymmetric_roles: Vec<u32>,
    /// The `owl:hasKey` axioms read. See `ParsedKey`.
    pub(crate) keys: Vec<ParsedKey>,
    /// How many `owl:hasKey` axioms the graph has, read or not.
    pub(crate) key_axioms: u64,
    /// How many could not be read: an empty or malformed list, a literal
    /// member, a blank-node member that is not an inverse property, or
    /// `owl:topDataProperty`, which OWL 2 DL forbids here.
    pub(crate) keys_unreadable: u64,
    /// The property chains, `(members, head)`, sorted, as the ontology
    /// writes them. `ProcessedTBox::new` adds the inverse of each.
    pub(crate) chains: Vec<(Vec<u32>, u32)>,
    /// How many `owl:propertyChainAxiom` lists could not be read as a chain:
    /// empty, broken, or naming a literal or a data property.
    pub(crate) chains_unread: u64,
    /// Every data role (design, "Data properties").
    pub(crate) data_roles: HashSet<u32>,
    /// Each data range read, by the atom of its canonical text.
    pub(crate) data_ranges: BTreeMap<u32, crate::datatypes::DataRange>,
    /// `(subject, property, range of {v})` for each literal assertion on a
    /// data property as given, which the tableau plants as a data node.
    pub(crate) data_values: Vec<(u32, u32, u32)>,
    /// Pairs of disjoint data properties.
    pub(crate) data_disjoint: Vec<(u32, u32)>,
    /// The constructs read approximately or not at all, with their counts.
    pub(crate) data_notes: BTreeMap<&'static str, u64>,
}

/// The OWL parser's reading of a triple set, before `ProcessedTBox` absorbs it.
///
/// `onto_classify_el` normalises these axioms for EL completion rather than
/// writing a second RDF-to-DL reader: one parser means the tableau and the EL
/// saturation disagree only where their rules do, never where their reading
/// of `owl:Restriction` or `rdf:List` does.
pub(crate) fn parse_owl(triples: Vec<(String, String, String)>) -> ParseResult {
    OwlParser::new(triples).parse()
}

// ── Absorption ──────────────────────────────────────────────────────────

/// Rewrites a TBox so that as few axioms as possible sit on every node.
///
/// An inclusion whose left-hand side is not a single named class used to go
/// into the GCI list as `¬C ⊔ D`, and every GCI is added to EVERY node of every
/// tableau. Each one is a disjunction, so each one can double the branching of
/// the whole search. That is what kept three different inputs from terminating:
/// the four-nominal LUBM repro in `benchmark/reasoner/regressions/` (each
/// `C ≡ ∃worksFor.{d}` puts `∀worksFor.¬{d} ⊔ C` on every node), the ORE 2015 EL
/// files (thirty-odd `∃r.⊤ ⊑ C` axioms), and the canonical Pizza ontology,
/// whose defined classes (`CheeseyPizza ≡ Pizza ⊓ ∃hasTopping.CheeseTopping`)
/// each contribute one reverse half of that shape.
///
/// The rewrites are the standard ones (Horrocks, *Optimising Tableaux Decision
/// Procedures for Description Logics*, 1997; Hudek and Weddell, *Binary
/// Absorption in Tableaux-Based Reasoning for Description Logics*, 2006), and
/// each one replaces an axiom by axioms that ENTAIL it over the original names
/// and are entailed by it once the fresh names are read as the sub-expressions
/// they stand for. So a model of the rewritten TBox is a model of the original,
/// and every model of the original extends to one of the rewritten TBox: the
/// rewrite neither adds nor loses an entailment over the ontology's own names.
///
///   - `⊤ ⊑ D` is `D` on every node, with no disjunction.
///   - `∃r.⊤ ⊑ D` is a DOMAIN of `r`, applied when an `r` edge is made.
///   - `∃r.F ⊑ X`, with `F` a named class, is `F ⊑ ∀r⁻.X`: whatever is an
///     `r`-successor in `F` puts `X` on its predecessor. A complex `F` is first
///     named by a fresh atom.
///   - `A₁ ⊓ … ⊓ Aₙ ⊑ D` over named classes is a BINARY rule, fired only on a
///     node that already carries both conjuncts, chained through fresh atoms
///     when there are more than two.
///   - `¬A ⊓ C ⊑ D` is `C ⊑ A ⊔ D`, which moves the negation to where a
///     disjunction is only met on `C`-nodes.
///   - Anything else in a conjunctive left-hand side stays a disjunction, but
///     only on the nodes that carry the absorbed part, not on every node.
///
/// The fresh atoms are named `_:oo-absorb-N`, a blank-node label, so no output
/// that lists NAMED classes can ever report one.
struct Absorber<'a> {
    interner: &'a mut Interner,
    inverse: HashMap<u32, u32>,
    concept_defs: HashMap<u32, Vec<Concept>>,
    /// `a → [(b, D)]`: a node carrying both `a` and `b` gets `D`. Stored under
    /// both conjuncts, so whichever arrives second fires the rule.
    binary_defs: HashMap<u32, Vec<(u32, Concept)>>,
    gcis: Vec<Concept>,
    domains: Vec<(u32, Concept)>,
    /// One fresh atom per distinct `∃r.F` on a left-hand side, so the reverse
    /// halves of many definitions that share a restriction share its name.
    exists_names: HashMap<(u32, Concept), u32>,
    /// One fresh atom per distinct conjunction of named classes.
    and_names: HashMap<Vec<u32>, u32>,
    fresh: usize,
    /// The data roles, which have no inverse to absorb through.
    data_roles: HashSet<u32>,
}

impl<'a> Absorber<'a> {
    fn fresh_atom(&mut self) -> u32 {
        let id = self.interner.intern(&format!("_:oo-absorb-{}", self.fresh));
        self.fresh += 1;
        id
    }

    /// `r`'s inverse, minting one under the parser's naming scheme when the
    /// ontology has none.
    fn inverse_of(&mut self, r: u32) -> u32 {
        if let Some(&inv) = self.inverse.get(&r) {
            return inv;
        }
        if own_inverse(self.interner.resolve(r)) {
            self.inverse.insert(r, r);
            return r;
        }
        let name = minted_inverse_name(self.interner.resolve(r));
        let inv = self.interner.intern(&name);
        self.inverse.insert(r, inv);
        self.inverse.insert(inv, r);
        inv
    }

    fn add_def(&mut self, a: u32, d: Concept) {
        if d != Concept::Top {
            self.concept_defs.entry(a).or_default().push(d);
        }
    }

    fn universal(&mut self, d: Concept) {
        match d {
            Concept::Top => {}
            Concept::And(parts) => {
                for p in parts {
                    self.universal(p);
                }
            }
            other => self.gcis.push(other),
        }
    }

    /// The single atom that stands for `a₁ ⊓ … ⊓ aₙ`, wiring the binary rules
    /// that put it on exactly the nodes carrying every conjunct.
    fn conjunction(&mut self, mut atoms: Vec<u32>) -> u32 {
        atoms.sort_unstable();
        atoms.dedup();
        if atoms.len() == 1 {
            return atoms[0];
        }
        if let Some(&t) = self.and_names.get(&atoms) {
            return t;
        }
        let mut acc = atoms[0];
        for (i, &next) in atoms.iter().enumerate().skip(1) {
            let prefix = atoms[..=i].to_vec();
            let t = match self.and_names.get(&prefix) {
                Some(&t) => t,
                None => {
                    let t = self.fresh_atom();
                    self.binary_defs.entry(acc).or_default().push((next, Concept::Atom(t)));
                    self.binary_defs.entry(next).or_default().push((acc, Concept::Atom(t)));
                    self.and_names.insert(prefix, t);
                    t
                }
            };
            acc = t;
        }
        acc
    }

    /// The atom `X` with `∃r.F ⊑ X`, wired so that `X` lands on every node that
    /// has an `r`-successor in `F`.
    fn exists_name(&mut self, r: u32, f: Concept) -> u32 {
        if let Some(&x) = self.exists_names.get(&(r, f.clone())) {
            return x;
        }
        let x = self.fresh_atom();
        self.exists_names.insert((r, f.clone()), x);
        // A data role has no inverse to absorb through. `∃p.F ⊑ X` is
        // `⊤ ⊑ X ⊔ ∀p.¬F`, which a node with no `p` value meets, so it is the
        // domain `X ⊔ ∀p.¬F`, which `add_role_edge` puts on each node with a
        // `p` edge. With `F = ⊤` it is the domain `X`, as for any role.
        if self.data_roles.contains(&r) {
            let d = match f {
                Concept::Top => Concept::Atom(x),
                other => disjunction(vec![Concept::Atom(x), Concept::ForAll(r, Box::new(other.negate()))]),
            };
            self.domains.push((r, d));
            return x;
        }
        match f {
            Concept::Top => self.domains.push((r, Concept::Atom(x))),
            Concept::Atom(c) => {
                let inv = self.inverse_of(r);
                self.add_def(c, Concept::ForAll(inv, Box::new(Concept::Atom(x))));
            }
            other => {
                let y = self.fresh_atom();
                self.absorb(other, Concept::Atom(y));
                let inv = self.inverse_of(r);
                self.add_def(y, Concept::ForAll(inv, Box::new(Concept::Atom(x))));
            }
        }
        x
    }

    fn absorb(&mut self, sub: Concept, sup: Concept) {
        if sup == Concept::Top {
            return;
        }
        let mut parts: Vec<Concept> = Vec::new();
        let mut stack = vec![sub];
        while let Some(c) = stack.pop() {
            match c {
                Concept::And(cs) => stack.extend(cs),
                other => parts.push(other),
            }
        }
        let mut atoms: Vec<u32> = Vec::new();
        let mut rest: Vec<Concept> = Vec::new();
        let mut moved: Vec<Concept> = Vec::new();
        for part in parts {
            match part {
                Concept::Top => {}
                // `⊥ ⊓ … ⊑ D` holds of nothing and constrains nothing.
                Concept::Bottom => return,
                Concept::Atom(a) => atoms.push(a),
                Concept::NegAtom(a) => moved.push(Concept::Atom(a)),
                Concept::Exists(r, f) | Concept::MinCard(r, 1, f) => {
                    let x = self.exists_name(r, *f);
                    atoms.push(x);
                }
                other => rest.push(other),
            }
        }
        let rhs = if moved.is_empty() {
            sup
        } else {
            moved.push(sup);
            disjunction(moved)
        };
        if !rest.is_empty() {
            let unabsorbed = if rest.len() == 1 { rest.remove(0) } else { Concept::And(rest) };
            let body = disjunction(vec![unabsorbed.negate(), rhs]);
            if atoms.is_empty() {
                self.gcis.push(body);
            } else {
                let t = self.conjunction(atoms);
                self.add_def(t, body);
            }
            return;
        }
        if atoms.is_empty() {
            self.universal(rhs);
        } else {
            let t = self.conjunction(atoms);
            self.add_def(t, rhs);
        }
    }
}

/// The conjuncts of `c`, with nested conjunctions flattened.
fn conjuncts(c: &Concept) -> Vec<Concept> {
    let mut out = Vec::new();
    let mut stack = vec![c.clone()];
    while let Some(x) = stack.pop() {
        match x {
            Concept::And(cs) => stack.extend(cs),
            other => out.push(other),
        }
    }
    out
}

/// The most left-hand-side cases one conjunction may be split into by
/// distributing its unions. Past this the axiom stays whole.
const MAX_DISTRIBUTED_CASES: usize = 32;

/// The steps the datatype checker may take on one question before it answers
/// `Unknown`. A backtracking search over values that a clique matching did not
/// settle is rare; this bounds the one that would not end.
const DATA_ALLOWANCE: u64 = 100_000;

/// The entries `ProcessedTBox::data_set_cache` holds before it is cleared.
const DATA_CACHE: usize = 4096;

/// Whether the conjunction `c` has a union among its conjuncts and few enough
/// cases that distributing all of them stays small.
fn distributable(c: &Concept) -> bool {
    let mut cases = 1usize;
    let mut any = false;
    for part in conjuncts(c) {
        if let Concept::Or(ds) = &part {
            if ds.is_empty() {
                return false;
            }
            any = true;
            cases = cases.saturating_mul(ds.len());
        }
    }
    any && cases <= MAX_DISTRIBUTED_CASES
}

/// `A ⊓ (B₁ ⊔ … ⊔ Bₙ)` as the cases `A ⊓ B₁`, …, `A ⊓ Bₙ`, splitting on its
/// first union. `(A ⊓ (B₁ ⊔ B₂)) ⊑ D` holds exactly when `A ⊓ B₁ ⊑ D` and
/// `A ⊓ B₂ ⊑ D` do, and each case can absorb into a binary rule on its named
/// conjuncts instead of leaving `¬A ⊔ D ⊔ (¬B₁ ⊓ ¬B₂)` on every `A` node.
fn distribute_first_union(c: &Concept) -> Vec<Concept> {
    let parts = conjuncts(c);
    let Some(at) = parts.iter().position(|p| matches!(p, Concept::Or(ds) if !ds.is_empty())) else {
        return vec![c.clone()];
    };
    let Concept::Or(ds) = &parts[at] else { unreachable!() };
    ds.iter()
        .map(|d| {
            let mut case = parts.clone();
            case[at] = d.clone();
            Concept::And(case)
        })
        .collect()
}

/// Whether `c` mentions one of the `atoms`, positively or negated.
fn concept_mentions_any(c: &Concept, atoms: &HashSet<u32>) -> bool {
    match c {
        Concept::Top | Concept::Bottom => false,
        Concept::Atom(a) | Concept::NegAtom(a) => atoms.contains(a),
        Concept::And(cs) | Concept::Or(cs) => cs.iter().any(|x| concept_mentions_any(x, atoms)),
        Concept::Exists(_, f)
        | Concept::ForAll(_, f)
        | Concept::MinCard(_, _, f)
        | Concept::MaxCard(_, _, f)
        | Concept::ForAllPath(_, _, f) => concept_mentions_any(f, atoms),
        Concept::SelfRole(_) | Concept::NotSelfRole(_) | Concept::DataRange(_) => false,
    }
}

/// Whether `c` uses `∃r.Self` or `¬∃r.Self` anywhere.
pub(crate) fn concept_mentions_self(c: &Concept) -> bool {
    match c {
        Concept::SelfRole(_) | Concept::NotSelfRole(_) => true,
        Concept::And(cs) | Concept::Or(cs) => cs.iter().any(concept_mentions_self),
        Concept::Exists(_, f)
        | Concept::ForAll(_, f)
        | Concept::MinCard(_, _, f)
        | Concept::MaxCard(_, _, f)
        | Concept::ForAllPath(_, _, f) => concept_mentions_self(f),
        Concept::Top | Concept::Bottom | Concept::Atom(_) | Concept::NegAtom(_) | Concept::DataRange(_) => false,
    }
}

/// Whether `c` uses a data range or a restriction on a data role.
pub(crate) fn concept_mentions_data(c: &Concept, data_roles: &HashSet<u32>) -> bool {
    match c {
        Concept::DataRange(_) => true,
        Concept::And(cs) | Concept::Or(cs) => cs.iter().any(|x| concept_mentions_data(x, data_roles)),
        Concept::Exists(r, f) | Concept::ForAll(r, f) | Concept::MinCard(r, _, f) | Concept::MaxCard(r, _, f) => {
            data_roles.contains(r) || concept_mentions_data(f, data_roles)
        }
        Concept::ForAllPath(_, _, f) => concept_mentions_data(f, data_roles),
        Concept::Top | Concept::Bottom | Concept::Atom(_) | Concept::NegAtom(_) | Concept::SelfRole(_) | Concept::NotSelfRole(_) => false,
    }
}

/// The atoms of `among` that `c` mentions, added to `out`.
fn collect_atoms_among(c: &Concept, among: &HashSet<u32>, out: &mut HashSet<u32>) {
    match c {
        Concept::Top | Concept::Bottom => {}
        Concept::Atom(a) | Concept::NegAtom(a) => {
            if among.contains(a) {
                out.insert(*a);
            }
        }
        Concept::And(cs) | Concept::Or(cs) => {
            for x in cs {
                collect_atoms_among(x, among, out);
            }
        }
        Concept::Exists(_, f)
        | Concept::ForAll(_, f)
        | Concept::MinCard(_, _, f)
        | Concept::MaxCard(_, _, f)
        | Concept::ForAllPath(_, _, f) => collect_atoms_among(f, among, out),
        Concept::SelfRole(_) | Concept::NotSelfRole(_) | Concept::DataRange(_) => {}
    }
}

/// Every role a concept mentions.
fn collect_roles(c: &Concept, out: &mut BTreeSet<u32>) {
    match c {
        Concept::Top | Concept::Bottom | Concept::Atom(_) | Concept::NegAtom(_) => {}
        Concept::And(cs) | Concept::Or(cs) => {
            for x in cs {
                collect_roles(x, out);
            }
        }
        Concept::Exists(r, f) | Concept::ForAll(r, f) => {
            out.insert(*r);
            collect_roles(f, out);
        }
        Concept::MinCard(r, _, f) | Concept::MaxCard(r, _, f) => {
            out.insert(*r);
            collect_roles(f, out);
        }
        Concept::SelfRole(r) | Concept::NotSelfRole(r) => {
            out.insert(*r);
        }
        // The automaton index is not a role.
        Concept::ForAllPath(_, _, f) => collect_roles(f, out),
        Concept::DataRange(_) => {}
    }
}

/// `C₁ ⊔ … ⊔ Cₙ`, flattened, with `⊥` dropped and `⊤` absorbing the rest.
fn disjunction(cs: Vec<Concept>) -> Concept {
    let mut out: Vec<Concept> = Vec::new();
    let mut stack = cs;
    while let Some(c) = stack.pop() {
        match c {
            Concept::Or(inner) => stack.extend(inner),
            Concept::Bottom => {}
            Concept::Top => return Concept::Top,
            other => out.push(other),
        }
    }
    out.sort();
    out.dedup();
    match out.len() {
        0 => Concept::Bottom,
        1 => out.remove(0),
        _ => Concept::Or(out),
    }
}

// ── Processed TBox ──────────────────────────────────────────────────────

/// One `owl:hasKey` axiom the key rule applies (OWL 2 Direct Semantics,
/// Section 2.3.5): two named elements of `class` that share a named value on
/// every property in `roles` and a value on every property in `data` are one
/// element. `DlReasoner::from_graph` keeps only the keys the rule decides
/// exactly: `class` is `Top`, `Atom(A)` or `NegAtom(A)`, and every role is
/// simple, not universal and not empty.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Key {
    class: Concept,
    roles: Vec<u32>,
    data: Vec<u32>,
}

#[derive(Clone)]
struct ProcessedTBox {
    /// Atomic LHS definitions: when Atom(A) appears, add these concepts.
    concept_defs: HashMap<u32, Vec<Concept>>,
    /// General Concept Inclusions for complex LHS: ¬C ⊔ D.
    gcis: Vec<Concept>,
    /// Binary absorption rules: `a → [(b, D)]` puts `D` on a node carrying
    /// both `a` and `b`. See `Absorber`.
    binary_defs: HashMap<u32, Vec<(u32, Concept)>>,
    /// Disjointness pairs.
    disjoint_pairs: Vec<(Concept, Concept)>,
    /// `a` → every atom `b` with `a ⊓ b ⊑ ⊥` as an absorbed binary rule,
    /// sorted. Two nodes carrying `a` and `b` can never be one element.
    exclusive_atoms: HashMap<u32, Vec<u32>>,
    /// Role hierarchy: super-role → every sub-role, transitively.
    super_to_sub: HashMap<u32, HashSet<u32>>,
    /// `r` → every transitive role `t` with `t ⊑* r`, `r` itself included
    /// when it is transitive, sorted. This is what the ∀+ rule reads: a
    /// `∀r.C` on a node puts `∀t.C` on each of its `t`-neighbours, because a
    /// chain of `t` edges is a `t` edge and so an `r` edge.
    trans_sub_roles: HashMap<u32, Vec<u32>>,
    /// Inverse role mapping (bidirectional): R → R⁻ and R⁻ → R.
    inverse_roles: HashMap<u32, u32>,
    /// Transitive closure of asserted Atom ⊑ Atom subsumption, used to decide
    /// cardinality clashes whose fillers are related by subsumption rather than
    /// syntactically equal.
    class_closure: HashMap<u32, HashSet<u32>>,
    /// Effective rdfs:domain per role, super-role constraints already folded in.
    /// Applied to the SOURCE node when an edge is created.
    role_domain: HashMap<u32, Vec<Concept>>,
    /// Effective rdfs:range per role, likewise. Applied to the TARGET node.
    role_range: HashMap<u32, Vec<Concept>>,
    /// The roles no pair of elements is in: `owl:bottomObjectProperty`,
    /// `owl:bottomDataProperty`, every sub-role of either and their inverses.
    /// An edge on one is a contradiction, so `∃e.C` and `≥n e.C` with `n ≥ 1`
    /// are `⊥`, and `∀e.C` and `≤n e.C` hold of everything.
    empty_roles: HashSet<u32>,
    /// The roles every pair of elements is in: `owl:topObjectProperty`, every
    /// super-role of it and their inverses. `∀u.C` puts `C` on every element,
    /// not only on the successors (see `Tableau::universals`). `∃u.C` and
    /// `≥n u.C` are met by successors like any role's, since a successor is an
    /// element and every element is a `u`-successor.
    universal_roles: HashSet<u32>,
    /// Whether an axiom uses a universal role. Then a class is satisfiable
    /// only together with the individuals: `∃u.C ⊑ D` makes every individual a
    /// `D` once anything is a `C`. See `DlReasoner::abox_in_every_test`.
    universal_in_tbox: bool,
    /// The `≤n u.C` with `n ≥ 1` on a universal role. They bound the `C`s in
    /// the whole domain, and the ≤-rule counts a node's neighbours, so they
    /// are applied only in part and are reported as not modelled. `≤0 u.C` is
    /// `∀u.¬C`.
    universal_counts: BTreeSet<Concept>,
    /// The atoms that stand for nominals `{a}`, one per individual. See
    /// `nominal_name`.
    nominals: HashSet<u32>,
    /// Whether a nominal can be on a node other than its individual's: a
    /// concept or an equality between individuals uses one. Then the
    /// tableau is the SHOIQ one of Horrocks and Sattler (JAR 39, 2007): the
    /// o-rule merges two nodes carrying one nominal, the NN-rule fixes the
    /// number of blockable predecessors of a nominal node a `≤` bound
    /// counts, and only blockable nodes block or are blocked. Without one no
    /// rule of it can fire, and the tableau is the SHIQ one it always was.
    nominals_in_play: bool,
    /// Whether any rule of `Tableau::edge_clash` can fire: a self restriction
    /// was read or two roles are disjoint. Set by `DlReasoner::from_graph`.
    /// Without one, `clash` never walks the edges.
    edge_constraints: bool,
    /// Pairs of disjoint roles, an asymmetric `r` as `(r, r⁻)`. Read by
    /// `Tableau::edge_clash`.
    disjoint_roles: Vec<(u32, u32)>,
    /// For each role, the pairs of `disjoint_roles` an edge on it can bear
    /// on: those with a role, or the inverse of one, at or above it. So
    /// `Tableau::edge_clash` looks up each stored edge's role instead of
    /// trying every pair on every edge.
    disjoint_by_role: HashMap<u32, Vec<(u32, u32)>>,
    /// The `owl:hasKey` axioms the key rule applies. Set by
    /// `DlReasoner::from_graph`. See `Key` and `Tableau::apply_key_rule`.
    keys: Vec<Key>,
    /// The nominal atoms of the individuals written as IRIs. Only these are
    /// in NAMED (OWL 2 Direct Semantics, Section 2.2), so only a node
    /// carrying one is bound by a key. A blank-node individual has a nominal
    /// too, and is not here.
    named_nominals: HashSet<u32>,
    /// The data roles (design, "Data properties"). An edge on one leads to a
    /// data node, which `Tableau::create_data_node` makes.
    data_roles: HashSet<u32>,
    /// Pairs of disjoint data properties: on one subject, every value of the
    /// first differs from every value of the second.
    data_disjoint: Vec<(u32, u32)>,
    /// For each data range atom, the set a positive label names (`up`) and
    /// the set a negative one names (the complement of `lo`), so the tableau
    /// never reads past an approximation (design, "Rules").
    data_sets: HashMap<u32, (ValueSet, ValueSet)>,
    /// Whether the datatype clash can fire: a data range or a disjointness of
    /// data properties was read. Set by `DlReasoner::from_graph`. Without
    /// one, `clash` never calls `data_clash`.
    data_in_play: bool,
    /// The set each sorted list of data range labels names, shared by every
    /// tableau of a reasoner: the set is a function of the labels, and the
    /// clash asks for it on every turn of the fixpoint. Cleared when it
    /// reaches `DATA_CACHE` entries.
    data_set_cache: Arc<Mutex<HashMap<Vec<DRange>, ValueSet>>>,
    /// Whether the parser read a property chain, used or not. `emit`
    /// refuses a model certificate then.
    chains_used: bool,
    /// The roles at or above the head of a chain with two members or more,
    /// with their inverses, other than the universal roles. None of them is
    /// simple (OWL 2 Structural Specification, Section 11.1).
    chain_roles: HashSet<u32>,
    /// The automata of the role inclusions (`crate::role_automata`), and
    /// the automaton of each role in `chain_roles`. Empty when the ontology
    /// has no chain, or when `chain_fallback` says why none was built.
    automata: Vec<crate::role_automata::Automaton>,
    automaton_of: HashMap<u32, u32>,
    /// Why no automaton was built, when none was. The chains are then left
    /// out and `DlReasoner::constructs_not_modelled` lists them.
    chain_fallback: Option<crate::role_automata::Refusal>,
}

/// Role-level axioms, grouped so `ProcessedTBox::new` keeps a workable
/// argument count as more role metadata (domains, ranges) is absorbed out of
/// the GCI list.
struct RoleAxioms<'a> {
    transitive_roles: HashSet<u32>,
    sub_to_super: &'a HashMap<u32, HashSet<u32>>,
    inverse_roles: HashMap<u32, u32>,
    functional_roles: &'a HashSet<u32>,
    inv_functional_roles: &'a HashSet<u32>,
    role_domains: &'a [(u32, Concept)],
    role_ranges: &'a [(u32, Concept)],
    disjoint_roles: &'a [(u32, u32)],
    asymmetric_roles: &'a [u32],
    /// The data roles: no inverse is minted for one, and absorption reads
    /// `∃p.F` on the left of an axiom as a domain.
    data_roles: &'a HashSet<u32>,
    chains: &'a [(Vec<u32>, u32)],
    /// The object properties of every `owl:hasKey` axiom read, each of which
    /// gets an inverse.
    key_roles: &'a [u32],
}

impl ProcessedTBox {
    fn new(
        axioms: &[(Concept, Concept)],
        disjoint_pairs: &[(Concept, Concept)],
        roles: RoleAxioms<'_>,
        interner: &mut Interner,
    ) -> Self {
        let RoleAxioms {
            mut transitive_roles,
            sub_to_super,
            inverse_roles,
            functional_roles,
            inv_functional_roles,
            role_domains,
            role_ranges,
            disjoint_roles,
            asymmetric_roles,
            data_roles,
            chains,
            key_roles,
        } = roles;
        // ── GCI absorption ──────────────────────────────────────────────
        //
        // An axiom with a non-atomic left-hand side becomes ¬sub ⊔ sup and is
        // added to EVERY node, so each one doubles the branching factor of the
        // whole tableau. Two standard rewrites turn most of them into atomic
        // left-hand sides, which absorb into concept_defs and fire only when
        // the class actually appears in a label:
        //
        //   (C₁ ⊔ C₂) ⊑ D   ==>   C₁ ⊑ D  and  C₂ ⊑ D
        //   C ⊑ (D₁ ⊓ D₂)   ==>   C ⊑ D₁  and  C ⊑ D₂
        //
        // The first is what hqdm.owl needs: `abstract_object ≡ class ⊔
        // relationship` produces a disjunctive left-hand side that kept the
        // whole ontology undecidable within budget.
        //
        // The first applies inside a conjunction too, `A ⊓ (C₁ ⊔ C₂) ⊑ D`
        // into `A ⊓ C₁ ⊑ D` and `A ⊓ C₂ ⊑ D`, while the cases stay few. Left
        // whole, the axiom absorbs into `A` as `D ⊔ (¬C₁ ⊓ ¬C₂)`, a choice on
        // every `A` node that tries `D` first. Pizza's `Country ≡
        // DomainConcept ⊓ {America, England, France, Germany, Italy}` put
        // that choice on every `DomainConcept` node, each of which first
        // became a `Country`, then one of the five countries through the
        // o-rule, and clashed back.
        let mut work: Vec<(Concept, Concept)> = axioms.to_vec();
        let mut absorbed: Vec<(Concept, Concept)> = Vec::new();
        let mut guard = 0usize;
        while let Some((sub, sup)) = work.pop() {
            guard += 1;
            if guard > 100_000 {
                absorbed.push((sub, sup));
                continue;
            }
            match (&sub, &sup) {
                (Concept::Or(parts), _) if !parts.is_empty() => {
                    for part in parts {
                        work.push((part.clone(), sup.clone()));
                    }
                }
                (_, Concept::And(parts)) if !parts.is_empty() => {
                    for part in parts {
                        work.push((sub.clone(), part.clone()));
                    }
                }
                (Concept::And(_), _) if distributable(&sub) => {
                    for case in distribute_first_union(&sub) {
                        work.push((case, sup.clone()));
                    }
                }
                _ => absorbed.push((sub, sup)),
            }
        }
        let axioms: &[(Concept, Concept)] = &absorbed;
        let bottom_roles: Vec<u32> = [OWL_BOTTOM_OBJECT, OWL_BOTTOM_DATA]
            .iter()
            .filter_map(|iri| interner.to_id.get(*iri).copied())
            .collect();
        let top_role: Option<u32> = interner.to_id.get(OWL_TOP_OBJECT).copied();

        let mut absorber = Absorber {
            interner,
            inverse: inverse_roles,
            concept_defs: HashMap::new(),
            binary_defs: HashMap::new(),
            gcis: Vec::new(),
            domains: Vec::new(),
            exists_names: HashMap::new(),
            and_names: HashMap::new(),
            fresh: 0,
            data_roles: data_roles.clone(),
        };
        for (sub, sup) in axioms {
            absorber.absorb(sub.clone(), sup.clone());
        }
        // `A disjointWith B` is `A ⊓ B ⊑ ⊥`, and absorbed as such it is a binary
        // rule that puts `⊥` on a node the moment both labels meet there. The
        // list `disjoint_pairs` is still checked, but only once a branch has
        // otherwise finished expanding, so a ≤-merge that fused two disjoint
        // successors went on expanding everything below them, further merges
        // included, before the clash was seen. On Pizza that is every
        // `X ⊑ InterestingPizza` test, which has to rule out every way of
        // merging four or five pairwise-disjoint toppings down to two.
        for (a, b) in disjoint_pairs {
            absorber.absorb(Concept::And(vec![a.clone(), b.clone()]), Concept::Bottom);
        }

        // Functional properties: R functional → every node gets ≤1 R.⊤
        for &role in functional_roles {
            absorber.gcis.push(Concept::MaxCard(role, 1, Box::new(Concept::Top)));
        }

        // A `∀r⁻` that absorption put on a node reaches its `r`-predecessors
        // through the stored inverse edge `add_role_edge` writes, and through
        // sub-roles of `r⁻`. So once any inverse is in play, every role the TBox
        // names needs one, or an edge on a sub-role of `r` would have no
        // inverse edge for the `∀` to follow.
        let mut roles_named: BTreeSet<u32> = BTreeSet::new();
        for (&sub, sups) in sub_to_super {
            roles_named.insert(sub);
            roles_named.extend(sups.iter().copied());
        }
        roles_named.extend(transitive_roles.iter().copied());
        roles_named.extend(functional_roles.iter().copied());
        roles_named.extend(inv_functional_roles.iter().copied());
        roles_named.extend(role_domains.iter().map(|(r, _)| *r));
        roles_named.extend(role_ranges.iter().map(|(r, _)| *r));
        for (sub, sup) in axioms {
            collect_roles(sub, &mut roles_named);
            collect_roles(sup, &mut roles_named);
        }
        for (a, b) in disjoint_pairs {
            collect_roles(a, &mut roles_named);
            collect_roles(b, &mut roles_named);
        }
        for &(a, b) in disjoint_roles {
            roles_named.insert(a);
            roles_named.insert(b);
        }
        roles_named.extend(asymmetric_roles.iter().copied());
        // A key on `r` reads the values of a node through `successors`, which
        // sees an assertion written from the value's side only as the mirror
        // edge `add_role_edge` stores for a role with an inverse. So every
        // key role has one.
        roles_named.extend(key_roles.iter().copied());
        for (w, h) in chains {
            roles_named.extend(w.iter().copied());
            roles_named.insert(*h);
        }
        for r in roles_named {
            if !data_roles.contains(&r) {
                absorber.inverse_of(r);
            }
        }

        // Inverse-functional: R inv-functional → ≤1 R⁻.⊤. Every role now has
        // an inverse, so this no longer depends on the ontology naming one;
        // before, an inverse-functional property with no declared inverse was
        // silently unconstrained.
        for &role in inv_functional_roles {
            let inv = absorber.inverse_of(role);
            absorber.gcis.push(Concept::MaxCard(inv, 1, Box::new(Concept::Top)));
        }

        // `Asymmetric(r)` is `Disjoint(r, r⁻)` (SROIQ; Horrocks, Kutz and
        // Sattler, KR 2006): no pair is in `r` both ways, a loop included.
        let mut disjoint_roles: Vec<(u32, u32)> = disjoint_roles.to_vec();
        for &r in asymmetric_roles {
            disjoint_roles.push((r, absorber.inverse_of(r)));
        }
        disjoint_roles.sort_unstable();
        disjoint_roles.dedup();

        let Absorber { inverse: inverse_roles, concept_defs, binary_defs, mut gcis, domains, .. } =
            absorber;

        // `a ⊓ b ⊑ ⊥` is absorbed as a binary rule `(a, b) → t` with `t ⊑ ⊥`,
        // which is how every `owl:disjointWith` arrives. Read back as a map
        // from each atom to the atoms it excludes, both directions, because a
        // binary rule is stored under both of its conjuncts.
        let mut exclusive_atoms: HashMap<u32, Vec<u32>> = HashMap::new();
        for (&a, rules) in &binary_defs {
            for (b, d) in rules {
                if let Concept::Atom(t) = d
                    && concept_defs.get(t).is_some_and(|ds| ds.contains(&Concept::Bottom))
                {
                    exclusive_atoms.entry(a).or_default().push(*b);
                }
            }
        }
        for v in exclusive_atoms.values_mut() {
            v.sort_unstable();
            v.dedup();
        }

        // The role hierarchy, closed under inverses (`r ⊑ s` gives `r⁻ ⊑ s⁻`)
        // and then transitively, which is what `successors` and the domain
        // and range folds below both need.
        let mut direct_roles: HashMap<u32, HashSet<u32>> = sub_to_super.clone();
        // A one-member chain `( r )` under `t` says what `r ⊑ t` says, and
        // HermiT reads it so. OWL 2 DL has no such chain, so `owl2_dl` puts
        // the ontology outside OWL 2 DL as well.
        for (w, h) in chains {
            if let [r] = w.as_slice()
                && r != h
            {
                direct_roles.entry(*r).or_default().insert(*h);
            }
        }
        let pairs: Vec<(u32, u32)> = direct_roles
            .iter()
            .flat_map(|(sub, sups)| sups.iter().map(move |sup| (*sub, *sup)))
            .collect();
        for (sub, sup) in pairs {
            if let (Some(&si), Some(&pi)) = (inverse_roles.get(&sub), inverse_roles.get(&sup))
                && si != pi
            {
                direct_roles.entry(si).or_default().insert(pi);
            }
        }
        for &r in transitive_roles.clone().iter() {
            if let Some(&inv) = inverse_roles.get(&r) {
                transitive_roles.insert(inv);
            }
        }
        let mut super_of: HashMap<u32, HashSet<u32>> = HashMap::new();
        for (&sub, sups) in &direct_roles {
            let mut seen: HashSet<u32> = HashSet::new();
            let mut stack: Vec<u32> = sups.iter().copied().collect();
            while let Some(x) = stack.pop() {
                if seen.insert(x)
                    && let Some(next) = direct_roles.get(&x)
                {
                    stack.extend(next.iter().copied());
                }
            }
            seen.remove(&sub);
            super_of.insert(sub, seen);
        }
        let mut super_to_sub_map: HashMap<u32, HashSet<u32>> = HashMap::new();
        for (&sub, sups) in &super_of {
            for &sup in sups {
                super_to_sub_map.entry(sup).or_default().insert(sub);
            }
        }
        let mut empty_roles: HashSet<u32> = HashSet::new();
        for &b in &bottom_roles {
            empty_roles.insert(b);
            empty_roles.extend(super_to_sub_map.get(&b).into_iter().flatten().copied());
        }
        let inverses: Vec<u32> =
            empty_roles.iter().filter_map(|r| inverse_roles.get(r).copied()).collect();
        empty_roles.extend(inverses);
        let mut universal_roles: HashSet<u32> = HashSet::new();
        if let Some(u) = top_role {
            universal_roles.insert(u);
            universal_roles.extend(super_of.get(&u).into_iter().flatten().copied());
        }
        let inverses: Vec<u32> =
            universal_roles.iter().filter_map(|r| inverse_roles.get(r).copied()).collect();
        universal_roles.extend(inverses);
        let mut trans_sub_roles: HashMap<u32, Vec<u32>> = HashMap::new();
        for &t in &transitive_roles {
            trans_sub_roles.entry(t).or_default().push(t);
            for &sup in super_of.get(&t).into_iter().flatten() {
                trans_sub_roles.entry(sup).or_default().push(t);
            }
        }
        for v in trans_sub_roles.values_mut() {
            v.sort_unstable();
            v.dedup();
        }

        // Transitive closure of asserted Atom ⊑ Atom subsumption. Needed because a
        // cardinality bound stated on a superclass constrains its subclasses too,
        // which a syntactic filler comparison cannot see.
        let mut direct: HashMap<u32, HashSet<u32>> = HashMap::new();
        for (sub, sup) in axioms {
            if let (Concept::Atom(a), Concept::Atom(b)) = (sub, sup)
                && a != b
            {
                direct.entry(*a).or_default().insert(*b);
            }
        }
        let mut class_closure: HashMap<u32, HashSet<u32>> = HashMap::new();
        for sub in direct.keys().copied().collect::<Vec<_>>() {
            let mut seen: HashSet<u32> = HashSet::new();
            let mut stack: Vec<u32> = direct
                .get(&sub)
                .map(|v| v.iter().copied().collect())
                .unwrap_or_default();
            while let Some(x) = stack.pop() {
                if seen.insert(x)
                    && let Some(next) = direct.get(&x)
                {
                    stack.extend(next.iter().copied());
                }
            }
            class_closure.insert(sub, seen);
        }

        // Domain and range are role metadata, applied when an edge is created,
        // NOT axioms. As GCIs they are `∃p.⊤ ⊑ D` and `⊤ ⊑ ∀p.R`, both with a
        // non-atomic left-hand side, so both land a disjunction on every node
        // and branching grows with the number of property declarations. hqdm.owl
        // alone carries 525 of them.
        //
        // A constraint on a super-role binds its sub-roles, so each role's list
        // is closed over its transitive super-roles once, here, rather than
        // walked on every edge.
        let fold = |src: &[(u32, Concept)]| -> HashMap<u32, Vec<Concept>> {
            let mut direct: HashMap<u32, Vec<Concept>> = HashMap::new();
            for (r, c) in src {
                direct.entry(*r).or_default().push(c.clone());
            }
            let mut out = direct.clone();
            for (role, sups) in &super_of {
                for sup in sups {
                    if let Some(cs) = direct.get(sup) {
                        out.entry(*role).or_default().extend(cs.iter().cloned());
                    }
                }
            }
            for v in out.values_mut() {
                v.sort();
                v.dedup();
            }
            out
        };
        let mut all_domains: Vec<(u32, Concept)> = role_domains.to_vec();
        all_domains.extend(domains);
        let role_domain = fold(&all_domains);
        let role_range = fold(role_ranges);

        // Every element is a source and a target of a universal role, itself
        // included, so its domain and range hold everywhere. No edge carries
        // one, so as role metadata they were never applied.
        let mut universal_sorted: Vec<u32> = universal_roles.iter().copied().collect();
        universal_sorted.sort_unstable();
        for u in &universal_sorted {
            for c in role_domain.get(u).into_iter().chain(role_range.get(u)).flatten() {
                if !gcis.contains(c) {
                    gcis.push(c.clone());
                }
            }
        }
        // A role both universal and empty, `owl:topObjectProperty ⊑
        // owl:bottomObjectProperty` say, has no model: the domain is never empty.
        if universal_roles.iter().any(|r| empty_roles.contains(r)) {
            gcis.push(Concept::Bottom);
        }
        // Two disjoint roles that are both universal relate every pair, so no
        // pair can be in only one of them and no model exists: the domain is
        // never empty. `Asymmetric(u)` is `Disjoint(u, u⁻)`. Every other case
        // clashes on a stored edge in `Tableau::edge_clash`.
        if disjoint_roles
            .iter()
            .any(|(a, b)| universal_roles.contains(a) && universal_roles.contains(b))
        {
            gcis.push(Concept::Bottom);
        }
        // `related(x, r, y)` holds through an edge on a role at or below `r`,
        // stored at `x`, or at or below `r⁻`, stored at `y`. So an edge on `t`
        // can bear on a pair `(r, s)` only if `t` is at or below one of `r`,
        // `s`, `r⁻` and `s⁻`.
        let mut disjoint_by_role: HashMap<u32, Vec<(u32, u32)>> = HashMap::new();
        for &(a, b) in &disjoint_roles {
            for r in [a, b] {
                for top in std::iter::once(r).chain(inverse_roles.get(&r).copied()) {
                    let below = super_to_sub_map.get(&top).into_iter().flatten().copied();
                    for t in std::iter::once(top).chain(below) {
                        disjoint_by_role.entry(t).or_default().push((a, b));
                    }
                }
            }
        }
        for v in disjoint_by_role.values_mut() {
            v.sort_unstable();
            v.dedup();
        }
        // Property chains (SROIQ; Horrocks, Kutz and Sattler, KR 2006). A
        // chain with one member is a sub-property, read above. A chain into
        // a universal role says nothing, since that role holds of every pair
        // already. Every other chain, with the inverse of each, goes into
        // the automata, and each role at or above a head gets one.
        let inverse_of = |r: u32| inverse_roles.get(&r).copied().unwrap_or(r);
        let long_chains: Vec<(Vec<u32>, u32)> = chains
            .iter()
            .filter(|(w, h)| w.len() >= 2 && !universal_roles.contains(h))
            .cloned()
            .collect();
        let long_chains = crate::role_automata::with_inverses(&long_chains, &inverse_roles);
        let mut chain_roles: HashSet<u32> = HashSet::new();
        for (_, h) in &long_chains {
            chain_roles.insert(*h);
            chain_roles.extend(super_of.get(h).into_iter().flatten().copied());
        }
        let inverses: Vec<u32> = chain_roles.iter().map(|&r| inverse_of(r)).collect();
        chain_roles.extend(inverses);
        chain_roles.retain(|r| !universal_roles.contains(r));
        let (automata, automaton_of, chain_fallback) = if chain_roles.is_empty() {
            (Vec::new(), HashMap::new(), None)
        } else {
            let role_box = crate::role_automata::RoleBox {
                direct: &direct_roles,
                chains: &long_chains,
                transitive: &transitive_roles,
                wanted: &chain_roles,
            };
            match crate::role_automata::build(&role_box, crate::role_automata::BUDGET) {
                Ok(built) => (built.automata, built.of_role, None),
                Err(why) => (Vec::new(), HashMap::new(), Some(why)),
            }
        };
        // A role with an automaton is related along paths as well as along
        // edges, so its domains and ranges are also read as the GCIs `∀r⁻.D`
        // and `∀r.E`, which the automaton walks. HermiT reads them so. An
        // empty role with an automaton has no path either: `∀e.⊥`.
        let mut path_gcis: Vec<Concept> = Vec::new();
        for (r, d) in &all_domains {
            if automaton_of.contains_key(r) {
                path_gcis.push(Concept::ForAll(inverse_of(*r), Box::new(d.clone())));
            }
        }
        for (r, e) in role_ranges {
            if automaton_of.contains_key(r) {
                path_gcis.push(Concept::ForAll(*r, Box::new(e.clone())));
            }
        }
        for &e in automaton_of.keys() {
            if empty_roles.contains(&e) {
                path_gcis.push(Concept::ForAll(e, Box::new(Concept::Bottom)));
            }
        }
        path_gcis.sort();
        path_gcis.dedup();
        for c in path_gcis {
            if !gcis.contains(&c) {
                gcis.push(c);
            }
        }
        let mut universal_in_tbox = false;
        let mut universal_counts: BTreeSet<Concept> = BTreeSet::new();
        let absorbed_concepts = gcis
            .iter()
            .chain(concept_defs.values().flatten())
            .chain(binary_defs.values().flatten().map(|(_, d)| d))
            .chain(role_domain.values().flatten())
            .chain(role_range.values().flatten());
        for c in absorbed_concepts {
            universal_uses(c, &universal_roles, &mut universal_in_tbox, &mut universal_counts);
        }
        // A transition on a universal role reaches every element, so a class
        // whose automaton has one depends on the individuals, as with `∀u.C`.
        if automata
            .iter()
            .flat_map(|a| a.next.iter().flatten())
            .any(|(s, _)| universal_roles.contains(s))
        {
            universal_in_tbox = true;
        }

        Self {
            concept_defs,
            gcis,
            binary_defs,
            disjoint_pairs: disjoint_pairs.to_vec(),
            exclusive_atoms,
            super_to_sub: super_to_sub_map,
            trans_sub_roles,
            inverse_roles,
            class_closure,
            role_domain,
            role_range,
            empty_roles,
            universal_roles,
            universal_in_tbox,
            universal_counts,
            nominals: HashSet::new(),
            nominals_in_play: false,
            edge_constraints: false,
            data_roles: data_roles.clone(),
            data_disjoint: Vec::new(),
            data_sets: HashMap::new(),
            data_in_play: false,
            data_set_cache: Arc::new(Mutex::new(HashMap::new())),
            disjoint_roles,
            disjoint_by_role,
            keys: Vec::new(),
            named_nominals: HashSet::new(),
            chains_used: !chains.is_empty(),
            chain_roles,
            automata,
            automaton_of,
            chain_fallback,
        }
    }
}

/// Whether `c` uses one of the `universal` roles, setting `uses`, and every
/// number restriction on one that `ProcessedTBox::universal_counts` describes.
fn universal_uses(
    c: &Concept,
    universal: &HashSet<u32>,
    uses: &mut bool,
    counts: &mut BTreeSet<Concept>,
) {
    match c {
        Concept::Top | Concept::Bottom | Concept::Atom(_) | Concept::NegAtom(_) => {}
        Concept::And(cs) | Concept::Or(cs) => {
            for x in cs {
                universal_uses(x, universal, uses, counts);
            }
        }
        Concept::Exists(r, f) | Concept::ForAll(r, f) => {
            *uses |= universal.contains(r);
            universal_uses(f, universal, uses, counts);
        }
        Concept::MinCard(r, _, f) => {
            *uses |= universal.contains(r);
            universal_uses(f, universal, uses, counts);
        }
        Concept::MaxCard(r, n, f) => {
            if universal.contains(r) {
                *uses = true;
                if *n >= 1 {
                    counts.insert(c.clone());
                }
            }
            universal_uses(f, universal, uses, counts);
        }
        // On a universal role `∃u.Self` holds of every element and `¬∃u.Self`
        // of none. Neither relates one element to another, so neither makes
        // a class depend on the individuals.
        Concept::SelfRole(_) | Concept::NotSelfRole(_) => {}
        // The universal letters of an automaton are found in ProcessedTBox::new.
        Concept::ForAllPath(_, _, f) => universal_uses(f, universal, uses, counts),
        Concept::DataRange(_) => {}
    }
}

// ── Tableau Node ────────────────────────────────────────────────────────

/// The choice points a label, an edge or a clash depends on.
///
/// Dependency-directed backjumping (Horrocks, 1997, section 6.3.2; Baader et
/// al., *The Description Logic Handbook*, chapter 9). Every label records the
/// `⊔` and `≤` choices it was derived under. When a branch clashes, the clash's
/// dependency set is the union of the clashing labels' sets, and a choice point
/// that is NOT in it did not cause the clash, so trying its other alternatives
/// cannot remove it: the search jumps straight past it.
///
/// Chronological backtracking, which this replaces, re-tried every later
/// choice before revisiting the one that failed. On the Pizza ontology a pizza
/// with five toppings carries one closure-axiom disjunction per topping, and a
/// wrong guess on the pizza itself (say `VegetarianPizza` on `AmericanHot`) only
/// clashes once a topping is expanded, so every combination of the toppings'
/// own disjuncts was re-tried first. That is exponential in the topping count
/// and it is why the three pizzas with the most toppings never finished.
///
/// THE SAFETY RULE: a set may be too LARGE and never too small. A set that is
/// too large only stops a jump the search could have made, which costs time.
/// A set that is too small jumps past a choice whose other alternative would
/// have found a model, and turns a satisfiable test into a proof of
/// unsatisfiability, which is a false subsumption. So anything this code does
/// not track precisely (a merge, an edge redirected by one, a label read
/// without a recorded set) is charged to EVERY open choice point.
type Dep = BTreeSet<u32>;

#[derive(Clone)]
struct TNode {
    labels: HashSet<Concept>,
    /// The choice points each label depends on. See `Dep`.
    deps: HashMap<Concept, Dep>,
    processed: HashSet<Concept>,
    edges: HashMap<u32, HashSet<u32>>,
    /// The choice points each outgoing edge depends on, keyed by role and
    /// target. An edge with no entry is read as depending on every open choice.
    edge_deps: HashMap<(u32, u32), Dep>,
    parent: Option<u32>,
    /// Which role created this node from its parent (for inverse propagation).
    parent_role: Option<u32>,
    /// The choice points this node's existence depends on: those of the `∃`
    /// or `≥` label that generated it.
    created: Dep,
    blocked: bool,
    /// The node that blocks this one directly, as `update_blocking` last
    /// decided. `None` for an unblocked node AND for an indirectly blocked one,
    /// which has no blocker of its own: an ancestor is blocked.
    blocker: Option<u32>,
    /// Whether this node is a data value (design, "Data nodes"): a leaf
    /// under its subject with only data range labels, never blocked on its
    /// own and never a blocker.
    data: bool,
}

impl TNode {
    fn new(parent: Option<u32>, parent_role: Option<u32>) -> Self {
        Self {
            labels: HashSet::new(),
            deps: HashMap::new(),
            processed: HashSet::new(),
            edges: HashMap::new(),
            edge_deps: HashMap::new(),
            parent,
            parent_role,
            created: Dep::new(),
            blocked: false,
            blocker: None,
            data: false,
        }
    }

    /// The union of the dependency sets of `labels`, or `None` if one of them
    /// has no recorded set, in which case the caller must charge every open
    /// choice point.
    fn deps_of<'a>(&self, labels: impl IntoIterator<Item = &'a Concept>) -> Option<Dep> {
        let mut out = Dep::new();
        for l in labels {
            out.extend(self.deps.get(l)?.iter().copied());
        }
        Some(out)
    }

    /// `has_clash`, with the choice points the clash depends on.
    ///
    /// The outer `Option` is whether there is a clash; the inner one is
    /// `None` when a clashing label carries no recorded set.
    fn clash_dep(&self) -> Option<Option<Dep>> {
        if self.labels.contains(&Concept::Bottom) {
            return Some(self.deps_of([&Concept::Bottom]));
        }
        // Sorted, so the clash reported, and so the dependency set a backjump
        // follows, does not depend on the label set's random hash seed.
        let mut sorted: Vec<&Concept> = self.labels.iter().collect();
        sorted.sort_unstable();
        for &label in &sorted {
            if let Concept::Atom(a) = label {
                let neg = Concept::NegAtom(*a);
                if self.labels.contains(&neg) {
                    return Some(self.deps_of([label, &neg]));
                }
            }
        }
        // A data range and its complement on one node. Read off the labels,
        // so it covers a range this reading does not know: nothing is in a
        // set and in its complement.
        for &label in &sorted {
            if let Concept::DataRange(d) = label
                && !d.neg
            {
                let neg = Concept::DataRange(DRange { id: d.id, neg: true });
                if self.labels.contains(&neg) {
                    return Some(self.deps_of([label, &neg]));
                }
            }
        }
        for &label in &sorted {
            if let Concept::MinCard(r1, n1, f1) = label {
                for &other in &sorted {
                    if let Concept::MaxCard(r2, n2, f2) = other
                        && r1 == r2 && n1 > n2 && (f1 == f2 || **f2 == Concept::Top)
                    {
                        return Some(self.deps_of([label, other]));
                    }
                }
            }
            if let Concept::Exists(r1, f1) = label {
                for &other in &sorted {
                    if let Concept::MaxCard(r2, n2, f2) = other
                        && r1 == r2 && *n2 == 0 && (f1 == f2 || **f2 == Concept::Top)
                    {
                        return Some(self.deps_of([label, other]));
                    }
                }
            }
        }
        None
    }

}

// ── Explanation Trace ───────────────────────────────────────────────────

/// Records reasoning steps for clash explanation.
#[derive(Clone, Default)]
struct ExplanationTrace {
    steps: Vec<String>,
    enabled: bool,
}

impl ExplanationTrace {
    fn new(enabled: bool) -> Self {
        Self {
            steps: Vec::new(),
            enabled,
        }
    }

    fn record(&mut self, step: &str) {
        if self.enabled {
            self.steps.push(step.to_string());
        }
    }
}

// ── Tableau ─────────────────────────────────────────────────────────────

/// Outcome of a satisfiability test.
///
/// A two-valued `bool` cannot express the difference between "I constructed a
/// clash, this concept is impossible" and "I ran out of budget before I could
/// decide". Conflating them is a soundness bug: the caller turns exhaustion
/// into an asserted `owl:Nothing` subsumption. This enum makes the third
/// outcome unavoidable at the type level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// A complete, clash-free model was constructed.
    Satisfiable,
    /// Every branch clashed. This is a proof.
    Unsatisfiable,
    /// A resource budget was hit first. Nothing is proven either way.
    Unknown,
}

impl Verdict {
    /// True only when the concept is PROVEN satisfiable. `Unknown` is not.
    ///
    /// Note that this is NOT the negation of [`Verdict::is_unsat`]: both return
    /// false for `Unknown`. Callers must handle the third case explicitly,
    /// which is the whole point of the type.
    pub fn is_sat(self) -> bool {
        matches!(self, Verdict::Satisfiable)
    }

    /// True only when unsatisfiability is PROVEN. `Unknown` is not.
    pub fn is_unsat(self) -> bool {
        matches!(self, Verdict::Unsatisfiable)
    }

    /// True when no decision was reached. Callers that treat this as either
    /// answer are reintroducing the bug this enum exists to prevent.
    pub fn is_unknown(self) -> bool {
        matches!(self, Verdict::Unknown)
    }
}

/// Why a tableau run stopped short of a decision.
// Not `Copy` any more: the step counter is an `Arc` so that the branches of one
// run share it. A `Copy` budget would hand every disjunct its own counter and
// bound nothing.
#[derive(Debug, Clone)]
struct Budget {
    /// Wall-clock cut-off for a single satisfiability test.
    ///
    /// NONDETERMINISTIC by construction, which is why the step budget beside
    /// it exists. A run bounded only by a clock gives different answers on a
    /// fast machine and a loaded one, and `#161` is what that costs: a
    /// soundness test that failed roughly three runs in five against an
    /// unmodified baseline, which teaches a reader to discount red.
    deadline: Option<Instant>,
    /// Steps taken, SHARED across the branches of one run.
    ///
    /// The clock is here because the node and depth budgets do not bound the
    /// number of BRANCHES explored: a tableau can stay small and shallow while
    /// backtracking exponentially. This counts that work directly. It is an
    /// `Arc<AtomicU64>` and not a field because `Tableau` is cloned per
    /// disjunct, and a per-clone counter would reset at every branch and bound
    /// nothing at all.
    steps: Arc<AtomicU64>,
    /// The step ceiling, or `None` for no step bound.
    max_steps: Option<u64>,
    /// Set when any budget was hit during expansion.
    exhausted: bool,
    /// Which bound stopped the run, for the report. A run that ran out of
    /// steps and a run that ran out of time are different facts, and a caller
    /// deciding whether to retry with a bigger budget needs to know which.
    stopped_by: Option<&'static str>,
}

impl Default for Budget {
    fn default() -> Self {
        Budget {
            deadline: None,
            steps: Arc::new(AtomicU64::new(0)),
            max_steps: crate::runtime::tableaux_max_steps(),
            exhausted: false,
            stopped_by: None,
        }
    }
}

impl Budget {
    /// Charge one step and report whether any bound has been reached.
    ///
    /// Charging and testing are one call, and there is deliberately no way to
    /// do one without the other. A separate `expired()` invites a loop that
    /// tests without charging, which is how a step budget quietly stops
    /// bounding anything; this type had one and it is gone.
    fn spend(&mut self) -> bool {
        let n = self.steps.fetch_add(1, Ordering::Relaxed) + 1;
        if let Some(max) = self.max_steps
            && n >= max
        {
            self.stopped_by = Some("steps");
            return true;
        }
        if self.deadline.is_some_and(|d| Instant::now() >= d) {
            self.stopped_by = Some("time");
            return true;
        }
        false
    }

}

/// Whether a named node is in a key's class. See `Tableau::key_membership`.
#[derive(Debug, Clone)]
enum Membership {
    /// In the class, on these choice points.
    In(Dep),
    /// Not in it on this branch so far.
    Out,
    /// The class is `¬A`, and the label has neither `A` nor `¬A`.
    Open,
}

/// Why the key rule stopped short.
enum KeyStop {
    /// Two nodes the rule makes one element are known to be different.
    Clash(Dep),
    /// One application would do more work than `tableaux_key_work` allows.
    OutOfRoom,
}

/// Which rule `Tableau::identify` serves, for the trace.
#[derive(Clone, Copy)]
enum Identify {
    /// The o-rule, over the nominal both nodes carry.
    Nominal(u32),
    /// The key rule.
    Key,
}

/// The work one application of the key rule has done, against
/// `crate::runtime::tableaux_key_work`.
struct KeyWork {
    done: u64,
    cap: Option<u64>,
}

impl KeyWork {
    fn new() -> Self {
        KeyWork { done: 0, cap: crate::runtime::tableaux_key_work() }
    }

    /// Charge one unit of work, and every 1,024 units one step of `budget`,
    /// so the step budget and the clocks bound the rule as well. Whether
    /// the application has to stop.
    fn charge(&mut self, budget: &mut Budget) -> bool {
        self.done += 1;
        self.cap.is_some_and(|c| self.done > c) || (self.done.is_multiple_of(1024) && budget.spend())
    }
}

/// One place of a key tuple: a named node for an object property, a data
/// value for a data property, compared by OWL 2 identity.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum KeyPart {
    Node(u32),
    Value(datatypes::Value),
}

/// The named nodes that have one key tuple, each with its membership in the
/// key's class (`None` when open) and the choice points of its name and
/// edges. See `Tableau::apply_key_rule`.
type KeyGroup = Vec<(u32, Option<Dep>, Dep)>;

/// A pair of named nodes that may share a key through data values the
/// datatype checker has not fixed. See `Tableau::apply_key_branch`.
struct KeyInstance {
    x: u32,
    y: u32,
    /// For a key on `¬A`: `A`, and those of `x`, `y` whose membership is open.
    class_atom: Option<u32>,
    open_members: Vec<u32>,
    /// One pair of `d`-values per data property not yet settled.
    pairs: Vec<(u32, u32)>,
    /// The choice points of the names, memberships, shared object values
    /// and edges the instance rests on.
    dep: Dep,
}

/// One alternative of `apply_key_branch`.
enum KeyAlt {
    /// The node is an `A`, so a key on `¬A` does not bind it.
    NotInClass(u32, u32),
    /// The two are one element.
    Merge,
    /// The two values differ.
    Differ(u32, u32),
}

/// What a branch knows about the values of two data nodes, of any parents
/// (design, "Value identity across nodes"). Labels and inequalities only grow
/// on a branch, so an answer stays true for the rest of it. The key rule
/// reads it (`Tableau::key_open_instance`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ValueRelation {
    /// Both are fixed to one value, the same one by OWL 2 identity.
    Same(Dep),
    /// They cannot hold one value.
    Different(Dep),
    /// Neither is proved on this branch.
    Open,
}

#[derive(Clone)]
struct Tableau {
    nodes: HashMap<u32, TNode>,
    next_id: u32,
    tbox: Arc<ProcessedTBox>,
    trace: ExplanationTrace,
    budget: Budget,
    /// Keep the completion graph of the branch that succeeded.
    ///
    /// The ⊔-rule explores a disjunct in a CLONE and returns `true` from the
    /// clone's expansion without copying it back, so after a successful run
    /// `self.nodes` is the state as it was BEFORE the last disjunction, not the
    /// model that was found. Every existing caller reads only the boolean, so
    /// this stays off by default and nothing changes; the model emitter turns it
    /// on because it has to hand over the graph, not the verdict.
    capture: bool,
    /// The choice points the label being added right now depends on. Every
    /// rule sets it to the set of the label that fired it before adding
    /// anything; between rules it is every open choice point, which is the
    /// safe value for anything that forgets. See `Dep`.
    ctx: Dep,
    /// The `⊔` and `≤` choice points open on the path to this tableau.
    open: Vec<u32>,
    /// The id the next choice point will take.
    next_choice: u32,
    /// Why the last `expand` that returned `false` failed: the choice points
    /// its clash depends on. Meaningless after a `true`.
    fail_dep: Dep,
    /// Whether any `⊔` branch or `≤` merge has been chosen on the path to
    /// the graph this tableau holds. See `ClassModel`.
    nondeterministic: bool,
    /// The inequality relation `≠` of the SHIQ calculus, as groups: every two
    /// members of one group stand for different elements and so may never be
    /// merged. Indexed by group id, each entry is the choice points the
    /// group's inequalities depend on.
    ///
    /// The ≥-rule is one source, and a ≤ merge that clashed is the other: it
    /// proves its two nodes different (see the ≤-rule). `≥n r.C` needs `n`
    /// DIFFERENT `C`-neighbours, and successors created without this relation could be
    /// merged back together by any `≤` bound that sees them, which left a
    /// node with one successor under `≥2`. One group per firing rather than
    /// one entry per pair, because `n` comes from a literal: a pair map made
    /// `≥2000000000 r` quadratic in the node cap. `are_distinct` also reads
    /// distinctness off labels that exclude each other; see `exclusion_dep`.
    distinct_groups: Vec<Dep>,
    /// Node → the groups it is in, sorted by group id, each with the choice
    /// points of its membership beyond the group's own: empty for a node the
    /// ≥-rule or a clashed merge put there, the merge's for a node that
    /// inherited the place.
    member_of: HashMap<u32, Vec<(u32, Dep)>>,
    /// Each `∀u.C` on a universal role met on this branch, with the choice
    /// points it depends on. `u` relates every element to every element, so
    /// the label holds of each node there is and each node made later, and
    /// each node then puts `C` on itself.
    universals: Vec<(Concept, Dep)>,
    /// Pairs of data nodes that must hold different values, each with the
    /// choice points it depends on, recorded by `add_value_inequality` for a
    /// rule outside the datatype clash. Cloned with the branch like every
    /// other field (design, "Value identity across nodes").
    value_unequal: Vec<(u32, u32, Dep)>,
    /// The node `decide` created for the concept under test.
    root: u32,
}

impl Tableau {
    fn new(tbox: Arc<ProcessedTBox>) -> Self {
        Self {
            nodes: HashMap::new(),
            next_id: 0,
            tbox,
            trace: ExplanationTrace::new(false),
            budget: Budget::default(),
            capture: false,
            ctx: Dep::new(),
            open: Vec::new(),
            next_choice: 0,
            fail_dep: Dep::new(),
            nondeterministic: false,
            distinct_groups: Vec::new(),
            member_of: HashMap::new(),
            universals: Vec::new(),
            value_unequal: Vec::new(),
            root: 0,
        }
    }

    /// The first group (by id) that `a` and `b` are both in, with the choice
    /// points of their inequality through it.
    fn shared_group(&self, a: u32, b: u32) -> Option<Dep> {
        let (ma, mb) = (self.member_of.get(&a)?, self.member_of.get(&b)?);
        for (g, ea) in ma {
            if let Some((_, eb)) = mb.iter().find(|(h, _)| h == g) {
                let mut d = self.distinct_groups[*g as usize].clone();
                d.extend(ea.iter().copied());
                d.extend(eb.iter().copied());
                return Some(d);
            }
        }
        None
    }

    /// Whether `a` and `b` stand for different elements: `a ≠ b` was
    /// asserted, their labels exclude each other, or they are data nodes
    /// whose values cannot be one (`value_relation`).
    fn are_distinct(&self, a: u32, b: u32) -> bool {
        self.shared_group(a, b).is_some()
            || !self.exclusions(a, b, |_, _| false)
            || matches!(self.value_relation(a, b), ValueRelation::Different(_))
    }

    /// The choice points `a ≠ b` depends on: the asserted inequality's, or
    /// else those of the labels that exclude each other, or every open one if
    /// neither is recorded.
    fn distinct_dep(&self, a: u32, b: u32) -> Dep {
        if let Some(d) = self.shared_group(a, b) {
            return d;
        }
        if let Some(d) = self.exclusion_dep(a, b) {
            return d;
        }
        match self.value_relation(a, b) {
            ValueRelation::Different(d) => d,
            _ => self.all_open(),
        }
    }

    /// Whether the labels of `a` and `b` say they are different elements,
    /// with the choice points of every pair of labels that does.
    ///
    /// An atom on one and its negation on the other, or two atoms of an
    /// absorbed `A ⊓ B ⊑ ⊥` (every `owl:disjointWith`), cannot hold of one
    /// element, and labels only grow, so the two nodes are distinct for the
    /// rest of the branch. Treating them as `≠` changes no answer: merging
    /// them clashes at once. What it saves is the ≥-rule's: Pizza's toppings
    /// are pairwise disjoint successors of one pizza, and without this a
    /// `≥3 hasTopping` made three more of them, which put 21% more steps on
    /// classifying it.
    ///
    /// The union over every witness, not the first found, so the set does not
    /// depend on the order a `HashSet` yields labels.
    fn exclusion_dep(&self, a: u32, b: u32) -> Option<Dep> {
        let mut found = false;
        let mut dep = Dep::new();
        self.exclusions(a, b, |la, lb| {
            found = true;
            dep.extend(self.label_dep(a, la));
            dep.extend(self.label_dep(b, lb));
            true
        });
        found.then_some(dep)
    }

    /// Hands each pair of labels (one on `a`, one on `b`) that exclude each
    /// other to `f`, until `f` returns `false`. Returns `false` if it was
    /// stopped, `true` if it saw every pair.
    fn exclusions(&self, a: u32, b: u32, mut f: impl FnMut(&Concept, &Concept) -> bool) -> bool {
        let (Some(na), Some(nb)) = (self.nodes.get(&a), self.nodes.get(&b)) else {
            return true;
        };
        for la in &na.labels {
            match la {
                Concept::Atom(x) => {
                    let neg = Concept::NegAtom(*x);
                    if nb.labels.contains(&neg) && !f(la, &neg) {
                        return false;
                    }
                    for &y in self.tbox.exclusive_atoms.get(x).into_iter().flatten() {
                        let other = Concept::Atom(y);
                        if nb.labels.contains(&other) && !f(la, &other) {
                            return false;
                        }
                    }
                }
                Concept::NegAtom(x) => {
                    let pos = Concept::Atom(*x);
                    if nb.labels.contains(&pos) && !f(la, &pos) {
                        return false;
                    }
                }
                _ => {}
            }
        }
        true
    }

    /// A set of pairwise-distinct nodes drawn from `nodes`, built greedily in
    /// the order given. Not necessarily the largest such set, which is all its
    /// two callers need: the ≥-rule stays sound with a smaller one (it creates
    /// more successors than it had to), and the ≤-rule only uses it to clash
    /// early on a case that merging would reach anyway.
    fn distinct_subset(&self, nodes: &[u32]) -> Vec<u32> {
        let mut out: Vec<u32> = Vec::new();
        for &m in nodes {
            if out.iter().all(|&o| self.are_distinct(o, m)) {
                out.push(m);
            }
        }
        out
    }

    fn with_deadline(tbox: Arc<ProcessedTBox>, deadline: Option<Instant>) -> Self {
        let mut t = Self::new(tbox);
        t.budget.deadline = deadline;
        t
    }

    fn new_with_tracing(tbox: Arc<ProcessedTBox>) -> Self {
        Self {
            nodes: HashMap::new(),
            next_id: 0,
            tbox,
            trace: ExplanationTrace::new(true),
            budget: Budget::default(),
            capture: false,
            ctx: Dep::new(),
            open: Vec::new(),
            next_choice: 0,
            fail_dep: Dep::new(),
            nondeterministic: false,
            distinct_groups: Vec::new(),
            member_of: HashMap::new(),
            universals: Vec::new(),
            value_unequal: Vec::new(),
            root: 0,
        }
    }

    fn decide(&mut self, concept: &Concept) -> Verdict {
        let root = self.fresh_node(None, None);
        self.root = root;
        self.add_label(root, concept.clone());
        // Add GCIs to root
        for gci in self.tbox.gcis.clone() {
            self.add_label(root, gci);
        }
        if self.expand(0) {
            Verdict::Satisfiable
        } else if self.budget.exhausted {
            // We never completed the search, so we have proven nothing.
            Verdict::Unknown
        } else {
            Verdict::Unsatisfiable
        }
    }

    fn fresh_node(&mut self, parent: Option<u32>, parent_role: Option<u32>) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.nodes.insert(id, TNode::new(parent, parent_role));
        let saved = self.ctx.clone();
        for (forall, dep) in self.universals.clone() {
            self.ctx = dep;
            self.add_label(id, forall);
        }
        self.ctx = saved;
        id
    }

    /// Every open choice point: the safe dependency set for anything whose
    /// real set is not tracked.
    fn all_open(&self) -> Dep {
        self.open.iter().copied().collect()
    }

    /// The set of a label on a node, or every open choice point if none is
    /// recorded.
    fn label_dep(&self, node_id: u32, c: &Concept) -> Dep {
        self.nodes
            .get(&node_id)
            .and_then(|n| n.deps.get(c).cloned())
            .unwrap_or_else(|| self.all_open())
    }

    /// The set of the edge `from --role--> to`, read through the sub-roles of
    /// `role` and the parent back-link the way `successors` reads them, or
    /// every open choice point if none is recorded.
    fn edge_dep(&self, from: u32, role: u32, to: u32) -> Dep {
        let Some(n) = self.nodes.get(&from) else {
            return self.all_open();
        };
        let mut roles = vec![role];
        if let Some(subs) = self.tbox.super_to_sub.get(&role) {
            roles.extend(subs.iter().copied());
        }
        for r in roles {
            if n.edges.get(&r).is_some_and(|t| t.contains(&to))
                && let Some(d) = n.edge_deps.get(&(r, to))
            {
                return d.clone();
            }
        }
        if n.parent == Some(to) {
            return n.created.clone();
        }
        self.all_open()
    }

    fn add_label(&mut self, node_id: u32, concept: Concept) -> bool {
        if concept == Concept::Top {
            return false;
        }
        let dep = self.ctx.clone();
        let node = self.nodes.get_mut(&node_id).unwrap();
        if !node.labels.insert(concept.clone()) {
            return false;
        }
        node.deps.insert(concept.clone(), dep.clone());
        // Trigger concept definitions for atomic labels
        if let Concept::Atom(a) = &concept {
            if let Some(defs) = self.tbox.concept_defs.get(a).cloned() {
                for d in defs {
                    self.add_label(node_id, d);
                }
            }
            // A binary rule fires on whichever of its two conjuncts arrives
            // second, so it is checked from both sides. See `Absorber`. What
            // it adds depends on BOTH conjuncts.
            if let Some(rules) = self.tbox.binary_defs.get(a).cloned() {
                for (other, d) in rules {
                    let other_dep = self.nodes.get(&node_id).and_then(|n| {
                        n.labels
                            .contains(&Concept::Atom(other))
                            .then(|| n.deps.get(&Concept::Atom(other)).cloned())
                    });
                    if let Some(other_dep) = other_dep {
                        let saved = self.ctx.clone();
                        let mut both = dep.clone();
                        both.extend(other_dep.unwrap_or_else(|| self.all_open()));
                        self.ctx = both;
                        self.add_label(node_id, d);
                        self.ctx = saved;
                    }
                }
            }
        }
        true
    }

    /// Does the node `s` satisfy the filler concept `filler`?
    ///
    /// This is the test every role-counting rule needs, and it is one function
    /// because it was three copies of `labels.contains(&filler)` and all three
    /// were wrong in the same way.
    ///
    /// `⊤` is satisfied by EVERY element of the domain. `add_label` refuses to
    /// store `Concept::Top` — correctly, since there is nothing to propagate from
    /// it and carrying it would bloat every label set in the tableau — so
    /// `labels.contains(&Top)` is false on every node that will ever exist. The
    /// ≤-rule, the ≥-rule and the ∃-rule all counted successors with a bare
    /// `contains`, so on a `⊤` filler the ≤-rule counted ZERO matching successors
    /// and its bound could not be violated, while the ≥- and ∃-rules also counted
    /// zero and manufactured successors they already had.
    ///
    /// `owl:FunctionalProperty` is encoded as the GCI `≤1 R.⊤` and
    /// `owl:InverseFunctionalProperty` as `≤1 R⁻.⊤`, so BOTH were completely
    /// inert: no merge could ever fire, and an ABox with two distinct fillers of
    /// a functional property in disjoint classes came back `consistent: true,
    /// undecided: false`. The module documentation claimed both as supported.
    /// `has_clash` already special-cased `⊤` when comparing two cardinality
    /// LABELS on one node; the successor-counting sites were simply missed.
    fn node_satisfies(&self, s: u32, filler: &Concept) -> bool {
        match self.nodes.get(&s) {
            Some(n) => *filler == Concept::Top || n.labels.contains(filler),
            None => false,
        }
    }

    /// Get successors via a role, considering sub-roles and inverse relationships.
    fn successors(&self, node_id: u32, role: u32) -> HashSet<u32> {
        let node = &self.nodes[&node_id];
        let mut result = HashSet::new();

        // Direct successors
        if let Some(succs) = node.edges.get(&role) {
            result.extend(succs);
        }

        // Sub-role successors
        if let Some(sub_roles) = self.tbox.super_to_sub.get(&role) {
            for &sub in sub_roles {
                if let Some(succs) = node.edges.get(&sub) {
                    result.extend(succs);
                }
            }
        }

        // Inverse: if parent_role has inverse == role, parent is a role-successor
        if let Some(parent_id) = node.parent
            && let Some(parent_role) = node.parent_role
                && let Some(&inv_of_parent) = self.tbox.inverse_roles.get(&parent_role)
                    && role == inv_of_parent {
                        result.insert(parent_id);
                    }

        result
    }

    /// Add a role edge, and apply everything the edge itself entails.
    ///
    /// `rdfs:domain` binds the SOURCE and `rdfs:range` binds the TARGET. The
    /// inverse edge `to inv(role) from` holds in every model in which `from role
    /// to` does, so the inverse role's domain and range bind the same two nodes
    /// the other way round. A symmetric role is its own inverse in
    /// `inverse_roles`, so that clause covers it too.
    ///
    /// This is the ONLY sanctioned way to add an edge, and that is the whole
    /// point of it existing. `create_successor` used to be the only place
    /// `role_domain` and `role_range` were consulted, while `build_abox_tableau`
    /// wrote asserted role assertions straight into the edge map. A GENERATED
    /// successor therefore carried its domain and its range and an ASSERTED edge
    /// carried neither, so an ABox that is inconsistent precisely because an
    /// asserted edge forces its subject into a class disjoint from one it
    /// already has came back `consistent: true, undecided: false` — the
    /// strongest answer this checker can give, and wrong. The defect was the
    /// split between the two edge-creating paths, not either path on its own, so
    /// the repair is a single primitive both of them go through.
    ///
    /// Termination is unaffected. This adds labels to nodes that already exist
    /// and creates none, and the labels are drawn from the same finite
    /// sub-concept closure every other rule draws on, so no node's label set can
    /// grow without bound and blocking still fires on the same condition. The
    /// Self rule adds one loop edge per `∃r.Self` label through here and
    /// creates no node.
    fn add_role_edge(&mut self, from: u32, role: u32, to: u32) {
        if !self.nodes.contains_key(&from) || !self.nodes.contains_key(&to) {
            return;
        }
        // No edge is in an empty role, so its source is a contradiction.
        if self.tbox.empty_roles.contains(&role) {
            self.add_label(from, Concept::Bottom);
        }
        let dep = self.ctx.clone();
        let from_node = self.nodes.get_mut(&from).unwrap();
        from_node.edges.entry(role).or_default().insert(to);
        from_node.edge_deps.entry((role, to)).or_insert_with(|| dep.clone());
        // The inverse edge holds in every model in which this one does, and it
        // is stored rather than inferred because a `∀r⁻` placed by absorption
        // has to reach an `r`-predecessor that is not a tree parent: an ABox
        // neighbour, or a parent reached through a sub-role of `r`. The parent
        // back-link in `successors` covered only the second case's simplest
        // form.
        if let Some(&inv) = self.tbox.inverse_roles.get(&role) {
            let to_node = self.nodes.get_mut(&to).unwrap();
            to_node.edges.entry(inv).or_default().insert(from);
            to_node.edge_deps.entry((inv, from)).or_insert(dep);
        }

        // Keeping domain and range out of the GCI list is deliberate: as GCIs
        // they are `∃p.⊤ ⊑ D` and `⊤ ⊑ ∀p.R`, both with a non-atomic left-hand
        // side, so both land a disjunction on every node in the tableau. Applied
        // here they cost one label each on the two nodes actually involved.
        if let Some(ds) = self.tbox.role_domain.get(&role).cloned() {
            for c in ds {
                self.add_label(from, c);
            }
        }
        if let Some(rs) = self.tbox.role_range.get(&role).cloned() {
            for c in rs {
                self.add_label(to, c);
            }
        }

        if let Some(&inv) = self.tbox.inverse_roles.get(&role) {
            if let Some(ds) = self.tbox.role_domain.get(&inv).cloned() {
                for c in ds {
                    self.add_label(to, c);
                }
            }
            if let Some(rs) = self.tbox.role_range.get(&inv).cloned() {
                for c in rs {
                    self.add_label(from, c);
                }
            }
        }
    }

    /// Create a new successor node and set up edges (including inverse back-edges).
    fn create_successor(&mut self, parent_id: u32, role: u32, filler: Concept) -> u32 {
        self.create_neighbour(parent_id, role, filler, false)
    }

    /// A new `role`-neighbour of `parent_id` carrying `filler`: a blockable
    /// successor, or with `nominal` a new nominal node, which has no parent
    /// and so is never blocked or pruned (the nodes the NN-rule makes).
    fn create_neighbour(&mut self, parent_id: u32, role: u32, filler: Concept, nominal: bool) -> u32 {
        if self.tbox.data_roles.contains(&role) {
            debug_assert!(!nominal, "the NN-rule never fires on a data role, which has no inverse");
            return self.create_data_node(parent_id, role, filler);
        }
        let succ = if nominal {
            self.fresh_node(None, None)
        } else {
            self.fresh_node(Some(parent_id), Some(role))
        };
        // The node exists only under the choices its generating `∃` or `≥`
        // label depends on, which is what the caller left in `ctx`.
        self.nodes.get_mut(&succ).unwrap().created = self.ctx.clone();
        // The edge goes in through the shared primitive, which is what applies
        // rdfs:domain to this node and rdfs:range to the new one.
        self.add_role_edge(parent_id, role, succ);
        self.add_label(succ, filler);

        // Add GCIs to new node
        for gci in self.tbox.gcis.clone() {
            self.add_label(succ, gci);
        }

        // Propagate ∀ labels from parent to new successor. What lands depends
        // on the `∀` label as well as on the edge.
        //
        // The new edge is a `role` edge, so it is an `S` edge for `role` and
        // for every super-role `S` of it: a `∀S.C` on the parent puts `C` on
        // the successor (the ∀-rule). And for every transitive `T` with
        // `role ⊑* T ⊑* S`, the successor is a `T`-neighbour, so it also gets
        // `∀T.C` (the ∀+ rule of SHIQ). Only `T = S = role` used to be handled,
        // so a `∀r.C` did not follow a chain of a transitive sub-role `s ⊑ r`.
        let edge_ctx = self.ctx.clone();
        let mut parent_labels: Vec<Concept> = self.nodes[&parent_id].labels.iter().cloned().collect();
        parent_labels.sort_unstable();
        let mut covering: Vec<u32> = self
            .tbox
            .super_to_sub
            .iter()
            .filter(|(_, subs)| subs.contains(&role))
            .map(|(&sup, _)| sup)
            .collect();
        covering.push(role);
        covering.sort_unstable();
        covering.dedup();
        for label in &parent_labels {
            // ∀2 along the new edge (Horrocks, Kutz and Sattler, KR 2006):
            // it is an `S` edge for each `S` in `covering`, so each transition
            // on one of those moves the label onto the new node.
            if let Concept::ForAllPath(a, q, f) = label {
                let tbox = Arc::clone(&self.tbox);
                let moves: Vec<u32> = tbox.automata[*a as usize].next[*q as usize]
                    .iter()
                    .filter(|&&(s, _)| covering.binary_search(&s).is_ok())
                    .map(|&(_, next)| next)
                    .collect();
                let mut d = edge_ctx.clone();
                d.extend(self.label_dep(parent_id, label));
                self.ctx = d;
                for next in moves {
                    self.add_label(succ, Concept::ForAllPath(*a, next, f.clone()));
                }
                self.ctx = edge_ctx.clone();
                continue;
            }
            let Concept::ForAll(r, f) = label else {
                continue;
            };
            // A `∀r.C` on a role with an automaton reaches the new node
            // through the `∀B(q).C` it becomes, above, now or when the
            // parent's rules next run.
            if self.tbox.automaton_of.contains_key(r) || covering.binary_search(r).is_err() {
                continue;
            }
            let mut d = edge_ctx.clone();
            d.extend(self.label_dep(parent_id, label));
            self.ctx = d;
            self.add_label(succ, *f.clone());
            for t in self.tbox.trans_sub_roles.get(r).cloned().unwrap_or_default() {
                if covering.binary_search(&t).is_ok() {
                    self.add_label(succ, Concept::ForAll(t, f.clone()));
                }
            }
            self.ctx = edge_ctx.clone();
        }

        // The forward edge was added by `add_role_edge` above, together with the
        // domain and range it entails.

        self.trace.record(&format!(
            "∃-rule: node {} creates successor {} via role {}",
            parent_id, succ, role
        ));

        succ
    }

    /// A new data value of `parent_id` on the data role `role`, carrying
    /// `filler` (design, "Data nodes"). It gets no GCI and no `∀u.C` of a
    /// universal role, which are about individuals, and `add_role_edge` puts
    /// the role's range on it and its domain on the parent. Every `∀S.D` on
    /// the parent with `role ⊑* S` puts `D` on it, the ∀-rule for a new
    /// successor; a data role is never transitive, so the ∀+ rule has
    /// nothing to add.
    fn create_data_node(&mut self, parent_id: u32, role: u32, filler: Concept) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let mut node = TNode::new(Some(parent_id), Some(role));
        node.data = true;
        node.created = self.ctx.clone();
        self.nodes.insert(id, node);
        self.add_role_edge(parent_id, role, id);
        self.add_label(id, filler);
        let edge_ctx = self.ctx.clone();
        let mut parent_labels: Vec<Concept> = self.nodes[&parent_id].labels.iter().cloned().collect();
        parent_labels.sort_unstable();
        for label in &parent_labels {
            let Concept::ForAll(r, f) = label else {
                continue;
            };
            if *r != role && !self.tbox.super_to_sub.get(r).is_some_and(|subs| subs.contains(&role)) {
                continue;
            }
            let mut d = edge_ctx.clone();
            d.extend(self.label_dep(parent_id, label));
            self.ctx = d;
            self.add_label(id, *f.clone());
            self.ctx = edge_ctx.clone();
        }
        self.trace.record(&format!("∃-rule: node {parent_id} creates data value {id} via role {role}"));
        id
    }

    /// Merge two nodes (for ≤-rule / MaxCard). Combines labels, edges, redirects.
    fn merge_nodes(&mut self, keep_id: u32, remove_id: u32) {
        self.trace.record(&format!(
            "≤-merge: merging node {} into node {}",
            remove_id, keep_id
        ));

        // Everything the merge moves depends on the merge itself, which the
        // caller left in `ctx` (the choice, the `≤` label, and the edges and
        // filler labels that made the two nodes candidates), and on whatever
        // the moved thing depended on where it was.
        let merge_ctx = self.ctx.clone();

        // The node under test merged into another (an individual's, when the
        // concept is a nominal's or a branch makes it one) lives on in the
        // survivor, whose label is a superset of its own.
        if remove_id == self.root {
            self.root = keep_id;
        }

        // A recorded value inequality follows a merged data node, under the
        // merge's choice points as well. A pair that becomes one node is a
        // node that must differ from itself, which `data_clash` finds
        // (design, "Value identity across nodes").
        for (a, b, d) in self.value_unequal.iter_mut() {
            if *a == remove_id || *b == remove_id {
                if *a == remove_id {
                    *a = keep_id;
                }
                if *b == remove_id {
                    *b = keep_id;
                }
                d.extend(merge_ctx.iter().copied());
            }
        }

        // 0. Prune. The generated nodes below the removed one go, with their
        // labels, edges, inequalities and blocking, as in the ≤-rule of
        // Horrocks, Sattler and Tobies for SHIQ (Prune(y), CADE 2000). Its
        // labels go over to the survivor, which grows what they still ask
        // for. Kept, the subtree hung from the survivor: merged into a root,
        // a successor left its own successor as the root's new neighbour,
        // which the same bound merged in turn, and so on to the depth cap.
        let pruned = self.prune_below(remove_id, keep_id);

        // 1. Merge labels
        let mut remove_labels: Vec<Concept> = self.nodes[&remove_id].labels.iter().cloned().collect();
        remove_labels.sort_unstable();
        for label in remove_labels {
            let mut d = merge_ctx.clone();
            d.extend(self.label_dep(remove_id, &label));
            self.ctx = d;
            self.add_label(keep_id, label);
        }
        self.ctx = merge_ctx.clone();

        // 2. Merge edges
        //
        // The two nodes become one element, so an edge between them, either
        // way round, or a loop on the removed node, is a loop on the survivor.
        // These edges used to be dropped: with `a T b` and `a`, `b` merged, the
        // survivor lost `a T a` and its inverse, and a `∀T⁻.D` on `a` never
        // reached `a` itself.
        let remove_edges = self.nodes[&remove_id].edges.clone();
        for (role, targets) in remove_edges {
            for target in targets {
                let to = if target == remove_id || target == keep_id { keep_id } else { target };
                let mut d = merge_ctx.clone();
                match self.nodes[&remove_id].edge_deps.get(&(role, target)) {
                    Some(e) => d.extend(e.iter().copied()),
                    None => d.extend(self.all_open()),
                }
                let keep = self.nodes.get_mut(&keep_id).unwrap();
                keep.edges.entry(role).or_default().insert(to);
                keep.edge_deps.entry((role, to)).or_insert(d);
            }
        }

        // 3. Redirect references: in every node, replace remove_id with
        // keep_id. On the survivor itself an edge to the removed node becomes a
        // loop, for the reason given in step 2.
        let mut all_ids: Vec<u32> = self.nodes.keys().copied().collect();
        // Sorted: HashMap iteration order is seeded per process, so an unsorted
        // traversal makes expansion order (and therefore which checks finish
        // inside budget) vary run to run. Node ids are assigned sequentially, so
        // sorting by id is creation order.
        all_ids.sort_unstable();
        for &nid in &all_ids {
            if nid == remove_id {
                continue;
            }
            let open = self.all_open();
            let node = self.nodes.get_mut(&nid).unwrap();
            let mut moved: Vec<u32> = Vec::new();
            for (&role, targets) in node.edges.iter_mut() {
                if targets.remove(&remove_id) {
                    targets.insert(keep_id);
                    moved.push(role);
                }
            }
            // An edge redirected to the survivor exists there only because of
            // the merge.
            for role in moved {
                let mut d = merge_ctx.clone();
                match node.edge_deps.remove(&(role, remove_id)) {
                    Some(e) => d.extend(e),
                    None => d.extend(open.iter().copied()),
                }
                node.edge_deps.insert((role, keep_id), d);
            }
            // Update parent references
            if node.parent == Some(remove_id) {
                node.parent = Some(keep_id);
                node.created.extend(merge_ctx.iter().copied());
            }
        }

        // 4. Move the inequalities. A node distinct from the removed one is
        // distinct from the survivor, because they are now one element, so
        // the survivor takes the removed node's place in each of its groups,
        // under the merge's choice points as well as the group's. The ≤-rule
        // never merges two nodes that share a group.
        if let Some(places) = self.member_of.remove(&remove_id) {
            let kept = self.member_of.entry(keep_id).or_default();
            for (g, extra) in places {
                debug_assert!(
                    kept.iter().all(|(h, _)| *h != g),
                    "a ≤ merge joined two distinct nodes"
                );
                if kept.iter().any(|(h, _)| *h == g) {
                    continue;
                }
                let mut d = merge_ctx.clone();
                d.extend(extra);
                kept.push((g, d));
            }
            kept.sort_by_key(|(g, _)| *g);
        }

        // 5. Remove merged node
        self.nodes.remove(&remove_id);

        // 6. Clear processed set for keep_id so rules are re-applied
        self.nodes.get_mut(&keep_id).unwrap().processed.clear();

        // 7. After a prune, blocking as it now stands. A node blocked by a
        // deleted node, or under one, would keep its mark through the next
        // pass, which skips it, and stay unexpanded if that pass changes
        // nothing.
        if pruned {
            self.update_blocking();
        }
    }

    /// Delete every generated node below `top`, the nodes whose chain of
    /// parents reaches it. An individual has no parent, so none is ever
    /// deleted. An edge from a node that stays to a deleted one goes too, and
    /// that node's rules run again, since an `∃` or `≥` it met through the
    /// deleted node is unmet now. Nothing is deleted if `keep` is among them:
    /// a parent is made before its children and the ≤-rule keeps the older
    /// node, so that does not happen. Whether anything was deleted.
    fn prune_below(&mut self, top: u32, keep: u32) -> bool {
        let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
        for (&id, node) in &self.nodes {
            if let Some(p) = node.parent {
                children.entry(p).or_default().push(id);
            }
        }
        let mut pruned: HashSet<u32> = HashSet::new();
        // The data values of a removed individual or nominal node are not
        // deleted: `merge_nodes` moves them to the survivor with its edges,
        // so a value asserted on an individual merged into another is kept
        // (design, "The ≤-rule and merges"). A generated node asserts no
        // value, and the survivor takes its labels and makes again the values
        // they ask for, so its values go with its other children, as in
        // Prune(y). Kept, each was one more value for the survivor's bounds
        // to merge, and under a functional data property that chain of
        // merges made a search its object analogue finishes in a second run
        // out of time. A data value has no children, so nothing below one is.
        let keep_values = !self.blockable(top);
        let mut stack: Vec<u32> = children
            .get(&top)
            .into_iter()
            .flatten()
            .copied()
            .filter(|c| !(keep_values && self.nodes[c].data))
            .collect();
        while let Some(id) = stack.pop() {
            if pruned.insert(id) {
                stack.extend(children.get(&id).into_iter().flatten().copied());
            }
        }
        debug_assert!(!pruned.contains(&keep), "a ≤ merge kept a node below the one it removed");
        if pruned.is_empty() || pruned.contains(&keep) {
            return false;
        }
        let mut gone: Vec<u32> = pruned.iter().copied().collect();
        gone.sort_unstable();
        self.trace.record(&format!("prune: removing the nodes {gone:?} below node {top}"));
        for id in &gone {
            self.nodes.remove(id);
            self.member_of.remove(id);
        }
        self.value_unequal.retain(|(a, b, _)| !pruned.contains(a) && !pruned.contains(b));
        for node in self.nodes.values_mut() {
            let mut lost = false;
            for targets in node.edges.values_mut() {
                let before = targets.len();
                targets.retain(|t| !pruned.contains(t));
                lost |= targets.len() != before;
            }
            if lost {
                node.edges.retain(|_, targets| !targets.is_empty());
                node.edge_deps.retain(|(_, t), _| !pruned.contains(t));
                node.processed.clear();
            }
        }
        true
    }

    /// Whether node `id` carries a nominal `{a}`.
    fn carries_nominal(&self, id: u32) -> bool {
        !self.tbox.nominals.is_empty()
            && self.nodes.get(&id).is_some_and(|n| {
                n.labels.iter().any(|l| matches!(l, Concept::Atom(a) if self.tbox.nominals.contains(a)))
            })
    }

    /// Whether node `id` is blockable in the sense of SHOIQ: a generated node
    /// that carries no nominal. An individual, the node under test and a node
    /// the NN-rule made have no parent; they are nominal nodes, never blocked.
    fn blockable(&self, id: u32) -> bool {
        self.nodes.get(&id).is_some_and(|n| n.parent.is_some() && !n.data)
            && !(self.tbox.nominals_in_play && self.carries_nominal(id))
    }

    /// Which of two nodes a merge keeps, as `(keep, remove)`. A node with no
    /// parent is kept over one with a parent, as the ≤-rule of SHOIQ keeps a
    /// nominal node, so the merge never makes a nominal node a generated
    /// one. Otherwise the older node is kept, which is the ancestor when one
    /// of them is: a parent is made before its children.
    fn merge_order(&self, a: u32, b: u32) -> (u32, u32) {
        let (lo, hi) = (a.min(b), a.max(b));
        let root = |id: u32| self.nodes.get(&id).is_some_and(|n| n.parent.is_none());
        if root(hi) && !root(lo) { (hi, lo) } else { (lo, hi) }
    }

    /// Make nodes `x` and `y` one element on the choice points `dep`, and
    /// return the node kept (the one `merge_order` picks), or the clash when
    /// they are known to be different elements, on `dep` and the
    /// inequality's choice points. The o-rule of SHOIQ (Horrocks and
    /// Sattler, JAR 39, 2007) and the key rule both make two individuals'
    /// nodes one, so they share this.
    fn identify(&mut self, x: u32, y: u32, mut dep: Dep, why: Identify) -> Result<u32, Dep> {
        if self.are_distinct(x, y) {
            dep.extend(self.distinct_dep(x, y));
            self.trace.record(&match why {
                Identify::Nominal(a) => {
                    format!("Clash: nodes {x} and {y} carry the nominal {a} and are different elements")
                }
                Identify::Key => format!("Clash: nodes {x} and {y} share a key and are different elements"),
            });
            return Err(dep);
        }
        let (keep, remove) = self.merge_order(x, y);
        self.trace.record(&match why {
            Identify::Nominal(a) => format!("o-rule: node {remove} carries the nominal {a} of node {keep}"),
            Identify::Key => format!("key rule: node {remove} shares a key with node {keep}"),
        });
        self.ctx = dep;
        self.merge_nodes(keep, remove);
        Ok(keep)
    }

    /// The choice points on which node `id` is a named individual's, or
    /// `None` when it is anonymous. Only an individual written as an IRI is
    /// in NAMED (OWL 2 Direct Semantics, Section 2.2), so a blank-node
    /// individual is anonymous, and so is every node a rule made unless the
    /// o-rule merged it into an individual's node. A node carrying several
    /// names is read by its smallest; any one would do.
    fn named(&self, id: u32) -> Option<Dep> {
        let n = self.nodes.get(&id)?;
        let a = n
            .labels
            .iter()
            .filter_map(|l| match l {
                Concept::Atom(a) if self.tbox.named_nominals.contains(a) => Some(*a),
                _ => None,
            })
            .min()?;
        Some(self.label_dep(id, &Concept::Atom(a)))
    }

    /// Whether named node `id` is in `class`, a key's class.
    ///
    /// The model a complete graph stands for reads every atom off the
    /// labels, so a node is an `A` exactly when it carries `A`, and a node
    /// that gains `A` later is seen at the next application. `¬A` differs: a
    /// node with neither `A` nor `¬A` is in `¬A` in that model, but may
    /// still gain `A` on this branch, so it is open, and is branched on
    /// rather than merged.
    fn key_membership(&self, id: u32, class: &Concept) -> Membership {
        let labels = &self.nodes[&id].labels;
        match class {
            Concept::Top => Membership::In(Dep::new()),
            Concept::Atom(_) | Concept::NegAtom(_) if labels.contains(class) => {
                Membership::In(self.label_dep(id, class))
            }
            Concept::NegAtom(a) if !labels.contains(&Concept::Atom(*a)) => Membership::Open,
            _ => Membership::Out,
        }
    }

    /// The named `role`-values of `x`, in id order, each with the choice
    /// points of its edge and of its name. `successors` reads `role`, its
    /// sub-roles and the parent back-link, and every key role has an inverse
    /// (`ProcessedTBox::new`), so an assertion written from the value's side
    /// is an edge here too.
    fn named_values(&self, x: u32, role: u32) -> Vec<(u32, Dep)> {
        let mut out: Vec<(u32, Dep)> = self
            .successors(x, role)
            .into_iter()
            .filter_map(|z| {
                let mut d = self.named(z)?;
                d.extend(self.edge_dep(x, role, z));
                Some((z, d))
            })
            .collect();
        out.sort_unstable_by_key(|&(z, _)| z);
        out
    }

    /// The `d`-values of `x`, in id order: each data node with the choice
    /// points of its edge and, when the datatype checker has fixed it to one
    /// value, that value, with the choice points of fixing it.
    fn key_data_values(&self, x: u32, d: u32) -> Vec<(u32, Option<datatypes::Value>, Dep)> {
        let mut out: Vec<(u32, Option<datatypes::Value>, Dep)> = self
            .successors(x, d)
            .into_iter()
            .map(|v| {
                let mut dep = self.edge_dep(x, d, v);
                let fixed = self.data_value(v).map(|(value, vd)| {
                    dep.extend(vd);
                    value
                });
                (v, fixed, dep)
            })
            .collect();
        out.sort_unstable_by_key(|(v, _, _)| *v);
        out
    }

    /// The first open data instance of a key: two named nodes, neither out
    /// of the class, sharing a named value on each object property, and for
    /// each data property either one identical value or a pair of values
    /// the checker has not proved distinct, with at least one pair of the
    /// second kind. A pair of nodes whose values are all fixed is the key
    /// rule's, so only pairs with a node that has an open value are tried.
    /// `Err` when the work bound is reached.
    fn key_open_instance(&mut self, work: &mut KeyWork) -> Result<Option<KeyInstance>, KeyStop> {
        struct Cand {
            id: u32,
            member: Option<Dep>,
            name: Dep,
            objects: Vec<Vec<(u32, Dep)>>,
            data: Vec<Vec<(u32, Option<datatypes::Value>, Dep)>>,
            all_fixed: bool,
        }
        let tbox = Arc::clone(&self.tbox);
        let mut ids: Vec<u32> = self.nodes.keys().copied().collect();
        ids.sort_unstable();
        let named: Vec<(u32, Dep)> = ids.into_iter().filter_map(|id| Some((id, self.named(id)?))).collect();
        if named.len() < 2 {
            return Ok(None);
        }
        for key in tbox.keys.iter().filter(|k| !k.data.is_empty()) {
            let mut cands: Vec<Cand> = Vec::new();
            for (id, name) in &named {
                let member = match self.key_membership(*id, &key.class) {
                    Membership::In(d) => Some(d),
                    Membership::Open => None,
                    Membership::Out => continue,
                };
                let objects: Vec<Vec<(u32, Dep)>> = key.roles.iter().map(|&r| self.named_values(*id, r)).collect();
                let data: Vec<Vec<(u32, Option<datatypes::Value>, Dep)>> =
                    key.data.iter().map(|&dp| self.key_data_values(*id, dp)).collect();
                if objects.iter().any(Vec::is_empty) || data.iter().any(Vec::is_empty) {
                    continue;
                }
                let all_fixed = data.iter().flatten().all(|(_, v, _)| v.is_some());
                cands.push(Cand { id: *id, member, name: name.clone(), objects, data, all_fixed });
            }
            let open: Vec<usize> = (0..cands.len()).filter(|&i| !cands[i].all_fixed).collect();
            for &i in &open {
                for j in 0..cands.len() {
                    // Each pair once: with both open, from the smaller index.
                    if j == i || (!cands[j].all_fixed && j < i) {
                        continue;
                    }
                    let (x, y) = if i < j { (&cands[i], &cands[j]) } else { (&cands[j], &cands[i]) };
                    if work.charge(&mut self.budget) {
                        return Err(KeyStop::OutOfRoom);
                    }
                    let mut dep = x.name.clone();
                    dep.extend(y.name.iter().copied());
                    for m in [&x.member, &y.member].into_iter().flatten() {
                        dep.extend(m.iter().copied());
                    }
                    let mut shared = true;
                    for (xs, ys) in x.objects.iter().zip(&y.objects) {
                        let common = xs
                            .iter()
                            .find_map(|(z, zd)| ys.iter().find(|(z2, _)| z2 == z).map(|(_, wd)| (zd, wd)));
                        match common {
                            Some((a, b)) => {
                                dep.extend(a.iter().copied());
                                dep.extend(b.iter().copied());
                            }
                            None => {
                                shared = false;
                                break;
                            }
                        }
                    }
                    if !shared {
                        continue;
                    }
                    let mut pairs: Vec<(u32, u32)> = Vec::new();
                    let mut possible = true;
                    for (xs, ys) in x.data.iter().zip(&y.data) {
                        let mut settled: Option<Dep> = None;
                        let mut open_pair: Option<(u32, u32, Dep)> = None;
                        'pairs: for (v, vv, vd) in xs {
                            for (w, wv, wd) in ys {
                                if work.charge(&mut self.budget) {
                                    return Err(KeyStop::OutOfRoom);
                                }
                                if let (Some(a), Some(b)) = (vv, wv) {
                                    if a == b {
                                        let mut d = vd.clone();
                                        d.extend(wd.iter().copied());
                                        settled = Some(d);
                                        break 'pairs;
                                    }
                                    continue;
                                }
                                match self.value_relation(*v, *w) {
                                    ValueRelation::Different(_) => {}
                                    ValueRelation::Same(sd) => {
                                        let mut d = vd.clone();
                                        d.extend(wd.iter().copied());
                                        d.extend(sd);
                                        settled = Some(d);
                                        break 'pairs;
                                    }
                                    ValueRelation::Open => {
                                        if open_pair.is_none() {
                                            let mut d = vd.clone();
                                            d.extend(wd.iter().copied());
                                            open_pair = Some((*v, *w, d));
                                        }
                                    }
                                }
                            }
                        }
                        match (settled, open_pair) {
                            (Some(d), _) => dep.extend(d),
                            (None, Some((v, w, d))) => {
                                dep.extend(d);
                                pairs.push((v, w));
                            }
                            (None, None) => {
                                possible = false;
                                break;
                            }
                        }
                    }
                    if !possible || pairs.is_empty() {
                        continue;
                    }
                    let class_atom = match key.class {
                        Concept::NegAtom(a) => Some(a),
                        _ => None,
                    };
                    let open_members = [x, y].iter().filter(|c| c.member.is_none()).map(|c| c.id).collect();
                    return Ok(Some(KeyInstance { x: x.id, y: y.id, class_atom, open_members, pairs, dep }));
                }
            }
        }
        Ok(None)
    }

    /// The branch point for a data instance no deterministic rule settles.
    /// HermiT's clause for a key has `x1 = x2` and one `y ≠ z` per data
    /// property in its head, and `A(x1)`, `A(x2)` for a key on `¬A`
    /// (Glimm, Horrocks, Motik, Stoilos and Wang, JAR 53, 2014); this tries
    /// the same alternatives, with backjumping as the NN-rule has it. Each
    /// alternative settles the instance, so the rule fires once per pair of
    /// values. `None` when there is no open instance.
    fn apply_key_branch(&mut self, depth: usize) -> Option<bool> {
        let mut work = KeyWork::new();
        let inst = match self.key_open_instance(&mut work) {
            Ok(Some(i)) => i,
            Ok(None) => return None,
            Err(_) => {
                self.budget.exhausted = true;
                self.fail_dep = self.all_open();
                return Some(false);
            }
        };
        self.trace.record(&format!("key rule: nodes {} and {} may share a key through data values", inst.x, inst.y));
        let mut alts: Vec<KeyAlt> = Vec::new();
        if let Some(a) = inst.class_atom {
            alts.extend(inst.open_members.iter().map(|&m| KeyAlt::NotInClass(m, a)));
        }
        alts.push(KeyAlt::Merge);
        alts.extend(inst.pairs.iter().map(|&(v, w)| KeyAlt::Differ(v, w)));
        let choice = self.next_choice;
        self.next_choice += 1;
        let mut failed = inst.dep.clone();
        for alt in alts {
            let mut branch = self.clone();
            branch.open.push(choice);
            branch.nondeterministic = true;
            let mut d = inst.dep.clone();
            d.insert(choice);
            branch.ctx = d.clone();
            match alt {
                KeyAlt::NotInClass(m, a) => {
                    branch.add_label(m, Concept::Atom(a));
                }
                KeyAlt::Differ(v, w) => {
                    branch.add_value_inequality(v, w, d.clone());
                }
                KeyAlt::Merge => {
                    if let Some(a) = inst.class_atom {
                        for &m in &inst.open_members {
                            branch.ctx = d.clone();
                            branch.add_label(m, Concept::NegAtom(a));
                        }
                    }
                    if let Err(fd) = branch.identify(inst.x, inst.y, d.clone(), Identify::Key) {
                        failed.extend(fd.iter().copied().filter(|&c| c != choice));
                        continue;
                    }
                }
            }
            branch.ctx = branch.all_open();
            if branch.expand_deeper(depth + 1) {
                *self = branch;
                return Some(true);
            }
            self.budget.exhausted |= branch.budget.exhausted;
            if self.budget.stopped_by.is_none() {
                self.budget.stopped_by = branch.budget.stopped_by;
            }
            if self.stopped_for_the_run() {
                return Some(false);
            }
            if !branch.fail_dep.contains(&choice) {
                self.fail_dep = branch.fail_dep;
                return Some(false);
            }
            failed.extend(branch.fail_dep.iter().copied().filter(|&c| c != choice));
        }
        self.fail_dep = failed;
        Some(false)
    }

    /// The key rule (OWL 2 Direct Semantics, Section 2.3.5): two named nodes
    /// in a key's class that share a named value on each of its object
    /// properties are one element.
    ///
    /// For each key, every named node in the class becomes its tuples, one
    /// named value per property in every combination, and the tuples go into
    /// a hash map, so the work is the number of tuples, not the number of
    /// pairs of nodes. The nodes of one group are merged into one, each merge
    /// on the choice points of both names, both memberships, and for each
    /// property both edges and the value's name. A group that an earlier
    /// merge of this application changed is left to the next application,
    /// which follows at once, since a merge sends `expand` round its loop
    /// again. Only named nodes are read and merged, which makes the rule
    /// DL-safe (Motik, Sattler and Studer, JWS 3(1), 2005): no blockable node
    /// is ever touched.
    ///
    /// Whether anything changed, or why the rule stopped.
    fn apply_key_rule(&mut self) -> Result<bool, KeyStop> {
        let mut work = KeyWork::new();
        let mut ids: Vec<u32> = self.nodes.keys().copied().collect();
        ids.sort_unstable();
        let named: Vec<(u32, Dep)> = ids.into_iter().filter_map(|id| Some((id, self.named(id)?))).collect();
        if named.len() < 2 {
            return Ok(false);
        }
        let tbox = Arc::clone(&self.tbox);
        let mut changed = false;
        for key in &tbox.keys {
            // A tuple of values, and the nodes that have it, each with its
            // membership and the choice points of its name and edges.
            let mut groups: HashMap<Vec<KeyPart>, KeyGroup> = HashMap::new();
            for (id, name_dep) in &named {
                if !self.nodes.contains_key(id) {
                    continue;
                }
                let member = match self.key_membership(*id, &key.class) {
                    Membership::In(d) => Some(d),
                    Membership::Open => None,
                    Membership::Out => continue,
                };
                let mut tuples: Vec<(Vec<KeyPart>, Dep)> = vec![(Vec::new(), name_dep.clone())];
                for &r in &key.roles {
                    let values = self.named_values(*id, r);
                    let mut next = Vec::with_capacity(tuples.len() * values.len());
                    for (t, d) in &tuples {
                        for (z, zd) in &values {
                            if work.charge(&mut self.budget) {
                                return Err(KeyStop::OutOfRoom);
                            }
                            let mut t = t.clone();
                            t.push(KeyPart::Node(*z));
                            let mut d = d.clone();
                            d.extend(zd.iter().copied());
                            next.push((t, d));
                        }
                    }
                    tuples = next;
                }
                // Each data property adds the values fixed so far, one each,
                // in every combination. An identical value is one entry. A
                // value the checker has not fixed is left to
                // `apply_key_branch`, which runs once this rule has nothing
                // left to merge.
                for &dp in &key.data {
                    let mut fixed: Vec<(datatypes::Value, Dep)> = Vec::new();
                    for (_, value, dep) in self.key_data_values(*id, dp) {
                        if let Some(value) = value
                            && !fixed.iter().any(|(f, _)| *f == value)
                        {
                            fixed.push((value, dep));
                        }
                    }
                    let mut next = Vec::with_capacity(tuples.len() * fixed.len());
                    for (t, d) in &tuples {
                        for (value, vd) in &fixed {
                            if work.charge(&mut self.budget) {
                                return Err(KeyStop::OutOfRoom);
                            }
                            let mut t = t.clone();
                            t.push(KeyPart::Value(value.clone()));
                            let mut d = d.clone();
                            d.extend(vd.iter().copied());
                            next.push((t, d));
                        }
                    }
                    tuples = next;
                }
                for (t, d) in tuples {
                    groups.entry(t).or_default().push((*id, member.clone(), d));
                }
            }
            let mut groups: Vec<(Vec<KeyPart>, KeyGroup)> = groups.into_iter().filter(|(_, m)| m.len() > 1).collect();
            groups.sort_unstable_by(|a, b| a.0.cmp(&b.0));
            for (tuple, members) in groups {
                let nodes_in_tuple = tuple.iter().filter_map(|p| match p {
                    KeyPart::Node(z) => Some(z),
                    KeyPart::Value(_) => None,
                });
                if nodes_in_tuple.chain(members.iter().map(|(id, _, _)| id)).any(|id| !self.nodes.contains_key(id)) {
                    continue;
                }
                let mut survivor: Option<(u32, Dep)> = None;
                for (id, member, d) in &members {
                    let Some(md) = member else { continue };
                    if !self.nodes.contains_key(id) || survivor.as_ref().is_some_and(|(s, _)| s == id) {
                        continue;
                    }
                    let mut dep = d.clone();
                    dep.extend(md.iter().copied());
                    survivor = Some(match survivor {
                        None => (*id, dep),
                        Some((s, sd)) => {
                            dep.extend(sd);
                            let kept = self.identify(s, *id, dep.clone(), Identify::Key).map_err(KeyStop::Clash)?;
                            changed = true;
                            (kept, dep)
                        }
                    });
                }
                // A member whose membership in `¬A` is open gets `A ⊔ ¬A`, a
                // tautology on no choice point, for the ⊔-rule to branch on:
                // as an `A` the key does not bind it, as a `¬A` the next
                // application merges it. HermiT's clause for a key on `¬A`
                // has the same disjunction in its head (Glimm, Horrocks,
                // Motik, Stoilos and Wang, JAR 53, 2014).
                if let Concept::NegAtom(a) = key.class {
                    let mut sides = vec![Concept::Atom(a), Concept::NegAtom(a)];
                    sides.sort_unstable();
                    for (id, member, _) in &members {
                        if member.is_none() && self.nodes.contains_key(id) {
                            self.ctx = Dep::new();
                            changed |= self.add_label(*id, Concept::Or(sides.clone()));
                        }
                    }
                }
            }
        }
        Ok(changed)
    }

    /// The o-rule of SHOIQ (Horrocks and Sattler, JAR 39, 2007): two nodes
    /// carrying one nominal `{a}` are one element and are merged, and if they
    /// are known to be different elements that is a clash. A merge here is
    /// forced, not a choice: it depends on the two `{a}` labels and nothing
    /// else. Whether anything was merged, or the clash's choice points.
    fn apply_o_rule(&mut self) -> Result<bool, Dep> {
        let mut merged = false;
        loop {
            let mut ids: Vec<u32> = self.nodes.keys().copied().collect();
            ids.sort_unstable();
            let mut holder: HashMap<u32, u32> = HashMap::new();
            let mut found: Option<(u32, u32, u32)> = None;
            'scan: for id in ids {
                let mut atoms: Vec<u32> = self.nodes[&id]
                    .labels
                    .iter()
                    .filter_map(|l| match l {
                        Concept::Atom(a) if self.tbox.nominals.contains(a) => Some(*a),
                        _ => None,
                    })
                    .collect();
                atoms.sort_unstable();
                for a in atoms {
                    match holder.get(&a) {
                        Some(&x) => {
                            found = Some((x, id, a));
                            break 'scan;
                        }
                        None => {
                            holder.insert(a, id);
                        }
                    }
                }
            }
            let Some((x, y, a)) = found else {
                return Ok(merged);
            };
            let nominal = Concept::Atom(a);
            let mut dep = self.label_dep(x, &nominal);
            dep.extend(self.label_dep(y, &nominal));
            self.identify(x, y, dep, Identify::Nominal(a))?;
            merged = true;
        }
    }

    /// Whether `nodes` holds `m` pairwise-distinct members. Tried greedily
    /// from both ends, because the m nodes one NN-rule firing made are the
    /// newest and are pairwise distinct, and a greedy pass from the oldest
    /// can take an older node first that is distinct from none of them.
    fn has_distinct(&self, nodes: &[u32], m: usize) -> bool {
        if self.distinct_subset(nodes).len() >= m {
            return true;
        }
        let mut rev = nodes.to_vec();
        rev.reverse();
        self.distinct_subset(&rev).len() >= m
    }

    /// Where the NN-rule of SHOIQ applies: a nominal node `x` with `≤n S.C`
    /// and a blockable `S`-neighbour `y` carrying `C` whose successor `x` is
    /// (an edge from the tree into the nominal, not a successor `x` made),
    /// and no `≤m S.C` on `x` with `1 ≤ m ≤ n` that `m` pairwise-distinct
    /// nominal `S`-neighbours carrying `C` already meet. As `(x, S, n, C, y)`.
    fn nn_rule_site(&self) -> Option<(u32, u32, u32, Concept, u32)> {
        let mut ids: Vec<u32> = self.nodes.keys().copied().collect();
        ids.sort_unstable();
        for x in ids {
            if self.blockable(x) {
                continue;
            }
            let mut bounds: Vec<(u32, u32, Concept)> = self.nodes[&x]
                .labels
                .iter()
                .filter_map(|l| match l {
                    Concept::MaxCard(r, n, f) if *n >= 1 => Some((*r, *n, *f.clone())),
                    _ => None,
                })
                .collect();
            bounds.sort_unstable();
            for (role, n, filler) in bounds {
                let mut nbrs: Vec<u32> = self.successors(x, role).into_iter().collect();
                nbrs.sort_unstable();
                let pred = nbrs.iter().copied().find(|&y| {
                    self.blockable(y)
                        && self.nodes[&y].parent != Some(x)
                        && self.node_satisfies(y, &filler)
                });
                let Some(y) = pred else { continue };
                let nominal_nbrs: Vec<u32> = nbrs
                    .iter()
                    .copied()
                    .filter(|&z| !self.blockable(z) && self.node_satisfies(z, &filler))
                    .collect();
                let fixed = (1..=n).any(|m| {
                    self.nodes[&x].labels.contains(&Concept::MaxCard(role, m, Box::new(filler.clone())))
                        && self.has_distinct(&nominal_nbrs, m as usize)
                });
                if !fixed {
                    return Some((x, role, n, filler, y));
                }
            }
        }
        None
    }

    /// The NN-rule, where `nn_rule_site` found it applies. It guesses the
    /// number `m`, `1 ≤ m ≤ n`, of `S`-neighbours carrying `C` the nominal
    /// node has, puts `≤m S.C` on it and makes `m` new pairwise-distinct
    /// nominal nodes carrying `C`, which the ≤-rule then merges the blockable
    /// one into. Without it a nominal node's bound counts only the
    /// predecessors the graph holds, while the model unravelled from a
    /// blocked one has as many as the unravelling makes. `None` when the rule
    /// does not apply, else whether a branch found a model.
    fn apply_nn_rule(&mut self, depth: usize) -> Option<bool> {
        let (x, role, n, filler, y) = self.nn_rule_site()?;
        self.trace.record(&format!(
            "NN-rule: nominal node {x} bounds its {role}-neighbours at {n} and node {y} is a blockable one"
        ));
        let bound = Concept::MaxCard(role, n, Box::new(filler.clone()));
        let mut rule_dep = self.label_dep(x, &bound);
        rule_dep.extend(self.edge_dep(x, role, y));
        if filler != Concept::Top {
            rule_dep.extend(self.label_dep(y, &filler));
        }
        // The nominal `S`-neighbours carrying `C` that are already known to be
        // different elements are `k` of the `m`, so only `m - k` new ones are
        // made, each different from them. Making all `m` new left every known
        // one to be merged into one of `m` interchangeable new nodes, and the
        // search tried each of them in turn: `nn_case(3)` in
        // `tests/tableaux_nominals_test.rs` did not finish in 10 s, and now
        // takes about 4 s in a release build.
        let mut nominal_nbrs: Vec<u32> = self
            .successors(x, role)
            .into_iter()
            .filter(|&z| !self.blockable(z) && self.node_satisfies(z, &filler))
            .collect();
        nominal_nbrs.sort_unstable();
        let known = self.distinct_subset(&nominal_nbrs);
        let mut known_dep = Dep::new();
        for (i, &a) in known.iter().enumerate() {
            known_dep.extend(self.edge_dep(x, role, a));
            if filler != Concept::Top {
                known_dep.extend(self.label_dep(a, &filler));
            }
            for &b in &known[i + 1..] {
                known_dep.extend(self.distinct_dep(a, b));
            }
        }
        let k = known.len() as u32;
        let choice = self.next_choice;
        self.next_choice += 1;
        let max_nodes = crate::runtime::tableaux_max_nodes();
        // With more than `n` known, no guess is possible: that is the clash
        // the ≤-rule would find, on the same labels, edges and inequalities.
        let mut failed = rule_dep.clone();
        failed.extend(known_dep.iter().copied());
        let lo = k.max(1);
        for m in lo..=n {
            let mut branch = self.clone();
            branch.open.push(choice);
            if n > lo {
                branch.nondeterministic = true;
            }
            let mut d = rule_dep.clone();
            d.insert(choice);
            branch.ctx = d.clone();
            branch.add_label(x, Concept::MaxCard(role, m, Box::new(filler.clone())));
            let group = (m >= 2 && m > k).then(|| {
                let g = branch.distinct_groups.len() as u32;
                let mut gd = d.clone();
                gd.extend(known_dep.iter().copied());
                branch.distinct_groups.push(gd);
                for &a in &known {
                    branch.member_of.entry(a).or_default().push((g, Dep::new()));
                }
                g
            });
            let mut out_of_room = false;
            for _ in k..m {
                if branch.nodes.len() > max_nodes || branch.budget.spend() {
                    out_of_room = true;
                    break;
                }
                branch.ctx = d.clone();
                let z = branch.create_neighbour(x, role, filler.clone(), true);
                if let Some(g) = group {
                    branch.member_of.entry(z).or_default().push((g, Dep::new()));
                }
            }
            branch.ctx = branch.all_open();
            // Out of room for `m` nodes is out of room for every larger `m`.
            if out_of_room {
                self.budget.exhausted = true;
                if self.budget.stopped_by.is_none() {
                    self.budget.stopped_by = branch.budget.stopped_by;
                }
                self.fail_dep = self.all_open();
                return Some(false);
            }
            if branch.expand_deeper(depth + 1) {
                *self = branch;
                return Some(true);
            }
            self.budget.exhausted |= branch.budget.exhausted;
            if self.budget.stopped_by.is_none() {
                self.budget.stopped_by = branch.budget.stopped_by;
            }
            if self.stopped_for_the_run() {
                return Some(false);
            }
            if !branch.fail_dep.contains(&choice) {
                self.fail_dep = branch.fail_dep;
                return Some(false);
            }
            failed.extend(branch.fail_dep.iter().copied().filter(|&c| c != choice));
        }
        self.fail_dep = failed;
        Some(false)
    }

    /// Main expansion with backtracking for disjunctions and MaxCard merging.
    /// Whether a bound that holds for the whole run, the step count or the
    /// clock, has stopped a branch, and if so, leave the search.
    ///
    /// Both bounds are shared by every branch: the step counter is one counter
    /// for the run and the deadline one instant, so once either is reached
    /// every further branch stops at its first step. The ⊔- and ≤-rules used to
    /// go on to the next alternative anyway, and each one is a clone of the
    /// whole completion graph, and for a merge a `merge_nodes` too, before
    /// that first step. With up to a hundred nested choices, and a `≤` bound
    /// over many neighbours offering a merge for every pair of them, the
    /// unwinding alone kept an 18-axiom ontology running past 400 s against a
    /// 180 s ceiling. Leaving at the first such branch gives the same verdict,
    /// `Unknown`, because none of the alternatives left could have taken a
    /// step. A branch stopped by the depth or node bound is different: those
    /// bound one branch, so its siblings still run.
    fn stopped_for_the_run(&mut self) -> bool {
        if self.budget.stopped_by.is_none() {
            return false;
        }
        self.budget.exhausted = true;
        self.fail_dep = self.all_open();
        true
    }

    /// How many levels of the search run on one stack. See `expand_deeper`.
    /// Fewer than the default depth cap of 100, which ran on 2 MiB rayon
    /// threads before `expand_deeper` existed, so the levels left on the
    /// calling thread are no more than it held then.
    const LEVELS_PER_STACK: usize = 64;

    /// The stack of each thread `expand_deeper` starts, in bytes. The 64
    /// levels of `tests/tableaux_deep_search_test.rs` took between 512 KiB
    /// and 1 MiB in a debug build, where a level takes the most, so this is
    /// sixteen times that at least.
    const STACK_PER_LEVELS: usize = 16 << 20;

    /// `expand` on a branch one choice point down, at `depth`.
    ///
    /// Each level of the search is a call of `expand` inside the one above,
    /// so the stack a search needs grows with its depth, which
    /// `tableaux_max_depth` bounds and `config.toml` may raise. On the calling
    /// thread alone a deep enough search overflowed the stack, and the
    /// process aborted instead of answering (a rayon worker's stack is
    /// 2 MiB). So every `LEVELS_PER_STACK` levels the search goes on in a new
    /// thread with a stack of its own, which this one waits for. The branch
    /// is the whole search state, and the cap is a global, so the new thread
    /// sees all that this one would. A search shallower than that starts no
    /// thread. When no thread can be started, the branch stops as it does at
    /// the depth cap: it found no model and refuted nothing.
    fn expand_deeper(&mut self, depth: usize) -> bool {
        if !depth.is_multiple_of(Self::LEVELS_PER_STACK) {
            return self.expand(depth);
        }
        let joined = std::thread::scope(|s| {
            std::thread::Builder::new()
                .name("owl-dl search".to_string())
                .stack_size(Self::STACK_PER_LEVELS)
                .spawn_scoped(s, || self.expand(depth))
                .ok()
                .map(|h| h.join())
        });
        match joined {
            Some(Ok(found)) => found,
            // A panic in the search is the caller's, as on one thread.
            Some(Err(panic)) => std::panic::resume_unwind(panic),
            None => {
                self.budget.exhausted = true;
                self.fail_dep = self.all_open();
                false
            }
        }
    }

    fn expand(&mut self, depth: usize) -> bool {
        let max_depth = crate::runtime::tableaux_max_depth();
        let max_nodes = crate::runtime::tableaux_max_nodes();
        // Hitting a budget is NOT a clash. Record it so the caller can report
        // Unknown instead of asserting unsatisfiability, then unwind. The
        // `false` return here means only "this branch produced no model".
        // One step per call to `expand`, charged BEFORE the test, so the count
        // measures work attempted rather than work that happened to finish.
        let out_of_budget = self.budget.spend();
        if depth > max_depth || self.nodes.len() > max_nodes || out_of_budget {
            self.budget.exhausted = true;
            // An exhausted branch refuted nothing, so it may not license a
            // jump past any choice point.
            self.fail_dep = self.all_open();
            return false;
        }

        // Apply deterministic rules until fixpoint
        loop {
            // The deadline must be checked HERE, not only on entry to expand().
            // This fixpoint loop can run for a very long time on a single call
            // (every iteration re-runs blocking over every node), so a check
            // only at function entry lets one expansion overrun the budget
            // without bound.
            // And one per turn of the fixpoint, which is where the expensive
            // work is: every iteration re-runs blocking over every node.
            if self.budget.spend() {
                self.budget.exhausted = true;
                self.fail_dep = self.all_open();
                return false;
            }
            if let Some(d) = self.clash() {
                self.fail_dep = d;
                return false;
            }
            // The o-rule first, as SHOIQ applies it: a node a nominal is on
            // is that individual's node, and every other rule should see it
            // as one.
            if self.tbox.nominals_in_play {
                match self.apply_o_rule() {
                    Err(d) => {
                        self.fail_dep = d;
                        return false;
                    }
                    Ok(true) => {
                        self.ctx = self.all_open();
                        self.update_blocking();
                        continue;
                    }
                    Ok(false) => {}
                }
            }
            let mut changed = false;
            let mut node_ids: Vec<u32> = self.nodes.keys().copied().collect();
            // Sorted: HashMap iteration order is seeded per process, so an unsorted
            // traversal makes expansion order (and therefore which checks finish
            // inside budget) vary run to run. Node ids are assigned sequentially, so
            // sorting by id is creation order.
            node_ids.sort_unstable();

            for &nid in &node_ids {
                if !self.nodes.contains_key(&nid) || self.nodes[&nid].blocked {
                    continue;
                }

                let mut labels: Vec<Concept> = self.nodes[&nid]
                    .labels
                    .iter()
                    .filter(|l| !self.nodes[&nid].processed.contains(l))
                    .cloned()
                    .collect();
                // Sorted, like the node traversals. A label set is a HashSet
                // with a per-instance random seed, and the order rules fire in
                // decides node ids, which clash is met first and therefore the
                // dependency set a backjump follows. Unsorted, the number of
                // branches explored moved between runs of one input (#161).
                labels.sort_unstable();

                for label in labels {
                    // Everything this rule adds depends on the label that
                    // fired it.
                    self.ctx = self.label_dep(nid, &label);
                    match &label {
                        // ⊓-rule: expand conjunction
                        Concept::And(cs) => {
                            let cs = cs.clone();
                            self.nodes.get_mut(&nid).unwrap().processed.insert(label);
                            for c in cs {
                                if self.add_label(nid, c) {
                                    changed = true;
                                }
                            }
                        }
                        // ∃-rule: create successor if needed (≥1 R.C)
                        Concept::Exists(role, filler) => {
                            let role = *role;
                            let filler = *filler.clone();
                            let succs = self.successors(nid, role);
                            let has_matching =
                                succs.iter().any(|&s| self.node_satisfies(s, &filler));
                            if !has_matching {
                                self.create_successor(nid, role, filler);
                                changed = true;
                            }
                            self.nodes.get_mut(&nid).unwrap().processed.insert(label);
                        }
                        // ≥-rule: ensure at least n PAIRWISE DISTINCT
                        // R-successors with C.
                        //
                        // Counting neighbours that carry C is not enough: two
                        // of them that are not known to be distinct may be one
                        // element, and a `≤` bound on a super-role, or on a
                        // filler a `∀` gives them, merges them. So the rule
                        // looks for a set of matching neighbours that are
                        // pairwise `≠`, makes up the shortfall with new
                        // successors, and records every new one as distinct
                        // from the others and from that set. The ≤-rule never
                        // merges two distinct nodes, so the bound stays met.
                        // `≥n e.C` on an empty role is `⊥`. The first
                        // successor would clash through `add_role_edge`, but
                        // only after the loop below had made all `n` of them,
                        // and a large `n` reaches the node bound first.
                        Concept::MinCard(role, n, _)
                            if *n >= 1 && self.tbox.empty_roles.contains(role) =>
                        {
                            if self.add_label(nid, Concept::Bottom) {
                                changed = true;
                            }
                            self.nodes.get_mut(&nid).unwrap().processed.insert(label);
                        }
                        Concept::MinCard(role, n, filler) => {
                            let role = *role;
                            let n = *n as usize;
                            let filler = *filler.clone();
                            let mut matching: Vec<u32> = self
                                .successors(nid, role)
                                .into_iter()
                                .filter(|&s| self.node_satisfies(s, &filler))
                                .collect();
                            matching.sort_unstable();
                            let basis = self.distinct_subset(&matching);
                            if basis.len() < n {
                                // What makes the new nodes distinct from the
                                // basis: each member being a C-neighbour, and
                                // the basis being pairwise distinct.
                                let min_dep = self.ctx.clone();
                                let mut basis_dep = min_dep.clone();
                                for (i, &m) in basis.iter().enumerate() {
                                    basis_dep.extend(self.edge_dep(nid, role, m));
                                    if filler != Concept::Top {
                                        basis_dep.extend(self.label_dep(m, &filler));
                                    }
                                    for &o in &basis[..i] {
                                        basis_dep.extend(self.distinct_dep(o, m));
                                    }
                                }
                                // Guard EVERY iteration: n comes from an owl:minCardinality
                                // literal with no magnitude cap, so an ingested value in the
                                // billions would allocate that many nodes before the outer
                                // fixpoint check (which only runs between passes) ever sees
                                // them. Hitting the node budget is not a clash; record it and
                                // unwind so the caller reports Unknown, not a fabricated answer.
                                let max_nodes = crate::runtime::tableaux_max_nodes();
                                // One group holds the basis and the new nodes.
                                // Its set covers both reasons a pair in it is
                                // distinct, which is larger than a pair of two
                                // new nodes needs and never smaller.
                                let group = (n >= 2).then(|| {
                                    let g = self.distinct_groups.len() as u32;
                                    self.distinct_groups.push(basis_dep.clone());
                                    for &m in &basis {
                                        let places = self.member_of.entry(m).or_default();
                                        places.push((g, Dep::new()));
                                        places.sort_by_key(|(h, _)| *h);
                                    }
                                    g
                                });
                                for _ in 0..(n - basis.len()) {
                                    if self.nodes.len() > max_nodes || self.budget.spend() {
                                        self.budget.exhausted = true;
                                        self.fail_dep = self.all_open();
                                        return false;
                                    }
                                    self.ctx = min_dep.clone();
                                    let y = self.create_successor(nid, role, filler.clone());
                                    if let Some(g) = group {
                                        self.member_of.entry(y).or_default().push((g, Dep::new()));
                                    }
                                }
                                changed = true;
                            }
                            self.nodes.get_mut(&nid).unwrap().processed.insert(label);
                        }
                        // ∀-rule on a universal role: `C` on this node, and
                        // the label on every node, now and later.
                        Concept::ForAll(role, filler) if self.tbox.universal_roles.contains(role) => {
                            let filler = *filler.clone();
                            let dep = self.ctx.clone();
                            if self.add_label(nid, filler) {
                                changed = true;
                            }
                            if !self.universals.iter().any(|(c, _)| *c == label) {
                                self.universals.push((label.clone(), dep.clone()));
                                // A data value is no element of the abstract
                                // domain, so a universal role's `∀` skips it.
                                let mut ids: Vec<u32> =
                                    self.nodes.iter().filter(|(_, n)| !n.data).map(|(&id, _)| id).collect();
                                ids.sort_unstable();
                                for id in ids {
                                    self.ctx = dep.clone();
                                    if self.add_label(id, label.clone()) {
                                        changed = true;
                                    }
                                }
                            }
                            self.nodes.get_mut(&nid).unwrap().processed.insert(label);
                        }
                        // ∀1 (SROIQ; Horrocks, Kutz and Sattler, KR 2006):
                        // `∀r.C` on a role with an automaton is `∀B(i).C` on
                        // the same node, `i` the automaton's initial state.
                        // The ∀2 and ∀3 arms below walk it. The ∀+ rule is
                        // not applied: the automaton holds the transitivity
                        // of every role at or below `r`.
                        Concept::ForAll(role, filler) if self.tbox.automaton_of.contains_key(role) => {
                            let path = Concept::ForAllPath(self.tbox.automaton_of[role], 0, filler.clone());
                            if self.add_label(nid, path) {
                                changed = true;
                            }
                            self.nodes.get_mut(&nid).unwrap().processed.insert(label);
                        }
                        // ∀-rule: apply filler to all successors + inverse propagation
                        Concept::ForAll(role, filler) => {
                            let role = *role;
                            let filler = *filler.clone();
                            let mut succs: Vec<u32> = self.successors(nid, role).into_iter().collect();
                            succs.sort_unstable();
                            let forall_dep = self.ctx.clone();
                            for s in succs {
                                if !self.nodes.contains_key(&s) {
                                    continue;
                                }
                                let mut d = forall_dep.clone();
                                d.extend(self.edge_dep(nid, role, s));
                                self.ctx = d;
                                if self.add_label(s, filler.clone()) {
                                    changed = true;
                                }
                            }
                            // ∀+-rule: for every transitive `t ⊑* role`, each
                            // `t`-neighbour gets `∀t.C`, so the constraint
                            // follows a chain of `t` edges, each of which is
                            // an edge of `role`. `t = role` is the case this
                            // rule always handled; a transitive SUB-role was
                            // missed, so `∀r.C` with `Trans(s)` and `s ⊑ r`
                            // stopped after one `s` step.
                            let trans = self.tbox.trans_sub_roles.get(&role).cloned().unwrap_or_default();
                            for t in trans {
                                let mut ts: Vec<u32> = self.successors(nid, t).into_iter().collect();
                                ts.sort_unstable();
                                for s in ts {
                                    if !self.nodes.contains_key(&s) {
                                        continue;
                                    }
                                    let mut d = forall_dep.clone();
                                    d.extend(self.edge_dep(nid, t, s));
                                    self.ctx = d;
                                    let forall = Concept::ForAll(t, Box::new(filler.clone()));
                                    if self.add_label(s, forall) {
                                        changed = true;
                                    }
                                }
                            }
                            self.nodes.get_mut(&nid).unwrap().processed.insert(label);
                        }
                        // ∀2 and ∀3 (Horrocks, Kutz and Sattler, KR 2006):
                        // `∀B(q).C` puts `C` on its own node when `q` is
                        // final, and `∀B(q').C` on each `S`-neighbour for each
                        // transition `q --S--> q'`. An `S`-neighbour is one
                        // through a role at or below `S`, which is what
                        // `successors` returns. On a universal `S` every node
                        // is a neighbour, now and later, so the label goes to
                        // `universals`. This adds labels to nodes that exist
                        // and creates none, and the states are finitely many,
                        // so termination is unaffected.
                        Concept::ForAllPath(a, q, filler) => {
                            let (a, q, filler) = (*a, *q, filler.clone());
                            let tbox = Arc::clone(&self.tbox);
                            let automaton = &tbox.automata[a as usize];
                            let dep = self.ctx.clone();
                            if automaton.is_final[q as usize] && self.add_label(nid, (*filler).clone()) {
                                changed = true;
                            }
                            for &(s, next) in &automaton.next[q as usize] {
                                let moved = Concept::ForAllPath(a, next, filler.clone());
                                if tbox.universal_roles.contains(&s) {
                                    if !self.universals.iter().any(|(c, _)| *c == moved) {
                                        self.universals.push((moved.clone(), dep.clone()));
                                        let mut ids: Vec<u32> =
                                            self.nodes.iter().filter(|(_, n)| !n.data).map(|(&id, _)| id).collect();
                                        ids.sort_unstable();
                                        for id in ids {
                                            self.ctx = dep.clone();
                                            if self.add_label(id, moved.clone()) {
                                                changed = true;
                                            }
                                        }
                                    }
                                    continue;
                                }
                                let mut succs: Vec<u32> = self.successors(nid, s).into_iter().collect();
                                succs.sort_unstable();
                                for y in succs {
                                    if !self.nodes.contains_key(&y) {
                                        continue;
                                    }
                                    let mut d = dep.clone();
                                    d.extend(self.edge_dep(nid, s, y));
                                    self.ctx = d;
                                    if self.add_label(y, moved.clone()) {
                                        changed = true;
                                    }
                                }
                            }
                            self.nodes.get_mut(&nid).unwrap().processed.insert(label);
                        }
                        // Atomic labels: already handled by add_label
                        Concept::Atom(_)
                        | Concept::NegAtom(_)
                        | Concept::Top
                        | Concept::Bottom => {
                            self.nodes.get_mut(&nid).unwrap().processed.insert(label);
                        }
                        // Self rule (SROIQ; Horrocks, Kutz and Sattler, KR
                        // 2006): `∃r.Self` is an `r` edge from the node to
                        // itself. It goes in through `add_role_edge`, so `r`'s
                        // domain and range bind the node, the inverse loop is
                        // stored, and a loop on an empty role is `⊥`. The
                        // ∀-rule then reads the node as one of its own
                        // `r`-successors.
                        //
                        // It is the one rule that adds an edge between two
                        // nodes that already exist, so a `∀` this node has
                        // already expanded never saw the loop. Labels expand
                        // in sorted order and `SelfRole` sorts last, so on a
                        // node with `∀r.B` that was every time, and `∃r.Self ⊓
                        // ∀r.B ⊓ ¬B` came back satisfiable. The node's `∀`
                        // labels, and the automaton states they became, run
                        // again on the next pass.
                        Concept::SelfRole(role) => {
                            let role = *role;
                            let looped = self.nodes[&nid].edges.get(&role).is_some_and(|t| t.contains(&nid));
                            if !looped {
                                self.add_role_edge(nid, role, nid);
                                if let Some(node) = self.nodes.get_mut(&nid) {
                                    node.processed.retain(|l| !matches!(l, Concept::ForAll(..) | Concept::ForAllPath(..)));
                                }
                                changed = true;
                            }
                            self.nodes.get_mut(&nid).unwrap().processed.insert(label);
                        }
                        // `¬∃r.Self` adds nothing. `edge_clash` reads it
                        // against the node's loops.
                        Concept::NotSelfRole(_) => {
                            self.nodes.get_mut(&nid).unwrap().processed.insert(label);
                        }
                        // A data range adds nothing either. The datatype
                        // clash reads it (Horrocks and Sattler, IJCAI 2001).
                        Concept::DataRange(_) => {
                            self.nodes.get_mut(&nid).unwrap().processed.insert(label);
                        }
                        // `≤0 u.C` on a universal role is `∀u.¬C`. A larger
                        // bound counts the whole domain, which the rules below
                        // apply only among this node's neighbours, and is
                        // reported (`universal_counts`).
                        Concept::MaxCard(role, 0, filler) if self.tbox.universal_roles.contains(role) => {
                            let forall = Concept::ForAll(*role, Box::new(filler.negate()));
                            if self.add_label(nid, forall) {
                                changed = true;
                            }
                            self.nodes.get_mut(&nid).unwrap().processed.insert(label);
                        }
                        // choose-rule: every `r`-neighbour of a node carrying
                        // `≤n r.C` has to be on one side of `C`, so each one
                        // that carries neither `C` nor `¬C` gets `C ⊔ ¬C`, and
                        // the ⊔-rule below makes the choice. Without it the
                        // ≤-rule counts only neighbours that happen to carry
                        // `C`, and a neighbour with neither label is in no
                        // count: `≥3 r ⊓ ≤1 r.A ⊓ ≤1 r.¬A` had three such
                        // successors and was returned as a model.
                        //
                        // The rule waits until more than `n` neighbours do not
                        // carry `¬C`. Until then no choice can break the bound,
                        // and since the bound is never marked processed the rule
                        // looks again on every pass, so a later neighbour is
                        // not missed. The merging part of the ≤-rule runs below.
                        //
                        // At a nominal node the wait does not hold for a
                        // blockable neighbour that is not its child, an edge
                        // from the tree into the nominal. The model unravelled
                        // from a blocked node has a copy of that neighbour for
                        // every copy of the path to it, so a few neighbours in
                        // the graph can be unboundedly many in the model. Such
                        // a neighbour gets its choice at once, as in the
                        // ?-rule of Horrocks and Sattler (JAR 39, 2007), and
                        // the NN-rule then sees the ones that chose `C`. With
                        // the wait, `{o} ⊑ ≤3 r⁻.(∃q.D)` and a chain of
                        // pairwise-distinct `r`-predecessors in `∃q.(D ⊓ E)`
                        // left three of them undecided, and the blocked graph
                        // was returned as a model that breaks the bound.
                        Concept::MaxCard(role, n, filler) => {
                            let role = *role;
                            let n = *n as usize;
                            let filler = *filler.clone();
                            if matches!(filler, Concept::Top | Concept::Bottom) {
                                continue;
                            }
                            let negated = filler.negate();
                            let mut open: Vec<u32> = self
                                .successors(nid, role)
                                .into_iter()
                                .filter(|s| self.nodes.get(s).is_some_and(|y| !y.labels.contains(&negated)))
                                .collect();
                            if open.len() <= n {
                                if self.blockable(nid) {
                                    continue;
                                }
                                open.retain(|&y| self.blockable(y) && self.nodes[&y].parent != Some(nid));
                                if open.is_empty() {
                                    continue;
                                }
                            }
                            open.sort_unstable();
                            let mut sides = vec![filler.clone(), negated];
                            sides.sort_unstable();
                            let either = Concept::Or(sides);
                            let bound_dep = self.ctx.clone();
                            for y in open {
                                if self.nodes[&y].labels.contains(&filler) {
                                    continue;
                                }
                                let mut d = bound_dep.clone();
                                d.extend(self.edge_dep(nid, role, y));
                                self.ctx = d;
                                if self.add_label(y, either.clone()) {
                                    changed = true;
                                }
                            }
                        }
                        // ⊔-rule: handled below (non-deterministic)
                        Concept::Or(_) => {}
                    }
                }
            }

            self.ctx = self.all_open();
            self.update_blocking();
            if !changed {
                // The key rule last, on the graph the other rules left. It
                // reads only named nodes, which no rule makes, and their
                // edges, and a merge it makes sends the loop round again, so
                // every graph `expand` accepts is closed under it.
                if self.tbox.keys.is_empty() {
                    break;
                }
                match self.apply_key_rule() {
                    Err(KeyStop::Clash(d)) => {
                        self.fail_dep = d;
                        return false;
                    }
                    // As at the depth and node caps: this branch proved
                    // nothing, so it may not license a jump.
                    Err(KeyStop::OutOfRoom) => {
                        self.budget.exhausted = true;
                        self.fail_dep = self.all_open();
                        return false;
                    }
                    Ok(true) => {
                        self.ctx = self.all_open();
                        self.update_blocking();
                        continue;
                    }
                    Ok(false) => break,
                }
            }
        }

        if let Some(d) = self.clash() {
            self.fail_dep = d;
            return false;
        }

        // ── NN-rule, before the ≤-rule merges at a nominal node ─────────
        if self.tbox.nominals_in_play
            && let Some(found) = self.apply_nn_rule(depth)
        {
            return found;
        }

        // ── Key branch: two individuals that may share a key through data
        // values the datatype checker has not fixed ─────────────────────
        if self.tbox.keys.iter().any(|k| !k.data.is_empty())
            && let Some(found) = self.apply_key_branch(depth)
        {
            return found;
        }

        // ── ≤-rule (MaxCard) with node merging ──────────────────────────
        // Check for MaxCard violations and merge nodes.
        //
        // Every bound is checked on every pass, and none is ever marked
        // processed. A bound that holds now can be broken later in the same
        // branch: a ⊔ choice can add an existential that creates another
        // successor, or put the filler on a successor that lacked it. The rule
        // used to mark a bound processed the first time it held, so `≤1 r`
        // checked while a node had one `r`-successor was never checked again,
        // and the branch was returned as a model with two.
        let mut node_ids: Vec<u32> = self.nodes.keys().copied().collect();
        // Sorted: HashMap iteration order is seeded per process, so an unsorted
        // traversal makes expansion order (and therefore which checks finish
        // inside budget) vary run to run. Node ids are assigned sequentially, so
        // sorting by id is creation order.
        node_ids.sort_unstable();
        for &nid in &node_ids {
            if !self.nodes.contains_key(&nid) || self.nodes[&nid].blocked {
                continue;
            }

            let mut max_labels: Vec<(u32, u32, Concept)> = self.nodes[&nid]
                .labels
                .iter()
                .filter_map(|l| match l {
                    Concept::MaxCard(r, n, f) => Some((*r, *n, *f.clone())),
                    _ => None,
                })
                .collect();
            max_labels.sort_unstable();

            for (role, n, filler) in max_labels {
                let succs = self.successors(nid, role);
                let mut matching: Vec<u32> = succs
                    .iter()
                    .filter(|&&s| self.node_satisfies(s, &filler))
                    .copied()
                    .collect();
                matching.sort_unstable();

                if matching.len() as u32 > n {
                    self.trace.record(&format!(
                        "≤-rule: node {} has {} {}-successors with filler but max is {}",
                        nid,
                        matching.len(),
                        role,
                        n
                    ));

                    // The bound is NOT marked processed here, and that is the
                    // second half of making functional properties work.
                    //
                    // This used to insert the `MaxCard` label into `nid.processed`
                    // before cloning, so every branch below inherited the mark and
                    // the rule could fire at most ONCE per node. One firing is one
                    // merge, which removes one successor. With three successors
                    // under `≤1` that leaves two, the bound is still violated, and
                    // the rule is already spent — so the branch completes and is
                    // returned as a MODEL of a constraint it visibly breaks. While
                    // `≤1 R.⊤` could never fire at all that was unreachable; the
                    // moment functionality started firing, three fillers of a
                    // functional property became an ordinary input.
                    //
                    // ── TERMINATION ──
                    //
                    // The measure that decreases is the recursion depth remaining,
                    // and it decreases by one on every merge with nothing that can
                    // give it back. Each firing of this rule performs exactly one
                    // `merge_nodes` and then recurses as `expand(depth + 1)`;
                    // `expand` returns `false` on entry once `depth >
                    // tableaux_max_depth`. So a chain of merges cannot be infinite,
                    // whatever the merges do to the graph. That is the guarantee,
                    // and it does not depend on the argument below being right.
                    //
                    // The argument below is why the bound is not reached in
                    // practice. `merge_nodes` removes a node, so each merge
                    // strictly decreases `self.nodes.len()`; the only rule that
                    // increases it is `create_successor`, driven by the ∃- and
                    // ≥-rules. Those cannot form a yo-yo with this one, because
                    // `merge_nodes` UNIONS the two label sets into the survivor: if
                    // `∃R.C` and `∃R.D` forced the two successors that were just
                    // identified, the survivor carries both `C` and `D`, so the
                    // ∃-rule's `has_matching` test is satisfied for both and it
                    // creates nothing. A new successor appears only for an
                    // existential that is genuinely unsatisfied, and each
                    // existential marks itself processed on its node, so it fires
                    // at most once there. A data node is a leaf, made by an `∃` or
                    // `≥` label on its parent or by an assertion, its labels come
                    // from the finite closure of data ranges, and the datatype
                    // checker is a bounded search.
                    //
                    // ── WHY BLOCKING STILL FIRES ──
                    //
                    // `update_blocking()` runs at the end of every pass of the
                    // deterministic fixpoint loop, and the recursive
                    // `expand(depth + 1)` on the merged branch re-enters that loop
                    // from the top. So blocking is recomputed against the
                    // POST-MERGE graph before this rule looks at the graph again,
                    // and the `blocked` test at the head of this loop sees the
                    // fresh answer. The condition is pairwise anywhere blocking:
                    // the pairwise test of Horrocks and Sattler (JAR 39), which is
                    // what stays sound with inverse roles and number restrictions
                    // together, applied against any earlier node rather than only
                    // an ancestor (Motik, Shearer and Horrocks, JAIR 36); see
                    // `update_blocking`. Inverse roles and number restrictions are
                    // the combination merging puts in play, since an
                    // inverse-functional bound is a bound on `R⁻`.
                    // Merging changes node labels and edges, which is precisely
                    // what that condition is computed from, so recomputing it after
                    // every merge is not an optimisation, it is required: a node
                    // blocked before a merge may not be blocked after it.
                    //
                    // ── AND IF THE ARGUMENT IS WRONG ANYWAY ──
                    //
                    // Depth, node count and a wall clock are all checked, the clock
                    // inside the inner fixpoint loop. Exhausting any of them sets
                    // `budget.exhausted`, which callers turn into `Verdict::Unknown`
                    // and `undecided: true`. The degraded answer is "I did not
                    // finish", never a verdict.
                    // A merge is a choice point. What it moves is charged to
                    // the choice, to the `≤` label and to each candidate's
                    // edge and filler label, on top of what it depended on
                    // before; see `merge_nodes`.
                    // Why the rule fired at all: the bound, and each candidate's
                    // edge and its filler label.
                    let max_label = Concept::MaxCard(role, n, Box::new(filler.clone()));
                    let mut rule_dep = self.label_dep(nid, &max_label);
                    for &m in &matching {
                        rule_dep.extend(self.edge_dep(nid, role, m));
                        if filler != Concept::Top {
                            rule_dep.extend(self.label_dep(m, &filler));
                        }
                    }
                    // Only two nodes NOT asserted distinct may be merged. A
                    // distinct pair is not an alternative, so whatever the
                    // search concludes from the others depends on the
                    // inequality that ruled it out as well.
                    let mut pairs: Vec<(u32, u32)> = Vec::new();
                    for i in 0..matching.len() {
                        for j in (i + 1)..matching.len() {
                            let (a, b) = (matching[i], matching[j]);
                            if self.are_distinct(a, b) {
                                rule_dep.extend(self.distinct_dep(a, b));
                            } else {
                                pairs.push((a, b));
                            }
                        }
                    }
                    // More than `n` pairwise-distinct neighbours carrying the
                    // filler is a clash: no merge can bring them under the bound.
                    // When no pair is mergeable at all, `matching` itself is
                    // such a set.
                    if pairs.is_empty() || self.distinct_subset(&matching).len() as u32 > n {
                        self.trace.record(&format!(
                            "Clash: node {nid} has more than {n} pairwise-distinct {role}-neighbours \
                             with the filler"
                        ));
                        self.fail_dep = rule_dep;
                        return false;
                    }
                    let choice = self.next_choice;
                    self.next_choice += 1;
                    let alternatives = pairs.len();
                    let mut failed = rule_dep.clone();
                    for (a, b) in pairs {
                        let mut branch = self.clone();
                        branch.open.push(choice);
                        if alternatives > 1 {
                            branch.nondeterministic = true;
                        }
                        let mut d = rule_dep.clone();
                        d.insert(choice);
                        branch.ctx = d;
                        let (keep, remove) = branch.merge_order(a, b);
                        branch.merge_nodes(keep, remove);
                        branch.ctx = branch.all_open();
                        if branch.expand_deeper(depth + 1) {
                            *self = branch;
                            return true;
                        }
                        // Carry the budget flag back: a branch that ran out
                        // of room does not license "all merges clash".
                        self.budget.exhausted |= branch.budget.exhausted;
                        if self.budget.stopped_by.is_none() {
                            self.budget.stopped_by = branch.budget.stopped_by;
                        }
                        if self.stopped_for_the_run() {
                            return false;
                        }
                        // Backjump, as for a disjunction: a clash that does
                        // not depend on this merge recurs under every other.
                        if !branch.fail_dep.contains(&choice) {
                            self.fail_dep = branch.fail_dep;
                            return false;
                        }
                        let refuted: Dep = branch.fail_dep.iter().copied().filter(|&c| c != choice).collect();
                        failed.extend(refuted.iter().copied());
                        // A merge that clashed proves `a ≠ b`, on the choice
                        // points of its clash, so every later alternative is
                        // tried with that inequality (semantic branching).
                        // Without it, `≤1` over seven neighbours tried every
                        // order of the six merges that put them in one node,
                        // 56,700 leaves; see
                        // `tests/tableaux_semantic_branching_test.rs`. A branch
                        // the budget stopped refuted nothing and proves nothing.
                        if !branch.budget.exhausted {
                            let g = self.distinct_groups.len() as u32;
                            self.distinct_groups.push(refuted);
                            self.member_of.entry(a).or_default().push((g, Dep::new()));
                            self.member_of.entry(b).or_default().push((g, Dep::new()));
                        }
                    }
                    self.fail_dep = failed;
                    return false; // All merges lead to clash
                }
            }
        }

        // ── ⊔-rule: find unprocessed disjunction → branch ──────────────
        let mut node_ids: Vec<u32> = self.nodes.keys().copied().collect();
        // Sorted: HashMap iteration order is seeded per process, so an unsorted
        // traversal makes expansion order (and therefore which checks finish
        // inside budget) vary run to run. Node ids are assigned sequentially, so
        // sorting by id is creation order.
        node_ids.sort_unstable();
        for &nid in &node_ids {
            if !self.nodes.contains_key(&nid) || self.nodes[&nid].blocked {
                continue;
            }
            let mut pending_ors: Vec<Concept> = self.nodes[&nid]
                .labels
                .iter()
                .filter(|l| matches!(l, Concept::Or(_)))
                .filter(|l| !self.nodes[&nid].processed.contains(l))
                .cloned()
                .collect();
            pending_ors.sort_unstable();

            for or_concept in pending_ors {
                if let Concept::Or(ref disjuncts) = or_concept {
                    let already_has = disjuncts
                        .iter()
                        .any(|d| self.nodes[&nid].labels.contains(d));
                    if already_has {
                        self.nodes
                            .get_mut(&nid)
                            .unwrap()
                            .processed
                            .insert(or_concept);
                        continue;
                    }
                    // Branch: try each disjunct
                    self.nodes
                        .get_mut(&nid)
                        .unwrap()
                        .processed
                        .insert(or_concept.clone());
                    let or_dep = self.label_dep(nid, &or_concept);
                    let choice = self.next_choice;
                    self.next_choice += 1;
                    // Why every disjunct failed, less this choice itself.
                    let mut failed = or_dep.clone();
                    for disjunct in disjuncts {
                        let mut branch = self.clone();
                        branch.open.push(choice);
                        branch.nondeterministic = true;
                        let mut d = or_dep.clone();
                        d.insert(choice);
                        branch.ctx = d;
                        branch.add_label(nid, disjunct.clone());
                        branch.ctx = branch.all_open();
                        if branch.expand_deeper(depth + 1) {
                            // Only the model emitter asks for the graph back. See
                            // `Tableau::capture`.
                            if self.capture {
                                *self = branch;
                            } else {
                                self.nondeterministic = true;
                            }
                            return true;
                        }
                        // Same here: an exhausted disjunct is not a refuted one.
                        self.budget.exhausted |= branch.budget.exhausted;
                        if self.budget.stopped_by.is_none() {
                            self.budget.stopped_by = branch.budget.stopped_by;
                        }
                        if self.stopped_for_the_run() {
                            return false;
                        }
                        // Backjump: a clash that does not depend on this
                        // choice would recur under every other disjunct.
                        if !branch.fail_dep.contains(&choice) {
                            self.fail_dep = branch.fail_dep;
                            return false;
                        }
                        failed.extend(branch.fail_dep.iter().copied().filter(|&c| c != choice));
                    }
                    self.fail_dep = failed;
                    return false; // All branches clash
                }
            }
        }

        // Check disjointness constraints
        let mut disjoint_clash: Option<Dep> = None;
        let mut by_id: Vec<u32> = self.nodes.keys().copied().collect();
        by_id.sort_unstable();
        for (a, b) in &self.tbox.disjoint_pairs {
            for node in by_id.iter().map(|id| &self.nodes[id]) {
                if node.blocked {
                    continue;
                }
                if node.labels.contains(a) && node.labels.contains(b) {
                    self.trace
                        .record(&format!("Clash: disjoint concepts {:?} and {:?}", a, b));
                    disjoint_clash = Some(node.deps_of([a, b]).unwrap_or_else(|| self.all_open()));
                    break;
                }
            }
            if disjoint_clash.is_some() {
                break;
            }
        }
        if let Some(d) = disjoint_clash {
            self.fail_dep = d;
            return false;
        }

        true // Complete, clash-free
    }

    /// The first clash on an unblocked node, with the choice points it
    /// depends on. Nodes are visited in id order so the answer does not depend
    /// on `HashMap` iteration. A clash on an edge is recorded in the trace.
    fn clash(&mut self) -> Option<Dep> {
        let mut ids: Vec<u32> = self.nodes.keys().copied().collect();
        ids.sort_unstable();
        for id in ids {
            let n = &self.nodes[&id];
            if n.blocked {
                continue;
            }
            if let Some(d) = n.clash_dep() {
                return Some(d.unwrap_or_else(|| self.all_open()));
            }
            if let Some(d) = self.card_clash_via_hierarchy(n) {
                return Some(d.unwrap_or_else(|| self.all_open()));
            }
        }
        if let Some(d) = self.data_clash() {
            return Some(d);
        }
        let (d, why) = self.edge_clash()?;
        self.trace.record(&why);
        Some(d)
    }

    /// The set of values data node `v` may hold, the intersection of what its
    /// labels name (`up` for a positive label, the complement of `lo` for a
    /// negative one), with the choice points of those labels. A `⊔` of two
    /// ranges, which only the choose rule puts on a data node, names nothing
    /// until the ⊔-rule picks a side.
    fn value_set(&self, v: u32) -> (ValueSet, Dep) {
        let mut ids: Vec<DRange> = self.nodes[&v]
            .labels
            .iter()
            .filter_map(|l| if let Concept::DataRange(d) = l { Some(*d) } else { None })
            .collect();
        ids.sort_unstable();
        let mut dep = Dep::new();
        for d in &ids {
            dep.extend(self.label_dep(v, &Concept::DataRange(*d)));
        }
        let cached = self.tbox.data_set_cache.lock().unwrap_or_else(|e| e.into_inner()).get(&ids).cloned();
        let set = match cached {
            Some(s) => s,
            None => {
                let mut s = ValueSet::literal();
                for d in &ids {
                    if let Some((up, not_lo)) = self.tbox.data_sets.get(&d.id) {
                        s = s.intersect(if d.neg { not_lo } else { up });
                    }
                }
                let mut cache = self.tbox.data_set_cache.lock().unwrap_or_else(|e| e.into_inner());
                if cache.len() >= DATA_CACHE {
                    cache.clear();
                }
                cache.insert(ids, s.clone());
                s
            }
        };
        (set, dep)
    }

    /// The choice points data node `v` exists under: its creation and every
    /// edge from its parent to it.
    fn data_node_dep(&self, v: u32) -> Dep {
        let n = &self.nodes[&v];
        let mut d = n.created.clone();
        if let Some(pn) = n.parent.and_then(|p| self.nodes.get(&p)) {
            for (&r, targets) in &pn.edges {
                if targets.contains(&v) {
                    d.extend(pn.edge_deps.get(&(r, v)).cloned().unwrap_or_else(|| self.all_open()));
                }
            }
        }
        d
    }

    /// The data values of node `x`, sorted.
    fn data_values_of(&self, x: u32) -> Vec<u32> {
        let mut out: Vec<u32> = self.nodes[&x]
            .edges
            .values()
            .flatten()
            .copied()
            .filter(|t| self.nodes.get(t).is_some_and(|n| n.data))
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The groups of abstract nodes whose data values the checker decides
    /// together: each node that is not blocked and has a data value, joined
    /// with every other such node that a recorded value inequality relates
    /// it to (design, "Value identity across nodes"). A pair with a value
    /// whose parent is blocked is left out, since the blocker stands for that
    /// parent.
    fn data_groups(&self) -> Vec<Vec<u32>> {
        let mut ids: Vec<u32> = self
            .nodes
            .iter()
            .filter(|(_, n)| !n.data && !n.blocked)
            .map(|(&id, _)| id)
            .collect();
        ids.sort_unstable();
        ids.retain(|&x| !self.data_values_of(x).is_empty());
        let mut up: HashMap<u32, u32> = ids.iter().map(|&x| (x, x)).collect();
        fn find(up: &HashMap<u32, u32>, mut x: u32) -> u32 {
            while up[&x] != x {
                x = up[&x];
            }
            x
        }
        for (a, b, _) in &self.value_unequal {
            let parent = |v: &u32| self.nodes.get(v).and_then(|n| n.parent).filter(|p| up.contains_key(p));
            if let (Some(pa), Some(pb)) = (parent(a), parent(b)) {
                let (ra, rb) = (find(&up, pa), find(&up, pb));
                if ra != rb {
                    up.insert(ra.max(rb), ra.min(rb));
                }
            }
        }
        let mut groups: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for &x in &ids {
            groups.entry(find(&up, x)).or_default().push(x);
        }
        groups.into_values().collect()
    }

    /// The pairs of `values` (as indices) that must hold different values,
    /// with the choice points of each: two members of one inequality group,
    /// and a value of `p` and a value of `q` under one parent for each pair
    /// of disjoint data properties, and each pair `add_value_inequality`
    /// recorded. A pair `(i, i)` is a node that must differ from itself.
    fn unequal_pairs(&self, parents: &[u32], values: &[u32]) -> Vec<(usize, usize, Dep)> {
        let index: HashMap<u32, usize> = values.iter().enumerate().map(|(i, &v)| (v, i)).collect();
        let mut out = Vec::new();
        for i in 0..values.len() {
            for j in i + 1..values.len() {
                if let Some(d) = self.shared_group(values[i], values[j]) {
                    out.push((i, j, d));
                }
            }
        }
        for &x in parents {
            for &(p, q) in &self.tbox.data_disjoint {
                let on = |r: u32| {
                    let mut vs: Vec<u32> = self.successors(x, r).into_iter().filter(|v| index.contains_key(v)).collect();
                    vs.sort_unstable();
                    vs
                };
                let (ps, qs) = (on(p), on(q));
                for &a in &ps {
                    for &b in &qs {
                        let mut d = self.edge_dep(x, p, a);
                        d.extend(self.edge_dep(x, q, b));
                        let (i, j) = (index[&a], index[&b]);
                        out.push((i.min(j), i.max(j), d));
                    }
                }
            }
        }
        for (a, b, d) in &self.value_unequal {
            if let (Some(&i), Some(&j)) = (index.get(a), index.get(b)) {
                out.push((i.min(j), i.max(j), d.clone()));
            }
        }
        out
    }

    /// The datatype clash (Horrocks and Sattler, IJCAI 2001): under each
    /// group of abstract nodes that are not blocked, one value must be
    /// chosen for each data value from the set its labels name, different
    /// wherever two must differ. The checker of Motik and Horrocks (ISWC
    /// 2008) decides it. Its `Unknown`, a search that ran out of its
    /// allowance, stops the run as a spent budget does, so it is never a
    /// clash and never a model.
    ///
    /// A value whose own set is empty clashes on its labels and its
    /// existence. Otherwise the clash depends on every label, edge and
    /// inequality in the group: too large, never too small (see `Dep`).
    fn data_clash(&mut self) -> Option<Dep> {
        if !self.tbox.data_in_play && self.value_unequal.is_empty() {
            return None;
        }
        for parents in self.data_groups() {
            let mut values: Vec<u32> = parents.iter().flat_map(|&x| self.data_values_of(x)).collect();
            values.sort_unstable();
            values.dedup();
            let mut sets = Vec::with_capacity(values.len());
            let mut dep = Dep::new();
            for &v in &values {
                let (set, mut own) = self.value_set(v);
                own.extend(self.data_node_dep(v));
                if set.is_unknown() {
                    // A string set past the automaton allowance: nothing is
                    // claimed of it, so the run stops undecided, as when the
                    // checker's own allowance runs out.
                    self.budget.exhausted = true;
                    self.budget.stopped_by = Some("datatype checker");
                    self.trace.record(&format!(
                        "datatype checker: the strings of data node {v} passed the automaton allowance, so the run stops undecided"
                    ));
                    return Some(self.all_open());
                }
                if set.count() == 0 {
                    self.trace.record(&format!("datatype clash: no value fits data node {v}"));
                    return Some(own);
                }
                dep.extend(own);
                sets.push(set);
            }
            let unequal = self.unequal_pairs(&parents, &values);
            if let Some((i, _, d)) = unequal.iter().find(|(i, j, _)| i == j) {
                let mut own = d.clone();
                own.extend(self.data_node_dep(values[*i]));
                self.trace.record(&format!("datatype clash: data node {} must differ from itself", values[*i]));
                return Some(own);
            }
            if unequal.is_empty() {
                continue;
            }
            let pairs: Vec<(usize, usize)> = unequal.iter().map(|&(i, j, _)| (i, j)).collect();
            match datatypes::satisfiable(&sets, &pairs, DATA_ALLOWANCE) {
                Answer::Sat => {}
                Answer::Unsat => {
                    for (_, _, d) in unequal {
                        dep.extend(d);
                    }
                    self.trace.record(&format!("datatype clash: the values under nodes {parents:?} cannot differ as they must"));
                    return Some(dep);
                }
                Answer::Unknown => {
                    self.budget.exhausted = true;
                    self.budget.stopped_by = Some("datatype checker");
                    self.trace.record("datatype checker: its allowance ran out, so the run stops undecided");
                    return Some(self.all_open());
                }
            }
        }
        None
    }

    /// The one value data node `v` can hold, when its set has exactly one,
    /// with the choice points of the labels that fix it. The set holds the
    /// exact one, so the node holds that value or the branch clashes. A range
    /// read by `Approx` fixes nothing it does not surely fix. `None` for a
    /// node that is not a data node.
    pub(crate) fn data_value(&self, v: u32) -> Option<(datatypes::Value, Dep)> {
        if !self.nodes.get(&v)?.data {
            return None;
        }
        let (set, dep) = self.value_set(v);
        if set.count() != 1 {
            return None;
        }
        set.values(1).into_iter().next().map(|x| (x, dep))
    }

    /// `Same`, `Different` or `Open` for data nodes `v` and `w`; `Open` when
    /// either is not a data node. Different when one inequality group holds
    /// both, when they are values of one parent on two disjoint data
    /// properties, when an inequality was recorded between them, or when
    /// their sets do not meet; Same when both are fixed to one value.
    pub(crate) fn value_relation(&self, v: u32, w: u32) -> ValueRelation {
        if ![v, w].iter().all(|x| self.nodes.get(x).is_some_and(|n| n.data)) {
            return ValueRelation::Open;
        }
        if v == w {
            return ValueRelation::Same(Dep::new());
        }
        if let Some(d) = self
            .shared_group(v, w)
            .or_else(|| self.disjoint_dep(v, w))
            .or_else(|| self.recorded_inequality(v, w))
        {
            return ValueRelation::Different(d);
        }
        let (sv, mut d) = self.value_set(v);
        let (sw, dw) = self.value_set(w);
        d.extend(dw);
        if sv.intersect(&sw).count() == 0 {
            return ValueRelation::Different(d);
        }
        match (self.data_value(v), self.data_value(w)) {
            (Some((x, _)), Some((y, _))) if x == y => ValueRelation::Same(d),
            _ => ValueRelation::Open,
        }
    }

    /// Record that data nodes `v` and `w` must hold different values, on the
    /// choice points `dep`. The datatype clash honours it from its next call
    /// on, across parents, and depends on `dep` when it fires. The key
    /// branch calls it (`Tableau::apply_key_branch`).
    pub(crate) fn add_value_inequality(&mut self, v: u32, w: u32, dep: Dep) {
        debug_assert!(
            [v, w].iter().all(|x| self.nodes.get(x).is_some_and(|n| n.data)),
            "a value inequality relates two data nodes"
        );
        self.value_unequal.push((v, w, dep));
    }

    /// The choice points of `v` and `w` being values of one parent on two
    /// disjoint data properties, if they are.
    fn disjoint_dep(&self, v: u32, w: u32) -> Option<Dep> {
        let x = self.nodes.get(&v)?.parent?;
        if self.nodes.get(&w)?.parent != Some(x) {
            return None;
        }
        for &(p, q) in &self.tbox.data_disjoint {
            for (a, b) in [(p, q), (q, p)] {
                if self.successors(x, a).contains(&v) && self.successors(x, b).contains(&w) {
                    let mut d = self.edge_dep(x, a, v);
                    d.extend(self.edge_dep(x, b, w));
                    return Some(d);
                }
            }
        }
        None
    }

    /// The choice points of a recorded inequality between `v` and `w`, if one
    /// was recorded.
    fn recorded_inequality(&self, v: u32, w: u32) -> Option<Dep> {
        self.value_unequal
            .iter()
            .find(|(a, b, _)| (*a, *b) == (v, w) || (*a, *b) == (w, v))
            .map(|(_, _, d)| d.clone())
    }

    /// Whether some stored edge says `x r y`, with the choice points that edge
    /// depends on.
    ///
    /// An edge from `x` to `y` on `r` or a sub-role of it says so, and so does
    /// an edge from `y` to `x` on `r⁻` or a sub-role of that: the hierarchy is
    /// closed under inverses only for roles that have one, so both directions
    /// are read. A universal role relates every pair, on no choice. Every edge
    /// clash reads this one helper, so no two of them can disagree about
    /// whether two nodes are related.
    fn related(&self, x: u32, r: u32, y: u32) -> Option<Dep> {
        if self.tbox.universal_roles.contains(&r) {
            return Some(Dep::new());
        }
        let on = |from: u32, role: u32, to: u32| -> Option<Dep> {
            let n = self.nodes.get(&from)?;
            let mut roles = vec![role];
            if let Some(subs) = self.tbox.super_to_sub.get(&role) {
                roles.extend(subs.iter().copied());
            }
            roles.sort_unstable();
            roles.into_iter().find_map(|t| {
                n.edges.get(&t).is_some_and(|ts| ts.contains(&to)).then(|| {
                    n.edge_deps.get(&(t, to)).cloned().unwrap_or_else(|| self.all_open())
                })
            })
        };
        on(x, r, y).or_else(|| self.tbox.inverse_roles.get(&r).and_then(|&inv| on(y, inv, x)))
    }

    /// The clashes that are about edges rather than labels (SROIQ; Horrocks,
    /// Kutz and Sattler, KR 2006): `¬∃r.Self` on a node that is `r`-related to
    /// itself, and two nodes related by both roles of a disjoint pair, a loop
    /// included, so an asymmetric role is irreflexive. Blocked nodes are
    /// skipped, as in `clash`: a blocked node is replaced by its blocker in
    /// the model. With the clash's choice points comes the line `clash` puts
    /// in the explanation trace.
    fn edge_clash(&self) -> Option<(Dep, String)> {
        if !self.tbox.edge_constraints {
            return None;
        }
        let mut ids: Vec<u32> = self.nodes.keys().copied().collect();
        ids.sort_unstable();
        for &x in &ids {
            let n = &self.nodes[&x];
            if n.blocked {
                continue;
            }
            let mut not_self: Vec<u32> = n
                .labels
                .iter()
                .filter_map(|l| if let Concept::NotSelfRole(r) = l { Some(*r) } else { None })
                .collect();
            not_self.sort_unstable();
            for r in not_self {
                if let Some(mut d) = self.related(x, r, x) {
                    d.extend(self.label_dep(x, &Concept::NotSelfRole(r)));
                    return Some((d, format!("Clash: node {x} carries ¬∃{r}.Self and is its own {r}-neighbour")));
                }
            }
            if self.tbox.disjoint_by_role.is_empty() {
                continue;
            }
            // Each stored edge, by its role, against the pairs it can bear
            // on. A clash needs a stored edge on at least one of the two
            // roles; the case with neither is the both-universal one, which
            // `ProcessedTBox::new` makes `⊥`. Both directions are tried,
            // since an edge stored at `x` can say `y r x`.
            let mut edges: Vec<(u32, u32)> =
                n.edges.iter().flat_map(|(&t, ys)| ys.iter().map(move |&y| (t, y))).collect();
            edges.sort_unstable();
            for (t, y) in edges {
                let Some(pairs) = self.tbox.disjoint_by_role.get(&t) else { continue };
                for &(r, s) in pairs {
                    for (a, b) in [(x, y), (y, x)] {
                        if let (Some(mut d), Some(e)) = (self.related(a, r, b), self.related(a, s, b)) {
                            d.extend(e);
                            return Some((
                                d,
                                format!("Clash: node {a} is related to node {b} by both {r} and {s}, which are disjoint"),
                            ));
                        }
                    }
                }
            }
        }
        None
    }

    /// ≥n1 R.C against ≤n2 R.D where n1 > n2 and C ⊑ D.
    ///
    /// `TNode::has_clash` only fires when the two fillers are syntactically equal
    /// or the max's filler is ⊤. That misses the common shape where a class
    /// asserts ≥2 R.C while inheriting ≤1 R.D from an ancestor with C ⊑ D: every
    /// C-successor is also a D-successor, so the bound is violated and the class
    /// is unsatisfiable.
    ///
    /// Measured on the GCHQ-published hqdm.owl, whose 39 unsatisfiable classes
    /// are all of this shape. Ablating its cardinality axioms takes the count to
    /// 0, while ablating rdfs:domain, rdfs:range or owl:disjointWith each leave
    /// all 39 standing.
    fn card_clash_via_hierarchy(&self, n: &TNode) -> Option<Option<Dep>> {
        let subsumed = |a: &Concept, b: &Concept| -> bool {
            match (a, b) {
                (Concept::Atom(x), Concept::Atom(y)) => {
                    x == y
                        || self
                            .tbox
                            .class_closure
                            .get(x)
                            .is_some_and(|anc| anc.contains(y))
                }
                _ => false,
            }
        };
        let mut sorted: Vec<&Concept> = n.labels.iter().collect();
        sorted.sort_unstable();
        for &label in &sorted {
            let (r1, n1, f1) = match label {
                Concept::MinCard(r, k, f) => (*r, *k, f.as_ref()),
                Concept::Exists(r, f) => (*r, 1u32, f.as_ref()),
                _ => continue,
            };
            for &other in &sorted {
                if let Concept::MaxCard(r2, n2, f2) = other
                    && r1 == *r2
                    && n1 > *n2
                    && subsumed(f1, f2)
                {
                    return Some(n.deps_of([label, other]));
                }
            }
        }
        None
    }

    /// Applies pairwise ANYWHERE blocking to every node, and marks the
    /// descendants of a blocked node indirectly blocked.
    ///
    /// The blocker used to have to be an ANCESTOR. On an EL ontology with long
    /// chains of existentials over distinct classes (ORE 2015 `ore_ont_11497`,
    /// an anatomy ontology whose developmental stages are each `preceded_by`
    /// the last, with about three existentials per class) no ancestor ever
    /// repeats a label before the chain ends, so every distinct path was
    /// expanded separately and the tree grew exponentially with the chain's
    /// depth: 21 s, one class undetermined, and a different answer on each run
    /// as the budget fell in a different place. Anywhere blocking lets ANY
    /// earlier node with the same pairwise signature block, so each signature
    /// is expanded once. It is sound for SHIQ with the pairwise condition
    /// below (Motik, Shearer and Horrocks, *Hypertableau Reasoning for
    /// Description Logics*, JAIR 36, 2009, section 5), and it is what HermiT
    /// does.
    ///
    /// Nodes are visited in id order, which is creation order, so a blocker is
    /// always older than the node it blocks and never its descendant. Only an
    /// unblocked, blockable node goes into the index, so no blocker is itself
    /// blocked. A node whose parent is blocked, directly or indirectly, is
    /// indirectly blocked and gets no rule, which is what makes the unravelled
    /// model well defined. A merge can point a node at a parent with a larger
    /// id; that parent's status is not yet known when the child is visited, so
    /// the child is simply not treated as indirectly blocked. Blocking less only
    /// costs expansion, never soundness.
    fn update_blocking(&mut self) {
        let mut node_ids: Vec<u32> = self.nodes.keys().copied().collect();
        node_ids.sort_unstable();
        let mut blocked_now: HashSet<u32> = HashSet::new();
        let mut decided: HashMap<u32, Option<u32>> = HashMap::new();
        let mut index: HashMap<Vec<Concept>, Vec<u32>> = HashMap::new();
        for &nid in &node_ids {
            let node = &self.nodes[&nid];
            if node.data {
                continue;
            }
            let Some(parent) = node.parent else {
                // A root is never blocked and never blocks.
                decided.insert(nid, None);
                continue;
            };
            // Nor is a node carrying a nominal: it is a nominal node, which
            // the o-rule merges into its individual's.
            if self.tbox.nominals_in_play && self.carries_nominal(nid) {
                decided.insert(nid, None);
                continue;
            }
            if blocked_now.contains(&parent) {
                blocked_now.insert(nid);
                decided.insert(nid, None);
                continue;
            }
            let mut sig: Vec<Concept> = node.labels.iter().cloned().collect();
            sig.sort_unstable();
            let blocker = index
                .get(&sig)
                .and_then(|cands| cands.iter().copied().find(|&t| self.pairwise_blocks(t, nid)));
            match blocker {
                Some(t) => {
                    blocked_now.insert(nid);
                    decided.insert(nid, Some(t));
                }
                None => {
                    decided.insert(nid, None);
                    index.entry(sig).or_default().push(nid);
                }
            }
        }
        // A data value is blocked exactly when its parent is, and never
        // blocks (design, "Blocking"). It is decided after every abstract
        // node, so the order of ids does not matter: a merge can give a value
        // a parent younger than itself.
        for &nid in &node_ids {
            let n = &self.nodes[&nid];
            if n.data {
                if n.parent.is_some_and(|p| blocked_now.contains(&p)) {
                    blocked_now.insert(nid);
                }
                decided.insert(nid, None);
            }
        }
        for (nid, blocker) in decided {
            let n = self.nodes.get_mut(&nid).unwrap();
            n.blocked = blocked_now.contains(&nid);
            n.blocker = blocker;
        }
    }

    /// Whether `t` blocks `s` under the pairwise condition, labels of the two
    /// nodes already known to be equal.
    ///
    /// Horrocks and Sattler, *A Tableau Decision Procedure for SHOIQ* (JAR 39,
    /// 2007): once a logic has BOTH inverse roles and number restrictions,
    /// single-node blocking is not sound, because unravelling replicates the
    /// fragment between a blocked node and its blocker, and with inverse roles a
    /// node constrains its predecessor, so the contexts have to match too. For
    /// `s` a blockable successor of `s'` and `t` one of `t'`, `t` blocks `s`
    /// iff `L(s) = L(t)`, `L(s') = L(t')`, `L(s,s') = L(t,t')` and
    /// `L(s',s) = L(t',t)`. Equality, not inclusion.
    fn pairwise_blocks(&self, t: u32, s: u32) -> bool {
        let (Some(sn), Some(tn)) = (self.nodes.get(&s), self.nodes.get(&t)) else {
            return false;
        };
        let (Some(sp), Some(tp)) = (sn.parent, tn.parent) else {
            return false;
        };
        let (Some(spn), Some(tpn)) = (self.nodes.get(&sp), self.nodes.get(&tp)) else {
            return false;
        };
        // With nominals the two predecessors have to be blockable as well
        // (SHOIQ, the definition of blocking): a nominal node is one element
        // however the tree below it is unravelled.
        if self.tbox.nominals_in_play && (!self.blockable(sp) || !self.blockable(tp)) {
            return false;
        }
        t < s
            && tn.labels == sn.labels
            && tpn.labels == spn.labels
            && self.roles_between(tp, t) == self.roles_between(sp, s)
            && self.roles_between(t, tp) == self.roles_between(s, sp)
    }

    /// The set of roles labelling the edge from `from` to `to`.
    fn roles_between(&self, from: u32, to: u32) -> BTreeSet<u32> {
        match self.nodes.get(&from) {
            Some(n) => n
                .edges
                .iter()
                .filter(|(_, targets)| targets.contains(&to))
                .map(|(r, _)| *r)
                .collect(),
            None => BTreeSet::new(),
        }
    }

    /// The node that directly blocks `s`, as `update_blocking` last decided.
    /// Split out so that the model emitter can fold a blocked node into the
    /// node that blocks it, which is the only way a completion graph with
    /// blocking becomes a finite interpretation. One decision, one place: the
    /// emitter reads the blocker the expansion used rather than recomputing
    /// one under a condition that could drift from it.
    fn blocker_of(&self, s: u32) -> Option<u32> {
        self.nodes.get(&s).and_then(|n| n.blocker)
    }
}

// ── DL Reasoner (Public API) ────────────────────────────────────────────

pub struct DlReasoner {
    interner: Interner,
    tbox: Arc<ProcessedTBox>,
    named_classes: HashSet<u32>,
    thing_id: u32,
    nothing_id: u32,
    individual_types: HashMap<u32, HashSet<u32>>,
    individual_anon_types: HashMap<u32, Vec<Concept>>,
    role_assertions: Vec<(u32, u32, u32)>,
    data_assertions: Vec<(u32, u32, u32)>,
    /// What the parser read approximately or not at all, with counts, which
    /// `constructs_not_modelled` reports (design, "Reporting").
    data_notes: BTreeMap<&'static str, u64>,
    /// `(subject, property, range of {v})` for each literal assertion on a
    /// data property as given (design, "Which literal assertions are data").
    /// `plant_abox` makes each a data node under its subject.
    data_values: Vec<(u32, u32, u32)>,
    definitions: HashMap<u32, Concept>,
    /// Sub-class closure over asserted rdfs:subClassOf, used by realization.
    subclass_closure: HashMap<u32, HashSet<u32>>,
    /// How LONG a phase of the run may take, in milliseconds. `None` means no
    /// time limit (the node/depth budgets still apply).
    ///
    /// A DURATION, not an instant, and the difference was a defect. This used to
    /// hold one `Instant` computed when the reasoner was CONSTRUCTED, shared by
    /// the satisfiability sweep, the subsumption sweep and the ABox check. One
    /// shared instant is not a per-test budget and it is not a per-phase budget:
    /// it is a budget for the whole run, handed out oldest-first. A
    /// classification that used the clock up left the ABox check starting already
    /// expired, and it reported `undecided` on an ABox it decides in
    /// microseconds. Honest, but a loaded machine silently degraded an answer
    /// that was there for the taking, and the output gave a reader no way to see
    /// that classification was what spent it.
    ///
    /// Each phase now opens its own from this duration, and no cap was raised:
    /// the number is unchanged and the node and depth caps are untouched. Which
    /// phase ran out is reported in `budget_exhausted_in`. See `phase_deadline`
    /// for why the unit is a phase rather than a single test, which is what the
    /// setting's own name says, and `phase_deadline_within` for how
    /// `classify_timeout_ms` is intersected into it so that no phase can outlive
    /// the run's ceiling.
    budget_ms: Option<u64>,
    /// The axioms as the OWL parser read them, before `ProcessedTBox` absorbed,
    /// rewrote and folded them. A model certificate is written against these, so
    /// that what the checker verifies is the ontology's own axioms rather than
    /// the reasoner's internal encoding of them.
    source: Arc<AxiomSource>,
    /// How many cardinality restrictions, functional and inverse-functional
    /// declarations included, are on a role that is not simple. See
    /// `constructs_not_modelled`.
    non_simple_cardinalities: u64,
    /// Whether every satisfiability test runs with the individuals in it,
    /// which is when an axiom or an individual's type uses a universal role.
    /// Without one a class satisfiable on its own is satisfiable beside a
    /// consistent ABox, because two models side by side are a model. With
    /// one they are not: `∃u.C ⊑ C` and an individual disjoint from `C` make
    /// `C` empty, which no test of `C` alone can see.
    abox_in_every_test: bool,
    /// How many number restrictions on a universal role are read only
    /// approximately. See `ProcessedTBox::universal_counts`.
    universal_counts: u64,
    /// How many statements say an individual differs from itself. See
    /// `ParseResult::self_differences`.
    self_differences: u64,
    /// How many `owl:propertyChainAxiom` lists the parser could not read as
    /// a chain. See `ParseResult::chains_unread`.
    chains_unread: u64,
    /// How many property chains with two members or more the parser read.
    /// `constructs_not_modelled` lists them when no automaton was built.
    chains_read: u64,
    /// Every individual, with the atom of its nominal. See
    /// `ParseResult::nominals`.
    nominals: std::collections::BTreeMap<u32, u32>,
    /// The other way round: a nominal's atom, with its individual.
    nominal_individual: HashMap<u32, u32>,
    /// The atoms of the nominals some axiom or individual's type mentions.
    mentioned_nominals: HashSet<u32>,
    /// How many `owl:hasKey` axioms the graph has, modelled or not. The ABox
    /// model certificate is refused when there is one, and a refutation that
    /// finds nothing says how many it left out.
    key_axioms: u64,
    /// The keys the tableau does not model, by the entry they are listed
    /// under. See `from_graph`.
    keys_not_modelled: std::collections::BTreeMap<&'static str, u64>,
}

/// The parsed axioms, kept whole for the model emitter.
///
/// `ProcessedTBox` is a compilation target: it absorbs atomic left-hand sides
/// into `concept_defs`, turns the rest into `¬C ⊔ D`, splits disjunctive
/// left-hand sides and lifts domain and range out of the axiom list entirely.
/// Certifying a model against THAT would certify the reasoner's encoding
/// against itself. This is the input to that compilation, kept so the checker
/// can be pointed at the axioms instead.
struct AxiomSource {
    axioms: Vec<(Concept, Concept)>,
    disjoint_pairs: Vec<(Concept, Concept)>,
    role_domains: Vec<(u32, Concept)>,
    role_ranges: Vec<(u32, Concept)>,
    sub_to_super: HashMap<u32, HashSet<u32>>,
    transitive_roles: HashSet<u32>,
    inverse_roles: HashMap<u32, u32>,
    functional_roles: HashSet<u32>,
    inv_functional_roles: HashSet<u32>,
}

impl DlReasoner {
    pub fn from_graph(graph: &Arc<GraphStore>) -> anyhow::Result<Self> {
        Self::from_triples(graph.all_triples()?)
    }

    /// `from_graph` over triples already in the store's N-Triples spelling.
    ///
    /// `from_graph` is this function applied to `graph.all_triples()`, so the
    /// two read one triple set identically. The justification search
    /// (`crate::justify_dl`) builds one reasoner per candidate subset, and
    /// going through a store for each would only respell what it already has.
    pub(crate) fn from_triples(triples: Vec<(String, String, String)>) -> anyhow::Result<Self> {
        let parser = OwlParser::new(triples);
        let mut result = parser.parse();

        // Transitive closure of asserted CLASS subsumption, so an individual typed
        // EnumerationTerm satisfies a conjunct requiring ClassTerm.
        //
        // Built from the axiom list, not from `sub_to_super`: that map is the ROLE hierarchy
        // (rdfs:subPropertyOf). Using it here silently produced an empty class closure and
        // no individual ever matched a definition naming a superclass.
        let mut direct: HashMap<u32, HashSet<u32>> = HashMap::new();
        for (sub, sup) in &result.axioms {
            if let (Concept::Atom(a), Concept::Atom(b)) = (sub, sup)
                && a != b {
                    direct.entry(*a).or_default().insert(*b);
                }
        }
        let mut closure: HashMap<u32, HashSet<u32>> = HashMap::new();
        for sub in direct.keys().copied().collect::<Vec<_>>() {
            let mut seen: HashSet<u32> = HashSet::new();
            let mut stack: Vec<u32> = direct.get(&sub).map(|v| v.iter().copied().collect()).unwrap_or_default();
            while let Some(x) = stack.pop() {
                if seen.insert(x)
                    && let Some(next) = direct.get(&x) {
                        stack.extend(next.iter().copied());
                    }
            }
            closure.insert(sub, seen);
        }

        let source = Arc::new(AxiomSource {
            axioms: result.axioms.clone(),
            disjoint_pairs: result.disjoint_pairs.clone(),
            role_domains: result.role_domains.clone(),
            role_ranges: result.role_ranges.clone(),
            sub_to_super: result.sub_to_super.clone(),
            transitive_roles: result.transitive_roles.clone(),
            inverse_roles: result.inverse_roles.clone(),
            functional_roles: result.functional_roles.clone(),
            inv_functional_roles: result.inv_functional_roles.clone(),
        });

        let key_roles: Vec<u32> = result.keys.iter().flat_map(|k| k.roles.iter().copied()).collect();
        let mut tbox = ProcessedTBox::new(
            &result.axioms,
            &result.disjoint_pairs,
            RoleAxioms {
                transitive_roles: result.transitive_roles,
                sub_to_super: &result.sub_to_super,
                inverse_roles: result.inverse_roles,
                functional_roles: &result.functional_roles,
                inv_functional_roles: &result.inv_functional_roles,
                role_domains: &result.role_domains,
                role_ranges: &result.role_ranges,
                disjoint_roles: &result.disjoint_roles,
                asymmetric_roles: &result.asymmetric_roles,
                data_roles: &result.data_roles,
                chains: &result.chains,
                key_roles: &key_roles,
            },
            &mut result.interner,
        );
        tbox.edge_constraints = result.self_restrictions || !tbox.disjoint_roles.is_empty();
        // The two readings of every data range, and whether the datatype
        // clash has anything to read (design, "Rules").
        for (&id, range) in &result.data_ranges {
            let (up, lo) = range.read();
            tbox.data_sets.insert(id, (up, lo.complement()));
        }
        tbox.data_disjoint = result.data_disjoint.clone();
        tbox.data_in_play = !tbox.data_sets.is_empty() || !tbox.data_disjoint.is_empty();

        // Equality and inequality between individuals, through their
        // nominals: `a = b` is `{b}` on `a` and `a ≠ b` is `¬{b}` on `a`.
        for &(a, b) in &result.same_individuals {
            if a != b {
                let nb = result.nominals[&b];
                result.individual_anon_types.entry(a).or_default().push(Concept::Atom(nb));
            }
        }
        for &(a, b) in &result.different_individuals {
            let nb = result.nominals[&b];
            result.individual_anon_types.entry(a).or_default().push(Concept::NegAtom(nb));
        }
        tbox.nominals = result.nominals.values().copied().collect();
        let uses_nominal = |c: &Concept| concept_mentions_any(c, &tbox.nominals);
        let tbox_nominals = result.axioms.iter().any(|(a, b)| uses_nominal(a) || uses_nominal(b))
            || result.disjoint_pairs.iter().any(|(a, b)| uses_nominal(a) || uses_nominal(b))
            || result.role_domains.iter().chain(&result.role_ranges).any(|(_, c)| uses_nominal(c));
        tbox.nominals_in_play =
            tbox_nominals || result.individual_anon_types.values().flatten().any(uses_nominal);
        // The nominals an axiom or a type mentions. Only an individual among
        // them needs a node when nothing else gives it one.
        let mut mentioned_nominals: HashSet<u32> = HashSet::new();
        for c in result
            .axioms
            .iter()
            .chain(&result.disjoint_pairs)
            .flat_map(|(a, b)| [a, b])
            .chain(result.role_domains.iter().chain(&result.role_ranges).map(|(_, c)| c))
            .chain(result.individual_anon_types.values().flatten())
        {
            collect_atoms_among(c, &tbox.nominals, &mut mentioned_nominals);
        }

        // Keys. Sorted here and not in the parser, because whether the key
        // rule decides a key exactly depends on the role hierarchy. A key on
        // `owl:Nothing` or with an empty property can never fire, so it is
        // dropped, which is exact. The rest the rule does not decide are
        // listed under their own names. See `Key`.
        tbox.named_nominals = result
            .nominals
            .iter()
            .filter(|&(&ind, _)| result.interner.resolve(ind).starts_with('<'))
            .map(|(_, &atom)| atom)
            .collect();
        let mut keys_not_modelled: std::collections::BTreeMap<&'static str, u64> =
            std::collections::BTreeMap::new();
        if result.keys_unreadable > 0 {
            keys_not_modelled.insert("owl:hasKey the tableau could not read", result.keys_unreadable);
        }
        // The test for a non-simple role below, where the cardinalities
        // read it.
        let key_non_simple = |r: &u32| tbox.trans_sub_roles.contains_key(r) || tbox.chain_roles.contains(r);
        let mut kept: Vec<Key> = Vec::new();
        for k in std::mem::take(&mut result.keys) {
            if k.class == Concept::Bottom || k.roles.iter().chain(&k.data).any(|r| tbox.empty_roles.contains(r)) {
                continue;
            }
            let entry = if !matches!(k.class, Concept::Top | Concept::Atom(_) | Concept::NegAtom(_)) {
                Some("owl:hasKey on a class expression")
            } else if k.roles.iter().any(|r| tbox.universal_roles.contains(r)) {
                Some("owl:hasKey on owl:topObjectProperty")
            } else if k.roles.iter().any(key_non_simple) {
                Some("owl:hasKey on a non-simple property")
            } else {
                None
            };
            match entry {
                Some(e) => *keys_not_modelled.entry(e).or_default() += 1,
                None => kept.push(Key { class: k.class, roles: k.roles, data: k.data }),
            }
        }
        tbox.keys = kept;
        let tbox = Arc::new(tbox);

        // With a nominal in the TBox a class is satisfiable only together with
        // the individuals, as with a universal role: `C ⊑ ∃r.{a}` and `a` an
        // individual typed `∀r⁻.¬C` make `C` empty.
        let mut abox_in_every_test = tbox.universal_in_tbox || tbox_nominals;
        let mut universal_counts = tbox.universal_counts.clone();
        for c in result.individual_anon_types.values().flatten() {
            universal_uses(c, &tbox.universal_roles, &mut abox_in_every_test, &mut universal_counts);
        }

        // A role is simple when no transitive role is a sub-role of it or of
        // its inverse, which is exactly when the ∀+ rule has nothing to read
        // for it: `trans_sub_roles` is computed over the hierarchy closed under
        // inverses, with the inverse of a transitive role transitive. Nor is
        // it simple when it is at or above the head of a chain (`chain_roles`;
        // OWL 2 Structural Specification, Section 11.1). An inverse-functional
        // `r` bounds `r⁻`.
        let non_simple = |r: &u32| tbox.trans_sub_roles.contains_key(r) || tbox.chain_roles.contains(r);
        let non_simple_cardinalities = result
            .cardinality_roles
            .iter()
            .chain(result.functional_roles.iter())
            .filter(|r| non_simple(r))
            .count()
            + result
                .inv_functional_roles
                .iter()
                .map(|r| tbox.inverse_roles.get(r).unwrap_or(r))
                .filter(|r| non_simple(r))
                .count();

        let nominal_individual: HashMap<u32, u32> =
            result.nominals.iter().map(|(&i, &a)| (a, i)).collect();
        let data_notes = std::mem::take(&mut result.data_notes);
        Ok(Self {
            nominals: result.nominals,
            nominal_individual,
            mentioned_nominals,
            interner: result.interner,
            non_simple_cardinalities: non_simple_cardinalities as u64,
            abox_in_every_test,
            universal_counts: universal_counts.len() as u64,
            self_differences: result.self_differences,
            chains_unread: result.chains_unread,
            chains_read: result.chains.iter().filter(|(w, _)| w.len() >= 2).count() as u64,
            key_axioms: result.key_axioms,
            keys_not_modelled,
            tbox,
            named_classes: result.named_classes,
            thing_id: result.thing_id,
            nothing_id: result.nothing_id,
            individual_types: result.individual_types,
            individual_anon_types: result.individual_anon_types,
            role_assertions: result.role_assertions,
            data_assertions: result.data_assertions,
            data_notes,
            data_values: std::mem::take(&mut result.data_values),
            definitions: result.definitions,
            subclass_closure: closure,
            budget_ms: crate::runtime::tableaux_test_timeout_ms(),
            source,
        })
    }

    /// A fresh cut-off for a PHASE that is about to start, counted from now.
    ///
    /// Call this once when a phase begins and hand the result to every tableau
    /// in that phase. Never store it on the reasoner: storing it is exactly what
    /// made the ABox check start on whatever the classification had left.
    ///
    /// A phase, not a test, and the distinction is a deliberate cost decision
    /// rather than a reading of the setting's name. `tableaux_test_timeout_ms`
    /// does say "a single tableau satisfiability test", and minting it per
    /// tableau is the literal reading — but the two sweeps run one tableau per
    /// class and one per ORDERED PAIR of classes, and the shape that bounds them
    /// as a whole is a budget per sweep rather than one per test. Minting per
    /// tableau is also what would make `classify_timeout_ms` the bound that
    /// fires, since with 10s per tableau a sweep runs until the 180s ceiling
    /// stops it — and it costs what it says
    /// it costs: MEASURED on this machine, a 20-ontology corpus went from 67s to
    /// over 600s, with the five ontologies that hit the cap moving from ~10s each
    /// to ~180s each and NO change in any verdict — the same classes stayed
    /// undetermined, just after eighteen times the work. Per phase fixes the
    /// defect that was reported (the ABox check inheriting a spent clock) and
    /// bounds the change at 3x the old worst case instead of 18x. The cost of
    /// that choice is that at the defaults the ceiling is not expected to be the
    /// bound that fires, and every `owl-dl` run now says which bound did fire in
    /// its `budget` block rather than leaving a reader to infer it from two
    /// settings and a phase count.
    ///
    /// THAT 67s NUMBER CANNOT BE REPRODUCED FROM THIS REPOSITORY and is kept only
    /// as the reason a route was abandoned. The corpus it was taken over is not
    /// written down anywhere: it is not the twenty case-study ontologies, which
    /// run in 0.10s and reach no budget at all, and it is not the ten hard ones,
    /// of which two reach a budget rather than five. Both of those ARE written
    /// down, in `tests/reasoner_budget_corpus_bench.rs`, which exists so that the
    /// next person to change a budget can measure rather than cite this
    /// paragraph. Cite the bench.
    ///
    /// `classify_timeout_ms` is now a CEILING over every phase, not a fifth
    /// budget beside them: see `phase_deadline_within`, which is what every
    /// phase inside a run actually calls. A bare `phase_deadline` is for a
    /// caller running one phase on its own with no run around it.
    fn phase_deadline(&self) -> Option<Instant> {
        self.budget_ms
            .map(|ms| Instant::now() + std::time::Duration::from_millis(ms))
    }

    /// A phase budget under a run's global ceiling: whichever expires first.
    ///
    /// This is the whole of the cheap half of making `classify_timeout_ms` real.
    /// A tableau already checks ONE deadline inside its expansion loop, so
    /// handing it the earlier of the two costs nothing at all — no second clock
    /// read, no extra branch — while making it impossible for any phase to
    /// outlive the global budget. The expensive half, minting a fresh budget per
    /// TABLEAU so that the global one is what eventually stops the sweep, is what
    /// took the corpus from 67s to over 600s (a number `phase_deadline` flags as
    /// unreproducible) and is not what this does.
    ///
    /// `None` on either side means "that one imposes nothing", so with the global
    /// budget switched off this is the phase budget unchanged, and with the phase
    /// budget switched off it is the global deadline, which is the case that used
    /// to leave a sweep with no clock at all.
    fn phase_deadline_within(&self, global: Option<Instant>) -> Option<Instant> {
        match (self.phase_deadline(), global) {
            (Some(phase), Some(global)) => Some(phase.min(global)),
            (Some(phase), None) => Some(phase),
            (None, global) => global,
        }
    }

    /// The ceiling for one whole run, opened now from `classify_timeout_ms`.
    ///
    /// Open it ONCE per run and pass it down. Opening it per phase is what made
    /// the setting vacuous: four phases each opening a fresh 180s meant a run
    /// could take 720s under a budget that says 180.
    fn global_deadline() -> Option<Instant> {
        crate::runtime::classify_timeout_ms()
            .map(|ms| Instant::now() + std::time::Duration::from_millis(ms))
    }

    /// The atom on an individual's node that says which element it is: its
    /// nominal, or for a data value that is a node, the value's own atom.
    fn own_atom(&self, ind: u32) -> u32 {
        self.nominals.get(&ind).copied().unwrap_or(ind)
    }

    /// `tableau` with the individuals in it when `abox_in_every_test` says a
    /// test needs them, and unchanged otherwise.
    fn with_individuals(&self, tableau: Tableau) -> Tableau {
        if self.abox_in_every_test { self.plant_abox(tableau).0 } else { tableau }
    }

    /// Three-valued satisfiability test — each call creates its own Tableau.
    ///
    /// Returns `Unknown` when a resource budget was hit before a decision was
    /// reached. Callers MUST NOT read `Unknown` as either answer.
    ///
    /// A bare call is its own phase and gets its own budget. Inside a sweep, use
    /// `decide_satisfiable_within` and pass the deadline the sweep opened with,
    /// so the thousands of tableaux in one sweep share one budget rather than
    /// taking one each.
    pub fn decide_satisfiable(&self, concept: &Concept) -> Verdict {
        self.decide_satisfiable_within(concept, self.phase_deadline())
    }

    /// `decide_satisfiable` against a deadline the caller already opened.
    fn decide_satisfiable_within(&self, concept: &Concept, deadline: Option<Instant>) -> Verdict {
        let mut tableau = self.with_individuals(Tableau::with_deadline(Arc::clone(&self.tbox), deadline));
        tableau.decide(concept)
    }

    /// `decide_satisfiable` for a named class, keeping what its model says about
    /// the class's subsumers. See `ClassModel`.
    fn satisfiable_with_model(&self, cls: u32, deadline: Option<Instant>) -> (Verdict, Option<ClassModel>) {
        let mut tableau = self.with_individuals(Tableau::with_deadline(Arc::clone(&self.tbox), deadline));
        // The graph of the branch that succeeded is the model; without
        // `capture` the ⊔-rule hands back the state before the last choice.
        tableau.capture = true;
        let verdict = tableau.decide(&Concept::Atom(cls));
        if !matches!(verdict, Verdict::Satisfiable) {
            return (verdict, None);
        }
        // `root` is the node `decide` created, or the node a merge put it in:
        // a nominal merges the node under test into an individual's, and that
        // node's label is then the tested element's. Should it be gone all the
        // same, the class falls back to pairwise testing rather than being
        // read off the wrong node.
        let Some(root) = tableau.nodes.get(&tableau.root) else {
            return (verdict, None);
        };
        let mut root_classes: Vec<u32> = root
            .labels
            .iter()
            .filter_map(|l| match l {
                Concept::Atom(a)
                    if *a != cls
                        && *a != self.thing_id
                        && *a != self.nothing_id
                        && self.named_classes.contains(a) =>
                {
                    Some(*a)
                }
                _ => None,
            })
            .collect();
        root_classes.sort_unstable();
        (verdict, Some(ClassModel { root_classes, deterministic: !tableau.nondeterministic }))
    }

    /// `decide_subsumption` against a deadline the caller already opened.
    fn decide_subsumption_within(
        &self,
        sub: &Concept,
        sup: &Concept,
        deadline: Option<Instant>,
    ) -> Verdict {
        let mut test = vec![sub.clone(), sup.negate()];
        test.sort();
        self.decide_satisfiable_within(&Concept::And(test), deadline)
    }

    /// Thread-safe satisfiability test.
    ///
    /// Collapses `Unknown` to `true`, which is the SAFE direction: an
    /// undecided class is left in the hierarchy rather than being declared
    /// impossible. Prefer `decide_satisfiable` where the distinction matters.
    pub fn is_satisfiable(&self, concept: &Concept) -> bool {
        !self.decide_satisfiable(concept).is_unsat()
    }

    /// Check if sub ⊑ sup (sub is subsumed by sup).
    ///
    /// A subsumption is asserted ONLY when the negated test concept is proven
    /// unsatisfiable. `Unknown` yields `false`: we decline to claim a
    /// subsumption we could not establish.
    pub fn is_subsumed(&self, sub: &Concept, sup: &Concept) -> bool {
        self.decide_subsumption(sub, sup).is_unsat()
    }

    /// Subsumption as a three-valued verdict. `Unsatisfiable` on the negated
    /// test concept means the subsumption holds.
    pub fn decide_subsumption(&self, sub: &Concept, sup: &Concept) -> Verdict {
        let mut test = vec![sub.clone(), sup.negate()];
        test.sort();
        self.decide_satisfiable(&Concept::And(test))
    }

    /// Check TBox consistency. An undecided run reports consistent, which is
    /// the safe direction: we do not condemn an ontology we failed to refute.
    pub fn is_consistent(&self) -> bool {
        self.is_consistent_within(Self::global_deadline())
    }

    /// `is_consistent` under a ceiling the caller already opened. This is the
    /// first phase of a run and used to be outside the global budget entirely.
    pub fn is_consistent_within(&self, global: Option<Instant>) -> bool {
        !self.decide_consistency_within(global).0.is_unsat()
    }

    /// TBox consistency as a three-valued verdict, with the wall clock that
    /// stopped it when one did (`"phase"` or `"global"`, as `expired_clock`).
    ///
    /// `is_consistent_within` collapses `Unknown` to consistent, which is the
    /// safe direction for a caller that only needs "not proven inconsistent".
    /// `run` states a headline verdict, and a verdict the search did not reach
    /// must not be printed as one (#355), so it reads this instead.
    fn decide_consistency_within(&self, global: Option<Instant>) -> (Verdict, Option<&'static str>) {
        let mut tableau = self.with_individuals(Tableau::with_deadline(
            Arc::clone(&self.tbox),
            self.phase_deadline_within(global),
        ));
        let verdict = tableau.decide(&Concept::Top);
        let clock = if verdict.is_unknown() && tableau.budget.stopped_by == Some("time") {
            expired_clock(tableau.budget.deadline, global)
        } else {
            None
        };
        (verdict, clock)
    }

    /// Explain why a class is unsatisfiable. Returns None if satisfiable.
    pub fn explain_unsatisfiable(&self, class_id: u32) -> Option<Vec<String>> {
        self.explain_unsatisfiable_within(class_id, self.phase_deadline())
    }

    /// `explain_unsatisfiable` against a deadline the caller already opened.
    ///
    /// `Tableau::new_with_tracing` left `Budget::deadline` at `None`, so an
    /// explanation was the one tableau in this engine that ran under no
    /// wall-clock budget at all — and `run` performs one per unsatisfiable
    /// class, in a loop, immediately after a classification that may have been
    /// cut short for want of exactly that budget. The node and depth caps still
    /// applied; nothing stopped the branching.
    ///
    /// An expired deadline yields `None`, which is the honest degradation: the
    /// tableau returns `Unknown`, and `Unknown` is not a proof of
    /// unsatisfiability, so there is no clash trace to report.
    pub fn explain_unsatisfiable_within(
        &self,
        class_id: u32,
        deadline: Option<Instant>,
    ) -> Option<Vec<String>> {
        match self.decide_class_explained(class_id, deadline) {
            (Verdict::Unsatisfiable, steps) => Some(steps),
            _ => None,
        }
    }

    /// The traced satisfiability test behind `explain_unsatisfiable_within`,
    /// with the verdict kept three-valued. `None` from that function means
    /// satisfiable OR undecided, and a caller that reports an answer has to
    /// know which.
    pub fn decide_class_explained(
        &self,
        class_id: u32,
        deadline: Option<Instant>,
    ) -> (Verdict, Vec<String>) {
        let mut tableau = self.with_individuals(Tableau::new_with_tracing(Arc::clone(&self.tbox)));
        tableau.budget.deadline = deadline;
        let verdict = tableau.decide(&Concept::Atom(class_id));
        (verdict, tableau.trace.steps)
    }

    /// Check subsumption with explanation trace.
    pub fn check_subsumption_explained(
        &self,
        sub: &Concept,
        sup: &Concept,
    ) -> (bool, Vec<String>) {
        let (verdict, steps) = self.decide_subsumption_explained(sub, sup);
        (verdict.is_unsat(), steps)
    }

    /// `check_subsumption_explained` with the verdict kept three-valued, so a
    /// subsumption the search refuted can be told from one it gave up on.
    pub fn decide_subsumption_explained(
        &self,
        sub: &Concept,
        sup: &Concept,
    ) -> (Verdict, Vec<String>) {
        let mut test = vec![sub.clone(), sup.negate()];
        test.sort();
        let test_concept = Concept::And(test);
        let mut tableau = self.with_individuals(Tableau::new_with_tracing(Arc::clone(&self.tbox)));
        let verdict = tableau.decide(&test_concept);
        (verdict, tableau.trace.steps)
    }

    /// Compute told-subsumer transitive closure (for pruning).
    ///
    /// A told subsumer of `A` is a class the axioms name directly above it: an
    /// atom among `A`'s definitions (the absorber stores `A ⊑ B ⊓ C` as the two
    /// definitions `B` and `C`), and a class every individual belongs to.
    /// `owl:Thing ⊑ X` is absorbed as a GCI and is a definition of no class, so
    /// it tells `A ⊑ X` for every named `A`. The hierarchy keeps every told
    /// pair when the subsumption sweep is cut short, so a told pair this misses
    /// is a pair a budgeted run loses.
    fn compute_told_subsumers(&self) -> HashMap<u32, HashSet<u32>> {
        let mut told: HashMap<u32, HashSet<u32>> = HashMap::new();
        for (&cls, defs) in &self.tbox.concept_defs {
            for def in defs {
                if let Concept::Atom(sup) = def {
                    told.entry(cls).or_default().insert(*sup);
                }
            }
        }
        let universal: Vec<u32> = self
            .tbox
            .gcis
            .iter()
            .filter_map(|gci| match gci {
                Concept::Atom(x) if self.named_classes.contains(x) && *x != self.thing_id => Some(*x),
                _ => None,
            })
            .collect();
        if !universal.is_empty() {
            for &cls in &self.named_classes {
                if cls != self.nothing_id {
                    told.entry(cls).or_default().extend(universal.iter().copied());
                }
            }
        }
        let mut changed = true;
        while changed {
            changed = false;
            let keys: Vec<u32> = told.keys().copied().collect();
            for cls in keys {
                let supers: Vec<u32> = told
                    .get(&cls)
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .collect();
                for sup in supers {
                    if let Some(grand) = told.get(&sup).cloned() {
                        for g in grand {
                            if told.entry(cls).or_default().insert(g) {
                                changed = true;
                            }
                        }
                    }
                }
            }
        }
        // `A ⊑ A` says nothing, and a told cycle, or `owl:Thing ⊑ X` reaching
        // X itself, would otherwise list X among its own superclasses.
        for (cls, sups) in told.iter_mut() {
            sups.remove(cls);
        }
        told
    }

    /// Agent-based parallel classification using rayon worker pool.
    ///
    /// Phase 1 — Satisfiability Agent: parallel sat testing for all named classes.
    /// Phase 2 — Subsumption Agent: parallel pairwise subsumption with told-pruning.
    /// Phase 3 — Equivalence detection from mutual subsumptions.
    pub fn classify_parallel(&self) -> AgentClassificationResult {
        self.classify_parallel_within(Self::global_deadline())
    }

    /// `classify_parallel` under a ceiling the caller already opened, so that
    /// classification and the phases around it share ONE global budget instead
    /// of opening one each.
    pub fn classify_parallel_within(
        &self,
        global_deadline: Option<Instant>,
    ) -> AgentClassificationResult {
        let start = Instant::now();

        // Sorted for the same reason as the node traversals: `named_classes` is a
        // HashSet, so its iteration order is seeded per process. That order fixes
        // the order of `satisfiable`, which fixes the order of `pairs`, which
        // decides which subsumption checks are reached before a budget runs out.
        // Unsorted, classification is not a function of the ontology alone.
        let mut classes: Vec<u32> = self
            .named_classes
            .iter()
            .filter(|&&c| c != self.thing_id && c != self.nothing_id)
            .copied()
            .collect();
        classes.sort_unstable();

        // The ceiling for the whole run, opened by the caller.
        //
        // The per-test deadline bounds one satisfiability check. It does not
        // bound classification, which runs one check per class plus one per
        // ordered pair of classes. On the Pizza ontology that is ~100 classes
        // and ~10,000 pairs; at the 10s per-test budget the worst case is over
        // a day. A global deadline is what actually stops that.
        //
        // It is folded into each phase's own deadline by `phase_deadline_within`,
        // and that folded deadline is checked at the head of each task, which is
        // the cheap place, AND inside every tableau, which is the place that
        // makes it a ceiling rather than a suggestion. The head-of-task check
        // used to read the GLOBAL deadline alone (#340). A tableau opened after
        // its phase deadline returns `Unknown` from its first step, so every
        // task reached after the phase ran out still paid for building one, and
        // with an undetermined class contributing a pair for every satisfiable
        // class the sweep ran for 26 times its phase budget on nothing but
        // those. Checking the folded deadline skips exactly the tableaux that
        // could only have returned `Unknown`, so no verdict changes.
        let expired = |d: Option<Instant>| d.is_some_and(|d| Instant::now() >= d);

        // ── Satisfiability Agent ─────────────────────────────────────
        let sat_start = Instant::now();
        // One budget for this phase, opened here. The subsumption sweep below
        // opens its own, and `check_abox` opens a third when it runs. Before
        // that, all three drew on a single instant fixed when the reasoner was
        // constructed, so whichever phase ran first spent the clock and the ABox
        // check — which runs last and is the one a user reads for their own data
        // — routinely reported `undecided` on an ABox it decides in microseconds.
        let sat_deadline = self.phase_deadline_within(global_deadline);
        let sat_full: Vec<(u32, Verdict, Option<ClassModel>)> = classes
            .par_iter()
            .map(|&cls| {
                if expired(sat_deadline) {
                    // Budget gone: report Unknown rather than guessing. This is
                    // the verdict the tableau would return from its first step.
                    return (cls, Verdict::Unknown, None);
                }
                let (verdict, model) = self.satisfiable_with_model(cls, sat_deadline);
                (cls, verdict, model)
            })
            .collect();
        let sat_results: Vec<(u32, Verdict)> = sat_full.iter().map(|(c, v, _)| (*c, *v)).collect();

        // Only PROVEN unsatisfiable classes go in the unsatisfiable list.
        // Classes we ran out of budget on are undetermined, and are kept in
        // the satisfiable set for downstream subsumption testing so they stay
        // in the hierarchy rather than silently vanishing.
        let satisfiable: Vec<u32> = sat_results
            .iter()
            .filter(|(_, v)| !v.is_unsat())
            .map(|(c, _)| *c)
            .collect();
        // Reported separately from `satisfiable`. That vector deliberately carries
        // the undetermined classes so they stay in the hierarchy for the
        // subsumption sweep, but counting them as "satisfiable_found" in the
        // output claims a proof that was never constructed. On a 234-class
        // ontology where every class is undetermined, the old field read
        // "satisfiable_found: 234", which is indistinguishable from a coherent
        // result.
        let proven_satisfiable = sat_results
            .iter()
            .filter(|(_, v)| matches!(v, Verdict::Satisfiable))
            .count();
        let unsatisfiable: Vec<u32> = sat_results
            .iter()
            .filter(|(_, v)| v.is_unsat())
            .map(|(c, _)| *c)
            .collect();
        let undetermined: Vec<u32> = sat_results
            .iter()
            .filter(|(_, v)| matches!(v, Verdict::Unknown))
            .map(|(c, _)| *c)
            .collect();
        let sat_clock = if undetermined.is_empty() {
            None
        } else {
            expired_clock(sat_deadline, global_deadline)
        };
        let sat_time = sat_start.elapsed();

        // ── Subsumption Agent ────────────────────────────────────────
        let sub_start = Instant::now();
        let told = self.compute_told_subsumers();

        // What each class's own model already settles, and the pairs left to
        // test. See `ClassModel`: a named class missing from the root label of
        // a model of `A` is a proven non-subsumer and is never tested; when the
        // model was built with no choice, every named class in the root label
        // is a proven subsumer and is not tested either. Only a class with no
        // model (undetermined) falls back to testing every pair, which is what
        // every class used to do.
        //
        // That fallback is NOT written out pair by pair (#340). `k` classes with
        // no model against `n` satisfiable ones is `k x n` pairs, 27 million on
        // a 6,000-class ontology whose satisfiability phase ran out, and the old
        // sweep materialised every one, then a verdict for every one. A row
        // with no model now carries only its class and a count, and its
        // candidates are generated while the phase budget lasts; whatever the
        // budget does not reach is counted undetermined in bulk.
        let sat_set: HashSet<u32> = satisfiable.iter().copied().collect();
        let mut rows: Vec<PairRow<'_>> = Vec::new();
        let mut from_models: Vec<(u32, u32)> = Vec::new();
        for (sub, verdict, model) in &sat_full {
            if verdict.is_unsat() {
                continue;
            }
            let told_sup = |sup: u32| told.get(sub).is_some_and(|s| s.contains(&sup));
            match model {
                Some(m) => {
                    let mut listed = Vec::new();
                    for &sup in &m.root_classes {
                        if !sat_set.contains(&sup) || told_sup(sup) {
                            continue;
                        }
                        if m.deterministic {
                            from_models.push((*sub, sup));
                        } else {
                            listed.push(sup);
                        }
                    }
                    if !listed.is_empty() {
                        rows.push(PairRow::listed(*sub, listed));
                    }
                }
                None => {
                    rows.push(PairRow::every(*sub, &satisfiable, &sat_set, told.get(sub)));
                }
            }
        }

        // This phase's own budget, opened now rather than inherited from the
        // satisfiability sweep that just finished.
        let sub_deadline = self.phase_deadline_within(global_deadline);
        let sweep = sweep_pairs(
            &rows,
            || expired(sub_deadline),
            |sub, sup| {
                self.decide_subsumption_within(
                    &Concept::Atom(sub),
                    &Concept::Atom(sup),
                    sub_deadline,
                )
            },
        );
        let pairs_scheduled: usize = rows.iter().map(|r| r.count).sum();
        let subsumptions_from_models = from_models.len();
        let mut inferred = from_models;
        inferred.extend(sweep.inferred);
        let undetermined_pairs = sweep.undetermined;
        let pairs_not_reached = sweep.not_reached;
        let pairs_tested = sweep.tested;
        let subsumption_cut_short = !undetermined_pairs.is_empty() || pairs_not_reached > 0;
        let sub_clock = if subsumption_cut_short {
            expired_clock(sub_deadline, global_deadline)
        } else {
            None
        };
        let sub_time = sub_start.elapsed();

        // Build hierarchy (told + inferred)
        let mut hierarchy: HashMap<u32, HashSet<u32>> = HashMap::new();
        for (&cls, supers) in &told {
            if sat_set.contains(&cls) {
                for &sup in supers {
                    if sat_set.contains(&sup) {
                        hierarchy.entry(cls).or_default().insert(sup);
                    }
                }
            }
        }
        for (sub, sup) in &inferred {
            hierarchy.entry(*sub).or_default().insert(*sup);
        }

        // Detect equivalences
        let mut equivalences: Vec<(u32, u32)> = Vec::new();
        for (&a, a_supers) in &hierarchy {
            for &b in a_supers {
                if a < b
                    && hierarchy.get(&b).is_some_and(|bs| bs.contains(&a)) {
                        equivalences.push((a, b));
                    }
            }
        }

        let total_time = start.elapsed();

        AgentClassificationResult {
            hierarchy,
            unsatisfiable,
            undetermined,
            subsumption_cut_short,
            undetermined_pairs,
            pairs_not_reached,
            pairs_scheduled,
            satisfiability_clock: sat_clock,
            subsumption_clock: sub_clock,
            subsumptions_from_models,
            equivalences,
            inferred_subsumptions: inferred.len(),
            agents: AgentMetrics {
                satisfiability: AgentTaskMetrics {
                    tasks: classes.len(),
                    results: proven_satisfiable,
                    time_ms: sat_time.as_millis() as u64,
                },
                subsumption: AgentTaskMetrics {
                    tasks: pairs_tested,
                    results: inferred.len(),
                    time_ms: sub_time.as_millis() as u64,
                },
                total_time_ms: total_time.as_millis() as u64,
                parallel_workers: rayon::current_num_threads(),
            },
        }
    }

    /// ABox Agent: check individual consistency and infer types.
    /// Realize individuals into classes that are DEFINED by an owl:equivalentClass axiom.
    ///
    /// `check_abox` reads concept labels off one completed tableau. That is sound for
    /// detecting inconsistency but it is not realization: a concept satisfied in the single
    /// model the expansion happened to find is not thereby entailed, and the branch that
    /// would have added a defined class is usually not the branch recorded. The practical
    /// consequence was that a class defined by owl:equivalentClass stayed permanently empty,
    /// so the whole idiom of defining a class and letting the reasoner find its members did
    /// not work at all.
    ///
    /// Full realization would test, for every individual and every class, whether asserting
    /// the negated class makes the ABox inconsistent. That is one tableau expansion over the
    /// entire ABox per pair, which is not affordable: a few thousand individuals against a
    /// few dozen classes is tens of thousands of full expansions.
    ///
    /// This instead matches definitions structurally against asserted facts, which is linear
    /// in individuals and is complete for the fragment it accepts: a conjunction whose
    /// conjuncts are named classes and existential restrictions whose filler is a named class
    /// or a nominal. That covers `owl:hasValue` and `owl:someValuesFrom` inside an
    /// `owl:intersectionOf`, which is how defined classes are written in practice. Anything
    /// outside the fragment is declined rather than guessed at, so a definition using
    /// negation, cardinality or a nested anonymous class yields no members here rather than
    /// wrong ones. Cardinality-based definitions in particular are closed-world questions and
    /// belong in SHACL.
    fn realize_definitions(&self) -> HashMap<u32, HashSet<u32>> {
        let mut out: HashMap<u32, HashSet<u32>> = HashMap::new();
        if std::env::var("OO_DEBUG_REALIZE").is_ok() {
            eprintln!("[realize] definitions={} individuals={} roles={}",
                self.definitions.len(), self.individual_types.len(), self.role_assertions.len());
            for (c, d) in &self.definitions {
                eprintln!("[realize]   {} := {:?}", self.interner.resolve(*c), d);
            }
        }
        if self.definitions.is_empty() {
            return out;
        }

        // role assertions indexed by subject for a linear scan per individual
        let mut by_subject: HashMap<u32, Vec<(u32, u32)>> = HashMap::new();
        for &(a, r, b) in &self.role_assertions {
            by_subject.entry(a).or_default().push((r, b));
        }
        for &(a, r, b) in &self.data_assertions {
            by_subject.entry(a).or_default().push((r, b));
        }

        // Every individual, not only the ones carrying a NAMED rdf:type, and
        // every subject of a data value.
        //
        // This used to iterate `individual_types`, which is keyed by exactly
        // those. An individual with no rdf:type at all — named only by its own
        // role assertions — and an individual typed ONLY by an anonymous class
        // expression both have no entry there, so neither was ever realized into
        // a defined class however completely it met the definition.
        // `build_abox_tableau` has given both a node for some time, because a
        // domain constraint binds them and a disjointness axiom can refute them:
        // the consistency check saw them and the realizer did not.
        //
        // The universe is built the same way `build_abox_tableau` builds its
        // node set, so the individuals realization considers and the individuals
        // the consistency check ran on are one set rather than two that can
        // drift. Widening it cannot widen what counts as a match: `satisfies`
        // declines everything outside its fragment, so an empty named-type set
        // can only fail to match.
        let mut individuals: Vec<u32> = self.individual_types.keys().copied().collect();
        for &ind in self.individual_anon_types.keys() {
            if !self.individual_types.contains_key(&ind) {
                individuals.push(ind);
            }
        }
        for &(a, _, b) in &self.role_assertions {
            individuals.push(a);
            individuals.push(b);
        }
        // The subject of a data value is a node of the ABox check too.
        for &(a, _, _) in &self.data_values {
            individuals.push(a);
        }
        individuals.sort_unstable();
        individuals.dedup();

        let empty: HashSet<u32> = HashSet::new();
        for ind in individuals {
            // Conjuncts of an anonymous rdf:type are assertions in their own
            // right, and the atomic ones are named types this individual has
            // exactly as if they had been written as an ordinary rdf:type.
            let asserted = self.asserted_concepts(ind);
            let declared = self.individual_types.get(&ind).unwrap_or(&empty);
            // Borrowed unless an anonymous type actually contributes a named
            // one. Widening the universe to every individual means this runs
            // once per individual rather than once per TYPED individual, and a
            // SKOS vocabulary is tens of thousands of individuals with no
            // anonymous type at all; a HashSet clone each would be a real cost
            // for nothing.
            let types: std::borrow::Cow<'_, HashSet<u32>> =
                if asserted.iter().any(|c| matches!(c, Concept::Atom(_))) {
                    std::borrow::Cow::Owned(
                        declared
                            .iter()
                            .copied()
                            .chain(asserted.iter().filter_map(|c| match c {
                                Concept::Atom(a) => Some(*a),
                                _ => None,
                            }))
                            .collect(),
                    )
                } else {
                    std::borrow::Cow::Borrowed(declared)
                };
            for (&cls, def) in &self.definitions {
                if types.contains(&cls) {
                    continue;
                }
                if self.satisfies(ind, &types, &asserted, def, &by_subject) {
                    out.entry(ind).or_default().insert(cls);
                }
            }
        }
        out
    }

    /// Every concept `ind` is DIRECTLY asserted to belong to by an anonymous
    /// `rdf:type`, flattened through conjunction.
    ///
    /// `x rdf:type C ⊓ D` entails `x rdf:type C` and `x rdf:type D`, so each
    /// conjunct is an assertion on its own. Nothing else is unfolded: no axiom is
    /// applied and no subsumption is followed here, so this stays a reading of
    /// what the graph SAYS rather than an inference from it, which is the same
    /// discipline the rest of this function keeps.
    fn asserted_concepts(&self, ind: u32) -> Vec<Concept> {
        let mut out = Vec::new();
        let Some(anon) = self.individual_anon_types.get(&ind) else {
            return out;
        };
        let mut stack: Vec<Concept> = anon.clone();
        while let Some(c) = stack.pop() {
            match c {
                Concept::And(parts) => stack.extend(parts),
                other => out.push(other),
            }
        }
        out
    }

    /// True when the asserted facts about `ind` entail `concept`, for the accepted fragment.
    /// Returns false for anything outside it, which keeps unsupported definitions empty
    /// rather than unsound.
    ///
    /// `types` is the individual's named types, `asserted` the conjuncts of its
    /// anonymous ones. Either may be empty; an individual with neither is decided
    /// entirely on its role assertions, which is the whole point of considering it.
    fn satisfies(
        &self,
        ind: u32,
        types: &HashSet<u32>,
        asserted: &[Concept],
        concept: &Concept,
        by_subject: &HashMap<u32, Vec<(u32, u32)>>,
    ) -> bool {
        // An assertion discharges the conjunct it is spelled the same as. Both
        // sides are in NNF and come from the same interner, so structural
        // equality here is concept identity, and `x : C` entails `C` for any `C`
        // whatever — including the shapes the match below declines.
        if asserted.iter().any(|a| a == concept) {
            return true;
        }
        match concept {
            Concept::Top => true,
            Concept::Atom(c) => self.has_type(types, *c),
            Concept::And(parts) => parts
                .iter()
                .all(|p| self.satisfies(ind, types, asserted, p, by_subject)),
            // A data restriction holds when asserted values surely meet it
            // (design, "The EL classifier and realization"). `MinCard` counts
            // distinct values, so two spellings of one value count once.
            Concept::Exists(role, filler) if self.tbox.data_roles.contains(role) => {
                self.sure_values(ind, *role).iter().any(|v| self.surely_in(filler, v))
            }
            Concept::MinCard(role, n, filler) if self.tbox.data_roles.contains(role) => {
                let mut vs: Vec<datatypes::Value> =
                    self.sure_values(ind, *role).into_iter().filter(|v| self.surely_in(filler, v)).collect();
                vs.sort_unstable();
                vs.dedup();
                vs.len() >= *n as usize
            }
            Concept::Exists(role, filler) => {
                let Concept::Atom(target) = **filler else {
                    return false;
                };
                by_subject.get(&ind).is_some_and(|edges| {
                    edges.iter().any(|&(r, o)| {
                        if !self.role_matches(r, *role) {
                            return false;
                        }
                        // nominal: the filler is the object's own nominal atom
                        // class filler: the object is typed by it, by a named
                        // type or by a named conjunct of an anonymous one.
                        // `has_type` holds for a set when it holds for one
                        // member, so the two sources are checked separately and
                        // the object's type set is never copied per edge.
                        //
                        // An IRI object is never compared with the filler
                        // itself. A filler atom is a class, and under punning a
                        // class and an individual share an IRI: with `:a :r :X`,
                        // the class `X` matched the individual `X`, and `a` was
                        // inferred into `∃r.X` though nothing puts the
                        // individual `X` in the class `X`.
                        self.nominal_individual.get(&target) == Some(&o)
                            || self
                                .individual_types
                                .get(&o)
                                .is_some_and(|ot| self.has_type(ot, target))
                            || self.asserted_concepts(o).iter().any(|c| match c {
                                Concept::Atom(a) => self.entails_type(*a, target),
                                _ => false,
                            })
                    })
                })
            }
            _ => false,
        }
    }

    fn has_type(&self, types: &HashSet<u32>, target: u32) -> bool {
        types.contains(&target) || types.iter().any(|&t| self.entails_type(t, target))
    }

    /// True when a named type `t` is `target` or told-below it.
    fn entails_type(&self, t: u32, target: u32) -> bool {
        t == target
            || self
                .subclass_closure
                .get(&t)
                .is_some_and(|sups| sups.contains(&target))
    }

    fn role_matches(&self, asserted: u32, required: u32) -> bool {
        asserted == required
            || self
                .tbox
                .super_to_sub
                .get(&required)
                .is_some_and(|subs| subs.contains(&asserted))
    }

    /// The values asserted for `ind` on data role `role` or a sub-property
    /// of it, each read from the range `{v}` of its constant when that range
    /// holds exactly one value. An ill-typed constant, or one read by
    /// `Approx`, gives none, so it never realizes a type.
    fn sure_values(&self, ind: u32, role: u32) -> Vec<datatypes::Value> {
        self.data_values
            .iter()
            .filter(|&&(a, p, _)| a == ind && self.role_matches(p, role))
            .filter_map(|&(_, _, range)| {
                let (up, _) = self.tbox.data_sets.get(&range)?;
                (up.count() == 1).then(|| up.values(1).remove(0))
            })
            .collect()
    }

    /// Whether value `v` surely meets `filler`: it is in `lo` of a positive
    /// range, outside `up` of a negative one, and anything meets `⊤`. A range
    /// read approximately realizes only what both of its readings support.
    fn surely_in(&self, filler: &Concept, v: &datatypes::Value) -> bool {
        match filler {
            Concept::Top => true,
            Concept::DataRange(d) => self
                .tbox
                .data_sets
                .get(&d.id)
                .is_some_and(|(up, not_lo)| if d.neg { !up.contains(v) } else { !not_lo.contains(v) }),
            _ => false,
        }
    }

    /// Build the single tableau the ABox check runs on, with one node per named
    /// individual and the asserted role assertions as edges.
    ///
    /// Extracted verbatim out of `check_abox` so the model emitter runs on the
    /// SAME graph the consistency answer came from. Two copies of this setup
    /// would let the certificate drift away from the verdict it is supposed to
    /// certify, which is precisely the failure this whole layer exists to catch.
    ///
    /// Returns the tableau, the individual-to-node map, and the number of
    /// individuals the check actually ran on, which is one per node in that map.
    ///
    /// That count USED TO BE the number of individuals carrying a type, taken
    /// before the nodes for role-assertion endpoints were added, so it undercounted
    /// by exactly the individuals this reasoner had the least information about. It
    /// is a reported number a reader uses to sanity-check that the check saw their
    /// data, and a node that can carry a label, a GCI and a clash has been checked
    /// whatever its `rdf:type` says. It matters more now: an untyped subject of a
    /// role assertion is a node that a domain constraint binds and a disjointness
    /// axiom can refute, and reporting `individuals_checked: 0` for an ABox made
    /// entirely of those also suppressed the whole `abox` block from the output.
    fn build_abox_tableau(&self, global: Option<Instant>) -> (Tableau, HashMap<u32, u32>, usize) {
        // The ABox check builds ONE tableau containing every named individual,
        // so it is the largest single expansion the reasoner ever performs and it
        // must be under a budget, or it is an unbounded hole in one. It opens its
        // OWN, which is the point of `phase_deadline`: sharing an instant with
        // classification is what had this phase reporting `undecided` on ABoxes
        // it decides in microseconds, because classification had already spent it.
        let tableau =
            Tableau::with_deadline(Arc::clone(&self.tbox), self.phase_deadline_within(global));
        self.plant_abox(tableau)
    }

    /// `tableau` with one node per named individual added and the asserted
    /// role assertions as edges: the graph `build_abox_tableau` builds, put
    /// into a tableau the caller made, so the ABox check and a test that needs
    /// the individuals (`with_individuals`) run on one construction.
    fn plant_abox(&self, mut tableau: Tableau) -> (Tableau, HashMap<u32, u32>, usize) {
        let mut ind_to_node: HashMap<u32, u32> = HashMap::new();

        // Create nodes for each individual carrying a named-class OR an anonymous
        // class type. An individual typed only by an anonymous class expression
        // (`:a rdf:type [ owl:Restriction … ]`) has no entry in individual_types,
        // and dropping it here is how a restriction-borne inconsistency was missed.
        let mut all_individuals: Vec<u32> = self.individual_types.keys().copied().collect();
        for &ind in self.individual_anon_types.keys() {
            if !self.individual_types.contains_key(&ind) {
                all_individuals.push(ind);
            }
        }
        all_individuals.sort_unstable();
        // Counted at the end, off `ind_to_node`, not here off `all_individuals`.
        for ind in all_individuals {
            let node_id = tableau.fresh_node(None, None);
            ind_to_node.insert(ind, node_id);
            if let Some(types) = self.individual_types.get(&ind) {
                for &cls in types {
                    tableau.add_label(node_id, Concept::Atom(cls));
                }
            }
            // Anonymous class expressions the individual is directly typed by.
            if let Some(anon) = self.individual_anon_types.get(&ind) {
                for concept in anon {
                    tableau.add_label(node_id, concept.clone());
                }
            }
            // The nominal `{a}` on `a`'s node: the node is the element `a`
            // denotes, and the o-rule merges into it any node a nominal puts
            // `{a}` on.
            tableau.add_label(node_id, Concept::Atom(self.own_atom(ind)));
            // Add GCIs
            for gci in tableau.tbox.gcis.clone() {
                tableau.add_label(node_id, gci);
            }
        }

        // An individual may be named only by a role assertion, typed by a
        // vocabulary this reasoner does not treat as a class (a skos:Concept, say) and never
        // declared owl:NamedIndividual. It still has to exist as a node, or the edge that
        // names it leads nowhere and the restriction that depends on it silently fails.
        //
        // BOTH endpoints, and the subject half is the newer one. The object half
        // was here already; the subject half was unreachable, because an untyped
        // subject's assertions were dropped during parsing and never became
        // `role_assertions` at all. Now that they survive, the subject needs a
        // node for the same reason the object does — and it needs one MORE than
        // the object does, because `rdfs:domain` binds the source of the edge, so
        // the subject is where a domain clash actually lands. The subject of a
        // data value is one as well, since its value is a node under it.
        let referenced: Vec<u32> = self
            .role_assertions
            .iter()
            .flat_map(|&(a, _, b)| [a, b])
            .chain(self.data_values.iter().map(|&(a, _, _)| a))
            .filter(|x| !ind_to_node.contains_key(x))
            .collect();
        for ind in referenced {
            // `referenced` can name the same individual twice, once as a subject
            // and once as an object, so this is not redundant with the filter.
            if ind_to_node.contains_key(&ind) {
                continue;
            }
            let node_id = tableau.fresh_node(None, None);
            ind_to_node.insert(ind, node_id);
            tableau.add_label(node_id, Concept::Atom(self.own_atom(ind)));
            // A GCI holds of EVERY element of the domain, so a node that does not
            // carry the GCIs is a hole this check cannot see into. These nodes were
            // the only ones in the tableau created without them — the loop above
            // adds them to every typed individual and `create_successor` adds them
            // to every generated successor — and the omission was a second false
            // clean of the same shape as the domain/range one: an ABox whose only
            // contradiction lands on an individual named just by a role assertion
            // was reported consistent.
            for gci in tableau.tbox.gcis.clone() {
                tableau.add_label(node_id, gci);
            }
        }

        // An individual named only by a nominal denotes an element as well:
        // `{a} ⊑ ⊥` is a contradiction with no assertion about `a` at all.
        // One that nothing mentions, say only declared, constrains nothing:
        // any element of any model can be it. It gets no node, as before
        // nominals, since a node with only the GCIs on it is one more element
        // the search has to build a tree for, and that took a 3-individual
        // ABox from 0.1 s to past its budget.
        let named_only: Vec<u32> = self
            .nominals
            .iter()
            .filter(|(i, atom)| !ind_to_node.contains_key(i) && self.mentioned_nominals.contains(atom))
            .map(|(&i, _)| i)
            .collect();
        for ind in named_only {
            let node_id = tableau.fresh_node(None, None);
            ind_to_node.insert(ind, node_id);
            tableau.add_label(node_id, Concept::Atom(self.nominals[&ind]));
            for gci in tableau.tbox.gcis.clone() {
                tableau.add_label(node_id, gci);
            }
        }

        // Add role assertions as edges. An asserted edge a R b also means b has an
        // R-inverse edge to a: without it, a ForAll or cardinality constraint on b
        // never propagates backward across the edge, and an inconsistency reachable
        // only through the inverse (or, since a symmetric role is its own inverse in
        // `inverse_roles`, a symmetric) role is silently missed. Unlike the tree
        // tableau, ABox individuals form an arbitrary graph, so the parent back-link
        // successors() uses cannot stand in for the inverse neighbour. Materialise it.
        //
        // Both edges go in through `add_role_edge`, which is what applies rdfs:domain
        // and rdfs:range. Writing them into the edge map directly, as this used to,
        // is what made an asserted edge weaker than a generated one.
        for &(a, r, b) in &self.role_assertions {
            if let (Some(&a_node), Some(&b_node)) = (ind_to_node.get(&a), ind_to_node.get(&b)) {
                let r_inv = tableau.tbox.inverse_roles.get(&r).copied();
                tableau.add_role_edge(a_node, r, b_node);
                if let Some(r_inv) = r_inv {
                    tableau.add_role_edge(b_node, r_inv, a_node);
                }
            }
        }

        // Each asserted data value is a data node under its subject, made
        // through `create_data_node` and so through `add_role_edge`: the
        // property's domain lands on the subject, its range on the value, and
        // an empty data property puts `⊥` on the subject (design, "Data
        // nodes"). One node per assertion, so two spellings of one value are
        // two nodes that a functional bound merges and the checker finds one
        // value for.
        for &(a, p, range) in &self.data_values {
            if let Some(&a_node) = ind_to_node.get(&a) {
                tableau.create_data_node(a_node, p, Concept::DataRange(DRange { id: range, neg: false }));
            }
        }

        let individuals_checked = ind_to_node.len();
        (tableau, ind_to_node, individuals_checked)
    }

    pub fn check_abox(&self) -> ABoxResult {
        self.check_abox_within(Self::global_deadline())
    }

    /// `check_abox` under a ceiling the caller already opened.
    ///
    /// This phase used to be outside `classify_timeout_ms` entirely: the setting
    /// was read inside `classify_parallel` and nowhere else, so a run that spent
    /// the whole global budget classifying went on to open a fresh phase budget
    /// here. A knob a run can exceed is not a ceiling.
    pub fn check_abox_within(&self, global: Option<Instant>) -> ABoxResult {
        // "No ABox" has to mean no ABox, and a role assertion is ABox. An
        // ontology whose entire instance data is untyped individuals related by
        // a property with a domain still states something refutable, and this
        // guard used to return `consistent: true` on it without building
        // anything, which is the same false clean one level up from the one
        // `add_role_edge` closed. A data value is ABox too.
        if self.individual_types.is_empty()
            && self.individual_anon_types.is_empty()
            && self.role_assertions.is_empty()
            && self.data_values.is_empty()
        {
            return ABoxResult {
                consistent: true,
                undecided: false,
                individuals_checked: 0,
                steps: 0,
                stopped_by: None,
                clock: None,
                inferred_types: HashMap::new(),
            };
        }

        let (mut tableau, ind_to_node, individuals_checked) = self.build_abox_tableau(global);

        // Same three-valued discipline as everywhere else: exhausting the
        // budget is not a proof of inconsistency. Declaring an ABox
        // inconsistent is a strong, user-visible claim and must never be the
        // by-product of giving up. Default to consistent when undecided.
        let expanded = tableau.expand(0);
        let abox_undecided = !expanded && tableau.budget.exhausted;
        let consistent = expanded || abox_undecided;

        // Infer additional types for each individual. Only when the expansion
        // genuinely completed: a partial tableau's labels are not conclusions.
        let mut inferred: HashMap<u32, HashSet<u32>> = HashMap::new();
        if expanded {
            // A merge (`owl:sameAs`, a ≤-merge of two individuals, a key)
            // removes one individual's node, and its nominal goes to the node
            // kept, so that is where its types are read: the two nodes are
            // one element.
            let mut holder: HashMap<u32, u32> = HashMap::new();
            let mut by_id: Vec<u32> = tableau.nodes.keys().copied().collect();
            by_id.sort_unstable();
            for id in by_id {
                for l in &tableau.nodes[&id].labels {
                    if let Concept::Atom(a) = l
                        && self.tbox.nominals.contains(a)
                    {
                        holder.entry(*a).or_insert(id);
                    }
                }
            }
            for (&ind, &node_id) in &ind_to_node {
                let node_id = if tableau.nodes.contains_key(&node_id) {
                    node_id
                } else if let Some(&kept) = holder.get(&self.own_atom(ind)) {
                    kept
                } else {
                    continue;
                };
                if let Some(node) = tableau.nodes.get(&node_id) {
                    for label in &node.labels {
                        if let Concept::Atom(cls) = label
                            && *cls != ind
                            && !self.tbox.nominals.contains(cls)
                            && !self.individual_types.get(&ind).is_some_and(|t| t.contains(cls)) {
                                inferred.entry(ind).or_default().insert(*cls);
                            }
                    }
                }
            }
        }

        // Structural realization runs regardless of which model the expansion found, and is
        // what actually populates classes defined by owl:equivalentClass.
        for (ind, classes) in self.realize_definitions() {
            inferred.entry(ind).or_default().extend(classes);
        }

        ABoxResult {
            consistent,
            undecided: abox_undecided,
            individuals_checked,
            inferred_types: inferred,
            steps: tableau.budget.steps.load(Ordering::Relaxed),
            stopped_by: tableau.budget.stopped_by,
            clock: if abox_undecided && tableau.budget.stopped_by == Some("time") {
                expired_clock(tableau.budget.deadline, global)
            } else {
                None
            },
        }
    }

    /// Entry point for integration with the existing reasoner.
    pub fn run(graph: &Arc<GraphStore>, materialize: bool) -> anyhow::Result<String> {
        let reasoner = Self::from_graph(graph)?;
        let initial_triples = graph.triple_count();

        // ONE ceiling for the whole run, opened here and passed to every phase.
        //
        // `classify_timeout_ms` used to be read inside `classify_parallel` and
        // nowhere else, so the three phases around it — the consistency check
        // before, the ABox check after, the explanation loop after that — each
        // opened a budget of their own and none of them was under it. A run
        // could exceed the ceiling it was given by three further phase budgets,
        // and the explanation loop had no wall clock at all.
        let global_deadline = Self::global_deadline();

        let (tbox_verdict, consistency_clock) = reasoner.decide_consistency_within(global_deadline);
        let result = reasoner.classify_parallel_within(global_deadline);
        let abox_result = reasoner.check_abox_within(global_deadline);

        // The headline flag answers for the whole knowledge base, in three values.
        // Reporting the TBox alone while the ABox check has PROVEN an inconsistency in
        // the same output is a false claim, so a proof from either phase makes it
        // `false`. It used to be `tbox && abox.consistent`, and both of those default
        // to consistent when their search runs out, so an inconsistent KB whose ABox
        // phase hit its budget printed a definite `true` beside `complete: false`
        // (#355). A phase that ran out and proved nothing now makes it `null`: only a
        // finished search says `true`.
        let tbox_consistent: Option<bool> = match tbox_verdict {
            Verdict::Satisfiable => Some(true),
            Verdict::Unsatisfiable => Some(false),
            Verdict::Unknown => None,
        };
        let unmodelled = reasoner.constructs_not_modelled(graph);
        // A finished search over a weaker axiom set cannot prove whole-graph
        // consistency: an unmodelled construct may carry the missed clash.
        let consistent: Option<bool> = if tbox_verdict.is_unsat() || !abox_result.consistent {
            Some(false)
        } else if tbox_verdict.is_unknown() || abox_result.undecided || !unmodelled.is_empty() {
            None
        } else {
            Some(true)
        };

        // Collect explanations for unsatisfiable classes. One phase, one budget,
        // under the same ceiling as the three before it.
        let explain_deadline = reasoner.phase_deadline_within(global_deadline);
        let mut explanations: Vec<serde_json::Value> = Vec::new();
        for &cls in &result.unsatisfiable {
            if let Some(steps) = reasoner.explain_unsatisfiable_within(cls, explain_deadline) {
                explanations.push(serde_json::json!({
                    "class": reasoner.interner.resolve(cls),
                    "trace": steps,
                }));
            }
        }

        let unsat_names: Vec<&str> = result
            .unsatisfiable
            .iter()
            .map(|&id| reasoner.interner.resolve(id))
            .collect();

        // Completeness signal. A caller must be able to tell a proof from a
        // run that gave up; without this the two are indistinguishable in the
        // output and every consumer silently over-trusts the result.
        let undetermined_names: Vec<&str> = result
            .undetermined
            .iter()
            .map(|&id| reasoner.interner.resolve(id))
            .collect();
        // A search that finished is not a classification that is complete. An
        // axiom this engine reads only approximately, or not at all, can carry
        // an entailment the search never had a chance to find, and the list of
        // such axioms used to be computed only when a model certificate was
        // requested. So `complete: true` was printed over runs that had
        // approximated nominals or dropped a property chain, and a reader had
        // no way to tell. Measured on ORE 2015 `ore_ont_5107`: seven
        // `ObjectOneOf`, every phase decided, `complete: true`, and none of the
        // six subsumptions HermiT infers.
        let search_finished = !tbox_verdict.is_unknown()
            && undetermined_names.is_empty()
            && !result.subsumption_cut_short
            && !abox_result.undecided;
        let complete = search_finished && unmodelled.is_empty();

        // WHICH phase ran out, not merely THAT something did.
        //
        // `complete: false` says the run is not a proof. It does not say which of
        // the three phases to give more room. Every phase now draws on the same
        // two settings — its own `tableaux_test_timeout_ms` budget, under the
        // `[reasoner] classify_timeout_ms` ceiling for the whole run — and the
        // `budget` block below says which of the two is the one that fires. The
        // ABox check used to be under the phase budget ALONE, outside the ceiling
        // entirely. A reader who is told only "incomplete" cannot act, and before
        // each phase got its own budget
        // the phase that hit the wall was usually not the phase that spent the
        // time — classification would eat the clock and the ABox check would be
        // the one reporting `undecided`. Naming the phases makes that visible
        // rather than leaving it to be inferred.
        let mut budget_exhausted_in: Vec<&str> = Vec::new();
        if tbox_verdict.is_unknown() {
            budget_exhausted_in.push("consistency");
        }
        if !undetermined_names.is_empty() {
            budget_exhausted_in.push("satisfiability");
        }
        if result.subsumption_cut_short {
            budget_exhausted_in.push("subsumption");
        }
        if abox_result.undecided {
            budget_exhausted_in.push("abox");
        }

        // WHICH budget was in force, in words, in the output.
        //
        // `classify_timeout_ms` defaults to 180 000 ms and its own documentation
        // called it "the budget that actually bounds the run". It had never
        // bounded one. Each phase opens its own deadline from
        // `tableaux_test_timeout_ms`, which defaults to 10 000 ms; five phases is
        // a worst case of 50 000 ms of tableau time, so at the defaults the
        // 180 000 ms ceiling is not expected to fire. Handing the global budget
        // the run instead means minting a deadline per TABLEAU, which was
        // measured and took a 20-ontology corpus from 67s to over 600s, and was
        // abandoned. That number is unreproducible from this tree;
        // `phase_deadline` says why and names the bench that is.
        //
        // What is left is the thing that was missing: SAYING SO. A knob that
        // reads as a safety limit may not enforce nothing, and the arithmetic
        // that decides whether it can fire is two settings and a phase count,
        // which is not something a reader of the output can be expected to do.
        // The ceiling is now genuinely enforced over every phase — see
        // `phase_deadline_within`.
        //
        // TWO answers, and they used to be one (#340). `configured_bound` is the
        // bound the settings predict, from that arithmetic. `binding_bound` is
        // the bound that ACTUALLY stopped this run, read off the phases that
        // were cut short: `"global"` if the ceiling's deadline had passed when
        // one of them ran out, `"phase"` if only a phase budget had, `"none"` if
        // no wall clock stopped anything. The prediction is not an observation:
        // it said "the ceiling cannot be the bound" over a run whose subsumption
        // sweep had outlived its phase budget by 26 times and was heading for
        // the ceiling, because the arithmetic assumed every phase ends at its
        // own deadline and the sweep did not.
        let phase_names = ["consistency", "satisfiability", "subsumption", "abox", "explanation"];
        let global_ms = crate::runtime::classify_timeout_ms();
        let phase_ms = crate::runtime::tableaux_test_timeout_ms();
        let phase_worst_case_ms = phase_ms.map(|ms| ms * phase_names.len() as u64);
        let (configured_bound, configured_note) = match (global_ms, phase_worst_case_ms) {
            (None, None) => (
                "none",
                format!(
                    "No wall-clock bound of any kind is in force: classify_timeout_ms and \
                     tableaux_test_timeout_ms are both 0. The only limits left are the node \
                     cap ({}) and the depth cap ({}), and neither bounds the number of \
                     BRANCHES a tableau explores.",
                    crate::runtime::tableaux_max_nodes(),
                    crate::runtime::tableaux_max_depth()
                ),
            ),
            (None, Some(worst)) => (
                "phase",
                format!(
                    "No global bound is in force: classify_timeout_ms is 0. Each of the {} \
                     phases opens its own {} ms budget, so the tableau work in this run is \
                     bounded at {worst} ms.",
                    phase_names.len(),
                    phase_ms.unwrap_or(0)
                ),
            ),
            (Some(g), None) => (
                "global",
                format!(
                    "classify_timeout_ms ({g} ms) is the only wall-clock bound: \
                     tableaux_test_timeout_ms is 0, so no phase budget can expire before it \
                     and every tableau runs to the global deadline."
                ),
            ),
            (Some(g), Some(worst)) if g <= worst => (
                "global",
                format!(
                    "classify_timeout_ms ({g} ms) is at or below the worst case the phase \
                     budgets permit ({} phases x {} ms = {worst} ms), so it is the bound \
                     expected to stop a run that needs it.",
                    phase_names.len(),
                    phase_ms.unwrap_or(0)
                ),
            ),
            (Some(g), Some(worst)) => (
                "phase",
                format!(
                    "At these settings classify_timeout_ms ({g} ms) is not expected to be the \
                     bound: {} phases at {} ms each bound the tableau work at {worst} ms. It \
                     is enforced as a ceiling over every phase and fires only if the work \
                     between tableaux (building pair lists and the hierarchy) takes the rest; \
                     lower it below {worst} ms to make it the expected bound.",
                    phase_names.len(),
                    phase_ms.unwrap_or(0)
                ),
            ),
        };
        let stopped_by_clock: Vec<(&str, &str)> = [
            ("consistency", consistency_clock),
            ("satisfiability", result.satisfiability_clock),
            ("subsumption", result.subsumption_clock),
            ("abox", abox_result.clock),
        ]
        .into_iter()
        .filter_map(|(phase, clock)| clock.map(|c| (phase, c)))
        .collect();
        let phases_stopped_by = |clock: &str| -> Vec<&str> {
            stopped_by_clock
                .iter()
                .filter(|(_, c)| *c == clock)
                .map(|(p, _)| *p)
                .collect()
        };
        let by_global = phases_stopped_by("global");
        let by_phase = phases_stopped_by("phase");
        let by_cap: Vec<&str> = budget_exhausted_in
            .iter()
            .copied()
            .filter(|p| !stopped_by_clock.iter().any(|(q, _)| q == p))
            .collect();
        let binding_bound = if !by_global.is_empty() {
            "global"
        } else if !by_phase.is_empty() {
            "phase"
        } else {
            "none"
        };
        let mut outcome = match binding_bound {
            "global" => format!(
                "The classify_timeout_ms ceiling ({} ms) stopped this run: it had passed \
                 when {} ran out of time.",
                global_ms.unwrap_or(0),
                by_global.join(", ")
            ),
            "phase" => format!(
                "A phase budget ({} ms) stopped this run, in {}; the classify_timeout_ms \
                 ceiling did not.",
                phase_ms.unwrap_or(0),
                by_phase.join(", ")
            ),
            _ if by_cap.is_empty() => {
                "No bound stopped this run: every phase finished inside its budget.".to_string()
            }
            _ => "No wall clock stopped this run.".to_string(),
        };
        if binding_bound == "global" && !by_phase.is_empty() {
            outcome.push_str(&format!(
                " {} had already run out of its own phase budget.",
                by_phase.join(", ")
            ));
        }
        if !by_cap.is_empty() {
            outcome.push_str(&format!(
                " {} {} cut short by the step, node or depth cap, not by a clock.",
                by_cap.join(", "),
                if by_cap.len() == 1 { "was" } else { "were" }
            ));
        }
        let note = format!("{outcome} {configured_note}");

        let mut hierarchy_json: Vec<serde_json::Value> = Vec::new();
        for (&cls, supers) in &result.hierarchy {
            let cls_name = reasoner.interner.resolve(cls);
            let super_names: Vec<&str> = supers
                .iter()
                .map(|&id| reasoner.interner.resolve(id))
                .collect();
            hierarchy_json.push(serde_json::json!({
                "class": cls_name,
                "superclasses": super_names,
            }));
        }

        let equiv_json: Vec<serde_json::Value> = result
            .equivalences
            .iter()
            .map(|&(a, b)| {
                serde_json::json!({
                    "class_a": reasoner.interner.resolve(a),
                    "class_b": reasoner.interner.resolve(b),
                })
            })
            .collect();

        // ABox results
        let abox_json = if abox_result.individuals_checked > 0 {
            let mut ind_json: Vec<serde_json::Value> = Vec::new();
            for (&ind, types) in &abox_result.inferred_types {
                let type_names: Vec<&str> = types
                    .iter()
                    .map(|&id| reasoner.interner.resolve(id))
                    .collect();
                ind_json.push(serde_json::json!({
                    "individual": reasoner.interner.resolve(ind),
                    "inferred_types": type_names,
                }));
            }
            serde_json::json!({
                // `ABoxResult::consistent` is a default when the run is
                // undecided, not a finding, so it is not printed as one (#355).
                "consistent": (!abox_result.undecided).then_some(abox_result.consistent),
                "undecided": abox_result.undecided,
                "individuals_checked": abox_result.individuals_checked,
                "inferred": ind_json,
            })
        } else {
            serde_json::json!(null)
        };

        // Materialize all hierarchy subsumptions
        let mut materialized = 0;
        if materialize && !result.hierarchy.is_empty() {
            let mut ntriples = String::new();
            for (&cls, supers) in &result.hierarchy {
                let cls_str = reasoner.interner.resolve(cls);
                for &sup in supers {
                    let sup_str = reasoner.interner.resolve(sup);
                    ntriples.push_str(cls_str);
                    ntriples.push(' ');
                    ntriples.push_str(RDFS_SUBCLASS);
                    ntriples.push(' ');
                    ntriples.push_str(sup_str);
                    ntriples.push_str(" .\n");
                    materialized += 1;
                }
            }
            if !ntriples.is_empty() {
                graph.load_ntriples(&ntriples)?;
            }
        }

        let mut output = serde_json::json!({
            "profile_used": "owl-dl",
            "algorithm": "tableaux",
            "description_logic": "SROIQ(D)",
            "consistent": consistent,
            "tbox_consistent": tbox_consistent,
            "named_classes": reasoner.named_classes.len(),
            "unsatisfiable_classes": unsat_names,
            "complete": complete,
            "search_finished": search_finished,
            "constructs_not_modelled": unmodelled
                .iter()
                .map(|(k, n)| serde_json::json!({"construct": k, "occurrences": n}))
                .collect::<Vec<_>>(),
            "budget_exhausted_in": budget_exhausted_in,
            "budget": {
                "classify_timeout_ms": global_ms,
                "phase_timeout_ms": phase_ms,
                "phases": phase_names,
                "phase_worst_case_ms": phase_worst_case_ms,
                "binding_bound": binding_bound,
                "configured_bound": configured_bound,
                "note": note,
            },
            "undetermined_classes": undetermined_names,
            "subsumption_sweep_cut_short": result.subsumption_cut_short,
            "inferred_subsumptions": result.inferred_subsumptions,
            "equivalences": equiv_json,
            "classification": hierarchy_json,
            "initial_triples": initial_triples,
            "final_triples": graph.triple_count(),
            "inferred_count": materialized,
            "agents": {
                "satisfiability_agent": {
                    "classes_checked": result.agents.satisfiability.tasks,
                    "satisfiable_found": result.agents.satisfiability.results,
                    "undetermined": result.undetermined.len(),
                    "time_ms": result.agents.satisfiability.time_ms,
                },
                "subsumption_agent": {
                    "pairs_tested": result.agents.subsumption.tasks,
                    "pairs_scheduled": result.pairs_scheduled,
                    "pairs_not_reached": result.pairs_not_reached,
                    "subsumptions_found": result.agents.subsumption.results,
                    "undetermined": result.undetermined_pair_count(),
                    "read_from_models": result.subsumptions_from_models,
                    "time_ms": result.agents.subsumption.time_ms,
                },
                "parallel_workers": result.agents.parallel_workers,
                "total_time_ms": result.agents.total_time_ms,
            },
        });

        // Opt-in model certificates. Off unless `OO_DL_MODEL_DIR` names a
        // directory, so the default behaviour of `owl-dl` is exactly what it
        // was. Only the POSITIVE answers are certified: an inconsistent TBox or
        // an unsatisfiable class produces `Refuted` here, which means "no
        // certificate", not "certified unsatisfiable".
        if let Ok(root) = std::env::var("OO_DL_MODEL_DIR") {
            let root = std::path::PathBuf::from(root);
            // A model whose folded completion graph fails an axiom leaves the
            // answer it stands for unchecked, so the run is not claimed as
            // complete, and the failed axiom is named. A wrong "satisfiable"
            // cannot pass this check, since no interpretation satisfies an
            // unsatisfiable axiom set; nor can an ontology whose models are
            // all infinite, which SHIQ allows.
            let mut refused: Vec<serde_json::Value> = Vec::new();
            let mut describe = |of: String, r: anyhow::Result<ModelOutcome>| match r {
                Ok(o) => {
                    if let Some(axiom) = o.unsatisfied_axiom() {
                        refused.push(serde_json::json!({"model_of": of, "axiom": axiom}));
                    }
                    o.describe()
                }
                Err(e) => format!("no certificate: {e}"),
            };
            // Per class as well as per ontology. TBox consistency is honestly
            // witnessed by a single point with empty extensions, which really
            // is what consistency means and is a weak-looking artefact; the
            // per-class certificates are the informative ones, and the sweep
            // that validated this layer used them.
            let mut classes = serde_json::Map::new();
            for (i, class) in reasoner.named_class_names().iter().enumerate() {
                let sub = root.join("classes").join(i.to_string());
                classes.insert(
                    class.clone(),
                    serde_json::json!(describe(
                        format!("class {class}"),
                        reasoner.certify_class_satisfiable(class, &sub)
                    )),
                );
            }
            let tbox = describe("tbox".to_string(), reasoner.certify_tbox_consistent(&root.join("tbox")));
            let abox = describe("abox".to_string(), reasoner.certify_abox_consistent(&root.join("abox")));
            output["model_certificate"] = serde_json::json!({
                "dir": root.display().to_string(),
                "tbox": tbox,
                "abox": abox,
                "classes": classes,
                "checker": "oo-dlmodel",
                "theorem": "Dl.satisfiable_of_checkModel",
                // The constructs below are IN THE GRAPH and NOT in the axioms
                // the certificate is about, so where this list is non-empty the
                // certificate describes a weaker axiom set than the ontology
                // states. Read the verdict against this list, not on its own.
                "certifies_a_weaker_axiom_set": !unmodelled.is_empty(),
                "constructs_not_modelled": unmodelled
                    .iter()
                    .map(|(k, n)| serde_json::json!({"construct": k, "occurrences": n}))
                    .collect::<Vec<_>>(),
                "not_covered": "unsatisfiability and inconsistency carry no certificate",
            });
            if !refused.is_empty() {
                output["complete"] = serde_json::json!(false);
            }
            output["model_certificate_refused"] = serde_json::json!(refused);
        }

        if !explanations.is_empty() {
            output["explanations"] = serde_json::json!(explanations);
        }
        if !abox_json.is_null() {
            output["abox"] = abox_json;
        }
        if !materialize {
            output["dry_run"] = serde_json::json!(true);
        }

        Ok(output.to_string())
    }

    /// Explain why a named class is unsatisfiable. For agent-friendly MCP tools.
    pub fn explain_class(graph: &Arc<GraphStore>, class_iri: &str) -> anyhow::Result<String> {
        let reasoner = Self::from_graph(graph)?;
        let class_id = reasoner
            .interner
            .to_id
            .get(class_iri)
            .copied()
            .ok_or_else(|| anyhow::anyhow!("Unknown class: {}", class_iri))?;

        let (verdict, steps) = reasoner.decide_class_explained(class_id, reasoner.phase_deadline());
        let mut out = match verdict {
            Verdict::Unsatisfiable => serde_json::json!({
                "class": class_iri,
                "satisfiable": false,
                "explanation": steps,
            }),
            Verdict::Satisfiable => serde_json::json!({
                "class": class_iri,
                "satisfiable": true,
                "explanation": "Class is satisfiable: no clash found.",
            }),
            Verdict::Unknown => serde_json::json!({
                "class": class_iri,
                "satisfiable": null,
                "explanation": "Undetermined: the search stopped at its budget before it \
                                finished, so no clash was found and none was ruled out.",
            }),
        };
        reasoner.add_completeness(&mut out, graph, &verdict);
        Ok(out.to_string())
    }

    /// Check if class_a ⊑ class_b. For agent-friendly MCP tools.
    pub fn check_subsumption(
        graph: &Arc<GraphStore>,
        sub_iri: &str,
        sup_iri: &str,
    ) -> anyhow::Result<String> {
        let reasoner = Self::from_graph(graph)?;
        let sub_id = reasoner
            .interner
            .to_id
            .get(sub_iri)
            .copied()
            .ok_or_else(|| anyhow::anyhow!("Unknown class: {}", sub_iri))?;
        let sup_id = reasoner
            .interner
            .to_id
            .get(sup_iri)
            .copied()
            .ok_or_else(|| anyhow::anyhow!("Unknown class: {}", sup_iri))?;

        let (verdict, trace) = reasoner.decide_subsumption_explained(
            &Concept::Atom(sub_id),
            &Concept::Atom(sup_id),
        );

        let mut out = serde_json::json!({
            "sub_class": sub_iri,
            "super_class": sup_iri,
            "subsumed": verdict.is_unsat(),
            "trace": trace,
        });
        reasoner.add_completeness(&mut out, graph, &verdict);
        Ok(out.to_string())
    }
}

// ── Subsumption sweep ───────────────────────────────────────────────────

/// What one satisfiability test's model says about a class's subsumers.
///
/// A complete, clash-free completion graph for `A` is a model of the TBox in
/// which the root is an instance of `A`, and in that model the root belongs to
/// a named class `B` exactly when `B` is in the root's label. So every named
/// class NOT in the root label is a proven non-subsumer of `A`: the model is a
/// witness that `A ⊓ ¬B` is satisfiable. That half needs nothing else.
///
/// The other half needs the run to have made no choice. When no `⊔` branch was
/// taken and no `≤` merge was chosen, every label in the graph was forced by
/// deterministic rules from `A` and the TBox, so it holds of the root in EVERY
/// model of `A`, and every named class in the root label is a subsumer. When a
/// choice was made, the label is only one model's answer, and each class in it
/// is a candidate that still needs its own `A ⊓ ¬B` test.
struct ClassModel {
    /// Named classes in the root label, the class itself excluded.
    root_classes: Vec<u32>,
    /// True when no `⊔` branch and no `≤` merge was taken.
    deterministic: bool,
}


/// Which wall clock a phase deadline belongs to, if that deadline has passed.
///
/// `phase_deadline_within` hands every phase the earlier of its own budget and
/// the run's ceiling, so a passed deadline is the ceiling exactly when it IS the
/// ceiling's instant. Read at the end of a phase that was cut short, this is the
/// bound that actually stopped it, which is what `budget.binding_bound` reports.
/// It used to report the bound the settings predicted instead, and said
/// `"phase"` over a run the ceiling had stopped (#340).
fn expired_clock(deadline: Option<Instant>, global: Option<Instant>) -> Option<&'static str> {
    let d = deadline?;
    if Instant::now() < d {
        return None;
    }
    Some(if global == Some(d) { "global" } else { "phase" })
}

/// The candidate superclasses of one class in the subsumption sweep.
enum Candidates<'a> {
    /// Read off a nondeterministic model of the class: every named class in
    /// its root label that is not already settled.
    Listed(Vec<u32>),
    /// No model to read, so every class in `pool` except the class itself and
    /// `exclude`. Never written out: see `PairRow::every`.
    Every {
        pool: &'a [u32],
        exclude: Option<&'a HashSet<u32>>,
    },
}

/// One class's share of the subsumption sweep, with its pair count known
/// before any pair is generated, so pairs the budget never reaches can be
/// counted without being built.
struct PairRow<'a> {
    sub: u32,
    candidates: Candidates<'a>,
    /// How many pairs `(sub, sup)` this row stands for.
    count: usize,
}

impl<'a> PairRow<'a> {
    fn listed(sub: u32, sups: Vec<u32>) -> Self {
        let count = sups.len();
        PairRow { sub, candidates: Candidates::Listed(sups), count }
    }

    /// Every class in `pool` other than `sub` and the members of `exclude`.
    ///
    /// `pool` must hold no duplicate and `pool_set` must be exactly its
    /// members. The count is then `|pool|`, less one if `sub` is in it, less
    /// the members of `exclude` other than `sub` that are in it, which costs
    /// `|exclude|` rather than `|pool|`. That difference is the point: for
    /// `k` classes with no model, counting by walking the pool is the `k x n`
    /// walk this row exists to avoid.
    fn every(
        sub: u32,
        pool: &'a [u32],
        pool_set: &HashSet<u32>,
        exclude: Option<&'a HashSet<u32>>,
    ) -> Self {
        let excluded = exclude.map_or(0, |e| {
            e.iter().filter(|&&x| x != sub && pool_set.contains(&x)).count()
        });
        let count = pool.len() - usize::from(pool_set.contains(&sub)) - excluded;
        PairRow { sub, candidates: Candidates::Every { pool, exclude }, count }
    }
}

/// What a sweep of subsumption tests established, kept three-valued.
#[derive(Default)]
struct PairSweep {
    /// Pairs whose test proved `sub ⊓ ¬sup` unsatisfiable, so `sub ⊑ sup`.
    inferred: Vec<(u32, u32)>,
    /// Pairs whose test was run and came back `Unknown`. Neither a
    /// subsumption nor a refutation of one.
    undetermined: Vec<(u32, u32)>,
    /// Pairs whose test was run: one tableau each.
    tested: usize,
    /// Pairs never tested because the sweep's deadline had passed before they
    /// were reached. Undetermined exactly as `undetermined` is, but counted
    /// rather than listed, because there can be tens of millions of them.
    not_reached: usize,
}

impl PairSweep {
    fn merge(mut self, other: PairSweep) -> PairSweep {
        self.inferred.extend(other.inferred);
        self.undetermined.extend(other.undetermined);
        self.tested += other.tested;
        self.not_reached += other.not_reached;
        self
    }
}

/// Run `decide` over every pair the rows stand for, until `expired` says the
/// sweep's deadline has passed, and keep the three answers apart.
///
/// This used to be a `filter` that kept a pair when its verdict `.is_unsat()`,
/// which folds `Unknown` into "not subsumed". The sweep only flagged itself
/// incomplete when the run's GLOBAL ceiling had passed before a pair was
/// reached; a test whose own phase budget ran out inside it returned
/// `Unknown`, was dropped exactly as a refuted pair is, and left no trace. The
/// phase budget is shared by every pair in the sweep, so once it expires every
/// remaining pair fails that way at once.
///
/// Measured on ORE 2015 `ore_ont_8937` (37 classes, 1,326 pairs): the sweep hit
/// its 10 s phase budget, two runs of one binary returned 36 and then 57
/// subsumptions against HermiT's 329, and both reported
/// `budget_exhausted_in: []`, `complete: true`. A result that is wrong and says
/// it is finished is the failure this codebase exists to rule out.
///
/// And once the deadline has passed it STOPS (#340). It used to call `decide`
/// on every remaining pair, and each call built a tableau that returned
/// `Unknown` from its first step, so the sweep's wall time grew with the pair
/// count rather than the budget: 5,042 ms under a 200 ms phase budget, over
/// 27.5 million pairs, on the issue's 6,000-class ontology. Now a pair reached
/// after `expired` first says yes is counted in `not_reached` without a call,
/// and a row reached after that is counted in bulk from its `count` without
/// generating its pairs. Since the skipped calls could only have returned
/// `Unknown`, which is what they are counted as, no verdict changes.
///
/// Both outputs are sorted, so the result does not depend on how the thread
/// pool happened to split the work.
///
/// Taking the verdict and the clock as functions is what lets a test hand the
/// sweep an `Unknown` or an expiry deterministically. The real failure needs a
/// wall clock to run out partway through a sweep, and a test that depends on a
/// wall clock is the flake `#161` removed.
fn sweep_pairs<E, F>(rows: &[PairRow<'_>], expired: E, decide: F) -> PairSweep
where
    E: Fn() -> bool + Sync,
    F: Fn(u32, u32) -> Verdict + Sync,
{
    // A latch, so that once one worker has seen the deadline pass no worker
    // reads the clock again.
    let stopped = AtomicBool::new(false);
    let stop = || {
        if stopped.load(Ordering::Relaxed) {
            return true;
        }
        if expired() {
            stopped.store(true, Ordering::Relaxed);
            return true;
        }
        false
    };
    let test = |mut acc: PairSweep, sub: u32, sup: u32| {
        if stop() {
            acc.not_reached += 1;
            return acc;
        }
        acc.tested += 1;
        match decide(sub, sup) {
            Verdict::Unsatisfiable => acc.inferred.push((sub, sup)),
            Verdict::Unknown => acc.undetermined.push((sub, sup)),
            Verdict::Satisfiable => {}
        }
        acc
    };
    let mut sweep = rows
        .par_iter()
        .map(|row| {
            if stop() {
                return PairSweep { not_reached: row.count, ..PairSweep::default() };
            }
            let sub = row.sub;
            match &row.candidates {
                Candidates::Listed(sups) => sups
                    .par_iter()
                    .fold(PairSweep::default, |acc, &sup| test(acc, sub, sup))
                    .reduce(PairSweep::default, PairSweep::merge),
                Candidates::Every { pool, exclude } => pool
                    .par_iter()
                    .filter(|&&sup| sup != sub && !exclude.is_some_and(|e| e.contains(&sup)))
                    .fold(PairSweep::default, |acc, &sup| test(acc, sub, sup))
                    .reduce(PairSweep::default, PairSweep::merge),
            }
        })
        .reduce(PairSweep::default, PairSweep::merge);
    sweep.inferred.sort_unstable();
    sweep.undetermined.sort_unstable();
    sweep
}

// ── Agent Result Types ──────────────────────────────────────────────────

/// A classification by IRI. See `DlReasoner::classification_by_name`.
#[cfg(test)]
pub(crate) struct NamedClassification {
    pub(crate) unsatisfiable: BTreeSet<String>,
    pub(crate) subsumptions: BTreeSet<(String, String)>,
    pub(crate) complete: bool,
}

pub struct AgentClassificationResult {
    pub hierarchy: HashMap<u32, HashSet<u32>>,
    /// Classes PROVEN to have no instances.
    pub unsatisfiable: Vec<u32>,
    /// Classes on which a resource budget was hit before a decision. Neither
    /// proven satisfiable nor proven unsatisfiable. Their presence means the
    /// classification as a whole is incomplete.
    pub undetermined: Vec<u32>,
    /// True when any subsumption test came back undecided, so the hierarchy
    /// may be missing pairs. Absence of a subsumption in the output is then
    /// not evidence that it does not hold.
    pub subsumption_cut_short: bool,
    /// The ordered pairs `(sub, sup)` whose test was run and came back
    /// `Unknown`, because a budget expired inside the test. See `sweep_pairs`.
    pub undetermined_pairs: Vec<(u32, u32)>,
    /// Pairs never tested because the sweep's deadline (its phase budget, or
    /// the run's ceiling if that came first) had passed before they were
    /// reached. Every one is undetermined; they are counted, not listed. See
    /// `undetermined_pair_count`.
    pub pairs_not_reached: usize,
    /// Every pair the sweep had to decide: tested plus not reached. Pairs
    /// settled by a model or by a told axiom are not in it.
    pub pairs_scheduled: usize,
    /// The wall clock that cut the satisfiability phase short, if one did:
    /// `"phase"` or `"global"`. `None` when the phase finished, or was cut
    /// short only by a step, node or depth cap.
    pub satisfiability_clock: Option<&'static str>,
    /// The same, for the subsumption sweep.
    pub subsumption_clock: Option<&'static str>,
    /// Subsumptions read off a satisfiability model built with no choice, so
    /// never tested pairwise. See `ClassModel`.
    pub subsumptions_from_models: usize,
    pub equivalences: Vec<(u32, u32)>,
    pub inferred_subsumptions: usize,
    pub agents: AgentMetrics,
}

impl AgentClassificationResult {
    /// Every pair left undecided: tested and `Unknown`, plus never reached.
    pub fn undetermined_pair_count(&self) -> usize {
        self.undetermined_pairs.len() + self.pairs_not_reached
    }
}

pub struct AgentMetrics {
    pub satisfiability: AgentTaskMetrics,
    pub subsumption: AgentTaskMetrics,
    pub total_time_ms: u64,
    pub parallel_workers: usize,
}

pub struct AgentTaskMetrics {
    pub tasks: usize,
    pub results: usize,
    pub time_ms: u64,
}

pub struct ABoxResult {
    /// Reported consistent unless inconsistency was PROVEN. See `undecided`.
    pub consistent: bool,
    /// True when the ABox expansion ran out of budget. `consistent` is then a
    /// default, not a finding.
    pub undecided: bool,
    pub individuals_checked: usize,
    pub inferred_types: HashMap<u32, HashSet<u32>>,
    /// Expansion steps this run took.
    ///
    /// The same ontology takes the same number on every machine, which is what
    /// makes a step budget a budget rather than a race. A test can assert on
    /// this; a clock-bounded run has no such number.
    pub steps: u64,
    /// Which budget stopped the run, if one did: `"steps"` or `"time"`.
    ///
    /// `undecided` alone says a run was cut short and not which bound cut it.
    /// Those call for different responses, and a reader deciding whether to
    /// raise a limit needs to know which limit.
    pub stopped_by: Option<&'static str>,
    /// When `stopped_by` is `"time"`, which wall clock that was: `"phase"` or
    /// `"global"`. See `expired_clock`.
    pub clock: Option<&'static str>,
}

pub struct ClassificationResult {
    pub hierarchy: HashMap<u32, HashSet<u32>>,
    pub unsatisfiable: Vec<u32>,
    pub equivalences: Vec<(u32, u32)>,
    pub inferred_subsumptions: usize,
}

// ── Model certificates ──────────────────────────────────────────────────
//
// Every verdict above is a bare verdict. A consumer who wants to know whether
// the reasoner was right has to trust the reasoner. This section closes half of
// that gap, and only half, deliberately.
//
// A tableaux run gives two kinds of answer and they are not equally hard to
// certify. SATISFIABLE is easy: the procedure builds a completion graph, and a
// completion graph either is a finite model or folds into one. A finite model is
// a finite object, and checking that a finite interpretation satisfies a set of
// axioms is decidable and provable. UNSATISFIABLE is hard: it needs the closed
// tableau, every branch, every clash and the blocking argument, which is a
// proof-checking problem and is not attempted here.
//
// So the positive answers carry a certificate and the negative ones do not. When
// the reasoner reports a class unsatisfiable or an ontology inconsistent, it
// still just says so, and the report says that plainly rather than blurring the
// two.
//
// The certificate is two tab-separated files, `axioms.tsv` and `model.tsv`, read
// by `oo-dlmodel` (`lean/DlMain.lean`). `lean/Dl/Syntax.lean` documents the
// format and is the normative description of it. `Dl.satisfiable_of_checkModel`
// is the machine-checked statement the exit code stands for: an interpretation
// the checker accepts is a model, so the axiom set is satisfiable.
//
// Three things this does NOT do, stated here so no reader has to discover them:
//
//  1. The OWL parser is outside the theorem. The axioms written out are the
//     axioms `OwlParser` read, not the ontology. A triple the parser ignores is
//     absent from the certificate and the checker never sees it.
//  2. Nothing is emitted for an answer that is not positive, and nothing is
//     emitted when the completion graph cannot be turned into a finite
//     interpretation that satisfies the axioms. `ModelOutcome::Refused`, or
//     `ModelOutcome::Unsatisfied` with the axiom that fails, says which, and no
//     file is written. Emitting something that will not check would be worse
//     than emitting nothing.
//  3. The self-check below decides whether to emit. It is the same semantics
//     `lean/Dl/Check.lean` implements, written twice on purpose: the Rust copy
//     is a gate on the emitter, and the Lean copy is the one with the proof. A
//     disagreement between them shows up as `oo-dlmodel` rejecting a certificate
//     this side thought was fine, which is a failure, not a shrug.

use std::path::Path;

/// An axiom in the fragment `lean/Dl/` covers, over interned identifiers.
#[derive(Clone, Debug)]
pub(crate) enum DlAxiom {
    Sub(Concept, Concept),
    Disjoint(Concept, Concept),
    Domain(u32, Concept),
    Range(u32, Concept),
    SubRole(u32, u32),
    Trans(u32),
    Sym(u32),
    Inv(u32, u32),
    InvFunc(u32),
    Inst(u32, Concept),
    Rel(u32, u32, u32),
    Indiv(u32),
    NonEmpty(Concept),
}

impl DlAxiom {
    /// Whether a concept of this axiom mentions one of the `atoms`.
    fn mentions_any(&self, atoms: &HashSet<u32>) -> bool {
        match self {
            DlAxiom::Sub(a, b) | DlAxiom::Disjoint(a, b) => {
                concept_mentions_any(a, atoms) || concept_mentions_any(b, atoms)
            }
            DlAxiom::Domain(_, c) | DlAxiom::Range(_, c) | DlAxiom::Inst(_, c) | DlAxiom::NonEmpty(c) => {
                concept_mentions_any(c, atoms)
            }
            DlAxiom::SubRole(..)
            | DlAxiom::Trans(_)
            | DlAxiom::Sym(_)
            | DlAxiom::Inv(..)
            | DlAxiom::InvFunc(_)
            | DlAxiom::Rel(..)
            | DlAxiom::Indiv(_) => false,
        }
    }

    /// Whether a concept of this axiom uses a self restriction.
    pub(crate) fn mentions_self(&self) -> bool {
        match self {
            DlAxiom::Sub(a, b) | DlAxiom::Disjoint(a, b) => concept_mentions_self(a) || concept_mentions_self(b),
            DlAxiom::Domain(_, c) | DlAxiom::Range(_, c) | DlAxiom::Inst(_, c) | DlAxiom::NonEmpty(c) => {
                concept_mentions_self(c)
            }
            DlAxiom::SubRole(..)
            | DlAxiom::Trans(_)
            | DlAxiom::Sym(_)
            | DlAxiom::Inv(..)
            | DlAxiom::InvFunc(_)
            | DlAxiom::Rel(..)
            | DlAxiom::Indiv(_) => false,
        }
    }

    /// Whether this axiom is about a data property or a data range.
    pub(crate) fn mentions_data(&self, data_roles: &HashSet<u32>) -> bool {
        match self {
            DlAxiom::Sub(a, b) | DlAxiom::Disjoint(a, b) => concept_mentions_data(a, data_roles) || concept_mentions_data(b, data_roles),
            DlAxiom::Inst(_, c) | DlAxiom::NonEmpty(c) => concept_mentions_data(c, data_roles),
            DlAxiom::Domain(r, c) | DlAxiom::Range(r, c) => data_roles.contains(r) || concept_mentions_data(c, data_roles),
            DlAxiom::SubRole(a, b) | DlAxiom::Inv(a, b) => data_roles.contains(a) || data_roles.contains(b),
            DlAxiom::Trans(r) | DlAxiom::Sym(r) | DlAxiom::InvFunc(r) => data_roles.contains(r),
            DlAxiom::Rel(_, r, _) => data_roles.contains(r),
            DlAxiom::Indiv(_) => false,
        }
    }
}

/// A folded completion graph: the node identifiers that survived, and the edges
/// between them, each written `(source, role, target)`.
type FoldedGraph = (Vec<u32>, Vec<(u32, u32, u32)>);

/// A finite interpretation whose domain elements are tableau node identifiers.
#[derive(Default)]
struct FiniteModel {
    dom: Vec<u32>,
    domset: HashSet<u32>,
    /// Atomic concept identifier → the nodes in its extension. Closed world on
    /// atoms: a node is in `A` exactly when `Atom(A)` is in its label. That is
    /// the canonical reading of a completion graph, and it is what makes the
    /// negated atoms in the labels mean anything.
    cext: HashMap<u32, HashSet<u32>>,
    /// (role, source) → deduplicated targets.
    rext: HashMap<(u32, u32), Vec<u32>>,
    /// Individual identifier → the node that denotes it.
    ind: HashMap<u32, u32>,
}

/// What `DlReasoner::certify_*` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelOutcome {
    /// `axioms.tsv` and `model.tsv` were written and pass the emitter's own
    /// check. `oo-dlmodel` is what turns that into a verified statement.
    Certified {
        axioms: usize,
        domain: usize,
        edges: usize,
    },
    /// The reasoner PROVED the negative answer. There is no model to hand over,
    /// and this layer says nothing about whether the proof is right.
    Refuted,
    /// A resource budget was hit. Nothing was proven either way.
    Undetermined,
    /// A positive answer was reached but no certificate could be written: a
    /// name would not survive the format, there is nothing to certify, or the
    /// completion graph did not fold into a well-formed finite interpretation.
    /// No file was written. The string says why.
    Refused(String),
    /// A positive answer was reached, the completion graph folded into a
    /// finite interpretation, and that interpretation does not satisfy
    /// `axiom`. No file was written. Either the answer is wrong or the
    /// ontology has no finite model this folding finds, which SHIQ allows;
    /// the answer is unchecked either way.
    Unsatisfied { axiom: String },
}

impl ModelOutcome {
    /// True only when files were written.
    pub fn is_certified(&self) -> bool {
        matches!(self, ModelOutcome::Certified { .. })
    }

    /// A one-line description, for logs and for the `owl-dl` JSON output.
    pub fn describe(&self) -> String {
        match self {
            ModelOutcome::Certified {
                axioms,
                domain,
                edges,
            } => format!("certified: {axioms} axioms, {domain} elements, {edges} edges"),
            ModelOutcome::Refuted => "no certificate: the answer was negative".to_string(),
            ModelOutcome::Undetermined => "no certificate: the run was undetermined".to_string(),
            ModelOutcome::Refused(why) => format!("no certificate: {why}"),
            ModelOutcome::Unsatisfied { axiom } => format!(
                "no certificate: the folded completion graph does not satisfy the axiom `{axiom}`"
            ),
        }
    }

    /// The axiom the folded completion graph failed, when that is why there is
    /// no certificate.
    pub fn unsatisfied_axiom(&self) -> Option<&str> {
        match self {
            ModelOutcome::Unsatisfied { axiom } => Some(axiom),
            _ => None,
        }
    }
}

/// A name that survives the round trip through the two files.
///
/// The concept grammar is space-separated and the files are tab-separated, so a
/// term carrying either would be read back as a different term. N-Triples IRIs
/// and blank node labels never do. A literal can, and a data `owl:hasValue` is
/// approximated here by an atomic concept named after the value, which is a
/// literal. Refusing is the only honest answer for one of those.
///
/// The body is `crate::boundary_core::name_is_safe_bytes`, which is the
/// function Aeneas translates into Lean. `OOBoundary.name_is_safe_bytes_iff`
/// proves it accepts a name IF AND ONLY IF the name is non-empty and carries
/// none of those four bytes, for names of every length, which is what the
/// proptest below can only sample. All four are ASCII and no ASCII byte occurs
/// inside a multi-byte UTF-8 sequence, so the byte-level test and
/// `str::contains` over a `char` array agree on every `&str`.
pub(crate) fn name_is_safe(s: &str) -> bool {
    crate::boundary_core::name_is_safe_bytes(s.as_bytes())
}

// ── Serialisation ───────────────────────────────────────────────────────

/// The ONE place a name enters either file, and therefore the one place the
/// guard has to be.
///
/// TCB-26 used to read: "the `names` vector is built by walking every axiom
/// variant, every role in `model.rext` and every class in `model.cext`.
/// Individuals in `model.ind` are covered only because `DlAxiom::Indiv(i)` is
/// emitted for every individual that reaches the model. That is an argument
/// about two separate loops agreeing, not a check." The separate loop is gone.
/// A name is checked as it is written, so "the guard covers every name that is
/// written" is true by construction: there is no other way to write one.
///
/// `bad` records the FIRST refused name and the caller refuses the whole
/// certificate. It is a sink rather than a `Result` so the serialisers stay
/// total and keep their shape; a certificate is written only after the caller
/// has looked at it.
pub(crate) fn push_name(out: &mut String, interner: &Interner, id: u32, bad: &mut Option<String>) {
    let s = interner.resolve(id);
    if !name_is_safe(s) && bad.is_none() {
        *bad = Some(s.to_string());
    }
    out.push_str(s);
}

fn write_concept(out: &mut String, interner: &Interner, c: &Concept, bad: &mut Option<String>) {
    match c {
        Concept::Top => out.push_str("top"),
        Concept::Bottom => out.push_str("bot"),
        Concept::Atom(a) => {
            out.push_str("atom ");
            push_name(out, interner, *a, bad);
        }
        Concept::NegAtom(a) => {
            out.push_str("not atom ");
            push_name(out, interner, *a, bad);
        }
        // `lean/Dl` has binary conjunction and disjunction, so the n-ary OWL
        // constructors are folded right-associatively here. An empty list is the
        // unit of the connective, which is how `RawConcept::to_nnf` already
        // reads it.
        Concept::And(cs) => write_nary(out, interner, cs, "and", &Concept::Top, bad),
        Concept::Or(cs) => write_nary(out, interner, cs, "or", &Concept::Bottom, bad),
        Concept::Exists(r, f) => {
            out.push_str("some ");
            push_name(out, interner, *r, bad);
            out.push(' ');
            write_concept(out, interner, f, bad);
        }
        Concept::ForAll(r, f) => {
            out.push_str("all ");
            push_name(out, interner, *r, bad);
            out.push(' ');
            write_concept(out, interner, f, bad);
        }
        Concept::MinCard(r, n, f) => {
            out.push_str("min ");
            out.push_str(&n.to_string());
            out.push(' ');
            push_name(out, interner, *r, bad);
            out.push(' ');
            write_concept(out, interner, f, bad);
        }
        Concept::MaxCard(r, n, f) => {
            out.push_str("max ");
            out.push_str(&n.to_string());
            out.push(' ');
            push_name(out, interner, *r, bad);
            out.push(' ');
            write_concept(out, interner, f, bad);
        }
        // `lean/Dl` has no self restriction. `emit` refuses an axiom set with
        // one and `dl_refute::certify_unsatisfiable` leaves such axioms out,
        // so no line with one is ever written.
        Concept::SelfRole(_) | Concept::NotSelfRole(_) => {
            unreachable!("no certificate is written for an axiom with a self restriction")
        }
        Concept::ForAllPath(..) => unreachable!("no axiom holds a path label"),
        Concept::DataRange(_) => unreachable!("a model certificate is refused when a data range was read"),
    }
}

fn write_nary(
    out: &mut String,
    interner: &Interner,
    cs: &[Concept],
    op: &str,
    unit: &Concept,
    bad: &mut Option<String>,
) {
    match cs.split_first() {
        None => write_concept(out, interner, unit, bad),
        Some((head, [])) => write_concept(out, interner, head, bad),
        Some((head, rest)) => {
            out.push_str(op);
            out.push(' ');
            write_concept(out, interner, head, bad);
            out.push(' ');
            write_nary(out, interner, rest, op, unit, bad);
        }
    }
}

pub(crate) fn concept_string(interner: &Interner, c: &Concept, bad: &mut Option<String>) -> String {
    let mut s = String::new();
    write_concept(&mut s, interner, c, bad);
    s
}

pub(crate) fn axiom_line(interner: &Interner, a: &DlAxiom, bad: &mut Option<String>) -> String {
    // Every name in the line goes through `push_name`, including the ones that
    // are not inside a concept, so `bad` is set by the time the line exists.
    let cs = |c: &Concept, bad: &mut Option<String>| concept_string(interner, c, bad);
    let r = |id: &u32, bad: &mut Option<String>| {
        let mut s = String::new();
        push_name(&mut s, interner, *id, bad);
        s
    };
    match a {
        DlAxiom::Sub(c, d) => format!("sub\t{}\t{}", cs(c, bad), cs(d, bad)),
        DlAxiom::Disjoint(c, d) => format!("disjoint\t{}\t{}", cs(c, bad), cs(d, bad)),
        DlAxiom::Domain(role, c) => format!("domain\t{}\t{}", r(role, bad), cs(c, bad)),
        DlAxiom::Range(role, c) => format!("range\t{}\t{}", r(role, bad), cs(c, bad)),
        DlAxiom::SubRole(a1, b1) => format!("subrole\t{}\t{}", r(a1, bad), r(b1, bad)),
        DlAxiom::Trans(role) => format!("trans\t{}", r(role, bad)),
        DlAxiom::Sym(role) => format!("sym\t{}", r(role, bad)),
        DlAxiom::Inv(a1, b1) => format!("inv\t{}\t{}", r(a1, bad), r(b1, bad)),
        DlAxiom::InvFunc(role) => format!("invfunc\t{}", r(role, bad)),
        DlAxiom::Inst(i, c) => format!("inst\t{}\t{}", r(i, bad), cs(c, bad)),
        DlAxiom::Rel(a1, role, b1) => {
            format!("rel\t{}\t{}\t{}", r(a1, bad), r(role, bad), r(b1, bad))
        }
        DlAxiom::Indiv(i) => format!("indiv\t{}", r(i, bad)),
        DlAxiom::NonEmpty(c) => format!("nonempty\t{}", cs(c, bad)),
    }
}

// ── The finite interpretation, and the check on it ──────────────────────

impl FiniteModel {
    fn successors(&self, role: u32, x: u32) -> &[u32] {
        self.rext
            .get(&(role, x))
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }

    fn in_class(&self, class: u32, x: u32) -> bool {
        self.cext.get(&class).is_some_and(|s| s.contains(&x))
    }

    /// The same clauses as `Dl.sat` in `lean/Dl/Check.lean`. `rext` entries are
    /// deduplicated when the model is built, so the counting cases compare
    /// against a count of DISTINCT successors, which is what `Dl.AtLeast` and
    /// `Dl.AtMost` mean.
    fn sat(&self, c: &Concept, x: u32) -> bool {
        match c {
            Concept::Top => true,
            Concept::Bottom => false,
            Concept::Atom(a) => self.in_class(*a, x),
            Concept::NegAtom(a) => !self.in_class(*a, x),
            Concept::And(cs) => cs.iter().all(|d| self.sat(d, x)),
            Concept::Or(cs) => cs.iter().any(|d| self.sat(d, x)),
            Concept::Exists(r, f) => self.successors(*r, x).iter().any(|&y| self.sat(f, y)),
            Concept::ForAll(r, f) => self.successors(*r, x).iter().all(|&y| self.sat(f, y)),
            Concept::MinCard(r, n, f) => {
                self.successors(*r, x).iter().filter(|&&y| self.sat(f, y)).count() >= *n as usize
            }
            Concept::MaxCard(r, n, f) => {
                self.successors(*r, x).iter().filter(|&&y| self.sat(f, y)).count() <= *n as usize
            }
            // `(x, x)` in `r`'s extension, or not.
            Concept::SelfRole(r) => self.successors(*r, x).contains(&x),
            Concept::NotSelfRole(r) => !self.successors(*r, x).contains(&x),
            Concept::ForAllPath(..) => unreachable!("no axiom holds a path label"),
            Concept::DataRange(_) => unreachable!("a model certificate is refused when a data range was read"),
        }
    }

    /// The same clauses as `Dl.holds`.
    fn holds(&self, a: &DlAxiom) -> bool {
        match a {
            DlAxiom::Sub(c, d) => self.dom.iter().all(|&x| !self.sat(c, x) || self.sat(d, x)),
            DlAxiom::Disjoint(c, d) => {
                self.dom.iter().all(|&x| !(self.sat(c, x) && self.sat(d, x)))
            }
            DlAxiom::Domain(r, c) => self
                .dom
                .iter()
                .all(|&x| self.successors(*r, x).is_empty() || self.sat(c, x)),
            DlAxiom::Range(r, c) => self
                .dom
                .iter()
                .all(|&x| self.successors(*r, x).iter().all(|&y| self.sat(c, y))),
            DlAxiom::SubRole(r, s) => self.dom.iter().all(|&x| {
                self.successors(*r, x)
                    .iter()
                    .all(|y| self.successors(*s, x).contains(y))
            }),
            DlAxiom::Trans(r) => self.dom.iter().all(|&x| {
                self.successors(*r, x).iter().all(|&y| {
                    self.successors(*r, y)
                        .iter()
                        .all(|z| self.successors(*r, x).contains(z))
                })
            }),
            DlAxiom::Sym(r) => self.dom.iter().all(|&x| {
                self.successors(*r, x)
                    .iter()
                    .all(|&y| self.successors(*r, y).contains(&x))
            }),
            DlAxiom::Inv(r, s) => {
                self.dom.iter().all(|&x| {
                    self.successors(*r, x)
                        .iter()
                        .all(|&y| self.successors(*s, y).contains(&x))
                }) && self.dom.iter().all(|&x| {
                    self.successors(*s, x)
                        .iter()
                        .all(|&y| self.successors(*r, y).contains(&x))
                })
            }
            DlAxiom::InvFunc(r) => self.dom.iter().all(|&y| {
                self.dom
                    .iter()
                    .filter(|&&x| self.successors(*r, x).contains(&y))
                    .count()
                    <= 1
            }),
            DlAxiom::Inst(i, c) => self.ind.get(i).is_some_and(|&x| self.sat(c, x)),
            DlAxiom::Rel(a1, r, b1) => match (self.ind.get(a1), self.ind.get(b1)) {
                (Some(&x), Some(&y)) => self.successors(*r, x).contains(&y),
                _ => false,
            },
            DlAxiom::Indiv(i) => self.ind.get(i).is_some_and(|x| self.domset.contains(x)),
            DlAxiom::NonEmpty(c) => self.dom.iter().any(|&x| self.sat(c, x)),
        }
    }

    /// The same clauses as `Dl.checkWF`. Returns the first failure.
    fn well_formed(&self, axioms: &[DlAxiom]) -> Result<(), String> {
        if self.dom.is_empty() {
            return Err("the domain is empty".to_string());
        }
        for (class, members) in &self.cext {
            if let Some(bad) = members.iter().find(|m| !self.domset.contains(m)) {
                return Err(format!(
                    "class {class} has member n{bad} outside the domain"
                ));
            }
        }
        for (&(role, from), targets) in &self.rext {
            if !self.domset.contains(&from) {
                return Err(format!("role {role} has an edge from n{from}, outside the domain"));
            }
            if let Some(bad) = targets.iter().find(|t| !self.domset.contains(t)) {
                return Err(format!("role {role} has an edge to n{bad}, outside the domain"));
            }
        }
        for a in axioms {
            let inds: Vec<u32> = match a {
                DlAxiom::Inst(i, _) | DlAxiom::Indiv(i) => vec![*i],
                DlAxiom::Rel(x, _, y) => vec![*x, *y],
                _ => vec![],
            };
            for i in inds {
                match self.ind.get(&i) {
                    Some(x) if self.domset.contains(x) => {}
                    _ => {
                        return Err(format!(
                            "individual {i} has no denotation inside the domain"
                        ));
                    }
                }
            }
        }
        Ok(())
    }
}

// ── Reading a completion graph off a finished tableau ────────────────────

impl Tableau {
    /// Fold blocked nodes into the nodes that block them, and return the
    /// surviving nodes with their labels and edges.
    ///
    /// A blocked node is never expanded, so its label can carry an `∃R.C` with
    /// no `R`-successor: the completion graph as it stands is NOT an
    /// interpretation. The standard repair is to send the edge that reaches the
    /// blocked node to its blocker instead. Pairwise blocking requires the two
    /// labels to be EQUAL, not merely included, so the redirect moves the edge
    /// to a node carrying exactly the same constraints.
    ///
    /// That argument is why the fold is worth doing at all. It is not why the
    /// result is trusted: the caller checks the folded interpretation against
    /// the axioms and refuses to emit if it does not hold. SHIQ has no finite
    /// model property, so for some inputs no fold can work, and refusing is the
    /// correct outcome there rather than a bug.
    fn folded_graph(&self) -> Result<FoldedGraph, String> {
        let resolve = |mut n: u32| -> Result<u32, String> {
            let mut steps = 0usize;
            while let Some(b) = self.blocker_of(n) {
                n = b;
                steps += 1;
                if steps > self.nodes.len() + 1 {
                    return Err("a blocking chain did not terminate".to_string());
                }
            }
            Ok(n)
        };

        let mut roots: Vec<u32> = self
            .nodes
            .iter()
            .filter(|(_, n)| n.parent.is_none())
            .map(|(&id, _)| id)
            .collect();
        roots.sort_unstable();
        if roots.is_empty() {
            return Err("the completion graph has no root node".to_string());
        }

        let mut kept: Vec<u32> = Vec::new();
        let mut seen: HashSet<u32> = HashSet::new();
        let mut edges: Vec<(u32, u32, u32)> = Vec::new();
        let mut queue: Vec<u32> = Vec::new();
        for r in roots {
            let r = resolve(r)?;
            if seen.insert(r) {
                kept.push(r);
                queue.push(r);
            }
        }
        while let Some(x) = queue.pop() {
            let Some(node) = self.nodes.get(&x) else {
                return Err(format!("node {x} is referenced but absent"));
            };
            let mut roles: Vec<u32> = node.edges.keys().copied().collect();
            roles.sort_unstable();
            for role in roles {
                let mut targets: Vec<u32> = node.edges[&role].iter().copied().collect();
                targets.sort_unstable();
                for t in targets {
                    let t = resolve(t)?;
                    edges.push((x, role, t));
                    if seen.insert(t) {
                        kept.push(t);
                        queue.push(t);
                    }
                }
            }
        }
        kept.sort_unstable();
        edges.sort_unstable();
        edges.dedup();
        Ok((kept, edges))
    }
}

// ── Closing the role extensions ─────────────────────────────────────────

/// Add every edge the role axioms force: super-roles, inverses (a symmetric role
/// is its own inverse here) and transitive closure.
///
/// The completion graph carries only the edges the tableau rules created, and
/// `Tableau::successors` reads the rest off the role hierarchy and the parent
/// back-link as it goes. A finite interpretation has to carry them, because
/// `subrole`, `inv`, `sym` and `trans` are axioms the checker will evaluate.
///
/// The cap is not a nicety. Closing a transitive role over a completion graph
/// can square the edge count, and a certificate nobody can read is no better
/// than none.
fn close_roles(
    src: &AxiomSource,
    raw: &[(u32, u32, u32)],
    cap: usize,
) -> Result<HashSet<(u32, u32, u32)>, String> {
    let mut super_of: HashMap<u32, HashSet<u32>> = HashMap::new();
    for (&sub, sups) in &src.sub_to_super {
        let mut seen: HashSet<u32> = HashSet::new();
        let mut stack: Vec<u32> = sups.iter().copied().collect();
        while let Some(x) = stack.pop() {
            if seen.insert(x)
                && let Some(next) = src.sub_to_super.get(&x)
            {
                stack.extend(next.iter().copied());
            }
        }
        seen.remove(&sub);
        super_of.insert(sub, seen);
    }

    let mut all: HashSet<(u32, u32, u32)> = raw.iter().copied().collect();
    let mut work: Vec<(u32, u32, u32)> = all.iter().copied().collect();
    while let Some((x, r, y)) = work.pop() {
        if all.len() > cap {
            return Err(format!(
                "closing the role extensions passed {cap} edges; no finite interpretation \
                 small enough to certify was produced"
            ));
        }
        let mut add: Vec<(u32, u32, u32)> = Vec::new();
        if let Some(sups) = super_of.get(&r) {
            for &s in sups {
                add.push((x, s, y));
            }
        }
        if let Some(&inv) = src.inverse_roles.get(&r) {
            add.push((y, inv, x));
        }
        if src.transitive_roles.contains(&r) {
            for &(a, rr, b) in all.iter() {
                if rr != r {
                    continue;
                }
                if b == x {
                    add.push((a, r, y));
                }
                if a == y {
                    add.push((x, r, b));
                }
            }
        }
        for e in add {
            if all.insert(e) {
                work.push(e);
            }
        }
    }
    Ok(all)
}

// ── The public entry points ─────────────────────────────────────────────

impl DlReasoner {
    /// A refutation is searched for over `tbox_axioms` and the ABox, which
    /// hold no property chain. One found there refutes the whole ontology,
    /// so it stands. When none is found and the ontology has a chain, the
    /// reason says the chains were left out.
    fn note_chains_left_out(
        &self,
        outcome: crate::dl_refute::RefuteOutcome,
    ) -> crate::dl_refute::RefuteOutcome {
        match outcome {
            crate::dl_refute::RefuteOutcome::NotFound(mut why) if self.tbox.chains_used => {
                why.push_str(
                    "; the property chains (owl:propertyChainAxiom) were left out, which the \
                     calculus cannot state",
                );
                crate::dl_refute::RefuteOutcome::NotFound(why)
            }
            other => other,
        }
    }

    /// The TBox axioms, as the OWL parser read them, in the `lean/Dl` fragment.
    fn tbox_axioms(&self) -> Vec<DlAxiom> {
        let s = &self.source;
        let mut out: Vec<DlAxiom> = Vec::new();
        for (sub, sup) in &s.axioms {
            out.push(DlAxiom::Sub(sub.clone(), sup.clone()));
        }
        for (a, b) in &s.disjoint_pairs {
            out.push(DlAxiom::Disjoint(a.clone(), b.clone()));
        }
        for (r, c) in &s.role_domains {
            out.push(DlAxiom::Domain(*r, c.clone()));
        }
        for (r, c) in &s.role_ranges {
            out.push(DlAxiom::Range(*r, c.clone()));
        }
        let mut subrole: Vec<(u32, u32)> = Vec::new();
        for (&sub, sups) in &s.sub_to_super {
            for &sup in sups {
                if sub != sup {
                    subrole.push((sub, sup));
                }
            }
        }
        subrole.sort_unstable();
        for (sub, sup) in subrole {
            out.push(DlAxiom::SubRole(sub, sup));
        }
        let mut trans: Vec<u32> = s.transitive_roles.iter().copied().collect();
        trans.sort_unstable();
        for r in trans {
            out.push(DlAxiom::Trans(r));
        }
        // `inverse_roles` holds both directions, and a symmetric role appears as
        // its own inverse. Emit each pair once, and a symmetric role as `sym`,
        // which is the same condition stated in the form a reader expects.
        let mut invs: Vec<(u32, u32)> = s.inverse_roles.iter().map(|(&a, &b)| (a, b)).collect();
        invs.sort_unstable();
        for (a, b) in invs {
            if a == b {
                out.push(DlAxiom::Sym(a));
            } else if a < b {
                out.push(DlAxiom::Inv(a, b));
            }
        }
        // A functional role is exactly `⊤ ⊑ ≤1 R.⊤`, so it needs no constructor
        // of its own. Inverse functionality does: `≤1 R⁻.⊤` is not expressible
        // as a concept unless `R` happens to have a named inverse.
        let mut func: Vec<u32> = s.functional_roles.iter().copied().collect();
        func.sort_unstable();
        for r in func {
            out.push(DlAxiom::Sub(
                Concept::Top,
                Concept::MaxCard(r, 1, Box::new(Concept::Top)),
            ));
        }
        let mut invfunc: Vec<u32> = s.inv_functional_roles.iter().copied().collect();
        invfunc.sort_unstable();
        for r in invfunc {
            out.push(DlAxiom::InvFunc(r));
        }
        out
    }

    /// The TBox axioms plus the ABox: class assertions, role assertions, and one
    /// `indiv` line per named individual so that a model is forced to contain it.
    fn abox_axioms(&self) -> Vec<DlAxiom> {
        let mut out = self.tbox_axioms();
        let mut inds: Vec<u32> = self.individual_types.keys().copied().collect();
        for &i in self.individual_anon_types.keys() {
            inds.push(i);
        }
        for &(a, _, b) in &self.role_assertions {
            inds.push(a);
            inds.push(b);
        }
        inds.sort_unstable();
        inds.dedup();
        for i in inds {
            out.push(DlAxiom::Indiv(i));
        }
        let mut typed: Vec<(u32, Vec<u32>)> = self
            .individual_types
            .iter()
            .map(|(&i, ts)| {
                let mut v: Vec<u32> = ts.iter().copied().collect();
                v.sort_unstable();
                (i, v)
            })
            .collect();
        typed.sort_unstable();
        for (i, ts) in typed {
            for t in ts {
                out.push(DlAxiom::Inst(i, Concept::Atom(t)));
            }
        }
        let mut anon: Vec<(u32, Vec<Concept>)> = self
            .individual_anon_types
            .iter()
            .map(|(&i, cs)| (i, cs.clone()))
            .collect();
        anon.sort_unstable_by_key(|(i, _)| *i);
        for (i, cs) in anon {
            for c in cs {
                out.push(DlAxiom::Inst(i, c));
            }
        }
        let mut rels: Vec<(u32, u32, u32)> = self.role_assertions.clone();
        rels.sort_unstable();
        rels.dedup();
        for (a, r, b) in rels {
            out.push(DlAxiom::Rel(a, r, b));
        }
        out
    }

    /// Build the finite interpretation, check it here, and write the two files.
    /// Nothing is written unless the check passes.
    fn emit(
        &self,
        tableau: &Tableau,
        ind_to_node: &HashMap<u32, u32>,
        axioms: Vec<DlAxiom>,
        dir: &Path,
    ) -> anyhow::Result<ModelOutcome> {
        // `lean/Dl` has no nominal, so an axiom with `{a}` in it would be read
        // there as one about an ordinary class, which a model satisfies far
        // more easily than the nominal: the checker would accept a model of a
        // weaker axiom set than the one the reasoner answered for. So none is
        // written.
        if axioms.iter().any(|a| a.mentions_any(&self.tbox.nominals)) {
            return Ok(ModelOutcome::Refused(
                "the axioms use a nominal (owl:oneOf, an object owl:hasValue, owl:sameAs or \
                 owl:differentFrom), which the lean/Dl fragment cannot state, so no model is \
                 written for oo-dlmodel to check"
                    .to_string(),
            ));
        }
        // `lean/Dl` has no self restriction and no disjointness of roles, so
        // a model written for it would be checked against a weaker axiom set
        // than the one the reasoner answered for. Disjoint roles never reach
        // `DlAxiom` at all, so nothing in the checked set would say them.
        // Folding a blocked graph can also make the loop that `¬∃r.Self`
        // forbids, or the pair two disjoint roles forbid. So none is written.
        if !self.tbox.disjoint_roles.is_empty() || axioms.iter().any(|a| a.mentions_self()) {
            return Ok(ModelOutcome::Refused(
                "the axioms use a self restriction (owl:hasSelf, or a reflexive or irreflexive \
                 property) or disjoint properties (owl:propertyDisjointWith, \
                 owl:AllDisjointProperties, or an asymmetric property), which the lean/Dl \
                 fragment cannot state, so no model is written for oo-dlmodel to check"
                    .to_string(),
            ));
        }
        // `lean/Dl` has no key, so a model of the individuals would be
        // checked against an axiom set without the keys the reasoner
        // answered for. A model with no individual in it satisfies every
        // key, since a key binds named individuals only, so the TBox and
        // class certificates stand.
        if !ind_to_node.is_empty() && self.key_axioms > 0 {
            return Ok(ModelOutcome::Refused(format!(
                "the ontology has {} owl:hasKey axiom(s), which the lean/Dl fragment cannot state, \
                 so no model of its individuals is written for oo-dlmodel to check",
                self.key_axioms
            )));
        }
        // `lean/Dl` has no data values, so a model of axioms with a data
        // range would be checked there against a weaker axiom set, and a
        // completion graph with a data node would be read as one with an
        // element no axiom about individuals was applied to. So none is
        // written. A disjointness of data properties alone still certifies:
        // a model can leave both properties empty.
        if !self.tbox.data_sets.is_empty() || tableau.nodes.values().any(|n| n.data) {
            return Ok(ModelOutcome::Refused(
                "the axioms use a data range or a data value, which the lean/Dl fragment cannot \
                 state, so no model is written for oo-dlmodel to check"
                    .to_string(),
            ));
        }
        // `lean/Dl` has no property chain, so a model written for it would
        // be checked against the axioms without the chains, which a model
        // satisfies more easily than the ones the reasoner answered for. A
        // chain never reaches `DlAxiom`, so nothing in the checked set would
        // say it. So none is written.
        if self.tbox.chains_used {
            return Ok(ModelOutcome::Refused(
                "the axioms use a property chain (owl:propertyChainAxiom), which the lean/Dl \
                 fragment cannot state, so no model is written for oo-dlmodel to check"
                    .to_string(),
            ));
        }
        let (kept, raw_edges) = match tableau.folded_graph() {
            Ok(v) => v,
            Err(e) => return Ok(ModelOutcome::Refused(e)),
        };
        if kept.is_empty() {
            return Ok(ModelOutcome::Refused(
                "the completion graph is empty, so there is no interpretation to hand over"
                    .to_string(),
            ));
        }

        let domset: HashSet<u32> = kept.iter().copied().collect();
        let closed = match close_roles(&self.source, &raw_edges, 200_000) {
            Ok(v) => v,
            Err(e) => return Ok(ModelOutcome::Refused(e)),
        };

        let mut rext: HashMap<(u32, u32), Vec<u32>> = HashMap::new();
        for (x, r, y) in closed {
            if !domset.contains(&x) || !domset.contains(&y) {
                return Ok(ModelOutcome::Refused(format!(
                    "closing the role extensions produced an edge outside the folded domain \
                     (n{x} to n{y}); the completion graph does not fold into a finite model"
                )));
            }
            rext.entry((r, x)).or_default().push(y);
        }
        // A universal role relates every element to every element, whatever
        // edges the completion graph happens to hold.
        let mut everything: Vec<u32> = kept.clone();
        everything.sort_unstable();
        for &u in &self.tbox.universal_roles {
            for &x in &kept {
                rext.insert((u, x), everything.clone());
            }
        }
        for v in rext.values_mut() {
            v.sort_unstable();
            v.dedup();
        }

        let mut cext: HashMap<u32, HashSet<u32>> = HashMap::new();
        for &n in &kept {
            let Some(node) = tableau.nodes.get(&n) else {
                return Ok(ModelOutcome::Refused(format!("node {n} vanished")));
            };
            for label in &node.labels {
                if let Concept::Atom(a) = label {
                    cext.entry(*a).or_default().insert(n);
                }
            }
        }

        let mut ind: HashMap<u32, u32> = HashMap::new();
        for (&i, &n) in ind_to_node {
            // An individual whose node was folded away denotes the node it was
            // folded into. Roots are never blocked, and every individual is a
            // root, so in practice this is the identity; it is written out
            // rather than assumed.
            let mut cur = n;
            let mut steps = 0usize;
            while let Some(b) = tableau.blocker_of(cur) {
                cur = b;
                steps += 1;
                if steps > tableau.nodes.len() + 1 {
                    return Ok(ModelOutcome::Refused(
                        "a blocking chain under a named individual did not terminate".to_string(),
                    ));
                }
            }
            if !domset.contains(&cur) {
                return Ok(ModelOutcome::Refused(format!(
                    "individual {} has no node in the folded domain",
                    self.interner.resolve(i)
                )));
            }
            ind.insert(i, cur);
        }

        let model = FiniteModel {
            dom: kept.clone(),
            domset,
            cext,
            rext,
            ind,
        };

        // Every name that appears in either file has to survive the round trip.
        // A data `owl:hasValue` is approximated by an atom named after the
        // value, and that value is a literal that can have a space in it.
        //
        // The check is AT THE POINT OF WRITING. It used to be a separate walk
        // over every axiom variant plus `model.rext` and `model.cext`, with
        // individuals in `model.ind` covered only because `DlAxiom::Indiv(i)`
        // happens to be emitted for every individual that reaches the model:
        // TCB-26, an argument about two loops agreeing rather than a check.
        // Building the text first and letting `push_name` record the first
        // refusal makes the coverage question disappear, because `push_name` is
        // the only way a name reaches either buffer.
        let mut bad: Option<String> = None;

        let mut axiom_text = String::new();
        for a in &axioms {
            axiom_text.push_str(&axiom_line(&self.interner, a, &mut bad));
            axiom_text.push('\n');
        }

        let mut model_text = String::new();
        for &n in &model.dom {
            model_text.push_str(&format!("domain\tn{n}\n"));
        }
        let mut classes: Vec<(u32, Vec<u32>)> = model
            .cext
            .iter()
            .map(|(&c, ms)| {
                let mut v: Vec<u32> = ms.iter().copied().collect();
                v.sort_unstable();
                (c, v)
            })
            .collect();
        classes.sort_unstable();
        for (c, ms) in classes {
            for m in ms {
                model_text.push_str("class\t");
                push_name(&mut model_text, &self.interner, c, &mut bad);
                model_text.push_str(&format!("\tn{m}\n"));
            }
        }
        let mut edge_lines: Vec<(u32, u32, u32)> = Vec::new();
        for (&(r, x), ys) in &model.rext {
            for &y in ys {
                edge_lines.push((x, r, y));
            }
        }
        edge_lines.sort_unstable();
        let edge_count = edge_lines.len();
        for (x, r, y) in edge_lines {
            model_text.push_str(&format!("edge\tn{x}\t"));
            push_name(&mut model_text, &self.interner, r, &mut bad);
            model_text.push_str(&format!("\tn{y}\n"));
        }
        let mut ind_lines: Vec<(u32, u32)> = model.ind.iter().map(|(&i, &n)| (i, n)).collect();
        ind_lines.sort_unstable();
        for (i, n) in ind_lines {
            model_text.push_str("ind\t");
            push_name(&mut model_text, &self.interner, i, &mut bad);
            model_text.push_str(&format!("\tn{n}\n"));
        }

        // Nothing has been written yet, so a refusal here writes nothing. The
        // order is the order it always was: the name guard decides before the
        // semantics gate does.
        if let Some(bad) = bad {
            return Ok(ModelOutcome::Refused(format!(
                "the name {bad:?} carries whitespace, so it would not survive the \
                 tab-and-space separated format; nothing was written"
            )));
        }

        // The gate. A certificate that will not check is worse than no
        // certificate, so the emitter runs the same semantics the checker does
        // and refuses when it does not hold.
        if let Err(why) = model.well_formed(&axioms) {
            return Ok(ModelOutcome::Refused(format!(
                "the folded completion graph is not a finite interpretation: {why}"
            )));
        }
        if let Some(bad) = axioms.iter().find(|a| !model.holds(a)) {
            return Ok(ModelOutcome::Unsatisfied {
                axiom: axiom_line(&self.interner, bad, &mut None).replace('\t', " "),
            });
        }

        std::fs::create_dir_all(dir)?;
        std::fs::write(dir.join("axioms.tsv"), axiom_text)?;
        std::fs::write(dir.join("model.tsv"), model_text)?;

        Ok(ModelOutcome::Certified {
            axioms: axioms.len(),
            domain: model.dom.len(),
            edges: edge_count,
        })
    }

    /// Certify that `class_iri` is satisfiable with respect to the TBox.
    ///
    /// The claim is written into the axiom set as `nonempty`, so a checker that
    /// accepts the certificate has verified the reasoner's actual answer and not
    /// merely that the TBox has some model. The ABox is NOT part of this
    /// certificate: classification in this reasoner is a TBox question, the
    /// completion graph has no named individuals in it, and pretending otherwise
    /// would produce a certificate that cannot check.
    pub fn certify_class_satisfiable(
        &self,
        class_iri: &str,
        dir: &Path,
    ) -> anyhow::Result<ModelOutcome> {
        let Some(&cid) = self.interner.to_id.get(class_iri) else {
            anyhow::bail!("no class named {class_iri} in this ontology");
        };
        let concept = Concept::Atom(cid);
        let mut tableau =
            self.with_individuals(Tableau::with_deadline(Arc::clone(&self.tbox), self.phase_deadline()));
        tableau.capture = true;
        match tableau.decide(&concept) {
            Verdict::Unsatisfiable => return Ok(ModelOutcome::Refuted),
            Verdict::Unknown => return Ok(ModelOutcome::Undetermined),
            Verdict::Satisfiable => {}
        }
        let mut axioms = self.tbox_axioms();
        axioms.push(DlAxiom::NonEmpty(concept));
        self.emit(&tableau, &HashMap::new(), axioms, dir)
    }

    /// The concept a class IRI names, in angle brackets as the store spells
    /// it, or `None` when this reasoner has no named class by that name.
    ///
    /// `owl:Thing` and `owl:Nothing` are `⊤` and `⊥`. A class the axioms never
    /// mention is `None`, and a caller has to treat it as a FRESH name: free
    /// to be interpreted as anything, so `A` alone is as satisfiable as `⊤`
    /// and `¬A` alone as satisfiable as `⊤`. Reading it as `⊤` on both sides
    /// would make `¬A` unsatisfiable, which is false.
    pub(crate) fn class_concept(&self, iri: &str) -> Option<Concept> {
        if iri == OWL_THING {
            return Some(Concept::Top);
        }
        if iri == OWL_NOTHING {
            return Some(Concept::Bottom);
        }
        let id = *self.interner.to_id.get(iri)?;
        self.named_classes.contains(&id).then_some(Concept::Atom(id))
    }

    /// Why a tableau that returned `Unknown` stopped: the step budget, a wall
    /// clock (the phase budget or the caller's ceiling, told apart as
    /// `expired_clock` tells them), the datatype checker, or else the node or
    /// depth cap, which bound one branch and record no name of their own.
    fn stop_reason(budget: &Budget, global: Option<Instant>) -> &'static str {
        match budget.stopped_by {
            Some("steps") => "step_budget",
            Some("time") => match expired_clock(budget.deadline, global) {
                Some("global") => "caller_deadline",
                _ => "phase_time_budget",
            },
            Some("datatype checker") => "datatype_checker",
            Some(_) => "other_budget",
            None => "node_or_depth_cap",
        }
    }

    /// Three-valued satisfiability of `concept` under a phase budget opened
    /// now and capped by `global`, with the budget that stopped it when the
    /// answer is `Unknown`. The individuals are in the test exactly when
    /// `decide_satisfiable` puts them there.
    pub(crate) fn decide_concept_why(
        &self,
        concept: &Concept,
        global: Option<Instant>,
    ) -> (Verdict, Option<&'static str>) {
        let mut tableau = self.with_individuals(Tableau::with_deadline(
            Arc::clone(&self.tbox),
            self.phase_deadline_within(global),
        ));
        let verdict = tableau.decide(concept);
        let why = verdict.is_unknown().then(|| Self::stop_reason(&tableau.budget, global));
        (verdict, why)
    }

    /// Whether the WHOLE ontology, individuals included, has a model, in three
    /// values: `Unsatisfiable` means it has none.
    ///
    /// The same reading `run` gives its headline flag. A proof of a clash in
    /// either the `⊤` test or the ABox expansion is inconsistency. With
    /// individuals, a finished clash-free ABox expansion is a model of the
    /// TBox too; with none, the `⊤` test decides. Anything that ran out is
    /// `Unknown`, with the budget that stopped it.
    pub(crate) fn decide_ontology_consistency_why(
        &self,
        global: Option<Instant>,
    ) -> (Verdict, Option<&'static str>) {
        let (tbox, tbox_why) = self.decide_concept_why(&Concept::Top, global);
        if tbox.is_unsat() {
            return (Verdict::Unsatisfiable, None);
        }
        let has_abox = !(self.individual_types.is_empty()
            && self.individual_anon_types.is_empty()
            && self.role_assertions.is_empty()
            && self.data_values.is_empty());
        if !has_abox {
            return (tbox, tbox_why);
        }
        let (mut tableau, _, _) = self.build_abox_tableau(global);
        if tableau.expand(0) {
            return (Verdict::Satisfiable, None);
        }
        if tableau.budget.exhausted {
            return (Verdict::Unknown, Some(Self::stop_reason(&tableau.budget, global)));
        }
        (Verdict::Unsatisfiable, None)
    }

    /// The named classes this run proves unsatisfiable and every named
    /// subsumption it proves, by IRI, from one classification under
    /// `global`. `owl:Thing`, `owl:Nothing` and every name that is not an IRI
    /// (the absorption atoms and the nominals) are left out. `complete` is
    /// false when any test ran out. The laconic split's tests compare two
    /// of these.
    #[cfg(test)]
    pub(crate) fn classification_by_name(&self, global: Option<Instant>) -> NamedClassification {
        let result = self.classify_parallel_within(global);
        let named = |id: u32| {
            let n = self.interner.resolve(id);
            (id != self.thing_id && id != self.nothing_id && n.starts_with('<')).then(|| n.to_string())
        };
        let unsatisfiable: BTreeSet<String> = result.unsatisfiable.iter().filter_map(|&c| named(c)).collect();
        let mut subsumptions: BTreeSet<(String, String)> = BTreeSet::new();
        for (&sub, sups) in &result.hierarchy {
            for &sup in sups {
                if let (Some(a), Some(b)) = (named(sub), named(sup))
                    && a != b
                {
                    subsumptions.insert((a, b));
                }
            }
        }
        for &(a, b) in &result.equivalences {
            if let (Some(a), Some(b)) = (named(a), named(b))
                && a != b
            {
                subsumptions.insert((a.clone(), b.clone()));
                subsumptions.insert((b, a));
            }
        }
        NamedClassification {
            complete: result.undetermined.is_empty() && !result.subsumption_cut_short,
            unsatisfiable,
            subsumptions,
        }
    }

    /// The internal id of a named class, by IRI, for callers that hold a name
    /// and need the id `explain_unsatisfiable` takes. Matches the spelling
    /// `named_class_names` returns, angle brackets and all, and also the bare
    /// IRI, because a caller that has one rarely has the other.
    pub fn named_class_id(&self, iri: &str) -> Option<u32> {
        let bare = iri.trim_start_matches('<').trim_end_matches('>');
        self.named_classes
            .iter()
            .copied()
            .find(|&id| self.interner.resolve(id).trim_start_matches('<').trim_end_matches('>') == bare)
    }

    /// The named classes, in the interner's order, so a caller can certify each
    /// one. `run` uses it because TBox consistency alone is witnessed by a
    /// single point with empty extensions, which is honest and uninformative.
    pub fn named_class_names(&self) -> Vec<String> {
        let mut v: Vec<String> = self
            .named_classes
            .iter()
            .map(|id| self.interner.resolve(*id).to_string())
            .collect();
        v.sort();
        v
    }

    /// What this reasoner, as built from `graph`, does not model: the
    /// constructs `unmodelled_constructs` finds in the graph, and any
    /// cardinality restriction on a role that is not simple. Every entry point
    /// that states an answer reads this list, so a construct added to it
    /// reaches all of them.
    ///
    /// SHIQ allows a number restriction, `owl:FunctionalProperty` and
    /// `owl:InverseFunctionalProperty` only on a SIMPLE role, one with no
    /// transitive sub-role, because with a transitive one the logic is
    /// undecidable and the calculus this tableau implements is not known to be
    /// sound or complete. OWL 2 DL has the same global restriction, and HermiT
    /// refuses such an ontology outright ("Non-simple property ... appears in
    /// the cardinality restriction ..."). The tableau still runs over it and
    /// its answers are kept, but they are not claimed as proofs.
    pub fn constructs_not_modelled(&self, graph: &Arc<GraphStore>) -> Vec<(String, u64)> {
        let mut found = Self::unmodelled_by(graph, true);
        // No automaton was built (`ProcessedTBox::chain_fallback`), so the
        // chains were left out and the answers hold for the ontology without
        // them. An unsatisfiable class or an inconsistency still holds, since
        // leaving an axiom out only loses consequences.
        if let Some(why) = self.tbox.chain_fallback {
            found.push(("owl:propertyChainAxiom".to_string(), self.chains_read));
            found.push((why.label().to_string(), 1));
        }
        if self.non_simple_cardinalities > 0 {
            found.push((
                "cardinality restriction on a non-simple role".to_string(),
                self.non_simple_cardinalities,
            ));
        }
        if self.universal_counts > 0 {
            found.push((
                "number restriction on owl:topObjectProperty".to_string(),
                self.universal_counts,
            ));
        }
        if self.self_differences > 0 {
            found.push(("an individual different from itself".to_string(), self.self_differences));
        }
        if self.chains_unread > 0 {
            found.push((
                "owl:propertyChainAxiom with an empty or broken list".to_string(),
                self.chains_unread,
            ));
        }
        for (what, n) in &self.data_notes {
            found.push((what.to_string(), *n));
        }
        for (entry, n) in &self.keys_not_modelled {
            found.push((entry.to_string(), *n));
        }
        found
    }

    /// The fields an entry point that answers one question puts beside its
    /// answer, so a caller can tell a finished answer from a partial read:
    /// `search_finished` (the verdict is not undecided), `complete` (it is,
    /// and every construct in the graph was modelled) and the constructs that
    /// were not. The same reading `run` gives a whole classification.
    fn add_completeness(&self, out: &mut serde_json::Value, graph: &Arc<GraphStore>, verdict: &Verdict) {
        let unmodelled = self.constructs_not_modelled(graph);
        let search_finished = !verdict.is_unknown();
        out["complete"] = serde_json::json!(search_finished && unmodelled.is_empty());
        out["search_finished"] = serde_json::json!(search_finished);
        out["constructs_not_modelled"] = serde_json::json!(
            unmodelled
                .iter()
                .map(|(k, n)| serde_json::json!({"construct": k, "occurrences": n}))
                .collect::<Vec<_>>()
        );
    }

    /// The OWL constructs present in the graph that this certificate layer does
    /// not model, with a count of each.
    ///
    /// This matters more than it looks. The emitter certifies that a finite
    /// interpretation satisfies THE AXIOMS IT EMITTED, and a construct the
    /// parser does not recognise is absent from both sides. So an ontology
    /// leaning on nominals, role chains, `owl:sameAs` or datatypes gets a
    /// perfectly valid certificate about a WEAKER axiom set than the one it
    /// actually states, and a reader who is not told that will draw a stronger
    /// conclusion than the proof supports. Naming them in a source comment is
    /// not enough: it has to be in the report, next to the verdict.
    pub fn unmodelled_constructs(graph: &Arc<GraphStore>) -> Vec<(String, u64)> {
        Self::unmodelled_by(graph, false)
    }

    /// `unmodelled_constructs`, for the tableau (`tableau`) or the EL
    /// classifier.
    ///
    /// The tableau reads `owl:oneOf` over individuals, an object `owl:hasValue`,
    /// `owl:sameAs`, `owl:differentFrom` and `owl:AllDifferent` through
    /// nominals, so for it they are modelled. It reads data restrictions, data
    /// `owl:hasValue`, `owl:oneOf` over literals and disjoint data properties
    /// by value, so for it they are modelled too, and what it reads
    /// approximately is in the parser's notes. Asserted data values are data
    /// nodes, so negative data assertions and values against a range are
    /// modelled for the tableau too. The EL classifier reads a
    /// nominal as an ordinary atom, so for it every one of them is still
    /// listed. The same holds of the constructs the tableau's edge rules read
    /// (`BY_EDGE_RULES`). The same holds of
    /// `owl:propertyChainAxiom`, which the tableau reads through automata
    /// (`BY_AUTOMATA`). The tableau reports keys through
    /// `DlReasoner::keys_not_modelled` instead (`BY_KEY_RULE`).
    fn unmodelled_by(graph: &Arc<GraphStore>, tableau: bool) -> Vec<(String, u64)> {
        const BY_NOMINALS: [&str; 5] =
            ["owl:sameAs", "owl:differentFrom", "owl:oneOf", "owl:hasValue", "owl:AllDifferent"];
        // Read by the tableau's edge rules, stage R1 of SROIQ (Horrocks, Kutz
        // and Sattler, KR 2006). The EL classifier has none of them.
        const BY_EDGE_RULES: [&str; 7] = [
            "owl:hasSelf",
            "owl:ReflexiveProperty",
            "owl:IrreflexiveProperty",
            "owl:AsymmetricProperty",
            "owl:propertyDisjointWith",
            "owl:AllDisjointProperties",
            "owl:NegativePropertyAssertion",
        ];
        // Read by the tableau through the automata of the role inclusions,
        // stage R2 of SROIQ (Horrocks, Kutz and Sattler, KR 2006). When none
        // can be built, `constructs_not_modelled` lists the chains itself.
        // The EL classifier does not read them.
        const BY_AUTOMATA: [&str; 1] = ["owl:propertyChainAxiom"];
        // Read by the tableau's key rule, whose own entries
        // (`DlReasoner::keys_not_modelled`) name what it leaves out. The EL
        // classifier has no key rule.
        const BY_KEY_RULE: [&str; 1] = ["owl:hasKey"];
        let count = |q: &str| -> u64 {
            let Ok(raw) = graph.sparql_select_union(q) else { return 0 };
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) else { return 0 };
            v["results"][0]["n"]
                .as_str()
                .and_then(|s| s.trim_matches('"').split('"').next())
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0)
        };
        // The tableau's edge rules read `owl:AsymmetricProperty` as a pair of
        // disjoint roles, `r` and `r⁻`, so it stays listed for the EL
        // classifier alone.
        const NOT_MODELLED: [(&str, &str); 14] = [
            ("owl:sameAs", "http://www.w3.org/2002/07/owl#sameAs"),
            ("owl:differentFrom", "http://www.w3.org/2002/07/owl#differentFrom"),
            (
                "owl:NegativePropertyAssertion",
                "http://www.w3.org/2002/07/owl#NegativePropertyAssertion",
            ),
            ("owl:oneOf", "http://www.w3.org/2002/07/owl#oneOf"),
            ("owl:hasValue", "http://www.w3.org/2002/07/owl#hasValue"),
            // The EL classifier reads `∃r.Self` as a name of its own, one per
            // role, which is sound and says nothing about the individual being
            // its own successor.
            ("owl:hasSelf", "http://www.w3.org/2002/07/owl#hasSelf"),
            ("owl:propertyChainAxiom", "http://www.w3.org/2002/07/owl#propertyChainAxiom"),
            ("owl:hasKey", "http://www.w3.org/2002/07/owl#hasKey"),
            ("owl:ReflexiveProperty", "http://www.w3.org/2002/07/owl#ReflexiveProperty"),
            ("owl:IrreflexiveProperty", "http://www.w3.org/2002/07/owl#IrreflexiveProperty"),
            ("owl:AsymmetricProperty", "http://www.w3.org/2002/07/owl#AsymmetricProperty"),
            // Disjointness of ROLES is an edge-level constraint, like asymmetry.
            ("owl:propertyDisjointWith", "http://www.w3.org/2002/07/owl#propertyDisjointWith"),
            ("owl:AllDisjointProperties", "http://www.w3.org/2002/07/owl#AllDisjointProperties"),
            // The n-ary form of `owl:differentFrom`, already listed above.
            ("owl:AllDifferent", "http://www.w3.org/2002/07/owl#AllDifferent"),
        ];
        let mut found = Vec::new();
        for (label, iri) in NOT_MODELLED {
            if tableau
                && (BY_NOMINALS.contains(&label)
                    || BY_EDGE_RULES.contains(&label)
                    || BY_AUTOMATA.contains(&label)
                    || BY_KEY_RULE.contains(&label))
            {
                continue;
            }
            let q = format!(
                "SELECT (COUNT(*) AS ?n) WHERE {{ {{ ?s <{iri}> ?o }} UNION {{ ?s ?p <{iri}> }} }}"
            );
            let Ok(raw) = graph.sparql_select_union(&q) else { continue };
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) else { continue };
            let n = v["results"][0]["n"]
                .as_str()
                .and_then(|s| s.trim_matches('"').split('"').next())
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            if n > 0 {
                found.push((label.to_string(), n));
            }
        }
        // No reader here applies a rule (#624). A rule is counted once, and by
        // its body or head too, since one without its type still says something.
        let n = count(
            "SELECT (COUNT(DISTINCT ?r) AS ?n) WHERE { \
             { ?r a <http://www.w3.org/2003/11/swrl#Imp> } \
             UNION { ?r <http://www.w3.org/2003/11/swrl#body> ?b } \
             UNION { ?r <http://www.w3.org/2003/11/swrl#head> ?h } }",
        );
        if n > 0 {
            found.push(("SWRL rule".to_string(), n));
        }
        if tableau {
            let n = count(
                "SELECT (COUNT(*) AS ?n) WHERE { \
                 ?r <http://www.w3.org/2002/07/owl#hasSelf> ?v \
                 FILTER(!(isLiteral(?v) && STR(?v) = \"true\" \
                          && DATATYPE(?v) = <http://www.w3.org/2001/XMLSchema#boolean>)) }",
            );
            if n > 0 {
                found.push(("owl:hasSelf with a value other than true".to_string(), n));
            }
        }
        // A data restriction is known by its property's declaration or by
        // its filler. Nothing has to declare the property: the OWL API reads
        // `∃p.xsd:integer` as a data restriction whatever `p` is. The EL
        // classifier reads a data restriction as a name, blind to values, so
        // it stays listed there; the tableau reads it by value. The bottom
        // data property is left out, since it is modelled exactly
        // (`ProcessedTBox::empty_roles`), and the top one, which is reported
        // on its own below.
        let q = "SELECT (COUNT(DISTINCT ?r) AS ?n) WHERE { \
                 { ?r <http://www.w3.org/2002/07/owl#onDataRange> ?range } \
                 UNION { ?r <http://www.w3.org/2002/07/owl#onProperties> ?properties } \
                 UNION { ?r <http://www.w3.org/2002/07/owl#onProperty> ?p . \
                        ?p a <http://www.w3.org/2002/07/owl#DatatypeProperty> } \
                 UNION { ?r <http://www.w3.org/2002/07/owl#onProperty> ?p . \
                        { ?r <http://www.w3.org/2002/07/owl#someValuesFrom> ?d } \
                        UNION { ?r <http://www.w3.org/2002/07/owl#allValuesFrom> ?d } \
                        FILTER(?p != <http://www.w3.org/2002/07/owl#bottomDataProperty> \
                               && ?p != <http://www.w3.org/2002/07/owl#topDataProperty>) \
                        FILTER(EXISTS { ?d a <http://www.w3.org/2000/01/rdf-schema#Datatype> } \
                               || (isIRI(?d) \
                                   && (STRSTARTS(STR(?d), \"http://www.w3.org/2001/XMLSchema#\") \
                                       || ?d IN (<http://www.w3.org/2000/01/rdf-schema#Literal>, \
                                                 <http://www.w3.org/1999/02/22-rdf-syntax-ns#PlainLiteral>, \
                                                 <http://www.w3.org/1999/02/22-rdf-syntax-ns#langString>, \
                                                 <http://www.w3.org/1999/02/22-rdf-syntax-ns#XMLLiteral>, \
                                                 <http://www.w3.org/2002/07/owl#real>, \
                                                 <http://www.w3.org/2002/07/owl#rational>)))) } \
                 }";
        if !tableau
            && let Ok(raw) = graph.sparql_select_union(q)
            && let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw)
        {
            let n = v["results"][0]["n"]
                .as_str()
                .and_then(|s| s.trim_matches('"').split('"').next())
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            if n > 0 {
                // Read as a name: sound, and blind to values, so no datatype
                // clash or value count is ever found.
                found.push(("datatype restriction".to_string(), n));
            }
        }
        // A value on a property with a data range, `p rdfs:range xsd:integer`
        // with `s p "abc"`, say, which HermiT finds inconsistent. The EL
        // classifier drops a datatype range, since a datatype is no class, so
        // no value is checked against one there; the tableau puts the range
        // on each data node. A value whose own datatype is the range is not
        // counted, nor is a range of rdfs:Literal; every other value on the
        // property or on a sub-property of it is.
        let q = "SELECT (COUNT(*) AS ?n) WHERE { \
                 ?p <http://www.w3.org/2000/01/rdf-schema#range> ?d . \
                 FILTER(?d != <http://www.w3.org/2000/01/rdf-schema#Literal>) \
                 FILTER(EXISTS { ?p a <http://www.w3.org/2002/07/owl#DatatypeProperty> } \
                        || EXISTS { ?d a <http://www.w3.org/2000/01/rdf-schema#Datatype> } \
                        || (isIRI(?d) \
                            && (STRSTARTS(STR(?d), \"http://www.w3.org/2001/XMLSchema#\") \
                                || ?d IN (<http://www.w3.org/1999/02/22-rdf-syntax-ns#PlainLiteral>, \
                                          <http://www.w3.org/1999/02/22-rdf-syntax-ns#langString>, \
                                          <http://www.w3.org/1999/02/22-rdf-syntax-ns#XMLLiteral>, \
                                          <http://www.w3.org/2002/07/owl#real>, \
                                          <http://www.w3.org/2002/07/owl#rational>)))) \
                 ?q <http://www.w3.org/2000/01/rdf-schema#subPropertyOf>* ?p . \
                 ?s ?q ?v . \
                 FILTER(isLiteral(?v)) \
                 FILTER(!(isIRI(?d) \
                          && (DATATYPE(?v) = ?d \
                              || (?d = <http://www.w3.org/1999/02/22-rdf-syntax-ns#PlainLiteral> \
                                  && DATATYPE(?v) IN (<http://www.w3.org/2001/XMLSchema#string>, \
                                                      <http://www.w3.org/1999/02/22-rdf-syntax-ns#langString>))))) \
                 }";
        if !tableau
            && let Ok(raw) = graph.sparql_select_union(q)
            && let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw)
        {
            let n = v["results"][0]["n"]
                .as_str()
                .and_then(|s| s.trim_matches('"').split('"').next())
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            if n > 0 {
                found.push(("data value tested against a data range".to_string(), n));
            }
        }
        // `owl:topDataProperty` relates every individual to every literal, and
        // read as an ordinary role it relates nothing it is not made to, which
        // is weaker. OWL 2 DL allows it only as the super-property of a
        // sub-property axiom, where it holds of every property and needs no
        // rule, and HermiT refuses every other use, so there is nothing to
        // check a reading of them against. Each is reported: a restriction on
        // it (through its `owl:onProperty`), a value asserted on it, and any
        // axiom with it as subject but its declaration and annotations.
        let q = "SELECT (COUNT(*) AS ?n) WHERE { \
                 { ?s ?p <http://www.w3.org/2002/07/owl#topDataProperty> . \
                   FILTER(?p != <http://www.w3.org/2000/01/rdf-schema#subPropertyOf>) } \
                 UNION { ?s <http://www.w3.org/2002/07/owl#topDataProperty> ?o } \
                 UNION { <http://www.w3.org/2002/07/owl#topDataProperty> ?p ?o . \
                   FILTER(?p != <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> \
                          || ?o != <http://www.w3.org/2002/07/owl#DatatypeProperty>) \
                   FILTER(?p NOT IN (<http://www.w3.org/2000/01/rdf-schema#label>, \
                                     <http://www.w3.org/2000/01/rdf-schema#comment>, \
                                     <http://www.w3.org/2000/01/rdf-schema#seeAlso>, \
                                     <http://www.w3.org/2000/01/rdf-schema#isDefinedBy>)) } \
                 }";
        if let Ok(raw) = graph.sparql_select_union(q)
            && let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw)
        {
            let n = v["results"][0]["n"]
                .as_str()
                .and_then(|s| s.trim_matches('"').split('"').next())
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            if n > 0 {
                found.push(("owl:topDataProperty outside the super-property position".to_string(), n));
            }
        }
        found
    }

    /// Certify that the TBox is consistent.
    ///
    /// No `nonempty` line is needed: `Dl.WellFormed` already requires the domain
    /// to be non-empty, so a model of the axiom set alone is exactly what TBox
    /// consistency asserts.
    ///
    /// This paragraph was stranded: it sat above `named_class_names`, four
    /// hundred lines from the function it describes and joined to that
    /// function's own doc comment with no blank line, so `cargo doc` printed a
    /// block about certification to a reader of a method that returns a list of
    /// names, and this method was documented nowhere. It is back where it
    /// belongs.
    pub fn certify_tbox_consistent(&self, dir: &Path) -> anyhow::Result<ModelOutcome> {
        let mut tableau =
            self.with_individuals(Tableau::with_deadline(Arc::clone(&self.tbox), self.phase_deadline()));
        tableau.capture = true;
        match tableau.decide(&Concept::Top) {
            Verdict::Unsatisfiable => return Ok(ModelOutcome::Refuted),
            Verdict::Unknown => return Ok(ModelOutcome::Undetermined),
            Verdict::Satisfiable => {}
        }
        self.emit(&tableau, &HashMap::new(), self.tbox_axioms(), dir)
    }

    /// Certify that a class is UNSATISFIABLE, which is the answer `emit` cannot
    /// certify and never could.
    ///
    /// `certify_class_satisfiable` hands over a model. There is no model to hand
    /// over here, so what is handed over is a closed tableau, and the checker
    /// that reads it is `oo-dlrefute` rather than `oo-dlmodel`. The two verdicts
    /// are different sentences and the two files must never be confused.
    ///
    /// The search that writes the tableau is NOT this reasoner. It is the small
    /// independent one in `crate::dl_refute`, over the certified rules only,
    /// because blocking and merging are completeness devices a refutation does
    /// not need and the certified calculus deliberately lacks. So this can fail
    /// to certify an unsatisfiability this reasoner decided, and when it does,
    /// the reasoner's answer is unchanged and uncertified, exactly as before.
    pub fn certify_class_unsatisfiable(
        &self,
        class_iri: &str,
        dir: &Path,
    ) -> anyhow::Result<crate::dl_refute::RefuteOutcome> {
        let Some(&cid) = self.interner.to_id.get(class_iri) else {
            anyhow::bail!("no class named {class_iri} in this ontology");
        };
        let concept = Concept::Atom(cid);
        let mut tableau =
            self.with_individuals(Tableau::with_deadline(Arc::clone(&self.tbox), self.phase_deadline()));
        match tableau.decide(&concept) {
            Verdict::Unsatisfiable => {}
            Verdict::Unknown => {
                return Ok(crate::dl_refute::RefuteOutcome::NotFound(
                    "the run was undetermined, so there is no negative answer to certify"
                        .to_string(),
                ))
            }
            Verdict::Satisfiable => {
                return Ok(crate::dl_refute::RefuteOutcome::NotFound(
                    "the class is satisfiable; certify the model instead".to_string(),
                ))
            }
        }
        let mut axioms = self.tbox_axioms();
        axioms.push(DlAxiom::NonEmpty(concept));
        let mut interner = self.interner.clone();
        crate::dl_refute::certify_unsatisfiable(
            &axioms,
            &mut interner,
            dir,
            crate::dl_refute::DEFAULT_BUDGET,
            &self.tbox.data_roles,
        )
        .map(|o| self.note_chains_left_out(o))
        .map(|o| self.note_keys(o))
    }

    /// Certify that the TBox is INCONSISTENT. The mirror of
    /// `certify_tbox_consistent`, and the same caveats apply.
    pub fn certify_tbox_inconsistent(
        &self,
        dir: &Path,
    ) -> anyhow::Result<crate::dl_refute::RefuteOutcome> {
        let mut tableau =
            self.with_individuals(Tableau::with_deadline(Arc::clone(&self.tbox), self.phase_deadline()));
        match tableau.decide(&Concept::Top) {
            Verdict::Unsatisfiable => {}
            Verdict::Unknown => {
                return Ok(crate::dl_refute::RefuteOutcome::NotFound(
                    "the run was undetermined".to_string(),
                ))
            }
            Verdict::Satisfiable => {
                return Ok(crate::dl_refute::RefuteOutcome::NotFound(
                    "the TBox is consistent; certify the model instead".to_string(),
                ))
            }
        }
        let mut axioms = self.tbox_axioms();
        axioms.push(DlAxiom::NonEmpty(Concept::Top));
        let mut interner = self.interner.clone();
        crate::dl_refute::certify_unsatisfiable(
            &axioms,
            &mut interner,
            dir,
            crate::dl_refute::DEFAULT_BUDGET,
            &self.tbox.data_roles,
        )
        .map(|o| self.note_chains_left_out(o))
        .map(|o| self.note_keys(o))
    }

    /// Certify that the ABox is INCONSISTENT with the TBox.
    pub fn certify_abox_inconsistent(
        &self,
        dir: &Path,
    ) -> anyhow::Result<crate::dl_refute::RefuteOutcome> {
        let (mut tableau, _, _) = self.build_abox_tableau(Self::global_deadline());
        if tableau.expand(0) {
            return Ok(crate::dl_refute::RefuteOutcome::NotFound(
                "the ABox is consistent; certify the model instead".to_string(),
            ));
        }
        if tableau.budget.exhausted {
            return Ok(crate::dl_refute::RefuteOutcome::NotFound(
                "the run was undetermined".to_string(),
            ));
        }
        let mut interner = self.interner.clone();
        crate::dl_refute::certify_unsatisfiable(
            &self.abox_axioms(),
            &mut interner,
            dir,
            crate::dl_refute::DEFAULT_BUDGET,
            &self.tbox.data_roles,
        )
        .map(|o| self.note_chains_left_out(o))
        .map(|o| self.note_keys(o))
    }

    /// Certify that the ABox is consistent with the TBox.
    pub fn certify_abox_consistent(&self, dir: &Path) -> anyhow::Result<ModelOutcome> {
        // Same four-part test as `check_abox`, and it has to be the same or the
        // certificate layer silently declines to certify an ABox the reasoner
        // decided. `abox_axioms` already emits one `indiv` line per role-assertion
        // endpoint, so refusing here left those axioms with nothing to certify.
        // An ABox of data values alone is refused below, for its data nodes.
        if self.individual_types.is_empty()
            && self.individual_anon_types.is_empty()
            && self.role_assertions.is_empty()
            && self.data_values.is_empty()
        {
            return Ok(ModelOutcome::Refused(
                "this ontology has no ABox, so there is nothing to certify beyond the TBox"
                    .to_string(),
            ));
        }
        let (mut tableau, ind_to_node, _) = self.build_abox_tableau(Self::global_deadline());
        tableau.capture = true;
        if !tableau.expand(0) {
            return Ok(if tableau.budget.exhausted {
                ModelOutcome::Undetermined
            } else {
                ModelOutcome::Refuted
            });
        }
        self.emit(&tableau, &ind_to_node, self.abox_axioms(), dir)
    }

    /// `outcome`, with the keys the refutation calculus left out named in
    /// the reason when it found nothing. `dl_refute` has no key, and a
    /// refutation of a subset of the axioms is one of the whole set, so a
    /// certificate it writes stands; when it writes none, the reader is
    /// told what it could not use.
    fn note_keys(&self, outcome: crate::dl_refute::RefuteOutcome) -> crate::dl_refute::RefuteOutcome {
        match outcome {
            crate::dl_refute::RefuteOutcome::NotFound(why) if self.key_axioms > 0 => {
                crate::dl_refute::RefuteOutcome::NotFound(format!(
                    "{why}; {} owl:hasKey axiom(s) were left out, which the calculus cannot state",
                    self.key_axioms
                ))
            }
            other => other,
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// The model certificate's serialisation boundary
//
// `axioms.tsv` is tab separated at the top level and SPACE separated inside a
// concept, and it carries IRIs and literals. `docs/trusted-computing-base.md`
// calls that TCB-25 and TCB-26: `name_is_safe` is the only explicit injection
// guard in this codebase, and the argument that it covers every name that gets
// written is an argument about two loops agreeing rather than a check.
// ─────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod certificate_boundary_tests {
    use super::*;
    use proptest::prelude::*;

    /// Names drawn from exactly the two sides of `name_is_safe`: some that must
    /// pass, some that must not, and the grammar's own keywords, which must be
    /// harmless because the encoding is prefix and positional rather than
    /// delimited.
    fn name() -> impl Strategy<Value = String> {
        prop_oneof![
            Just("<http://e/A>".to_string()),
            Just("\"lit\"".to_string()),
            Just("_:b0".to_string()),
            // Keywords of the concept grammar.
            Just("atom".to_string()),
            Just("top".to_string()),
            Just("not".to_string()),
            Just("some".to_string()),
            Just("min".to_string()),
            Just("2".to_string()),
            // Must be refused.
            Just("a b".to_string()),
            Just("a\tb".to_string()),
            Just("a\nb".to_string()),
            Just("a\rb".to_string()),
            Just(String::new()),
            "[^ \t\n\r]{1,5}",
        ]
    }

    /// A concept over name SLOTS rather than interned ids, so the shape can be
    /// generated once and instantiated against whatever names the case drew.
    #[derive(Clone, Debug)]
    enum Shape {
        Top,
        Bot,
        Atom(usize),
        NegAtom(usize),
        And(Vec<Shape>),
        Or(Vec<Shape>),
        Exists(usize, Box<Shape>),
        ForAll(usize, Box<Shape>),
        Min(usize, u32, Box<Shape>),
        Max(usize, u32, Box<Shape>),
    }

    fn shape() -> impl Strategy<Value = Shape> {
        let leaf = prop_oneof![
            Just(Shape::Top),
            Just(Shape::Bot),
            (0usize..6).prop_map(Shape::Atom),
            (0usize..6).prop_map(Shape::NegAtom),
        ];
        leaf.prop_recursive(3, 12, 3, |inner| {
            prop_oneof![
                prop::collection::vec(inner.clone(), 0..3).prop_map(Shape::And),
                prop::collection::vec(inner.clone(), 0..3).prop_map(Shape::Or),
                (0usize..6, inner.clone()).prop_map(|(r, f)| Shape::Exists(r, Box::new(f))),
                (0usize..6, inner.clone()).prop_map(|(r, f)| Shape::ForAll(r, Box::new(f))),
                (0usize..6, 0u32..3, inner.clone())
                    .prop_map(|(r, n, f)| Shape::Min(r, n, Box::new(f))),
                (0usize..6, 0u32..3, inner).prop_map(|(r, n, f)| Shape::Max(r, n, Box::new(f))),
            ]
        })
    }

    fn build(s: &Shape, ids: &[u32]) -> Concept {
        let pick = |i: usize| ids[i % ids.len()];
        match s {
            Shape::Top => Concept::Top,
            Shape::Bot => Concept::Bottom,
            Shape::Atom(i) => Concept::Atom(pick(*i)),
            Shape::NegAtom(i) => Concept::NegAtom(pick(*i)),
            Shape::And(cs) => Concept::And(cs.iter().map(|c| build(c, ids)).collect()),
            Shape::Or(cs) => Concept::Or(cs.iter().map(|c| build(c, ids)).collect()),
            Shape::Exists(r, f) => Concept::Exists(pick(*r), Box::new(build(f, ids))),
            Shape::ForAll(r, f) => Concept::ForAll(pick(*r), Box::new(build(f, ids))),
            Shape::Min(r, n, f) => Concept::MinCard(pick(*r), *n, Box::new(build(f, ids))),
            Shape::Max(r, n, f) => Concept::MaxCard(pick(*r), *n, Box::new(build(f, ids))),
        }
    }

    /// How many space-separated tokens the encoding in `write_concept` must
    /// produce for a concept, derived from the shape alone. Written out here so
    /// it is an independent statement of the grammar rather than a second call
    /// to the same code.
    fn tokens(c: &Concept) -> usize {
        match c {
            Concept::Top | Concept::Bottom => 1,
            Concept::Atom(_) => 2,
            Concept::NegAtom(_) => 3,
            Concept::And(cs) => nary_tokens(cs, &Concept::Top),
            Concept::Or(cs) => nary_tokens(cs, &Concept::Bottom),
            Concept::Exists(_, f) | Concept::ForAll(_, f) => 2 + tokens(f),
            Concept::MinCard(_, _, f) | Concept::MaxCard(_, _, f) => 3 + tokens(f),
            // `write_concept` writes no self restriction; `Shape` never builds one.
            Concept::SelfRole(_) | Concept::NotSelfRole(_) => unreachable!("no grammar for a self restriction"),
            Concept::ForAllPath(..) => unreachable!("no grammar for a path label"),
            Concept::DataRange(_) => unreachable!("no grammar for a data range"),
        }
    }

    fn nary_tokens(cs: &[Concept], unit: &Concept) -> usize {
        match cs.split_first() {
            None => tokens(unit),
            Some((head, [])) => tokens(head),
            Some((head, rest)) => 1 + tokens(head) + nary_tokens(rest, unit),
        }
    }

    /// TCB-26, as a statement about this file rather than about a run.
    ///
    /// The guard covers every name that is written because `push_name` is the
    /// only thing that writes one. This reads the source of the two writers and
    /// requires it: no `interner.resolve` may append to a certificate buffer.
    /// It is a crude check and it is the one that matches the claim. The
    /// previous arrangement — a `names` vector built by one loop and the files
    /// written by another — could not be checked this way at all, which is why
    /// TCB-26 was listed as trusted rather than tested.
    #[test]
    fn tcb_26_only_push_name_writes_a_name() {
        // Normalise line endings before any of the anchors below are matched.
        // git on Windows checks this file out with CRLF by default, and the
        // `fn emit(\n` anchor wants a newline immediately after the paren, so
        // without this the anchor misses, `expect` fires, and the test fails on
        // Windows alone while passing on Linux and macOS. It did exactly that.
        let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/tableaux.rs"))
            .expect("this file is readable")
            .replace("\r\n", "\n");

        // The two regions that build certificate text: the serialisers, and the
        // emitter that assembles `axioms.tsv` and `model.tsv` out of them.
        let ser_start = src.find("// ── Serialisation ──").expect("the serialisation section");
        let ser_end = src[ser_start..]
            .find("\n// ── The finite interpretation")
            .expect("the section after it")
            + ser_start;
        let emit_start = src.find("    fn emit(\n").expect("the emitter");
        let emit_end = src[emit_start..]
            .find("\n    /// Certify that `class_iri` is satisfiable")
            .expect("the method after it")
            + emit_start;
        let regions = [&src[ser_start..ser_end], &src[emit_start..emit_end]];
        assert!(regions[0].contains("fn push_name("), "the guard left the serialisers");
        assert!(regions[1].contains("axioms.tsv"), "the emitter region is not the emitter");

        let mut offenders: Vec<&str> = Vec::new();
        for region in regions {
            for line in region.lines() {
                let t = line.trim();
                if !t.contains("resolve(") || t.starts_with("//") {
                    continue;
                }
                // The one inside `push_name`, and the one that names an
                // individual in an ERROR MESSAGE rather than in a line.
                if t == "let s = interner.resolve(id);" || t == "self.interner.resolve(i)" {
                    continue;
                }
                offenders.push(line);
            }
        }
        assert!(
            offenders.is_empty(),
            "a name reaches a certificate buffer without passing `push_name`:\n{}",
            offenders.join("\n")
        );
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: 512, ..ProptestConfig::default() })]

        /// TCB-25. `name_is_safe` refuses exactly the names that would break the
        /// format: empty, or carrying a space, tab, carriage return or newline.
        #[test]
        fn tcb_25_name_is_safe_refuses_every_separator(n in name()) {
            let safe = name_is_safe(&n);
            prop_assert_eq!(
                safe,
                !n.is_empty() && !n.contains([' ', '\t', '\n', '\r'])
            );
        }

        /// TCB-25. Given names the guard accepts, a concept serialises to
        /// exactly the number of space-separated tokens its shape determines.
        ///
        /// This is the property that makes the encoding readable back: the
        /// grammar is prefix and positional, so a name that happens to be a
        /// keyword (`atom`, `top`, `min`) is harmless, and a name carrying a
        /// space is not. If the guard ever stopped refusing one, the token count
        /// would drift from the shape and the checker would read a different
        /// concept from the one the reasoner decided about.
        #[test]
        fn tcb_25_a_safe_concept_serialises_to_the_tokens_its_shape_demands(
            ns in prop::collection::vec(name(), 1..6),
            sh in shape(),
        ) {
            let mut interner = Interner::new();
            let ids: Vec<u32> = ns.iter().map(|n| interner.intern(n)).collect();
            let c = build(&sh, &ids);
            let mut bad = None;
            let s = concept_string(&interner, &c, &mut bad);
            // The condition is now the GUARD's verdict, not the test author's
            // recollection of which names the concept happens to mention. That
            // is TCB-26: `push_name` is the only way a name reaches the buffer,
            // so `bad` is set exactly when the buffer carries an unsafe one.
            if bad.is_none() {
                prop_assert_eq!(
                    s.split(' ').count(), tokens(&c),
                    "token count drifted from the shape: {:?}", s
                );
                prop_assert!(!s.contains('\t') && !s.contains('\n') && !s.contains('\r'));
            } else {
                prop_assert!(
                    ns.iter().any(|n| !name_is_safe(n)),
                    "the guard refused {:?} but every name is safe", s
                );
            }
        }

        /// TCB-25 for `axiom_line`. Every axiom is a tab-separated record whose
        /// field count its variant fixes, so a name carrying a tab would add a
        /// field and the checker would read a different axiom.
        #[test]
        fn tcb_25_an_axiom_line_has_the_fields_its_variant_fixes(n in name()) {
            let mut interner = Interner::new();
            let id = interner.intern(&n);
            let c = Concept::Atom(id);
            let cases: Vec<(DlAxiom, usize)> = vec![
                (DlAxiom::Sub(c.clone(), c.clone()), 3),
                (DlAxiom::Disjoint(c.clone(), c.clone()), 3),
                (DlAxiom::Domain(id, c.clone()), 3),
                (DlAxiom::Range(id, c.clone()), 3),
                (DlAxiom::SubRole(id, id), 3),
                (DlAxiom::Trans(id), 2),
                (DlAxiom::Sym(id), 2),
                (DlAxiom::Inv(id, id), 3),
                (DlAxiom::InvFunc(id), 2),
                (DlAxiom::Inst(id, c.clone()), 3),
                (DlAxiom::Rel(id, id, id), 4),
                (DlAxiom::Indiv(id), 2),
                (DlAxiom::NonEmpty(c), 2),
            ];
            for (a, want) in cases {
                let mut bad = None;
                let line = axiom_line(&interner, &a, &mut bad);
                // Every one of these variants mentions the generated name, so
                // the guard's verdict and the name's safety have to agree. That
                // is the TCB-26 claim: no variant writes a name the guard did
                // not see, and none reports one it did not write.
                prop_assert_eq!(bad.is_none(), name_is_safe(&n), "{:?}", line);
                if bad.is_none() {
                    prop_assert_eq!(
                        line.split('\t').count(), want,
                        "{:?} is not {} tab-separated fields", line, want
                    );
                    prop_assert!(!line.contains('\n') && !line.contains('\r'));
                }
            }
        }
    }
}

#[cfg(test)]
mod pair_sweep_tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    fn never() -> bool {
        false
    }

    /// The pairs listed rows stand for, in the order given.
    fn rows_of(pairs: &[(u32, u32)]) -> Vec<PairRow<'static>> {
        pairs.iter().map(|&(sub, sup)| PairRow::listed(sub, vec![sup])).collect()
    }

    /// An undecided subsumption test is reported as undecided, not dropped.
    ///
    /// The old sweep kept a pair when its verdict `.is_unsat()` and discarded
    /// everything else, so the `Unknown` pair below vanished exactly as the
    /// refuted one did and the sweep could not say it had been cut short.
    #[test]
    fn an_unknown_pair_is_kept_apart_from_a_refuted_one() {
        let rows = rows_of(&[(1, 2), (1, 3), (2, 3), (3, 1)]);
        let sweep = sweep_pairs(&rows, never, |sub, sup| match (sub, sup) {
            (1, 2) => Verdict::Unsatisfiable,
            (1, 3) => Verdict::Unknown,
            (3, 1) => Verdict::Unknown,
            _ => Verdict::Satisfiable,
        });
        assert_eq!(sweep.inferred, vec![(1, 2)]);
        assert_eq!(sweep.undetermined, vec![(1, 3), (3, 1)]);
        assert_eq!((sweep.tested, sweep.not_reached), (4, 0));
    }

    /// A sweep in which every test was decided has nothing to report.
    #[test]
    fn a_fully_decided_sweep_reports_no_undetermined_pair() {
        let rows = rows_of(&[(1, 2), (2, 1)]);
        let sweep = sweep_pairs(&rows, never, |sub, _| {
            if sub == 1 { Verdict::Unsatisfiable } else { Verdict::Satisfiable }
        });
        assert_eq!(sweep.inferred, vec![(1, 2)]);
        assert!(sweep.undetermined.is_empty());
        assert_eq!(sweep.not_reached, 0);
    }

    /// A row with no model stands for every other class in the pool that is
    /// not excluded, and its count says so without walking the pool.
    #[test]
    fn a_row_with_no_model_counts_exactly_the_pairs_it_would_generate() {
        let pool: Vec<u32> = (0..50).collect();
        let pool_set: HashSet<u32> = pool.iter().copied().collect();
        // 7 is the class itself, 99 is outside the pool, 3 and 7 are in it.
        let exclude: HashSet<u32> = [3, 7, 99].into_iter().collect();
        let row = PairRow::every(7, &pool, &pool_set, Some(&exclude));
        assert_eq!(row.count, 48, "50 classes, less 7 itself, less 3");
        let sweep = sweep_pairs(&[row], never, |_, _| Verdict::Satisfiable);
        assert_eq!(sweep.tested, 48);
        assert_eq!(sweep.not_reached, 0);
        let row = PairRow::every(7, &pool, &pool_set, None);
        assert_eq!(row.count, 49);
    }

    /// #340: once the deadline has passed, the sweep stops building tableaux.
    ///
    /// The old sweep called `decide` on every pair, and after the phase
    /// deadline each call built a tableau that returned `Unknown` from its
    /// first step: 27.5 million of them under a 200 ms budget. Here the clock
    /// expires after `BUDGET` calls. A call already in flight on another
    /// worker when it expires may still complete, so the bound is `BUDGET`
    /// plus one per worker, and everything else must be counted, not tested.
    #[test]
    fn a_sweep_whose_deadline_passes_stops_deciding_and_counts_the_rest() {
        const BUDGET: usize = 100;
        let pool: Vec<u32> = (0..2_000).collect();
        let pool_set: HashSet<u32> = pool.iter().copied().collect();
        let mut rows: Vec<PairRow<'_>> = (0..2_000)
            .map(|sub| PairRow::every(sub, &pool, &pool_set, None))
            .collect();
        rows.push(PairRow::listed(5, vec![6, 7, 8]));
        let total: usize = rows.iter().map(|r| r.count).sum();
        assert_eq!(total, 2_000 * 1_999 + 3);

        let calls = AtomicUsize::new(0);
        let sweep = sweep_pairs(
            &rows,
            || calls.load(Ordering::SeqCst) >= BUDGET,
            |sub, sup| {
                calls.fetch_add(1, Ordering::SeqCst);
                // Never a proof: nothing below may be reported as inferred
                // unless a decided call said so.
                if sub == 0 && sup == 1 { Verdict::Unsatisfiable } else { Verdict::Satisfiable }
            },
        );
        let made = calls.load(Ordering::SeqCst);
        let workers = rayon::current_num_threads();
        assert!(
            made <= BUDGET + workers,
            "{made} tableaux built after a deadline that passed at {BUDGET}; the sweep \
             kept deciding pairs it could only have answered Unknown"
        );
        assert_eq!(sweep.tested, made, "every call is counted as tested");
        assert_eq!(
            sweep.tested + sweep.not_reached,
            total,
            "every pair is either tested or counted as not reached"
        );
        assert!(sweep.not_reached >= total - BUDGET - workers);
        assert!(sweep.undetermined.is_empty(), "no tested pair came back Unknown");
        assert!(
            sweep.inferred.iter().all(|&p| p == (0, 1)),
            "only a decided Unsatisfiable may be inferred: {:?}",
            sweep.inferred
        );
    }

    /// A deadline already gone when the sweep starts: no tableau at all, and
    /// every pair counted from the rows' counts.
    #[test]
    fn a_sweep_that_starts_after_its_deadline_builds_nothing() {
        let pool: Vec<u32> = (0..300).collect();
        let pool_set: HashSet<u32> = pool.iter().copied().collect();
        let rows: Vec<PairRow<'_>> =
            (0..300).map(|sub| PairRow::every(sub, &pool, &pool_set, None)).collect();
        let sweep = sweep_pairs(&rows, || true, |_, _| {
            panic!("a tableau was built after the deadline had passed")
        });
        assert_eq!(sweep.tested, 0);
        assert_eq!(sweep.not_reached, 300 * 299);
        assert!(sweep.inferred.is_empty() && sweep.undetermined.is_empty());
    }

    /// The clock a phase deadline belongs to is read off the instant itself.
    #[test]
    fn an_expired_deadline_names_its_clock() {
        let past = Instant::now() - std::time::Duration::from_millis(5);
        let later = Instant::now() + std::time::Duration::from_secs(3600);
        assert_eq!(expired_clock(Some(past), Some(past)), Some("global"));
        assert_eq!(expired_clock(Some(past), Some(later)), Some("phase"));
        assert_eq!(expired_clock(Some(past), None), Some("phase"));
        assert_eq!(expired_clock(Some(later), Some(later)), None);
        assert_eq!(expired_clock(None, Some(past)), None);
    }
}

#[cfg(test)]
mod data_parse_tests {
    //! The parser's reading of data properties and data ranges (design,
    //! "Representation"). These are facts of the mapping to RDF (OWL 2
    //! Mapping to RDF Graphs, Section 3.2) and of the design, not reasoning
    //! questions; the reasoning tests are in `tests/tableaux_datatypes_test.rs`.
    use super::*;
    use crate::datatypes::{Dt, ValueSet};

    const PREFIXES: &str = "@prefix : <http://example.org/> .\n\
        @prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
        @prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .\n\
        @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n\
        @prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n";

    fn parsed(body: &str) -> ParseResult {
        let store = crate::graph::GraphStore::new();
        store.load_turtle(&format!("{PREFIXES}{body}"), None).unwrap();
        parse_owl(store.all_triples().unwrap())
    }

    fn id(r: &mut ParseResult, local: &str) -> u32 {
        r.interner.intern(&format!("<http://example.org/{local}>"))
    }

    /// The range of the filler of the `∃p.D` told about class `c`.
    fn filler(r: &mut ParseResult, c: &str) -> DRange {
        let a = id(r, c);
        r.axioms
            .iter()
            .find_map(|(sub, sup)| match (sub, sup) {
                (Concept::Atom(x), Concept::Exists(_, f)) if *x == a => match **f {
                    Concept::DataRange(d) => Some(d),
                    _ => None,
                },
                _ => None,
            })
            .expect("a data existential on the class")
    }

    fn sets(r: &ParseResult, d: DRange) -> (ValueSet, ValueSet) {
        r.data_ranges[&d.id].read()
    }

    const P: &str = ":p a owl:DatatypeProperty .\n";

    #[test]
    fn two_spellings_of_one_range_share_an_id() {
        let mut r = parsed(&format!(
            "{P}:A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom \
             [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 5 ] ) ] ] .\n\
             :B a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom \
             [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive \"05\"^^xsd:integer ] ) ] ] .\n"
        ));
        assert_eq!(filler(&mut r, "A"), filler(&mut r, "B"));
    }

    #[test]
    fn a_constant_keeps_its_spelling() {
        let mut r = parsed(&format!(
            "{P}:A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:hasValue \"01\"^^xsd:integer ] .\n\
             :B a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:oneOf ( 1 ) ] ] .\n"
        ));
        let (a, b) = (filler(&mut r, "A"), filler(&mut r, "B"));
        assert_ne!(a.id, b.id);
        assert_eq!(sets(&r, a), sets(&r, b));
    }

    #[test]
    fn a_datatype_definition_is_replaced_where_it_is_used() {
        let digit = "[ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 0 ] [ xsd:maxInclusive 9 ] ) ]";
        let mut r = parsed(&format!(
            "{P}:digit a rdfs:Datatype ; owl:equivalentClass {digit} .\n\
             :A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom :digit ] .\n\
             :B a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom {digit} ] .\n"
        ));
        assert_eq!(filler(&mut r, "A"), filler(&mut r, "B"));
        let d = id(&mut r, "digit");
        assert!(!r.named_classes.contains(&d), "a datatype is no class");
        let a = filler(&mut r, "A");
        assert_eq!(sets(&r, a).0.count(), 10);
    }

    #[test]
    fn data_roles_come_from_declarations_and_from_fillers() {
        let mut r = parsed(
            ":p a owl:DatatypeProperty , owl:FunctionalProperty .\n\
             :A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :q ; owl:someValuesFrom xsd:integer ] ,\n\
               [ a owl:Restriction ; owl:onProperty :r ; owl:hasValue \"x\" ] ,\n\
               [ a owl:Restriction ; owl:onProperty :s ; owl:maxQualifiedCardinality \"1\"^^xsd:nonNegativeInteger ; owl:onDataRange xsd:string ] .\n\
             :t a owl:FunctionalProperty .\n",
        );
        for p in ["p", "q", "r", "s"] {
            let i = id(&mut r, p);
            assert!(r.data_roles.contains(&i), "{p}");
        }
        let t = id(&mut r, "t");
        assert!(!r.data_roles.contains(&t));
        let p = id(&mut r, "p");
        assert!(r.functional_roles.contains(&p));
    }

    #[test]
    fn a_data_range_of_a_property_is_a_role_range() {
        let mut r = parsed(":p rdfs:range xsd:integer .\n");
        let p = id(&mut r, "p");
        let d = r
            .role_ranges
            .iter()
            .find_map(|(q, c)| match c {
                Concept::DataRange(d) if *q == p => Some(*d),
                _ => None,
            })
            .expect("a data range on p");
        assert_eq!(sets(&r, d).0, ValueSet::of_type(Dt::Integer));
        assert!(r.data_roles.contains(&p));
    }

    #[test]
    fn a_literal_assertion_is_a_value_only_on_a_property_typed_as_data() {
        let mut r = parsed(
            ":p a owl:DatatypeProperty .\n:q rdfs:range xsd:string .\n\
             :a a owl:NamedIndividual ; :p 1 ; :q \"x\" .\n\
             :b a owl:NamedIndividual , [ a owl:Restriction ; owl:onProperty :s ; owl:allValuesFrom xsd:string ] ; :s 1 .\n\
             :o a owl:ObjectProperty .\n:c a owl:NamedIndividual ; :o 2 .\n",
        );
        let (a, p, q, s) = (id(&mut r, "a"), id(&mut r, "p"), id(&mut r, "q"), id(&mut r, "s"));
        let on = |x: u32, y: u32| r.data_values.iter().any(|&(i, prop, _)| i == x && prop == y);
        assert!(on(a, p) && on(a, q));
        assert!(!r.data_values.iter().any(|&(_, prop, _)| prop == s));
        assert_eq!(r.data_notes.get("data property assertion on a property declared only by use"), Some(&1));
        assert_eq!(r.data_notes.get("literal value of an object property"), Some(&1));
        assert!(r.role_assertions.is_empty(), "a literal is no value of an object property");
    }

    #[test]
    fn a_negative_data_assertion_is_a_universal_on_the_complement() {
        let mut r = parsed(&format!(
            "{P}:a a owl:NamedIndividual .\n\
             [] a owl:NegativePropertyAssertion ; owl:sourceIndividual :a ; owl:assertionProperty :p ; owl:targetValue 1 .\n"
        ));
        let (a, p) = (id(&mut r, "a"), id(&mut r, "p"));
        assert!(r.individual_anon_types[&a].iter().any(|c| matches!(c,
            Concept::ForAll(q, f) if *q == p && matches!(**f, Concept::DataRange(DRange { neg: true, .. })))));
    }

    #[test]
    fn disjoint_data_properties_are_a_data_pair() {
        let mut r = parsed(":p a owl:DatatypeProperty .\n:q a owl:DatatypeProperty .\n:p owl:propertyDisjointWith :q .\n");
        let (p, q) = (id(&mut r, "p"), id(&mut r, "q"));
        assert_eq!(r.data_disjoint, vec![(p, q)]);
        assert!(r.disjoint_roles.is_empty());
    }

    #[test]
    fn the_notes_name_what_is_read_approximately() {
        let r = parsed(&format!(
            "{P}:A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom :undefined ] ,\n\
               [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:date ] ,\n\
               [ a owl:Restriction ; owl:onProperty :p ; owl:hasValue \"abc\"^^xsd:integer ] ,\n\
               [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:double ; \
                 owl:withRestrictions ( [ xsd:minInclusive \"NaN\"^^xsd:double ] ) ] ] ,\n\
               [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; \
                 owl:withRestrictions ( [ xsd:minInclusive \"1.5\"^^xsd:double ] ) ] ] ,\n\
               [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:token ] .\n"
        ));
        let notes: Vec<&str> = r.data_notes.keys().copied().collect();
        assert_eq!(
            notes,
            vec![
                "datatype outside the OWL 2 datatype map",
                "facet value NaN",
                "facet value outside the facet space",
                "literal outside the lexical space of its datatype",
                "string datatype defined by a pattern",
            ]
        );
        assert_eq!(r.data_notes["datatype outside the OWL 2 datatype map"], 2);
    }
}

#[cfg(test)]
mod value_relation_tests {
    //! The value interface (design, "Value identity across nodes") on the
    //! planted ABox tableau of key ontologies. This stage does not read
    //! `owl:hasKey`: the key's individuals are pairwise different, so
    //! HermiT's "inconsistent" says their values are one (`Same`), and its
    //! "consistent" says they cannot be one (`Different`) or can differ
    //! (`Open`, with a recorded inequality that does not clash).
    use super::*;
    use crate::datatypes::{Q, Value};

    const PREFIXES: &str = r#"
@prefix : <http://example.org/> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
"#;

    /// A reasoner, the ABox tableau it plants, and its individuals' nodes.
    struct Planted {
        r: DlReasoner,
        t: Tableau,
        nodes: HashMap<u32, u32>,
        p: u32,
    }

    fn planted(body: &str) -> Planted {
        let store = Arc::new(GraphStore::new());
        store.load_turtle(&format!("{PREFIXES}{body}"), None).unwrap();
        let r = DlReasoner::from_graph(&store).unwrap();
        let (t, nodes, _) = r.plant_abox(Tableau::with_deadline(Arc::clone(&r.tbox), None));
        let p = r.interner.to_id["<http://example.org/p>"];
        Planted { r, t, nodes, p }
    }

    impl Planted {
        /// The data node of individual `name` on `:p`: its asserted value,
        /// or else a value of its `∃p.D` type made now under the choice
        /// points `ctx`, as the ∃-rule would make it.
        fn value(&mut self, name: &str, ctx: &[u32]) -> u32 {
            let i = self.r.interner.to_id[&format!("<http://example.org/{name}>")];
            let x = self.nodes[&i];
            if let Some((&v, _)) = self.t.nodes.iter().find(|(_, n)| n.data && n.parent == Some(x)) {
                return v;
            }
            let p = self.p;
            let filler = self
                .r
                .asserted_concepts(i)
                .into_iter()
                .find_map(|c| match c {
                    Concept::Exists(q, f) if q == p => Some(*f),
                    _ => None,
                })
                .expect("an asserted value or an ∃p type");
            self.t.ctx = ctx.iter().copied().collect();
            let v = self.t.create_neighbour(x, p, filler, false);
            self.t.ctx = Dep::new();
            v
        }
    }

    fn dep(xs: &[u32]) -> Dep {
        xs.iter().copied().collect()
    }

    fn int(n: i64) -> Value {
        Value::Real(Q::from_integer(n.into()))
    }

    /// HermiT, with the key: inconsistent. `1` and `"01"^^xsd:integer` are one
    /// value, so the key makes `a` and `b` one individual.
    #[test]
    fn two_spellings_are_one_value() {
        let mut k = planted(r#"
            :p a owl:DatatypeProperty .
            :C a owl:Class ; owl:hasKey ( :p ) .
            :a a owl:NamedIndividual , :C ; :p 1 .
            :b a owl:NamedIndividual , :C ; :p "01"^^xsd:integer .
            :a owl:differentFrom :b .
        "#);
        let (a, b) = (k.value("a", &[]), k.value("b", &[]));
        assert_eq!(k.t.data_value(a).map(|(x, _)| x), Some(int(1)));
        assert!(matches!(k.t.value_relation(a, b), ValueRelation::Same(_)), "{:?}", k.t.value_relation(a, b));
    }

    /// HermiT, with the key: consistent. `1` and `2` are two values, so the key
    /// says nothing.
    #[test]
    fn two_integers_are_two_values() {
        let mut k = planted(r#"
            :p a owl:DatatypeProperty .
            :C a owl:Class ; owl:hasKey ( :p ) .
            :a a owl:NamedIndividual , :C ; :p 1 .
            :b a owl:NamedIndividual , :C ; :p 2 .
            :a owl:differentFrom :b .
        "#);
        let (a, b) = (k.value("a", &[]), k.value("b", &[]));
        assert!(matches!(k.t.value_relation(a, b), ValueRelation::Different(_)), "{:?}", k.t.value_relation(a, b));
    }

    /// HermiT, with the key: consistent. `-0.0` and `0.0` are two values of
    /// `xsd:float`, equal only under IEEE comparison.
    #[test]
    fn the_float_zeros_are_two_values() {
        let mut k = planted(r#"
            :p a owl:DatatypeProperty .
            :C a owl:Class ; owl:hasKey ( :p ) .
            :a a owl:NamedIndividual , :C ; :p "-0.0"^^xsd:float .
            :b a owl:NamedIndividual , :C ; :p "0.0"^^xsd:float .
            :a owl:differentFrom :b .
        "#);
        let (a, b) = (k.value("a", &[]), k.value("b", &[]));
        assert!(matches!(k.t.value_relation(a, b), ValueRelation::Different(_)), "{:?}", k.t.value_relation(a, b));
        assert_eq!(k.t.data_value(a).map(|(x, _)| x), Some(Value::Float(0x8000_0000)));
        assert_eq!(k.t.data_value(b).map(|(x, _)| x), Some(Value::Float(0)));
    }

    /// HermiT, with the key: consistent. An integer and a double are in disjoint
    /// value spaces.
    #[test]
    fn an_integer_and_a_double_are_two_values() {
        let mut k = planted(r#"
            :p a owl:DatatypeProperty .
            :C a owl:Class ; owl:hasKey ( :p ) .
            :a a owl:NamedIndividual , :C ; :p 1 .
            :b a owl:NamedIndividual , :C ; :p "1"^^xsd:double .
            :a owl:differentFrom :b .
        "#);
        let (a, b) = (k.value("a", &[]), k.value("b", &[]));
        assert!(matches!(k.t.value_relation(a, b), ValueRelation::Different(_)), "{:?}", k.t.value_relation(a, b));
    }

    /// HermiT, with the key: inconsistent. `"x"` is `"x"^^xsd:string`.
    #[test]
    fn a_plain_and_a_typed_string_are_one_value() {
        let mut k = planted(r#"
            :p a owl:DatatypeProperty .
            :C a owl:Class ; owl:hasKey ( :p ) .
            :a a owl:NamedIndividual , :C ; :p "x" .
            :b a owl:NamedIndividual , :C ; :p "x"^^xsd:string .
            :a owl:differentFrom :b .
        "#);
        let (a, b) = (k.value("a", &[]), k.value("b", &[]));
        assert_eq!(k.t.data_value(a).map(|(x, _)| x), Some(Value::Str("x".to_string())));
        assert!(matches!(k.t.value_relation(a, b), ValueRelation::Same(_)), "{:?}", k.t.value_relation(a, b));
    }

    /// HermiT, with the key: inconsistent. Language tags compare without case.
    #[test]
    fn language_tags_compare_without_case() {
        let mut k = planted(r#"
            :p a owl:DatatypeProperty .
            :C a owl:Class ; owl:hasKey ( :p ) .
            :a a owl:NamedIndividual , :C ; :p "x"@en .
            :b a owl:NamedIndividual , :C ; :p "x"@EN .
            :a owl:differentFrom :b .
        "#);
        let (a, b) = (k.value("a", &[]), k.value("b", &[]));
        assert_eq!(k.t.data_value(a).map(|(x, _)| x), Some(Value::Lang("x".to_string(), "en".to_string())));
        assert!(matches!(k.t.value_relation(a, b), ValueRelation::Same(_)), "{:?}", k.t.value_relation(a, b));
    }

    /// HermiT, with the key: inconsistent. `"1"^^xsd:boolean` is `true`.
    #[test]
    fn true_and_one_are_one_boolean() {
        let mut k = planted(r#"
            :p a owl:DatatypeProperty .
            :C a owl:Class ; owl:hasKey ( :p ) .
            :a a owl:NamedIndividual , :C ; :p true .
            :b a owl:NamedIndividual , :C ; :p "1"^^xsd:boolean .
            :a owl:differentFrom :b .
        "#);
        let (a, b) = (k.value("a", &[]), k.value("b", &[]));
        assert_eq!(k.t.data_value(a).map(|(x, _)| x), Some(Value::Bool(true)));
        assert!(matches!(k.t.value_relation(a, b), ValueRelation::Same(_)), "{:?}", k.t.value_relation(a, b));
    }

    /// HermiT, with the key: consistent. One instant at two offsets is two values.
    #[test]
    fn one_instant_at_two_offsets_is_two_values() {
        let mut k = planted(r#"
            :p a owl:DatatypeProperty .
            :C a owl:Class ; owl:hasKey ( :p ) .
            :a a owl:NamedIndividual , :C ; :p "2000-01-01T12:00:00Z"^^xsd:dateTime .
            :b a owl:NamedIndividual , :C ; :p "2000-01-01T13:00:00+01:00"^^xsd:dateTime .
            :a owl:differentFrom :b .
        "#);
        let (a, b) = (k.value("a", &[]), k.value("b", &[]));
        assert!(matches!(k.t.value_relation(a, b), ValueRelation::Different(_)), "{:?}", k.t.value_relation(a, b));
    }

    /// HermiT, with the key: consistent. `a` has some boolean value and `b` has
    /// `true`, so `a` can take `false`.
    #[test]
    fn an_open_boolean_can_differ() {
        let mut k = planted(r#"
            :p a owl:DatatypeProperty , owl:FunctionalProperty .
            :C a owl:Class ; owl:hasKey ( :p ) .
            :a a owl:NamedIndividual , :C , [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:boolean ] .
            :b a owl:NamedIndividual , :C ; :p true .
            :a owl:differentFrom :b .
        "#);
        let (a, b) = (k.value("a", &[]), k.value("b", &[]));
        assert_eq!(k.t.value_relation(a, b), ValueRelation::Open);
        k.t.add_value_inequality(a, b, dep(&[1]));
        assert_eq!(k.t.value_relation(a, b), ValueRelation::Different(dep(&[1])));
        assert_eq!(k.t.clash(), None);
    }

    /// HermiT, with the key: inconsistent. Three individuals with some boolean
    /// value each cannot all differ.
    #[test]
    fn three_open_booleans_cannot_all_differ() {
        let mut k = planted(r#"
            :p a owl:DatatypeProperty , owl:FunctionalProperty .
            :C a owl:Class ; owl:hasKey ( :p ) .
            :a a owl:NamedIndividual , :C , [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:boolean ] .
            :b a owl:NamedIndividual , :C , [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:boolean ] .
            :c a owl:NamedIndividual , :C , [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:boolean ] .
            [] a owl:AllDifferent ; owl:distinctMembers ( :a :b :c ) .
        "#);
        let (a, b, c) = (k.value("a", &[]), k.value("b", &[]), k.value("c", &[]));
        assert_eq!(k.t.value_relation(a, b), ValueRelation::Open);
        k.t.add_value_inequality(a, b, dep(&[1]));
        k.t.add_value_inequality(a, c, dep(&[2]));
        assert_eq!(k.t.clash(), None, "two inequalities over two booleans fit");
        k.t.add_value_inequality(b, c, dep(&[3]));
        let d = k.t.clash().expect("three booleans cannot all differ");
        assert!(dep(&[1, 2, 3]).is_subset(&d), "{d:?}");
    }

    /// HermiT, with the key: consistent. Two individuals with some boolean value
    /// each can differ.
    #[test]
    fn two_open_booleans_can_differ() {
        let mut k = planted(r#"
            :p a owl:DatatypeProperty , owl:FunctionalProperty .
            :C a owl:Class ; owl:hasKey ( :p ) .
            :a a owl:NamedIndividual , :C , [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:boolean ] .
            :b a owl:NamedIndividual , :C , [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:boolean ] .
            :a owl:differentFrom :b .
        "#);
        let (a, b) = (k.value("a", &[]), k.value("b", &[]));
        assert_eq!(k.t.value_relation(a, b), ValueRelation::Open);
        k.t.add_value_inequality(a, b, dep(&[1]));
        assert_eq!(k.t.value_relation(a, b), ValueRelation::Different(dep(&[1])));
        assert_eq!(k.t.clash(), None);
    }

    /// The same ontology. A recorded inequality follows a data node merged
    /// into another, under the merge's choice points as well: the survivor
    /// must differ from `b` as the merged node did.
    #[test]
    fn an_inequality_follows_a_merged_value() {
        let mut k = planted(r#"
            :p a owl:DatatypeProperty , owl:FunctionalProperty .
            :C a owl:Class ; owl:hasKey ( :p ) .
            :a a owl:NamedIndividual , :C , [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:boolean ] .
            :b a owl:NamedIndividual , :C , [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom xsd:boolean ] .
            :a owl:differentFrom :b .
        "#);
        let (a, b) = (k.value("a", &[]), k.value("b", &[]));
        k.t.add_value_inequality(a, b, dep(&[1]));
        let x = k.t.nodes[&a].parent.expect("a value has a parent");
        let range = k.t.nodes[&a]
            .labels
            .iter()
            .filter(|c| matches!(c, Concept::DataRange(_)))
            .min()
            .cloned()
            .expect("a value has its range");
        let a2 = k.t.create_neighbour(x, k.p, range, false);
        assert_eq!(k.t.value_relation(a2, b), ValueRelation::Open);
        k.t.ctx = dep(&[5]);
        k.t.merge_nodes(a2, a);
        k.t.ctx = Dep::new();
        assert_eq!(k.t.value_relation(a2, b), ValueRelation::Different(dep(&[1, 5])));
        assert_eq!(k.t.clash(), None);
    }

    /// HermiT, with the key: inconsistent. The range `[1, 1]` fixes `b`'s value to
    /// `a`'s.
    #[test]
    fn a_range_fixes_a_value() {
        let mut k = planted(r#"
            :p a owl:DatatypeProperty , owl:FunctionalProperty .
            :C a owl:Class ; owl:hasKey ( :p ) .
            :a a owl:NamedIndividual , :C ; :p 1 .
            :b a owl:NamedIndividual , :C , [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 1 ] [ xsd:maxInclusive 1 ] ) ] ] .
            :a owl:differentFrom :b .
        "#);
        let (a, b) = (k.value("a", &[]), k.value("b", &[]));
        assert_eq!(k.t.data_value(b).map(|(x, _)| x), Some(int(1)));
        assert!(matches!(k.t.value_relation(a, b), ValueRelation::Same(_)), "{:?}", k.t.value_relation(a, b));
    }

    /// HermiT, with the key: consistent. `[2, 3]` does not hold `1`, and the
    /// answer depends on the choice `b`'s value was made under.
    #[test]
    fn a_range_apart_from_a_value() {
        let mut k = planted(r#"
            :p a owl:DatatypeProperty , owl:FunctionalProperty .
            :C a owl:Class ; owl:hasKey ( :p ) .
            :a a owl:NamedIndividual , :C ; :p 1 .
            :b a owl:NamedIndividual , :C , [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 2 ] [ xsd:maxInclusive 3 ] ) ] ] .
            :a owl:differentFrom :b .
        "#);
        let (a, b) = (k.value("a", &[]), k.value("b", &[7]));
        match k.t.value_relation(a, b) {
            ValueRelation::Different(d) => assert!(d.contains(&7), "{d:?}"),
            other => panic!("{other:?}"),
        }
    }

    /// HermiT, with the key: consistent. `[1, 2]` and `[2, 3]` share `2` and need
    /// not.
    #[test]
    fn overlapping_ranges_leave_the_values_open() {
        let mut k = planted(r#"
            :p a owl:DatatypeProperty , owl:FunctionalProperty .
            :C a owl:Class ; owl:hasKey ( :p ) .
            :a a owl:NamedIndividual , :C , [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 1 ] [ xsd:maxInclusive 2 ] ) ] ] .
            :b a owl:NamedIndividual , :C , [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 2 ] [ xsd:maxInclusive 3 ] ) ] ] .
            :a owl:differentFrom :b .
        "#);
        let (a, b) = (k.value("a", &[]), k.value("b", &[]));
        assert_eq!(k.t.value_relation(a, b), ValueRelation::Open);
        k.t.add_value_inequality(a, b, dep(&[1]));
        assert_eq!(k.t.value_relation(a, b), ValueRelation::Different(dep(&[1])));
        assert_eq!(k.t.clash(), None);
    }

    /// HermiT, with the key: inconsistent. `b` is `2` and `c` is `1`, so `a`, in
    /// `[1, 2]`, cannot differ from both.
    #[test]
    fn overlapping_ranges_of_one_value_meet() {
        let mut k = planted(r#"
            :p a owl:DatatypeProperty , owl:FunctionalProperty .
            :C a owl:Class ; owl:hasKey ( :p ) .
            :a a owl:NamedIndividual , :C , [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 1 ] [ xsd:maxInclusive 2 ] ) ] ] .
            :b a owl:NamedIndividual , :C , [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 2 ] [ xsd:maxInclusive 2 ] ) ] ] .
            :c a owl:NamedIndividual , :C , [ a owl:Restriction ; owl:onProperty :p ; owl:someValuesFrom [ a rdfs:Datatype ; owl:onDatatype xsd:integer ; owl:withRestrictions ( [ xsd:minInclusive 1 ] [ xsd:maxInclusive 1 ] ) ] ] .
            [] a owl:AllDifferent ; owl:distinctMembers ( :a :b :c ) .
        "#);
        let (a, b, c) = (k.value("a", &[]), k.value("b", &[]), k.value("c", &[]));
        assert_eq!(k.t.value_relation(a, b), ValueRelation::Open);
        assert!(matches!(k.t.value_relation(b, c), ValueRelation::Different(_)));
        k.t.add_value_inequality(a, b, dep(&[1]));
        assert_eq!(k.t.clash(), None);
        k.t.add_value_inequality(a, c, dep(&[2]));
        let d = k.t.clash().expect("a has no value left");
        assert!(dep(&[1, 2]).is_subset(&d), "{d:?}");
    }
}

#[cfg(test)]
mod told_subsumer_tests {
    use super::*;

    const PREFIXES: &str = "@prefix : <http://example.org/t#> .\n\
         @prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
         @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n";

    /// The named told subsumers of each named class, by local name.
    fn told_of(ttl: &str) -> std::collections::BTreeMap<String, std::collections::BTreeSet<String>> {
        let store = Arc::new(GraphStore::new());
        store.load_turtle(&format!("{PREFIXES}{ttl}"), None).unwrap();
        let reasoner = DlReasoner::from_graph(&store).unwrap();
        let local = |id: u32| {
            let iri = reasoner.interner.resolve(id).trim_start_matches('<').trim_end_matches('>');
            iri.rsplit('#').next().unwrap().to_string()
        };
        let mut out = std::collections::BTreeMap::new();
        for (cls, sups) in reasoner.compute_told_subsumers() {
            if !reasoner.named_classes.contains(&cls) {
                continue;
            }
            let named: std::collections::BTreeSet<String> = sups
                .into_iter()
                .filter(|s| reasoner.named_classes.contains(s))
                .map(local)
                .collect();
            if !named.is_empty() {
                out.insert(local(cls), named);
            }
        }
        out
    }

    fn set(names: &[&str]) -> std::collections::BTreeSet<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    /// `owl:Thing ⊑ X` puts X above every named class. It is absorbed as a GCI
    /// and defines no class, so the closure used to miss it, and a run whose
    /// sweep was cut short lost every `A ⊑ X`. `owl:Thing ⊑ X ⊓ Y` is two GCIs
    /// and tells both.
    #[test]
    fn a_superclass_of_owl_thing_is_told_above_every_class() {
        let told = told_of(
            ":A a owl:Class ; rdfs:subClassOf :B .\n\
             :B a owl:Class .\n:C a owl:Class .\n:Top a owl:Class ; rdfs:subClassOf :Root .\n\
             :Root a owl:Class .\n\
             :Also a owl:Class .\n:Too a owl:Class .\n\
             owl:Thing rdfs:subClassOf :Top , [ a owl:Class ; owl:intersectionOf ( :Also :Too ) ] .\n",
        );
        for cls in ["A", "B", "C"] {
            assert!(
                told.get(cls).is_some_and(|s| ["Top", "Root", "Also", "Too"].iter().all(|x| s.contains(*x))),
                "{cls} must be told below Top, Also and Too and, through Top, Root: {told:?}"
            );
        }
        assert_eq!(told.get("Top"), Some(&set(&["Root", "Also", "Too"])), "{told:?}");
        assert!(told.iter().all(|(c, s)| !s.contains(c)), "no class is its own told subsumer: {told:?}");
    }

    /// `A ⊑ B ⊓ C` tells `A ⊑ B` and `A ⊑ C`, and the closure carries `C ⊑ D`
    /// up to `A`.
    #[test]
    fn each_named_conjunct_of_an_intersection_is_told() {
        let told = told_of(
            ":A a owl:Class ; rdfs:subClassOf [ a owl:Class ; owl:intersectionOf ( :B :C ) ] .\n\
             :B a owl:Class .\n:C a owl:Class ; rdfs:subClassOf :D .\n:D a owl:Class .\n",
        );
        assert_eq!(told.get("A"), Some(&set(&["B", "C", "D"])), "{told:?}");
    }

    /// A union or a restriction tells nothing, above one class or above
    /// `owl:Thing`: `A ⊑ B ⊔ C` says neither `A ⊑ B` nor `A ⊑ C`, and
    /// `owl:Thing ⊑ ∃r.B` does not put anything below B.
    #[test]
    fn a_union_or_a_restriction_tells_no_named_subsumer() {
        let told = told_of(
            ":r a owl:ObjectProperty .\n\
             :A a owl:Class ; rdfs:subClassOf [ a owl:Class ; owl:unionOf ( :B :C ) ] ,\n\
               [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom :B ] .\n\
             :B a owl:Class .\n:C a owl:Class .\n\
             owl:Thing rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom :C ] ,\n\
               [ a owl:Class ; owl:unionOf ( :B :C ) ] .\n",
        );
        assert_eq!(told.get("A"), None, "{told:?}");
    }
}
