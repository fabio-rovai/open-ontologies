// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Settling the terms a reading used, so that facts worded differently can be
//! compared.
//!
//! Three things bring two wordings of one thing together. A name with a
//! trailing legal form and the same name without it are one entity, by rule
//! ([`super::names::entity_key`]). The extractor is shown the terms already
//! in use and asked to reuse them. And the command line, once every chunk is
//! read, asks the model which of the new predicates and names mean the same
//! as another; a gate in code checks the answer before anything is applied.
//! Every term must be one that was sent, the canonical term must be in its
//! group, only two predicates whose objects are entities can be inverses, a
//! predicate whose object is an entity is never merged with one whose object
//! is a value, a term the store already holds is never renamed, and no term is
//! in two groups. A reply that cannot be read settles nothing.
//!
//! [`Resolver::apply`] puts a fact under the canonical IRIs, turning it round
//! for an inverse, and returns the merges it rests on, which the store records
//! in the sources graph with the wording each document used.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use oxigraph::model::{Literal, NamedNode, NamedOrBlankNode, Term, Triple};
use serde::Serialize;
use serde_json::{Value, json};

use super::extract::PROMPT_TERMS;
use super::gates::Accepted;
use super::names::{entity_iri, entity_key, has_legal_form, normalise_label, term_key};
use super::vocab::{OWL, RDFS};
use crate::graph::GraphStore;

pub const BASIS_EXTRACTOR: &str = "proposed by the extractor";
pub const BASIS_LEGAL_FORM: &str = "legal form";

pub const RELATION: &str = "relation";
pub const ENTITY: &str = "entity";

/// The most new predicates, and the most new names, one settling request
/// carries. More are sent in further requests.
pub const SETTLE_BATCH: usize = 120;

pub const NOT_SENT: &str = "is not one of the terms sent";
pub const AMBIGUOUS: &str = "names more than one of the terms sent";
pub const CANONICAL_NOT_MEMBER: &str = "the canonical term is not one of the group's members";
pub const CANONICAL_INVERSE: &str = "the canonical term cannot be the inverse of itself";
pub const KINDS_DIFFER: &str =
    "a predicate whose object is an entity and one whose object is a value are not one relation";
pub const BOTH_KINDS: &str =
    "has facts whose objects are entities and facts whose objects are values, so it is not merged";
pub const INVERSE_NEEDS_ENTITIES: &str =
    "only two predicates whose objects are entities can be inverses";
pub const STORED_RENAMED: &str = "is already in the store and is not renamed; only a group's canonical term may be one the store holds";
pub const IN_TWO_GROUPS: &str = "is in an earlier group as well";
pub const ONTOLOGY_FIXES_PREDICATES: &str =
    "an ontology is loaded, so its predicates are not settled";
pub const NOT_THE_FORM: &str = "the group is not in the form asked for";

/// What a predicate's facts take as their object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectKind {
    Entity,
    Value,
    Both,
}

impl ObjectKind {
    pub fn words(self) -> &'static str {
        match self {
            ObjectKind::Entity => "entity",
            ObjectKind::Value => "value",
            ObjectKind::Both => "entity or value",
        }
    }
}

/// One fact written with a predicate, shown with it when settling.
#[derive(Clone, Debug, Default)]
pub struct Example {
    pub subject: String,
    pub predicate: String,
    pub object: String,
    pub quote: String,
}

/// A predicate in use.
#[derive(Clone, Debug, Default)]
pub struct PredicateEntry {
    pub iri: String,
    pub label: String,
    pub entity_facts: usize,
    pub value_facts: usize,
    pub example: Option<Example>,
    /// In the store before this reading.
    pub stored: bool,
}

impl PredicateEntry {
    pub fn kind(&self) -> ObjectKind {
        match (self.entity_facts > 0, self.value_facts > 0) {
            (true, false) => ObjectKind::Entity,
            (false, true) => ObjectKind::Value,
            _ => ObjectKind::Both,
        }
    }

    pub fn facts(&self) -> usize {
        self.entity_facts + self.value_facts
    }
}

/// An entity in use: every name whose [`entity_key`] is `key`.
#[derive(Clone, Debug, Default)]
pub struct EntityEntry {
    pub key: String,
    /// The IRIs the store holds facts under for this key, when it holds any.
    pub stored_iris: BTreeSet<String>,
    pub names: BTreeSet<String>,
    pub types: BTreeSet<String>,
    pub facts: usize,
}

impl EntityEntry {
    pub fn stored(&self) -> bool {
        !self.stored_iris.is_empty()
    }

