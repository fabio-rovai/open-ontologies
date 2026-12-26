// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The terms a fact may use.
//!
//! With an ontology in the store, a fact's predicate must be a property it
//! declares and its types classes it declares, read the way `onto_vocab_check`
//! reads them. Without one the vocabulary is open: terms are minted from the
//! text and declared, so the graph describes itself. Terms minted by an earlier
//! read are recorded in the sources graph and never count as an ontology, so
//! reading a second folder into the same store keeps the vocabulary open.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use oxigraph::model::Term as RdfTerm;

use super::names::{local_name, normalise_label, term_key};
use crate::graph::{GraphStore, SOURCES_GRAPH};

pub const OOP: &str = "https://open-ontologies.org/provenance#";
pub const OWL: &str = "http://www.w3.org/2002/07/owl#";
pub const RDFS: &str = "http://www.w3.org/2000/01/rdf-schema#";

/// What a property takes as its object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropertyKind {
    /// `owl:ObjectProperty`: an entity.
    Object,
    /// `owl:DatatypeProperty`: a value.
    Datatype,
    /// Declared some other way, so either.
    Either,
}

/// A declared term and what it is called.
#[derive(Clone, Debug)]
pub struct Term {
    pub iri: String,
    pub labels: Vec<String>,
}

/// The terms an ontology in the store declares.
#[derive(Clone, Debug, Default)]
pub struct Ontology {
    pub classes: Vec<Term>,
    pub properties: Vec<(Term, PropertyKind)>,
}

#[derive(Clone, Debug)]
pub enum Vocabulary {
    /// No ontology: terms are minted in this namespace.
    Open {
        namespace: String,
    },
    Ontology(Ontology),
}

/// Why a name is not a term.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Miss {
    None,
    Ambiguous(Vec<String>),
}

/// The rows of a SELECT over the store's union and the named graphs.
pub(crate) fn rows(
    graph: &Arc<GraphStore>,
    query: &str,
) -> anyhow::Result<Vec<BTreeMap<String, RdfTerm>>> {
    Ok(graph
        .sparql_select_union_terms(query)?
        .into_iter()
        .map(|r| r.into_iter().collect())
        .collect())
}

pub(crate) fn iri_of(t: Option<&RdfTerm>) -> Option<String> {
    match t? {
        RdfTerm::NamedNode(n) => Some(n.as_str().to_string()),
        _ => None,
    }
}

pub(crate) fn text_of(t: Option<&RdfTerm>) -> Option<String> {
    match t? {
        RdfTerm::Literal(l) => Some(l.value().to_string()),
        RdfTerm::NamedNode(n) => Some(n.as_str().to_string()),
        _ => None,
    }
}

/// The terms earlier reads minted, which are not an ontology.
pub fn minted_terms(graph: &Arc<GraphStore>) -> anyhow::Result<BTreeSet<String>> {
    let q =
        format!("SELECT DISTINCT ?t WHERE {{ GRAPH <{SOURCES_GRAPH}> {{ ?n <{OOP}mints> ?t }} }}");
    Ok(rows(graph, &q)?
        .iter()
        .filter_map(|r| iri_of(r.get("t")))
        .collect())
}

impl Vocabulary {
    /// The vocabulary the store's ontology gives, or an open one minting in
    /// `namespace` when it declares no class or property.
    pub fn load(graph: &Arc<GraphStore>, namespace: &str) -> anyhow::Result<Vocabulary> {
        let minted = minted_terms(graph)?;
        let (classes, properties) = crate::vocab_check::declared_terms(graph)?;
        let classes: BTreeSet<String> = classes
            .into_iter()
            .filter(|t| !minted.contains(t))
            .collect();
        let properties: BTreeSet<String> = properties
            .into_iter()
            .filter(|t| !minted.contains(t))
            .collect();
        if classes.is_empty() && properties.is_empty() {
            return Ok(Vocabulary::Open {
                namespace: namespace.to_string(),
            });
        }
        let mut labels: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for r in rows(
            graph,
            &format!("SELECT ?t ?l WHERE {{ ?t <{RDFS}label> ?l }}"),
        )? {
            if let (Some(t), Some(l)) = (iri_of(r.get("t")), text_of(r.get("l"))) {
                labels.entry(t).or_default().push(l);
            }
        }
        let mut kinds: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
        let q = format!(
            "SELECT ?t ?k WHERE {{ ?t a ?k . FILTER(?k = <{OWL}ObjectProperty> || ?k = <{OWL}DatatypeProperty>) }}"
        );
        for r in rows(graph, &q)? {
            if let (Some(t), Some(k)) = (iri_of(r.get("t")), iri_of(r.get("k"))) {
                kinds
                    .entry(t)
                    .or_default()
                    .insert(if k.ends_with("ObjectProperty") {
                        "o"
                    } else {
                        "d"
                    });
            }
        }
        let term = |iri: &String| {
            let mut ls = labels.get(iri).cloned().unwrap_or_default();
            ls.sort();
            ls.dedup();
            Term {
                iri: iri.clone(),
                labels: ls,
            }
        };
        Ok(Vocabulary::Ontology(Ontology {
            classes: classes.iter().map(term).collect(),
            properties: properties
                .iter()
                .map(|p| {
                    let kind = match kinds.get(p).map(|k| (k.contains("o"), k.contains("d"))) {
                        Some((true, false)) => PropertyKind::Object,
                        Some((false, true)) => PropertyKind::Datatype,
                        _ => PropertyKind::Either,
                    };
                    (term(p), kind)
                })
                .collect(),
        }))
    }
}

/// The one term `name` names, by IRI, then by label, then by letters and
/// digits of the local name or a label, case ignored. A name that matches
/// two terms at the first level that matches at all is ambiguous.
pub fn resolve<'a>(
    terms: impl Iterator<Item = &'a Term> + Clone,
    name: &str,
) -> Result<&'a Term, Miss> {
    let name = name.trim().trim_start_matches('<').trim_end_matches('>');
    let label = normalise_label(name);
    let key = term_key(name.rsplit(':').next().unwrap_or(name));
    let tiers: [&dyn Fn(&Term) -> bool; 3] = [
        &|t: &Term| t.iri == name,
        &|t: &Term| !label.is_empty() && t.labels.iter().any(|l| normalise_label(l) == label),
        &|t: &Term| {
            !key.is_empty()
                && (term_key(local_name(&t.iri)) == key
                    || t.labels.iter().any(|l| term_key(l) == key))
        },
    ];
    for tier in tiers {
        let hits: Vec<&Term> = terms.clone().filter(|t| tier(t)).collect();
        match hits.len() {
            0 => continue,
            1 => return Ok(hits[0]),
            _ => {
                return Err(Miss::Ambiguous(
                    hits.iter().map(|t| t.iri.clone()).collect(),
                ));
            }
        }
    }
    Err(Miss::None)
}
