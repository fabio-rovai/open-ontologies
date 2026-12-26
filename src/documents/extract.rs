// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! What the extractor is asked, and how its reply is read.
//!
//! One prompt and one schema serve both paths: the command line sends them to
//! an OpenAI-compatible endpoint, and `onto_documents_read` hands them to the
//! agent calling the server along with the chunks. With an ontology in the
//! store, the prompt lists its classes and properties, with their labels, the
//! properties each class has and which of them it requires, and asks for
//! those terms.

use std::sync::Arc;

use serde_json::{Value, json};

use super::chunk::Chunk;
use super::settle::Terms;
use super::vocab::{PropertyKind, Vocabulary};
use crate::graph::GraphStore;

/// The most terms the prompt lists. A larger ontology still gates every fact
/// against all of its terms; the prompt names the first ones by IRI order.
pub const PROMPT_TERMS: usize = 400;

const RULES: &str = r#"You read a passage of a document and list the facts it states. Reply with one JSON object and nothing else, in this form:

{"facts": [{"subject": "...", "subject_type": "...", "predicate": "...", "object": "...", "object_kind": "entity", "object_type": "...", "single_valued": true, "quote": "..."}]}

Each fact is one relationship or attribute the passage states outright. Leave out anything it only suggests.

- "quote" is the sentence the fact comes from, copied from the passage exactly, character for character. Do not shorten it, reword it or join two sentences.
- "object" must appear word for word in the quote.
- "subject" is the full name of the thing the fact is about, as the passage gives it, even when the quote calls it "it" or "the company".
- The subject is the thing the attribute or relationship belongs to, and "predicate" names that attribute as a noun, such as "chief executive" or "founding year", not as a verb phrase and not from the other side. For "Jane Doe is the chief executive of Acme Ltd" and for "Acme Ltd named Jane Doe its chief executive", the subject is Acme Ltd, the predicate "chief executive" and the object Jane Doe; the predicate is never "is chief executive of" or "named chief executive".
- "object_kind" is "entity" when the object is a named thing (a person, an organisation, a place, a product) and "value" when it is a date, a number, an amount or other text.
- "subject_type" and, for an entity, "object_type" are short class names such as Company or Person. A value needs no "object_type".
- "single_valued" is true when the subject can have only one such value at a time (its chief executive, its founding date) and false when it can have several (its directors, its products).
- If the passage states no facts, reply {"facts": []}."#;

/// The instructions for one extraction, the ontology's terms included when
/// the store has one.
pub fn instructions(graph: &Arc<GraphStore>, vocab: &Vocabulary) -> String {
    let Vocabulary::Ontology(onto) = vocab else {
        return RULES.to_string();
    };
    let mut out = String::from(RULES);
    out.push_str(
        "\n\nUse only the terms of this ontology. \"subject_type\" and \"object_type\" must each be one of the classes below, and \"predicate\" one of the properties, written as its label or its IRI exactly as listed.\n\nClasses:\n",
    );
    let label = |labels: &[String], iri: &str| {
        labels
            .first()
            .cloned()
            .unwrap_or_else(|| super::names::local_name(iri).to_string())
    };
    let mut listed = 0usize;
    for class in onto.classes.iter().take(PROMPT_TERMS) {
        out.push_str(&format!(
            "- {} <{}>\n",
            label(&class.labels, &class.iri),
            class.iri
        ));
        listed += 1;
        if let Ok(scaffold) = crate::extract_scaffold::build_scaffold(graph, &class.iri) {
            let mut seen = std::collections::BTreeSet::new();
            for p in scaffold.property_schema {
                if seen.insert(p.property_iri.clone()) {
                    out.push_str(&format!(
                        "  - has {} <{}>{}\n",
                        p.property_label
                            .as_deref()
                            .unwrap_or(super::names::local_name(&p.property_iri)),
                        p.property_iri,
                        if p.required { ", required" } else { "" }
                    ));
                }
            }
        }
    }
    out.push_str("\nProperties:\n");
    for (p, kind) in onto
        .properties
        .iter()
        .take(PROMPT_TERMS.saturating_sub(listed).max(1))
    {
        let takes = match kind {
            PropertyKind::Object => " (object_kind entity)",
            PropertyKind::Datatype => " (object_kind value)",
            PropertyKind::Either => "",
        };
        out.push_str(&format!(
            "- {} <{}>{takes}\n",
            label(&p.labels, &p.iri),
            p.iri
        ));
    }
    let total = onto.classes.len() + onto.properties.len();
    if total > PROMPT_TERMS {
        out.push_str(&format!("\nThe ontology has {total} terms and {PROMPT_TERMS} are listed; any of its terms is accepted.\n"));
    }
    out
}