    /// The name it is shown by: one with a legal form before one without,
    /// then the first in order.
    pub fn name(&self) -> String {
        self.names
            .iter()
            .min_by(|a, b| {
                (!has_legal_form(a), normalise_label(a), a.as_str()).cmp(&(
                    !has_legal_form(b),
                    normalise_label(b),
                    b.as_str(),
                ))
            })
            .cloned()
            .unwrap_or_else(|| self.key.clone())
    }

    /// The IRI its facts go under: the one the store holds, the one its
    /// shown name mints among them first; otherwise the one its shown name
    /// mints.
    pub fn iri(&self, base: &str) -> Option<String> {
        let minted = entity_iri(base, &self.name());
        if self.stored_iris.is_empty() {
            return minted;
        }
        match minted {
            Some(m) if self.stored_iris.contains(&m) => Some(m),
            _ => self.stored_iris.iter().next().cloned(),
        }
    }

    /// The name that goes with [`EntityEntry::iri`]: the one that mints it,
    /// or else the shown name.
    pub fn name_of_iri(&self, base: &str, iri: &str) -> String {
        let mut names: Vec<&String> = self.names.iter().collect();
        names.sort_by_key(|n| (!has_legal_form(n), normalise_label(n)));
        names
            .into_iter()
            .find(|n| entity_iri(base, n).as_deref() == Some(iri))
            .cloned()
            .unwrap_or_else(|| self.name())
    }
}

/// The predicates and entities in use: the store's, and those of the facts
/// a reading has passed so far.
#[derive(Clone, Debug, Default)]
pub struct Terms {
    pub predicates: BTreeMap<String, PredicateEntry>,
    pub entities: BTreeMap<String, EntityEntry>,
}

impl Terms {
    /// The terms the store's facts use.
    pub fn from_store(graph: &Arc<GraphStore>) -> anyhow::Result<Terms> {
        let mut t = Terms::default();
        let labels = super::store::predicate_labels(graph)?;
        let types = super::store::entity_types(graph)?;
        for f in super::store::stored_facts(graph)? {
            let p = t
                .predicates
                .entry(f.predicate.clone())
                .or_insert_with(|| PredicateEntry {
                    iri: f.predicate.clone(),
                    label: labels
                        .get(&f.predicate)
                        .and_then(|l| l.first().cloned())
                        .unwrap_or_else(|| f.predicate_text.clone()),
                    stored: true,
                    ..Default::default()
                });
            let object_iri = match &f.object {
                Term::NamedNode(n) => {
                    p.entity_facts += 1;
                    Some(n.as_str().to_string())
                }
                _ => {
                    p.value_facts += 1;
                    None
                }
            };
            if p.example.is_none() {
                p.example = Some(Example {
                    subject: f.subject_text.clone(),
                    predicate: p.label.clone(),
                    object: f.object_text.clone(),
                    quote: f.quote.clone(),
                });
            }
            let mut entity = |iri: &str, name: &str| {
                let e = t.entities.entry(entity_key(name)).or_default();
                e.key = entity_key(name);
                e.stored_iris.insert(iri.to_string());
                e.names.insert(name.to_string());
                e.facts += 1;
                if let Some(ts) = types.get(iri) {
                    e.types.extend(ts.iter().cloned());
                }
            };
            entity(&f.subject, &f.subject_text);
            if let Some(o) = object_iri {
                entity(&o, &f.object_text);
            }
        }
        t.entities.remove("");
        Ok(t)
    }

    /// Count a fact that passed the gates and is not stored yet.
    pub fn add(&mut self, acc: &Accepted) {
        let f = &acc.fact;
        let p = self
            .predicates
            .entry(acc.predicate.as_str().to_string())
            .or_insert_with(|| PredicateEntry {
                iri: acc.predicate.as_str().to_string(),
                label: f.predicate.clone(),
                ..Default::default()
            });
        if f.is_entity() {
            p.entity_facts += 1;
        } else {
            p.value_facts += 1;
        }
        if p.example.is_none() {
            p.example = Some(Example {
                subject: f.subject.clone(),
                predicate: f.predicate.clone(),
                object: f.object.clone(),
                quote: f.quote.clone(),
            });
        }
        let mut entity = |name: &str, ty: Option<&str>| {
            let key = entity_key(name);
            if key.is_empty() {
                return;
            }
            let e = self.entities.entry(key.clone()).or_default();
            e.key = key;
            e.names.insert(name.to_string());
            e.facts += 1;
            if let Some(ty) = ty {
                e.types.insert(ty.to_string());
            }
        };
        entity(&f.subject, Some(&f.subject_type));
        if f.is_entity() {
            entity(&f.object, f.object_type.as_deref());
        }
    }

