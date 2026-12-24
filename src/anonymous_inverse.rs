// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The blank nodes a reasoning run treats as properties, and the IRIs it gives
//! them for the run (#528, decision 0022).
//!
//! # The problem
//!
//! `SubObjectPropertyOf(ObjectInverseOf(:r) :t)` reaches RDF as
//! `_:x owl:inverseOf :r . _:x rdfs:subPropertyOf :t`. From `:b :r :a` the
//! OWL 2 RL rules conclude `:a :t :b`, through `:a _:x :b`, whose predicate is
//! a blank node. That is a generalised triple: OWL 2 Profiles section 4.3 runs
//! its rules over one, and no RDF serialisation can write one, so the engine
//! refused it and concluded nothing past it.
//!
//! # What this module does
//!
//! It picks out the blank nodes that stand on either side of an ASSERTED
//! `owl:inverseOf` triple and names each with a Skolem IRI under
//! [`INVERSE_SKOLEM_PREFIX`]. The fixpoint runs over the named copy, so
//! `:a <iri> :b` is an ordinary triple, the certificate is written over the
//! named copy, and nothing in the certificate format, the three checkers or the
//! writer boundary (`boundary_core::writable_triple_bytes`) changes.
//!
//! On the way back out every term is spelled with the store's own blank node
//! again, and a conclusion whose PREDICATE is a named node is not written at
//! all, because spelled with the blank node it is the generalised triple again.
//!
//! # Why these nodes and only these
//!
//! The OWL 2 mapping to RDF (Table 1) writes `ObjectInverseOf( OP )` as
//! `_:x owl:inverseOf T(OP)`, and that is the only property expression in OWL 2
//! that is a blank node. `InverseObjectProperties( OPE1 OPE2 )` is
//! `T(OPE1) owl:inverseOf T(OPE2)`, which puts such a node in the object
//! position as well. `prp-inv1` and `prp-inv2` read the two positions alike, so
//! a blank node in either is a property in the RL rules' reading. A blank node
//! that stands where a property goes and is the inverse of nothing
//! (`:q rdfs:subPropertyOf [ ]`) is no OWL 2 construct, is not named, and is
//! still refused and counted in `skipped_unserialisable`.
//!
//! Only asserted triples are read, because the run's input is what gets
//! named: a node that is the inverse of something only by a conclusion stays
//! blank, and deriving less is the sound direction.
//!
//! # Why the name is the label
//!
//! A Skolem IRI must not occur anywhere else (RDF 1.1 Concepts section 3.5).
//! The name is the prefix and the store's label, so it is a function of the
//! store and one store gives one certificate on every run, the property #427
//! pins for the rest of the certificate. A label carries no `/`, so no label
//! under [`crate::projection_entailment::SKOLEM_PREFIX`] can spell one of these.
//! A store that already holds the IRI a node would get keeps that node blank
//! and says so: two things under one name would be a merge, and a merge is not
//! a skolemisation.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::projection_entailment::{Spelled, is_blank, skolem_iri_with_prefix};

/// `owl:inverseOf`, in N-Triples spelling.
pub const OWL_INVERSE_OF: &str = "<http://www.w3.org/2002/07/owl#inverseOf>";

/// Where a run's names for anonymous inverse properties live. Under the
/// `.well-known/genid/` path RDF 1.1 Concepts section 3.5 reserves for Skolem
/// IRIs, in a directory of its own.
pub const INVERSE_SKOLEM_PREFIX: &str = "https://open-ontologies.org/.well-known/genid/inverse/";

/// The certificate file that records the names, one `_:label TAB <iri>` line
/// per named node, sorted on the label. Written only when a run named one.
pub const MAP_FILE: &str = "skolem.tsv";

/// The names one run gives, and the nodes it could not name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AnonymousInverses {
    /// Blank node to IRI, both in N-Triples spelling.
    to_iri: BTreeMap<String, String>,
    /// The other way round.
    to_blank: HashMap<String, String>,
    /// Nodes left blank because the store already uses their IRI.
    in_use: Vec<String>,
}

