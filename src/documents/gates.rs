// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The gates every extracted fact passes, in order, before it is stored.
//!
//! 1. Shape: every field present and non-empty.
//! 2. The quote is in the chunk, under [`super::normalise`] and nothing looser.
//! 3. The object is in the quote, under the same normalisation. The subject
//!    may be a pronoun in the sentence, so it is not looked for.
//! 4. Vocabulary: with an ontology, the predicate and the types are terms it
//!    declares; without one they are minted from the text and declared.
//!
//! A fact that fails is rejected with the reason of the first gate it failed,
//! and the caller keeps it in the report. Nothing is dropped in silence.

use oxigraph::model::{Literal, NamedNode, Term, Triple};
use serde::Serialize;
use serde_json::Value;

use super::names::{entity_iri, lower_camel, upper_camel};
use super::normalise::{Normalised, normalise};
use super::vocab::{Miss, OWL, PropertyKind, RDFS, Vocabulary, resolve};

pub const MISSING_FIELD: &str = "a field is missing or empty";
pub const QUOTE_NOT_IN_DOCUMENT: &str = "the quote is not in the document";
pub const VALUE_NOT_IN_QUOTE: &str = "the value is not in the quote";
pub const NOT_A_TERM: &str = "not a term in the ontology";
pub const WRONG_KIND: &str = "the property takes the other kind of object";

const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";

/// A fact as the extractor returns it, after the shape gate.
#[derive(Clone, Debug, Serialize)]
pub struct Fact {
    pub subject: String,
    pub subject_type: String,
    pub predicate: String,
    pub object: String,
    /// `entity` or `value`.
    pub object_kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub object_type: Option<String>,
    pub single_valued: bool,
    pub quote: String,
}

impl Fact {
    pub fn is_entity(&self) -> bool {
        self.object_kind == "entity"
    }
}

/// A fact that passed every gate, with the triples it puts in the default
/// graph.
#[derive(Clone, Debug)]
pub struct Accepted {
    pub fact: Fact,
    pub subject: NamedNode,
    pub predicate: NamedNode,
    pub object: Term,
    /// Where the quote is in the chunk, in characters.
    pub quote_span: (usize, usize),
    /// Every triple the fact asserts: the fact itself, the types and labels of
    /// its entities, and the declarations of any terms minted for it.
    pub asserts: Vec<Triple>,
    /// The terms minted for it.
    pub mints: Vec<NamedNode>,
    /// Stored turned round, as the inverse of the predicate it was written
    /// with: set by [`super::settle::Resolver::apply`].
    pub inverse: bool,
}

/// A fact that failed a gate.
#[derive(Clone, Debug, Serialize)]
pub struct Rejected {
    pub reason: String,
    pub fact: Value,
}

fn reject(reason: impl Into<String>, raw: &Value) -> Rejected {
    Rejected {
        reason: reason.into(),
        fact: raw.clone(),
    }
}

fn field(raw: &Value, name: &str) -> Result<String, Rejected> {
    match raw.get(name).and_then(Value::as_str).map(str::trim) {
        Some(s) if !s.is_empty() => Ok(s.to_string()),
        _ => Err(reject(format!("{MISSING_FIELD}: {name}"), raw)),
    }
}

/// Gate 1.
pub fn shape(raw: &Value) -> Result<Fact, Rejected> {
    if !raw.is_object() {
        return Err(reject(
            format!("{MISSING_FIELD}: the fact is not a JSON object"),
            raw,
        ));
    }
    let subject = field(raw, "subject")?;
    let subject_type = field(raw, "subject_type")?;
    let predicate = field(raw, "predicate")?;
    let object = field(raw, "object")?;
    let object_kind = field(raw, "object_kind")?.to_ascii_lowercase();
    if object_kind != "entity" && object_kind != "value" {
        return Err(reject(
            format!("{MISSING_FIELD}: object_kind must be \"entity\" or \"value\""),
            raw,
        ));
    }
    let object_type = match field(raw, "object_type") {
        Ok(t) => Some(t),
        Err(e) if object_kind == "entity" => return Err(e),
        Err(_) => None,
    };
    let single_valued = match raw.get("single_valued") {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) if s.eq_ignore_ascii_case("true") => true,
        Some(Value::String(s)) if s.eq_ignore_ascii_case("false") => false,
        _ => return Err(reject(format!("{MISSING_FIELD}: single_valued"), raw)),
    };
    let quote = field(raw, "quote")?;
    Ok(Fact {
        subject,
        subject_type,
        predicate,
        object,
        object_kind,
        object_type,
        single_valued,
        quote,
    })
}