    /// The terms in use as the extractor is shown them: the predicates, then
    /// the entities, each by how many facts use them, at most
    /// [`PROMPT_TERMS`] in all.
    pub fn listed(&self) -> (Vec<&PredicateEntry>, Vec<&EntityEntry>) {
        let mut ps: Vec<&PredicateEntry> = self.predicates.values().collect();
        ps.sort_by(|a, b| (b.facts(), &a.label).cmp(&(a.facts(), &b.label)));
        ps.truncate(PROMPT_TERMS);
        let mut es: Vec<&EntityEntry> = self.entities.values().collect();
        es.sort_by_key(|e| (std::cmp::Reverse(e.facts), e.name()));
        es.truncate(PROMPT_TERMS.saturating_sub(ps.len()));
        (ps, es)
    }

    /// Add `other`'s terms to these: a term in both keeps its place in the
    /// store, and its counts add up.
    pub fn absorb(&mut self, other: &Terms) {
        for (iri, p) in &other.predicates {
            let mine = self
                .predicates
                .entry(iri.clone())
                .or_insert_with(|| PredicateEntry {
                    iri: iri.clone(),
                    label: p.label.clone(),
                    ..Default::default()
                });
            mine.entity_facts += p.entity_facts;
            mine.value_facts += p.value_facts;
            mine.stored |= p.stored;
            if mine.example.is_none() {
                mine.example = p.example.clone();
            }
        }
        for (key, e) in &other.entities {
            let mine = self.entities.entry(key.clone()).or_default();
            mine.key = key.clone();
            mine.stored_iris.extend(e.stored_iris.iter().cloned());
            mine.names.extend(e.names.iter().cloned());
            mine.types.extend(e.types.iter().cloned());
            mine.facts += e.facts;
        }
    }

    pub fn total(&self) -> usize {
        self.predicates.len() + self.entities.len()
    }

    /// [`Terms::listed`] as `onto_documents_read` returns it.
    pub fn to_json(&self) -> Value {
        let (ps, es) = self.listed();
        let mut out = json!({
            "predicates": ps.iter().map(|p| json!({"predicate": p.label, "object_kind": p.kind().words(), "facts": p.facts()})).collect::<Vec<_>>(),
            "entities": es.iter().map(|e| json!({"name": e.name(), "types": e.types, "facts": e.facts})).collect::<Vec<_>>(),
        });
        if ps.len() + es.len() < self.total() {
            out["note"] = json!(format!(
                "{} terms are in use and the {} most used are listed.",
                self.total(),
                ps.len() + es.len()
            ));
        }
        out
    }
}

/// One settling request: the new predicates and names, and those the store
/// already holds, that the model is asked about.
#[derive(Clone, Debug, Default)]
pub struct Request {
    pub new_predicates: Vec<PredicateEntry>,
    pub stored_predicates: Vec<PredicateEntry>,
    pub new_entities: Vec<EntityEntry>,
    pub stored_entities: Vec<EntityEntry>,
    /// An ontology fixes the predicates, so only names are asked about.
    pub entities_only: bool,
}

impl Request {
    /// How many new predicates and new names it asks about.
    pub fn asks(&self) -> (usize, usize) {
        (self.new_predicates.len(), self.new_entities.len())
    }
}

/// The settling requests for `terms`: none when no new term could mean the
/// same as another one.
pub fn requests(terms: &Terms, entities_only: bool) -> Vec<Request> {
    let by_use =
        |a: &PredicateEntry, b: &PredicateEntry| (b.facts(), &a.label).cmp(&(a.facts(), &b.label));
    let mut new_p: Vec<PredicateEntry> = Vec::new();
    let mut old_p: Vec<PredicateEntry> = Vec::new();
    if !entities_only {
        for p in terms.predicates.values() {
            if p.stored {
                old_p.push(p.clone());
            } else {
                new_p.push(p.clone());
            }
        }
    }
    old_p.sort_by(by_use);
    old_p.truncate(PROMPT_TERMS);
    let mut new_e: Vec<EntityEntry> = Vec::new();
    let mut old_e: Vec<EntityEntry> = Vec::new();
    for e in terms.entities.values() {
        if e.stored() {
            old_e.push(e.clone());
        } else {
            new_e.push(e.clone());
        }
    }
    old_e.sort_by_key(|e| (std::cmp::Reverse(e.facts), e.name()));
    old_e.truncate(PROMPT_TERMS);
    let worth = |new: usize, old: usize| new >= 1 && new + old >= 2;
    if !worth(new_p.len(), old_p.len()) {
        new_p.clear();
    }
    if !worth(new_e.len(), old_e.len()) {
        new_e.clear();
    }
    let batches = new_p
        .len()
        .div_ceil(SETTLE_BATCH)
        .max(new_e.len().div_ceil(SETTLE_BATCH));
    (0..batches)
        .map(|i| Request {
            new_predicates: new_p
                .iter()
                .skip(i * SETTLE_BATCH)
                .take(SETTLE_BATCH)
                .cloned()
                .collect(),
            stored_predicates: old_p.clone(),
            new_entities: new_e
                .iter()
                .skip(i * SETTLE_BATCH)
                .take(SETTLE_BATCH)
                .cloned()
                .collect(),
            stored_entities: old_e.clone(),
            entities_only,
        })
        .collect()
}