impl AnonymousInverses {
    /// The blank nodes on either side of an `owl:inverseOf` triple in
    /// `triples`, named.
    pub fn of(triples: &[Spelled]) -> Self {
        let mut nodes: BTreeSet<&str> = BTreeSet::new();
        for (s, p, o) in triples {
            if p == OWL_INVERSE_OF {
                for end in [s, o] {
                    if is_blank(end) {
                        nodes.insert(end);
                    }
                }
            }
        }
        if nodes.is_empty() {
            return Self::default();
        }
        let reserved = format!("<{INVERSE_SKOLEM_PREFIX}");
        let taken: HashSet<&str> = triples
            .iter()
            .flat_map(|(s, p, o)| [s.as_str(), p.as_str(), o.as_str()])
            .filter(|t| t.starts_with(&reserved))
            .collect();
        let mut out = Self::default();
        for node in nodes {
            let iri = skolem_iri_with_prefix(node, INVERSE_SKOLEM_PREFIX)
                .expect("a blank node has a Skolem IRI");
            if taken.contains(iri.as_str()) {
                out.in_use.push(node.to_string());
            } else {
                out.to_blank.insert(iri.clone(), node.to_string());
                out.to_iri.insert(node.to_string(), iri);
            }
        }
        out
    }

    /// What [`of`](Self::of) gives over the triples an unscoped `onto_reason`
    /// reads from `graph` (`triples_in_scope(&ReadScope::AllGraphs)`), found
    /// through the store's indexes rather than by reading every triple (#559).
    ///
    /// `of` depends on two things only: the `owl:inverseOf` triples, whose
    /// blank ends are the nodes, and whether each node's IRI occurs in the
    /// input. So it is called here over exactly those triples of the same
    /// input: every `owl:inverseOf` triple, then every triple that mentions a
    /// candidate's IRI. Measured in a release build on a 2M-triple store with
    /// one anonymous inverse, reading every triple took 1.35 s and an
    /// incremental run through this lookup under a millisecond, so the
    /// incremental reasoner, which needs the names and nothing else of the
    /// store, does not read it all.
    pub fn of_store(graph: &crate::graph::GraphStore) -> anyhow::Result<Self> {
        let excluded = [crate::reason::INFERRED_GRAPH];
        let mut input =
            graph.triples_outside_matching(&excluded, &[(None, Some(OWL_INVERSE_OF), None)])?;
        let candidates = Self::of(&input);
        if candidates.is_empty() {
            return Ok(candidates);
        }
        let iris: Vec<&str> = candidates.to_iri.values().map(String::as_str).collect();
        let patterns: Vec<_> = iris
            .iter()
            .flat_map(|&iri| [(Some(iri), None, None), (None, Some(iri), None), (None, None, Some(iri))])
            .collect();
        input.extend(graph.triples_outside_matching(&excluded, &patterns)?);
        Ok(Self::of(&input))
    }

    /// Whether this run named nothing, which is the run that was always run.
    pub fn is_empty(&self) -> bool {
        self.to_iri.is_empty()
    }

    /// How many nodes were named.
    pub fn named(&self) -> usize {
        self.to_iri.len()
    }

    /// The nodes left blank because the store already used their IRI.
    pub fn left_blank_because_the_iri_is_in_use(&self) -> &[String] {
        &self.in_use
    }

    /// Whether this blank node was named.
    pub fn is_named(&self, blank: &str) -> bool {
        self.to_iri.contains_key(blank)
    }

    /// Whether `term` is an IRI this run minted.
    pub fn is_name(&self, term: &str) -> bool {
        self.to_blank.contains_key(term)
    }

    /// The term as the run reads it: a named blank node becomes its IRI.
    pub fn name<'a>(&'a self, term: &'a str) -> &'a str {
        self.to_iri.get(term).map_or(term, String::as_str)
    }

    /// The term as the store spells it: a minted IRI becomes its blank node.
    pub fn unname<'a>(&'a self, term: &'a str) -> &'a str {
        self.to_blank.get(term).map_or(term, String::as_str)
    }