/// The terms already in use, for the extractor to reuse: at most
/// [`PROMPT_TERMS`] of them, the most used first. Empty when there are none.
pub fn terms_section(terms: &Terms) -> String {
    let (ps, es) = terms.listed();
    if ps.is_empty() && es.is_empty() {
        return String::new();
    }
    let q = |s: &str| serde_json::to_string(s).unwrap_or_else(|_| format!("\"{s}\""));
    let mut out = String::from(
        "\n\nTerms already in use. When a fact means the same as one of these, write it with the term exactly as listed here, not with a new wording or another spelling of the name.\n",
    );
    if !ps.is_empty() {
        out.push_str("\nPredicates:\n");
        for p in &ps {
            out.push_str(&format!(
                "- {} (object_kind {})\n",
                q(&p.label),
                p.kind().words()
            ));
        }
    }
    if !es.is_empty() {
        out.push_str("\nNames:\n");
        for e in &es {
            let types: Vec<&str> = e.types.iter().map(String::as_str).collect();
            if types.is_empty() {
                out.push_str(&format!("- {}\n", q(&e.name())));
            } else {
                out.push_str(&format!("- {} ({})\n", q(&e.name()), types.join(", ")));
            }
        }
    }
    let listed = ps.len() + es.len();
    if listed < terms.total() {
        out.push_str(&format!(
            "\n{} terms are in use and the {listed} most used are listed.\n",
            terms.total()
        ));
    }
    out
}

/// What `onto_documents_read` adds to the instructions, with the terms in
/// use in a field of their own.
pub const TERMS_IN_USE: &str = "\n\nterms_in_use lists the predicates and names already in the store. When a fact means the same as one of them, write it with that term exactly as listed, not with a new wording or another spelling of the name.";

/// The passage as the extractor is given it.
pub fn passage(document_name: &str, chunk: &Chunk) -> String {
    let page = chunk
        .page
        .map(|p| format!(", page {p}"))
        .unwrap_or_default();
    format!("Passage from {document_name}{page}:\n\n{}", chunk.text)
}

/// The JSON Schema of the reply.
pub fn fact_schema() -> Value {
    let s = json!({"type": "string", "minLength": 1});
    json!({
        "type": "object",
        "required": ["facts"],
        "properties": {"facts": {"type": "array", "items": {
            "type": "object",
            "required": ["subject", "subject_type", "predicate", "object", "object_kind", "single_valued", "quote"],
            "properties": {
                "subject": s, "subject_type": s, "predicate": s, "object": s,
                "object_kind": {"enum": ["entity", "value"]},
                "object_type": s,
                "single_valued": {"type": "boolean"},
                "quote": s,
            }
        }}}
    })
}

/// The facts in a reply: code fences dropped, and the first JSON object (or
/// array) in what is left read leniently. An object without a `facts` array is
/// an error, which the caller can feed back once.
pub fn parse_reply(reply: &str) -> Result<Vec<Value>, String> {
    match first_json(reply)? {
        Value::Array(facts) => Ok(facts),
        Value::Object(mut o) => match o.remove("facts") {
            Some(Value::Array(facts)) => Ok(facts),
            _ => Err("the reply has no \"facts\" array".to_string()),
        },
        _ => Err("the reply holds no JSON object".to_string()),
    }
}

/// The first JSON object or array in a reply, code fences dropped, read
/// leniently.
pub fn first_json(reply: &str) -> Result<Value, String> {
    let text = strip_fences(reply);
    if text.trim().is_empty() {
        return Err("the reply was empty".to_string());
    }
    let start = text
        .find(['{', '['])
        .ok_or("the reply holds no JSON object")?;
    let json = balanced(&text[start..]).ok_or("the reply's JSON object is not closed")?;
    serde_json::from_str(json).map_err(|e| format!("the reply is not valid JSON: {e}"))
}

fn strip_fences(reply: &str) -> String {
    let Some(open) = reply.find("```") else {
        return reply.to_string();
    };
    let after = &reply[open + 3..];
    let body = after
        .split_once('\n')
        .map(|(_, rest)| rest)
        .unwrap_or(after);
    body.split("```").next().unwrap_or(body).to_string()
}

/// The prefix of `s` that is one balanced JSON value starting at its first
/// character, strings and escapes respected.
fn balanced(s: &str) -> Option<&str> {
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escaped = false;
    for (i, c) in s.char_indices() {
        if in_string {
            match (escaped, c) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '{' | '[' => depth += 1,
            '}' | ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&s[..i + 1]);
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reply_is_read_through_fences_and_prose() {
        let r = "Here you go:\n```json\n{\"facts\": [{\"subject\": \"a } b\"}]}\n```\nDone.";
        assert_eq!(parse_reply(r).unwrap().len(), 1);
        assert_eq!(parse_reply("{\"facts\": []} trailing {").unwrap().len(), 0);
        assert_eq!(parse_reply("[{\"subject\": \"x\"}]").unwrap().len(), 1);
        assert!(parse_reply("").is_err());
        assert!(
            parse_reply("{\"items\": []}")
                .unwrap_err()
                .contains("facts")
        );
        assert!(
            parse_reply("{\"facts\": [")
                .unwrap_err()
                .contains("not closed")
        );
    }
}