/// What the model is told when it is asked to settle the terms.
pub const SETTLE_RULES: &str = r#"You are given the predicates and names read from a set of documents. Say which of them mean the same thing, so that facts worded differently can be compared. Reply with one JSON object and nothing else, in this form:

{"relations": [{"canonical": "...", "members": [{"term": "...", "inverse": false}]}], "entities": [{"canonical": "...", "members": ["..."]}]}

- A relation group lists predicates that name the same attribute or relationship. "canonical" is the predicate the others are to be written as, and it is one of the members. When one of the members is already in the store, it is the canonical one.
- "inverse" is true for a member that states the relationship from the other side, so that its subject is the canonical predicate's object and its object the canonical predicate's subject. "chief executive of", from a person to a company, is the inverse of "chief executive", from a company to a person. Only two predicates whose objects are entities can be inverses.
- A predicate whose object is an entity and a predicate whose object is a value are never in one group.
- Two predicates are the same only when every fact written with one could be written with the other. A narrower or a broader one is not the same.
- An entity group lists names of one and the same thing, such as a person named in full in one place and with a title in another. Two different things of the same kind, or names that are only alike, are not a group.
- Leave out every predicate and name that nothing else means the same as. If nothing means the same as anything else, reply {"relations": [], "entities": []}.
- Write every term exactly as it is listed."#;

fn quoted(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| format!("\"{s}\""))
}

/// The user message of a settling request.
pub fn message(r: &Request) -> String {
    let mut out = String::new();
    if r.entities_only {
        out.push_str("The predicates are fixed by an ontology, so give only entity groups, with \"relations\": [].\n\n");
    } else {
        out.push_str("Predicates read now, each with one fact written with it:\n");
        for p in &r.new_predicates {
            out.push_str(&format!(
                "- {} (object: {})",
                quoted(&p.label),
                p.kind().words()
            ));
            if let Some(e) = &p.example {
                out.push_str(&format!(
                    ". {} | {} | {}. From: {}",
                    e.subject,
                    e.predicate,
                    e.object,
                    quoted(&e.quote)
                ));
            }
            out.push('\n');
        }
        if !r.stored_predicates.is_empty() {
            out.push_str("\nPredicates already in the store:\n");
            for p in &r.stored_predicates {
                out.push_str(&format!(
                    "- {} (object: {})\n",
                    quoted(&p.label),
                    p.kind().words()
                ));
            }
        }
        out.push('\n');
    }
    let name = |e: &EntityEntry| {
        let shown = e.name();
        let mut s = quoted(&shown);
        if !e.types.is_empty() {
            s.push_str(&format!(
                " ({})",
                e.types.iter().cloned().collect::<Vec<_>>().join(", ")
            ));
        }
        let others: Vec<String> = e
            .names
            .iter()
            .filter(|n| normalise_label(n) != normalise_label(&shown))
            .map(|n| quoted(n))
            .collect();
        if !others.is_empty() {
            s.push_str(&format!(", also written {}", others.join(", ")));
        }
        s
    };
    out.push_str("Names read now:\n");
    for e in &r.new_entities {
        out.push_str(&format!("- {}\n", name(e)));
    }
    if !r.stored_entities.is_empty() {
        out.push_str("\nNames already in the store:\n");
        for e in &r.stored_entities {
            out.push_str(&format!("- {}\n", name(e)));
        }
    }
    out
}

/// A group of predicates the gate accepted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelationGroup {
    pub canonical: String,
    pub label: String,
    /// The other members' IRIs, each with whether it is the inverse.
    pub members: Vec<(String, bool)>,
}