    /// Every triple, named. Position for position, so the order of a
    /// certificate written from the result is the order of the input.
    pub fn name_all(&self, triples: Vec<Spelled>) -> Vec<Spelled> {
        if self.is_empty() {
            return triples;
        }
        triples
            .into_iter()
            .map(|(s, p, o)| {
                (
                    self.name(&s).to_string(),
                    self.name(&p).to_string(),
                    self.name(&o).to_string(),
                )
            })
            .collect()
    }

    /// One triple, in the store's spelling.
    pub fn unname_triple(&self, t: &Spelled) -> Spelled {
        (
            self.unname(&t.0).to_string(),
            self.unname(&t.1).to_string(),
            self.unname(&t.2).to_string(),
        )
    }

    /// The bytes of [`MAP_FILE`].
    pub fn to_tsv(&self) -> String {
        let mut out = String::new();
        for (blank, iri) in &self.to_iri {
            out.push_str(blank);
            out.push('\t');
            out.push_str(iri);
            out.push('\n');
        }
        out
    }

    /// Read [`MAP_FILE`] back. Each line must be a blank node and the IRI this
    /// module gives it, so the file is checked against the naming rule rather
    /// than trusted.
    pub fn from_tsv(text: &str) -> anyhow::Result<Self> {
        let mut out = Self::default();
        for (n, line) in text.lines().enumerate() {
            if line.is_empty() {
                continue;
            }
            let mut f = line.split('\t');
            let (Some(blank), Some(iri), None) = (f.next(), f.next(), f.next()) else {
                anyhow::bail!("{MAP_FILE} line {} is not `_:label TAB <iri>`", n + 1);
            };
            let expected = skolem_iri_with_prefix(blank, INVERSE_SKOLEM_PREFIX);
            anyhow::ensure!(
                expected.as_deref() == Some(iri),
                "{MAP_FILE} line {} names {blank} {iri}, which is not the name this engine gives it",
                n + 1
            );
            out.to_blank.insert(iri.to_string(), blank.to_string());
            out.to_iri.insert(blank.to_string(), iri.to_string());
        }
        Ok(out)
    }
}

/// The triples a certificate over `triples` asserts: `triples`, named.
///
/// What a holder of a store recomputes to ask whether a certificate is about
/// it (`reason::asserted_digest`, `reason::certificate_binds_to_store`,
/// `pack`). The run names its input with the same call, so the two cannot
/// disagree about which node gets which IRI.
pub fn certificate_triples(triples: Vec<Spelled>) -> Vec<Spelled> {
    AnonymousInverses::of(&triples).name_all(triples)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str, p: &str, o: &str) -> Spelled {
        (s.into(), p.into(), o.into())
    }

    #[test]
    fn both_ends_of_owl_inverse_of_are_named_and_nothing_else() {
        let g = vec![
            t("_:a", OWL_INVERSE_OF, "<http://e/r>"),
            t("<http://e/p>", OWL_INVERSE_OF, "_:b"),
            t("_:c", "<http://e/q>", "_:d"),
        ];
        let m = AnonymousInverses::of(&g);
        assert_eq!(m.named(), 2);
        assert!(m.is_named("_:a") && m.is_named("_:b"));
        assert!(!m.is_named("_:c") && !m.is_named("_:d"));
        assert_eq!(m.name("_:a"), format!("<{INVERSE_SKOLEM_PREFIX}a>"));
        assert_eq!(m.unname(m.name("_:b")), "_:b");
        assert_eq!(m.name("_:c"), "_:c");
    }

    #[test]
    fn the_map_file_round_trips_and_refuses_a_name_it_did_not_give() {
        let m = AnonymousInverses::of(&[t("_:x1", OWL_INVERSE_OF, "<http://e/r>")]);
        assert_eq!(AnonymousInverses::from_tsv(&m.to_tsv()).unwrap(), m);
        assert!(AnonymousInverses::from_tsv("_:x1\t<http://e/elsewhere>\n").is_err());
        assert!(AnonymousInverses::from_tsv("_:x1\n").is_err());
    }
}