/// Run every gate on `raw` against the chunk it was read from.
pub fn check(
    raw: &Value,
    chunk: &Normalised,
    vocab: &Vocabulary,
    base: &str,
) -> Result<Accepted, Rejected> {
    let fact = shape(raw)?;
    // Gate 2.
    let quote = normalise(&fact.quote);
    let Some(quote_span) = chunk.find(&quote) else {
        return Err(reject(QUOTE_NOT_IN_DOCUMENT, raw));
    };
    // Gate 3.
    if !quote.contains(&normalise(&fact.object)) {
        return Err(reject(VALUE_NOT_IN_QUOTE, raw));
    }
    // Gate 4, and the IRIs.
    let iri = |s: String| {
        NamedNode::new(s.clone()).map_err(|e| {
            reject(
                format!("{MISSING_FIELD}: no IRI can be made from {s:?}: {e}"),
                raw,
            )
        })
    };
    let subject = iri(entity_iri(base, &fact.subject)
        .ok_or_else(|| reject(format!("{MISSING_FIELD}: subject"), raw))?)?;
    let mut mints: Vec<NamedNode> = Vec::new();
    let mut asserts: Vec<Triple> = Vec::new();
    let label = |s: &str| Term::Literal(Literal::new_simple_literal(s));
    let a = NamedNode::new_unchecked(RDF_TYPE);
    let rdfs_label = NamedNode::new_unchecked(format!("{RDFS}label"));
    let (predicate, subject_type, object_type) = match vocab {
        Vocabulary::Ontology(onto) => {
            let class = |name: &str| -> Result<NamedNode, Rejected> {
                match resolve(onto.classes.iter(), name) {
                    Ok(t) => iri(t.iri.clone()),
                    Err(miss) => Err(not_a_term(name, miss, raw)),
                }
            };
            let (p, kind) = match resolve(onto.properties.iter().map(|(t, _)| t), &fact.predicate) {
                Ok(t) => {
                    let kind = onto
                        .properties
                        .iter()
                        .find(|(x, _)| x.iri == t.iri)
                        .map(|(_, k)| *k)
                        .unwrap_or(PropertyKind::Either);
                    (iri(t.iri.clone())?, kind)
                }
                Err(miss) => return Err(not_a_term(&fact.predicate, miss, raw)),
            };
            let wrong = matches!(
                (kind, fact.is_entity()),
                (PropertyKind::Object, false) | (PropertyKind::Datatype, true)
            );
            if wrong {
                let takes = if kind == PropertyKind::Object {
                    "an entity"
                } else {
                    "a value"
                };
                return Err(reject(
                    format!("{WRONG_KIND}: <{}> takes {takes}", p.as_str()),
                    raw,
                ));
            }
            let st = class(&fact.subject_type)?;
            let ot = match (&fact.object_type, fact.is_entity()) {
                (Some(t), true) => Some(class(t)?),
                _ => None,
            };
            (p, st, ot)
        }
        Vocabulary::Open { namespace } => {
            let mint = |local: String, field_name: &str| -> Result<NamedNode, Rejected> {
                if local.is_empty() {
                    return Err(reject(format!("{MISSING_FIELD}: {field_name}"), raw));
                }
                iri(format!("{namespace}{local}"))
            };
            let p = mint(lower_camel(&fact.predicate), "predicate")?;
            let kind = if fact.is_entity() {
                "ObjectProperty"
            } else {
                "DatatypeProperty"
            };
            asserts.push(Triple::new(
                p.clone(),
                a.clone(),
                NamedNode::new_unchecked(format!("{OWL}{kind}")),
            ));
            asserts.push(Triple::new(
                p.clone(),
                rdfs_label.clone(),
                label(&fact.predicate),
            ));
            mints.push(p.clone());
            let mut class = |text: &str, field_name: &str| -> Result<NamedNode, Rejected> {
                let c = mint(upper_camel(text), field_name)?;
                asserts.push(Triple::new(
                    c.clone(),
                    a.clone(),
                    NamedNode::new_unchecked(format!("{OWL}Class")),
                ));
                asserts.push(Triple::new(c.clone(), rdfs_label.clone(), label(text)));
                mints.push(c.clone());
                Ok(c)
            };
            let st = class(&fact.subject_type, "subject_type")?;
            let ot = match (&fact.object_type, fact.is_entity()) {
                (Some(t), true) => Some(class(t, "object_type")?),
                _ => None,
            };
            (p, st, ot)
        }
    };
    let object: Term = if fact.is_entity() {
        let o = iri(entity_iri(base, &fact.object)
            .ok_or_else(|| reject(format!("{MISSING_FIELD}: object"), raw))?)?;
        if let Some(t) = &object_type {
            asserts.push(Triple::new(o.clone(), a.clone(), t.clone()));
        }
        asserts.push(Triple::new(
            o.clone(),
            rdfs_label.clone(),
            label(&fact.object),
        ));
        Term::NamedNode(o)
    } else {
        label(&fact.object)
    };
    asserts.insert(
        0,
        Triple::new(subject.clone(), predicate.clone(), object.clone()),
    );
    asserts.push(Triple::new(subject.clone(), a, subject_type));
    asserts.push(Triple::new(
        subject.clone(),
        rdfs_label,
        label(&fact.subject),
    ));
    mints.sort_by(|x, y| x.as_str().cmp(y.as_str()));
    mints.dedup();
    Ok(Accepted {
        fact,
        subject,
        predicate,
        object,
        quote_span,
        asserts,
        mints,
        inverse: false,
    })
}

fn not_a_term(name: &str, miss: Miss, raw: &Value) -> Rejected {
    match miss {
        Miss::None => reject(format!("{NOT_A_TERM}: {name:?}"), raw),
        Miss::Ambiguous(iris) => reject(
            format!(
                "{NOT_A_TERM}: {name:?} names more than one term ({})",
                iris.join(", ")
            ),
            raw,
        ),
    }
}