/// A group of names the gate accepted, by their [`entity_key`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntityGroup {
    pub canonical: String,
    pub members: Vec<String>,
}

/// A group the gate refused.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Refusal {
    pub kind: &'static str,
    pub canonical: String,
    pub reason: String,
}

/// What the gate made of the replies.
#[derive(Clone, Debug, Default)]
pub struct Gated {
    pub relations: Vec<RelationGroup>,
    pub entities: Vec<EntityGroup>,
    pub refused: Vec<Refusal>,
    /// Why a reply settled nothing, for each reply that could not be read.
    pub unreadable: Vec<String>,
}

impl Gated {
    pub fn extend(&mut self, other: Gated) {
        self.relations.extend(other.relations);
        self.entities.extend(other.entities);
        self.refused.extend(other.refused);
        self.unreadable.extend(other.unreadable);
    }
}

fn member_term(v: &Value) -> Option<(String, bool)> {
    match v {
        Value::String(s) => Some((s.clone(), false)),
        Value::Object(o) => {
            let term = o.get("term").and_then(Value::as_str)?.to_string();
            let inverse = match o.get("inverse") {
                None | Some(Value::Null) => false,
                Some(Value::Bool(b)) => *b,
                Some(Value::String(s)) if s.eq_ignore_ascii_case("true") => true,
                Some(Value::String(s)) if s.eq_ignore_ascii_case("false") => false,
                Some(_) => return None,
            };
            Some((term, inverse))
        }
        _ => None,
    }
}

fn find_predicate<'a>(r: &'a Request, term: &str) -> Result<&'a PredicateEntry, String> {
    let label = normalise_label(term);
    let key = term_key(term);
    let hits: Vec<&PredicateEntry> = r
        .new_predicates
        .iter()
        .chain(r.stored_predicates.iter())
        .filter(|p| {
            p.iri == term
                || (!label.is_empty() && normalise_label(&p.label) == label)
                || (!key.is_empty() && term_key(&p.label) == key)
        })
        .collect();
    match hits.as_slice() {
        [one] => Ok(one),
        [] => Err(format!("{} {NOT_SENT}", quoted(term))),
        _ => Err(format!("{} {AMBIGUOUS}", quoted(term))),
    }
}

fn find_entity<'a>(r: &'a Request, term: &str) -> Result<&'a EntityEntry, String> {
    let label = normalise_label(term);
    let key = entity_key(term);
    let hits: Vec<&EntityEntry> = r
        .new_entities
        .iter()
        .chain(r.stored_entities.iter())
        .filter(|e| {
            (!key.is_empty() && e.key == key)
                || (!label.is_empty() && e.names.iter().any(|n| normalise_label(n) == label))
        })
        .collect();
    match hits.as_slice() {
        [one] => Ok(one),
        [] => Err(format!("{} {NOT_SENT}", quoted(term))),
        _ => Err(format!("{} {AMBIGUOUS}", quoted(term))),
    }
}

/// The terms groups already accepted have placed, in this reply or an
/// earlier one.
#[derive(Clone, Debug, Default)]
pub struct Taken {
    /// Terms read as another one.
    members: BTreeSet<String>,
    /// Terms others are read as. Two groups may share their canonical term,
    /// but a term is never read as one term and another, nor both read as
    /// another and read as itself.
    canonicals: BTreeSet<String>,
}

impl Taken {
    fn free(&self, term: &str, canonical: bool) -> bool {
        if canonical {
            !self.members.contains(term)
        } else {
            !self.members.contains(term) && !self.canonicals.contains(term)
        }
    }
}

/// Check a reply to the settling request `r`. A reply that cannot be read
/// settles nothing and says why; a group that breaks a rule is refused with
/// the rule, and the others stand.
pub fn gate(reply: &str, r: &Request, taken: &mut Taken) -> Gated {
    let mut out = Gated::default();
    let value = match super::extract::first_json(reply) {
        Ok(Value::Object(o)) => o,
        Ok(_) => {
            out.unreadable
                .push("the reply is not a JSON object".to_string());
            return out;
        }
        Err(why) => {
            out.unreadable.push(why);
            return out;
        }
    };
    let list = |k: &str| match value.get(k) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(a)) => Ok(a.clone()),
        Some(_) => Err(format!("\"{k}\" in the reply is not a list")),
    };
    let (relations, entities) = match (list("relations"), list("entities")) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(why), _) | (_, Err(why)) => {
            out.unreadable.push(why);
            return out;
        }
    };
    if !value.contains_key("relations") && !value.contains_key("entities") {
        out.unreadable
            .push("the reply has no \"relations\" or \"entities\" list".to_string());
        return out;
    }
    for g in &relations {
        let canonical_text = g
            .get("canonical")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let refuse = |reason: String| Refusal {
            kind: RELATION,
            canonical: canonical_text.clone(),
            reason,
        };
        match relation_group(g, r, taken) {
            Ok(Some(group)) => out.relations.push(group),
            Ok(None) => {}
            Err(reason) => out.refused.push(refuse(reason)),
        }
    }
    for g in &entities {
        let canonical_text = g
            .get("canonical")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        match entity_group(g, r, taken) {
            Ok(Some(group)) => out.entities.push(group),
            Ok(None) => {}
            Err(reason) => out.refused.push(Refusal {
                kind: ENTITY,
                canonical: canonical_text,
                reason,
            }),
        }
    }
    out
}

fn relation_group(
    g: &Value,
    r: &Request,
    taken: &mut Taken,
) -> Result<Option<RelationGroup>, String> {
    if r.entities_only {
        return Err(ONTOLOGY_FIXES_PREDICATES.to_string());
    }
    let canonical = g
        .get("canonical")
        .and_then(Value::as_str)
        .ok_or_else(|| NOT_THE_FORM.to_string())?;
    let members: Vec<(String, bool)> = g
        .get("members")
        .and_then(Value::as_array)
        .ok_or_else(|| NOT_THE_FORM.to_string())?
        .iter()
        .map(member_term)
        .collect::<Option<_>>()
        .ok_or_else(|| NOT_THE_FORM.to_string())?;
    let c = find_predicate(r, canonical)?;
    let mut found: Vec<(&PredicateEntry, bool)> = Vec::new();
    for (term, inverse) in &members {
        let p = find_predicate(r, term)?;
        if !found.iter().any(|(q, _)| q.iri == p.iri) {
            found.push((p, *inverse));
        }
    }
    let Some((_, canonical_inverse)) = found.iter().find(|(p, _)| p.iri == c.iri) else {
        return Err(CANONICAL_NOT_MEMBER.to_string());
    };
    if *canonical_inverse {
        return Err(CANONICAL_INVERSE.to_string());
    }
    if found.len() < 2 {
        return Ok(None);
    }
    for (p, inverse) in &found {
        if p.kind() == ObjectKind::Both {
            return Err(format!("{} {BOTH_KINDS}", quoted(&p.label)));
        }
        if p.kind() != c.kind() {
            return Err(KINDS_DIFFER.to_string());
        }
        if *inverse && (p.kind() != ObjectKind::Entity || c.kind() != ObjectKind::Entity) {
            return Err(INVERSE_NEEDS_ENTITIES.to_string());
        }
        if p.stored && p.iri != c.iri {
            return Err(format!("{} {STORED_RENAMED}", quoted(&p.label)));
        }
        if !taken.free(&format!("p {}", p.iri), p.iri == c.iri) {
            return Err(format!("{} {IN_TWO_GROUPS}", quoted(&p.label)));
        }
    }
    for (p, _) in &found {
        let key = format!("p {}", p.iri);
        if p.iri == c.iri {
            taken.canonicals.insert(key);
        } else {
            taken.members.insert(key);
        }
    }
    Ok(Some(RelationGroup {
        canonical: c.iri.clone(),
        label: c.label.clone(),
        members: found
            .iter()
            .filter(|(p, _)| p.iri != c.iri)
            .map(|(p, inverse)| (p.iri.clone(), *inverse))
            .collect(),
    }))
}

fn entity_group(g: &Value, r: &Request, taken: &mut Taken) -> Result<Option<EntityGroup>, String> {
    let canonical = g
        .get("canonical")
        .and_then(Value::as_str)
        .ok_or_else(|| NOT_THE_FORM.to_string())?;
    let members: Vec<String> = g
        .get("members")
        .and_then(Value::as_array)
        .ok_or_else(|| NOT_THE_FORM.to_string())?
        .iter()
        .map(|m| member_term(m).map(|(t, _)| t))
        .collect::<Option<_>>()
        .ok_or_else(|| NOT_THE_FORM.to_string())?;
    let c = find_entity(r, canonical)?;
    let mut found: Vec<&EntityEntry> = Vec::new();
    for term in &members {
        let e = find_entity(r, term)?;
        if !found.iter().any(|f| f.key == e.key) {
            found.push(e);
        }
    }
    if !found.iter().any(|e| e.key == c.key) {
        return Err(CANONICAL_NOT_MEMBER.to_string());
    }
    if found.len() < 2 {
        return Ok(None);
    }
    for e in &found {
        if e.stored() && e.key != c.key {
            return Err(format!("{} {STORED_RENAMED}", quoted(&e.name())));
        }
        if !taken.free(&format!("e {}", e.key), e.key == c.key) {
            return Err(format!("{} {IN_TWO_GROUPS}", quoted(&e.name())));
        }
    }
    for e in &found {
        let key = format!("e {}", e.key);
        if e.key == c.key {
            taken.canonicals.insert(key);
        } else {
            taken.members.insert(key);
        }
    }
    Ok(Some(EntityGroup {
        canonical: c.key.clone(),
        members: found
            .iter()
            .filter(|e| e.key != c.key)
            .map(|e| e.key.clone())
            .collect(),
    }))
}

/// What the settling pass of one reading did.
#[derive(Clone, Debug, Default)]
pub struct Settling {
    /// The pass was turned off.
    pub off: bool,
    /// Requests sent.
    pub requests: usize,
    pub gated: Gated,
    /// Requests the endpoint did not answer, with the reason.
    pub failed: Vec<String>,
}

impl Settling {
    /// Why some terms were not settled: each reply that could not be read
    /// and each request that failed.
    pub fn not_settled(&self) -> Vec<String> {
        self.gated
            .unreadable
            .iter()
            .chain(self.failed.iter())
            .cloned()
            .collect()
    }

    pub fn to_json(&self) -> Value {
        if self.off {
            return json!({"off": true});
        }
        json!({
            "requests": self.requests,
            "relation_groups": self.gated.relations.len(),
            "entity_groups": self.gated.entities.len(),
            "refused": self.gated.refused,
            "not_settled": self.not_settled(),
        })
    }
}

/// One merge a fact rests on: a wording or a name read as another.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, serde::Deserialize)]
pub struct Merge {
    /// [`RELATION`] or [`ENTITY`].
    pub kind: String,
    /// The predicate or name as the document has it.
    pub term: String,
    /// The predicate or name it is read as.
    pub canonical: String,
    pub inverse: bool,
    /// [`BASIS_EXTRACTOR`] or [`BASIS_LEGAL_FORM`].
    pub basis: String,
    /// The IRI the wording would have had on its own.
    pub term_iri: String,
    pub canonical_iri: String,
}

#[derive(Clone, Debug)]
struct EntityTarget {
    iri: String,
    name: String,
    by_extractor: bool,
}

#[derive(Clone, Debug)]
struct RelationTarget {
    iri: String,
    label: String,
    inverse: bool,
}

/// Where each name and predicate of a reading goes.
#[derive(Clone, Debug, Default)]
pub struct Resolver {
    entities: BTreeMap<String, EntityTarget>,
    relations: BTreeMap<String, RelationTarget>,
}

impl Resolver {
    /// The resolver for `terms`, every name and predicate a reading uses with
    /// the store's, after the groups the gate accepted.
    pub fn build(base: &str, terms: &Terms, gated: &Gated) -> Resolver {
        let mut entities: BTreeMap<String, EntityTarget> = BTreeMap::new();
        for (key, e) in &terms.entities {
            if let Some(iri) = e.iri(base) {
                entities.insert(
                    key.clone(),
                    EntityTarget {
                        name: e.name_of_iri(base, &iri),
                        iri,
                        by_extractor: false,
                    },
                );
            }
        }
        for g in &gated.entities {
            let Some(target) = entities.get(&g.canonical).cloned() else {
                continue;
            };
            for m in &g.members {
                entities.insert(
                    m.clone(),
                    EntityTarget {
                        by_extractor: true,
                        ..target.clone()
                    },
                );
            }
        }
        let mut relations = BTreeMap::new();
        for g in &gated.relations {
            for (m, inverse) in &g.members {
                relations.insert(
                    m.clone(),
                    RelationTarget {
                        iri: g.canonical.clone(),
                        label: g.label.clone(),
                        inverse: *inverse,
                    },
                );
            }
        }
        Resolver {
            entities,
            relations,
        }
    }

    fn entity(&self, name: &str, own: &NamedNode, merges: &mut Vec<Merge>) -> NamedNode {
        let Some(t) = self.entities.get(&entity_key(name)) else {
            return own.clone();
        };
        if t.iri == own.as_str() {
            return own.clone();
        }
        let Ok(iri) = NamedNode::new(t.iri.clone()) else {
            return own.clone();
        };
        merges.push(Merge {
            kind: ENTITY.to_string(),
            term: name.to_string(),
            canonical: t.name.clone(),
            inverse: false,
            basis: if t.by_extractor {
                BASIS_EXTRACTOR
            } else {
                BASIS_LEGAL_FORM
            }
            .to_string(),
            term_iri: own.as_str().to_string(),
            canonical_iri: t.iri.clone(),
        });
        iri
    }

    /// Put `acc` under the canonical IRIs, turned round when its predicate
    /// is read as the inverse of the canonical one, and return the merges it
    /// rests on.
    pub fn apply(&self, acc: &mut Accepted) -> Vec<Merge> {
        let mut merges = Vec::new();
        let own_s = acc.subject.clone();
        let own_p = acc.predicate.clone();
        let own_o = acc.object.clone();
        let s = self.entity(&acc.fact.subject, &own_s, &mut merges);
        let o = match &own_o {
            Term::NamedNode(n) => Term::NamedNode(self.entity(&acc.fact.object, n, &mut merges)),
            other => other.clone(),
        };
        let mut renames: BTreeMap<String, NamedNode> = BTreeMap::new();
        renames.insert(own_s.as_str().to_string(), s.clone());
        if let (Term::NamedNode(from), Term::NamedNode(to)) = (&own_o, &o) {
            renames.insert(from.as_str().to_string(), to.clone());
        }
        let (p, label, inverse) = match self.relations.get(own_p.as_str()) {
            Some(r) => match NamedNode::new(r.iri.clone()) {
                Ok(p) => {
                    let inverse = r.inverse && o.is_named_node();
                    merges.push(Merge {
                        kind: RELATION.to_string(),
                        term: acc.fact.predicate.clone(),
                        canonical: r.label.clone(),
                        inverse,
                        basis: BASIS_EXTRACTOR.to_string(),
                        term_iri: own_p.as_str().to_string(),
                        canonical_iri: r.iri.clone(),
                    });
                    (p, Some(r.label.clone()), inverse)
                }
                Err(_) => (own_p.clone(), None, false),
            },
            None => (own_p.clone(), None, false),
        };
        let (fs, fo) = match (&o, inverse) {
            (Term::NamedNode(on), true) => (on.clone(), Term::NamedNode(s.clone())),
            _ => (s.clone(), o.clone()),
        };
        let fact = Triple::new(own_s.clone(), own_p.clone(), own_o.clone());
        let rdfs_label = NamedNode::new_unchecked(format!("{RDFS}label"));
        let mut asserts = Vec::with_capacity(acc.asserts.len());
        for t in &acc.asserts {
            if *t == fact {
                asserts.push(Triple::new(fs.clone(), p.clone(), fo.clone()));
                continue;
            }
            let NamedOrBlankNode::NamedNode(subject) = &t.subject else {
                asserts.push(t.clone());
                continue;
            };
            if subject == &own_p {
                if let Some(label) = &label {
                    let object = if t.predicate == rdfs_label {
                        Term::Literal(Literal::new_simple_literal(label))
                    } else {
                        t.object.clone()
                    };
                    asserts.push(Triple::new(p.clone(), t.predicate.clone(), object));
                } else {
                    asserts.push(t.clone());
                }
                continue;
            }
            match renames.get(subject.as_str()) {
                Some(to) => asserts.push(Triple::new(
                    to.clone(),
                    t.predicate.clone(),
                    t.object.clone(),
                )),
                None => asserts.push(t.clone()),
            }
        }
        if label.is_some() {
            let kind = if fo.is_named_node() {
                "ObjectProperty"
            } else {
                "DatatypeProperty"
            };
            let declared = Triple::new(
                p.clone(),
                NamedNode::new_unchecked("http://www.w3.org/1999/02/22-rdf-syntax-ns#type"),
                NamedNode::new_unchecked(format!("{OWL}{kind}")),
            );
            if !asserts.contains(&declared) {
                asserts.push(declared);
            }
        }
        let mut seen = BTreeSet::new();
        asserts.retain(|t| seen.insert(t.to_string()));
        for m in &mut acc.mints {
            if *m == own_p {
                *m = p.clone();
            }
        }
        acc.mints.sort_by(|x, y| x.as_str().cmp(y.as_str()));
        acc.mints.dedup();
        acc.asserts = asserts;
        acc.subject = fs;
        acc.predicate = p;
        acc.object = fo;
        acc.inverse = inverse;
        merges
    }
}
