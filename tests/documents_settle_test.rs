// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Settling the terms of a reading: the gate on the settling reply, rule by
//! rule; each merge applied to the canonical IRI and recorded with the
//! wording the document used; inverses stored turned round; a name with a
//! legal form and without one read as one entity; and merges going with the
//! last fact that rests on them.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use open_ontologies::documents::gates;
use open_ontologies::documents::names::{entity_iri, entity_key, lower_camel, terms_namespace};
use open_ontologies::documents::normalise::normalise;
use open_ontologies::documents::resolve::ChunkCache;
use open_ontologies::documents::session;
use open_ontologies::documents::settle::{
    self, AMBIGUOUS, BASIS_EXTRACTOR, BASIS_LEGAL_FORM, BOTH_KINDS, CANONICAL_INVERSE,
    CANONICAL_NOT_MEMBER, EntityEntry, Gated, IN_TWO_GROUPS, INVERSE_NEEDS_ENTITIES, KINDS_DIFFER,
    NOT_SENT, NOT_THE_FORM, ONTOLOGY_FIXES_PREDICATES, PredicateEntry, Request, Resolver,
    STORED_RENAMED, Taken, Terms,
};
use open_ontologies::documents::store;
use open_ontologies::documents::vocab::Vocabulary;
use open_ontologies::documents::{DEFAULT_BASE, extract, store_report};
use open_ontologies::graph::{GraphStore, SOURCES_GRAPH};
use serde_json::{Value, json};

const BASE: &str = DEFAULT_BASE;
const OOP: &str = "https://open-ontologies.org/provenance#";

fn ns() -> String {
    terms_namespace(BASE)
}

fn write(dir: &Path, name: &str, text: &str) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, text).unwrap();
    p
}

fn entity(s: &str, st: &str, p: &str, o: &str, ot: &str, single: bool, quote: &str) -> Value {
    json!({"subject": s, "subject_type": st, "predicate": p, "object": o, "object_kind": "entity",
           "object_type": ot, "single_valued": single, "quote": quote})
}

fn value(s: &str, st: &str, p: &str, o: &str, single: bool, quote: &str) -> Value {
    json!({"subject": s, "subject_type": st, "predicate": p, "object": o, "object_kind": "value",
           "single_valued": single, "quote": quote})
}

fn ask(graph: &Arc<GraphStore>, pattern: &str) -> bool {
    rows(graph, pattern) > 0
}

fn rows(graph: &Arc<GraphStore>, pattern: &str) -> usize {
    let q = format!("SELECT * WHERE {{ {pattern} }}");
    let v: Value = serde_json::from_str(&graph.sparql_select(&q).unwrap()).unwrap();
    v["results"].as_array().unwrap().len()
}

/// Read each document's first chunk with `facts` as the extractor's reply,
/// the way the command line does: every reply first, then the settling
/// reply through the gate, then the facts into the store.
fn read_settled(
    graph: &Arc<GraphStore>,
    docs: &[(&Path, Vec<Value>)],
    reply: Option<&str>,
) -> Gated {
    let cache = ChunkCache::new();
    let vocab = Vocabulary::load(graph, &ns()).unwrap();
    let mut terms = Terms::from_store(graph).unwrap();
    let mut opened = Vec::new();
    for (p, facts) in docs {
        let o = session::open(graph, &cache, p).unwrap();
        let n = normalise(&o.extracted.chunks[0].text);
        for raw in facts {
            if let Ok(acc) = gates::check(raw, &n, &vocab, BASE) {
                terms.add(&acc);
            }
        }
        opened.push(o);
    }
    let mut gated = Gated::default();
    if let Some(reply) = reply {
        let mut taken = Taken::default();
        let only = matches!(vocab, Vocabulary::Ontology(_));
        for r in settle::requests(&terms, only) {
            gated.extend(settle::gate(reply, &r, &mut taken));
        }
    }
    let resolver = Resolver::build(BASE, &terms, &gated);
    for (o, (_, facts)) in opened.iter().zip(docs) {
        store::add_chunk_settled(
            graph,
            &vocab,
            BASE,
            &o.record,
            &o.extracted.chunks[0],
            facts,
            &resolver,
        )
        .unwrap();
    }
    gated
}

fn pred(label: &str, entity_facts: usize, value_facts: usize, stored: bool) -> PredicateEntry {
    PredicateEntry {
        iri: format!("{}{}", ns(), lower_camel(label)),
        label: label.to_string(),
        entity_facts,
        value_facts,
        example: None,
        stored,
    }
}

fn ent(name: &str, stored: bool) -> EntityEntry {
    EntityEntry {
        key: entity_key(name),
        stored_iris: if stored {
            [entity_iri(BASE, name).unwrap()].into()
        } else {
            Default::default()
        },
        names: [name.to_string()].into(),
        types: ["Company".to_string()].into(),
        facts: 1,
    }
}

/// A settling request with a term for every rule.
fn request() -> Request {
    let mut upper = pred("CEO", 1, 0, false);
    upper.iri = format!("{}chiefExecutiveOfficer", ns());
    Request {
        new_predicates: vec![
            pred("chief executive", 1, 0, false),
            pred("named chief executive", 1, 0, false),
            pred("chief executive of", 1, 0, false),
            pred("founding year", 0, 1, false),
            pred("year founded", 0, 1, false),
            pred("headcount", 1, 1, false),
            pred("ceo", 1, 0, false),
            upper,
        ],
        stored_predicates: vec![
            pred("head office", 1, 0, true),
            pred("based in", 1, 0, true),
        ],
        new_entities: vec![
            ent("Mara Ellison", false),
            ent("Dr Mara Ellison", false),
            ent("Tobias Renn", false),
        ],
        stored_entities: vec![
            ent("Brindlewick Instruments Ltd", true),
            ent("Velloran Optics Ltd", true),
        ],
        entities_only: false,
    }
}

fn iri(label: &str) -> String {
    format!("{}{}", ns(), lower_camel(label))
}

fn gate(reply: Value) -> Gated {
    settle::gate(&reply.to_string(), &request(), &mut Taken::default())
}

#[test]
fn the_gate_accepts_groups_of_the_terms_sent_and_reads_members_leniently() {
    let g = gate(json!({
        "relations": [
            {"canonical": "chief executive", "members": [
                {"term": "chief executive"},
                "Named Chief Executive",
                {"term": "chiefExecutiveOf", "inverse": "true"}
            ]},
            {"canonical": "founding year", "members": ["founding year", {"term": "year founded", "inverse": false}]},
            {"canonical": "based in", "members": ["based in", "based in"]}
        ],
        "entities": [{"canonical": "Mara Ellison", "members": ["Mara Ellison", "Dr Mara Ellison"]}]
    }));
    assert!(g.refused.is_empty(), "{:?}", g.refused);
    assert!(g.unreadable.is_empty());
    // A group of one term settles nothing and is no error.
    assert_eq!(g.relations.len(), 2);
    assert_eq!(g.relations[0].canonical, iri("chief executive"));
    assert_eq!(g.relations[0].label, "chief executive");
    assert_eq!(
        g.relations[0].members,
        vec![
            (iri("named chief executive"), false),
            (iri("chief executive of"), true)
        ]
    );
    assert_eq!(g.relations[1].members, vec![(iri("year founded"), false)]);
    assert_eq!(g.entities.len(), 1);
    assert_eq!(g.entities[0].canonical, "mara ellison");
    assert_eq!(g.entities[0].members, vec!["dr mara ellison".to_string()]);
}

#[test]
fn a_reply_that_cannot_be_read_settles_nothing_and_says_why() {
    for (reply, why) in [
        ("", "the reply was empty"),
        (
            "These all look different to me.",
            "the reply holds no JSON object",
        ),
        ("[1, 2]", "the reply is not a JSON object"),
        (r#"{"facts": []}"#, "no \"relations\" or \"entities\" list"),
        (
            r#"{"relations": {"canonical": "x"}}"#,
            "\"relations\" in the reply is not a list",
        ),
        (
            r#"{"relations": [], "entities": "none"}"#,
            "\"entities\" in the reply is not a list",
        ),
        ("{\"relations\": [", "not closed"),
    ] {
        let g = settle::gate(reply, &request(), &mut Taken::default());
        assert!(g.relations.is_empty() && g.entities.is_empty(), "{reply}");
        assert!(g.refused.is_empty(), "{reply}");
        assert_eq!(g.unreadable.len(), 1, "{reply}");
        assert!(
            g.unreadable[0].contains(why),
            "{reply}: {}",
            g.unreadable[0]
        );
    }
    // Empty lists are an answer, not an unreadable one.
    let g = settle::gate(
        "```json\n{\"relations\": [], \"entities\": []}\n```",
        &request(),
        &mut Taken::default(),
    );
    assert!(g.unreadable.is_empty() && g.refused.is_empty());
}

/// The reason the gate gives for the one group in `group`, sent with a group
/// it accepts, which must stand.
fn refused(kind: &str, group: Value) -> String {
    let good = json!({"canonical": "head office", "members": ["head office", "chief executive"]});
    let reply = if kind == "relations" {
        json!({"relations": [good, group], "entities": []})
    } else {
        json!({"relations": [good], "entities": [group]})
    };
    let g = gate(reply);
    assert_eq!(
        g.relations.len(),
        1,
        "the good group must stand: {:?}",
        g.refused
    );
    assert_eq!(g.refused.len(), 1, "{:?}", g);
    g.refused[0].reason.clone()
}

#[test]
fn every_rule_of_the_gate_refuses_the_group_that_breaks_it_and_only_that_one() {
    let r = |members: Value, canonical: &str| json!({"canonical": canonical, "members": members});
    let cases: Vec<(&str, Value, String)> = vec![
        (
            "relations",
            r(
                json!(["named chief executive", "boss"]),
                "named chief executive",
            ),
            format!("\"boss\" {NOT_SENT}"),
        ),
        (
            "relations",
            r(
                json!(["named chief executive", "ceo"]),
                "named chief executive",
            ),
            format!("\"ceo\" {AMBIGUOUS}"),
        ),
        (
            "relations",
            r(
                json!(["named chief executive", "chief executive of"]),
                "founding year",
            ),
            CANONICAL_NOT_MEMBER.to_string(),
        ),
        (
            "relations",
            r(
                json!([{"term": "named chief executive", "inverse": true}, "chief executive of"]),
                "named chief executive",
            ),
            CANONICAL_INVERSE.to_string(),
        ),
        (
            "relations",
            r(
                json!(["named chief executive", "founding year"]),
                "named chief executive",
            ),
            KINDS_DIFFER.to_string(),
        ),
        (
            "relations",
            r(
                json!(["named chief executive", "headcount"]),
                "named chief executive",
            ),
            format!("\"headcount\" {BOTH_KINDS}"),
        ),
        (
            "relations",
            r(
                json!(["founding year", {"term": "year founded", "inverse": true}]),
                "founding year",
            ),
            INVERSE_NEEDS_ENTITIES.to_string(),
        ),
        (
            "relations",
            r(
                json!(["named chief executive", "based in"]),
                "named chief executive",
            ),
            format!("\"based in\" {STORED_RENAMED}"),
        ),
        (
            "relations",
            r(
                json!(["named chief executive", "chief executive"]),
                "named chief executive",
            ),
            format!("\"chief executive\" {IN_TWO_GROUPS}"),
        ),
        (
            "relations",
            json!({"canonical": 3, "members": ["chief executive of"]}),
            NOT_THE_FORM.to_string(),
        ),
        (
            "relations",
            json!({"canonical": "chief executive of", "members": "chief executive of"}),
            NOT_THE_FORM.to_string(),
        ),
        (
            "relations",
            r(json!(["chief executive of", 7]), "chief executive of"),
            NOT_THE_FORM.to_string(),
        ),
        (
            "relations",
            r(
                json!(["chief executive of", {"term": "named chief executive", "inverse": 1}]),
                "chief executive of",
            ),
            NOT_THE_FORM.to_string(),
        ),
        (
            "entities",
            r(json!(["Mara Ellison", "M. Ellison"]), "Mara Ellison"),
            format!("\"M. Ellison\" {NOT_SENT}"),
        ),
        (
            "entities",
            r(json!(["Mara Ellison", "Dr Mara Ellison"]), "Tobias Renn"),
            CANONICAL_NOT_MEMBER.to_string(),
        ),
        (
            "entities",
            r(json!(["Tobias Renn", "Velloran Optics Ltd"]), "Tobias Renn"),
            format!("\"Velloran Optics Ltd\" {STORED_RENAMED}"),
        ),
    ];
    for (kind, group, reason) in cases {
        let got = refused(kind, group.clone());
        assert!(
            got.starts_with(&reason),
            "{group}: got {got:?}, want {reason:?}"
        );
    }
}

#[test]
fn two_groups_may_share_a_canonical_term_but_no_term_is_read_as_two() {
    let mut taken = Taken::default();
    let r = request();
    let first = settle::gate(
        &json!({"entities": [{"canonical": "Brindlewick Instruments Ltd", "members": ["Brindlewick Instruments Ltd", "Mara Ellison"]}]}).to_string(),
        &r,
        &mut taken,
    );
    assert_eq!(first.entities.len(), 1, "{:?}", first.refused);
    // A second reply, as a later batch sends, may read another name as the
    // same stored entity.
    let second = settle::gate(
        &json!({"entities": [
            {"canonical": "Brindlewick Instruments Ltd", "members": ["Brindlewick Instruments Ltd", "Tobias Renn"]},
            {"canonical": "Dr Mara Ellison", "members": ["Dr Mara Ellison", "Mara Ellison"]},
            {"canonical": "Mara Ellison", "members": ["Mara Ellison", "Dr Mara Ellison"]}
        ]})
        .to_string(),
        &r,
        &mut taken,
    );
    assert_eq!(second.entities.len(), 1, "{:?}", second.refused);
    assert_eq!(second.refused.len(), 2);
    assert!(
        second.refused[0].reason.ends_with(IN_TWO_GROUPS),
        "a term already read as another is not read as a third: {:?}",
        second.refused
    );
    assert!(
        second.refused[1].reason.ends_with(IN_TWO_GROUPS),
        "a term already read as another is not a canonical term: {:?}",
        second.refused
    );
    // A term others are read as is not then read as another.
    let third = settle::gate(
        &json!({"relations": [
            {"canonical": "chief executive", "members": ["chief executive", "named chief executive"]},
            {"canonical": "chief executive of", "members": ["chief executive of", {"term": "chief executive", "inverse": true}]}
        ]})
        .to_string(),
        &r,
        &mut taken,
    );
    assert_eq!(third.relations.len(), 1, "{:?}", third.refused);
    assert_eq!(third.relations[0].label, "chief executive");
    assert_eq!(third.refused.len(), 1);
    assert_eq!(
        third.refused[0].reason,
        format!("\"chief executive\" {IN_TWO_GROUPS}")
    );
}

#[test]
fn with_an_ontology_only_names_are_asked_about_and_relation_groups_are_refused() {
    let mut r = request();
    r.entities_only = true;
    let g = settle::gate(
        &json!({
            "relations": [{"canonical": "chief executive", "members": ["chief executive", "named chief executive"]}],
            "entities": [{"canonical": "Mara Ellison", "members": ["Mara Ellison", "Dr Mara Ellison"]}]
        })
        .to_string(),
        &r,
        &mut Taken::default(),
    );
    assert!(g.relations.is_empty());
    assert_eq!(g.refused.len(), 1);
    assert_eq!(g.refused[0].reason, ONTOLOGY_FIXES_PREDICATES);
    assert_eq!(g.entities.len(), 1);

    // The requests built for an ontology send no predicates and say so.
    let mut terms = Terms::default();
    for p in r.new_predicates.iter().chain(&r.stored_predicates) {
        terms.predicates.insert(p.iri.clone(), p.clone());
    }
    for e in r.new_entities.iter().chain(&r.stored_entities) {
        terms.entities.insert(e.key.clone(), e.clone());
    }
    let requests = settle::requests(&terms, true);
    assert_eq!(requests.len(), 1);
    assert!(requests[0].new_predicates.is_empty());
    assert!(requests[0].stored_predicates.is_empty());
    let message = settle::message(&requests[0]);
    assert!(
        message.starts_with("The predicates are fixed by an ontology"),
        "{message}"
    );
    assert!(!message.contains("chief executive"), "{message}");
    assert!(
        message.contains("\"Dr Mara Ellison\" (Company)"),
        "{message}"
    );
    let open = settle::message(&settle::requests(&terms, false)[0]);
    assert!(
        open.contains("- \"named chief executive\" (object: entity)"),
        "{open}"
    );
    assert!(
        open.contains("\nPredicates already in the store:\n"),
        "{open}"
    );
    assert!(
        open.contains("- \"head office\" (object: entity)\n"),
        "{open}"
    );
}

#[test]
fn an_inverse_is_stored_turned_round_under_the_canonical_predicate_with_its_wording_kept() {
    let dir = tempfile::tempdir().unwrap();
    let a = write(
        dir.path(),
        "a.txt",
        "Ada Quill is the chief executive of Brindle Works Ltd.",
    );
    let b = write(
        dir.path(),
        "b.txt",
        "Brindle Works Ltd named Bram Oake chief executive.",
    );
    let g = Arc::new(GraphStore::new());
    let gated = read_settled(
        &g,
        &[
            (
                &a,
                vec![entity(
                    "Ada Quill",
                    "Person",
                    "chief executive of",
                    "Brindle Works Ltd",
                    "Company",
                    true,
                    "Ada Quill is the chief executive of Brindle Works Ltd.",
                )],
            ),
            (
                &b,
                vec![entity(
                    "Brindle Works Ltd",
                    "Company",
                    "chief executive",
                    "Bram Oake",
                    "Person",
                    true,
                    "Brindle Works Ltd named Bram Oake chief executive.",
                )],
            ),
        ],
        Some(
            r#"{"relations": [{"canonical": "chief executive", "members": [{"term": "chief executive"}, {"term": "chief executive of", "inverse": true}]}], "entities": []}"#,
        ),
    );
    assert_eq!(gated.relations.len(), 1, "{gated:?}");
    let ns = ns();
    // The fact is stored from the company's side, under the canonical term,
    // and the other wording is gone from the default graph.
    assert!(ask(
        &g,
        &format!("<{BASE}brindle-works-ltd> <{ns}chiefExecutive> <{BASE}ada-quill>")
    ));
    assert!(!ask(&g, &format!("?s <{ns}chiefExecutiveOf> ?o")));
    assert!(!ask(&g, &format!("<{ns}chiefExecutiveOf> ?p ?o")));
    assert_eq!(
        rows(
            &g,
            &format!("<{ns}chiefExecutive> <http://www.w3.org/2000/01/rdf-schema#label> ?l")
        ),
        1,
        "the canonical term keeps one label"
    );
    // Its source keeps the document's wording and says it was turned round.
    assert!(ask(
        &g,
        &format!(
            "GRAPH <{SOURCES_GRAPH}> {{ ?n <http://www.w3.org/1999/02/22-rdf-syntax-ns#subject> <{BASE}brindle-works-ltd> ;
               <http://www.w3.org/1999/02/22-rdf-syntax-ns#object> <{BASE}ada-quill> ;
               <{OOP}predicateText> \"chief executive of\" ; <{OOP}subjectText> \"Ada Quill\" ;
               <{OOP}inverse> true ; <{OOP}settledBy> ?m .
               ?m a <{OOP}Merge> ; <{OOP}kind> \"relation\" ; <{OOP}term> \"chief executive of\" ;
               <{OOP}canonicalText> \"chief executive\" ; <{OOP}canonical> <{ns}chiefExecutive> ;
               <{OOP}termIri> <{ns}chiefExecutiveOf> ; <{OOP}inverse> true ;
               <{OOP}basis> \"{BASIS_EXTRACTOR}\" }}"
        )
    ));
    // It records minting the canonical term, not the wording it replaced.
    assert!(ask(
        &g,
        &format!(
            "GRAPH <{SOURCES_GRAPH}> {{ ?n <{OOP}predicateText> \"chief executive of\" ; <{OOP}mints> <{ns}chiefExecutive> }}"
        )
    ));
    assert!(!ask(
        &g,
        &format!("GRAPH <{SOURCES_GRAPH}> {{ ?n <{OOP}mints> <{ns}chiefExecutiveOf> }}")
    ));
    // The contradiction is found, oriented, and names the merge.
    let cs = store::conflicts(&g).unwrap();
    assert_eq!(cs.len(), 1, "{cs:?}");
    assert_eq!(cs[0].subject, "Brindle Works Ltd");
    assert_eq!(cs[0].predicate, "chief executive");
    let values: Vec<&str> = cs[0].values.iter().map(|v| v.value.as_str()).collect();
    assert_eq!(values, ["Ada Quill", "Bram Oake"]);
    assert_eq!(cs[0].rests_on.len(), 1);
    assert_eq!(cs[0].rests_on[0].term, "chief executive of");
    assert!(cs[0].rests_on[0].inverse);
    let report = store_report(&g).unwrap();
    let summary = report["summary"].as_str().unwrap();
    assert!(
        summary.starts_with(
            "Treated 2 wordings as the same relation, listed below. Read 2 documents in 2 chunks."
        ),
        "{summary}"
    );
    assert!(
        summary.ends_with("Found 1 contradiction: Brindle Works Ltd's chief executive is Ada Quill (a.txt) and Bram Oake (b.txt)."),
        "{summary}"
    );
    assert_eq!(report["settled"][0]["facts"], 1);
    assert_eq!(report["settled"][0]["canonical"], "chief executive");
    assert_eq!(report["predicates"][0]["predicate"], "chief executive");
    assert_eq!(report["predicates"][0]["facts"], 2);
}

#[test]
fn a_relation_merge_compares_facts_worded_differently_and_agreement_stays_agreement() {
    let dir = tempfile::tempdir().unwrap();
    let a = write(
        dir.path(),
        "a.txt",
        "Calder Mills was founded in 1911. It is based in Lowmarsh.",
    );
    let b = write(
        dir.path(),
        "b.txt",
        "Calder Mills was established in 1911. Its head office is in Tarnby.",
    );
    let g = Arc::new(GraphStore::new());
    read_settled(
        &g,
        &[
            (
                &a,
                vec![
                    value(
                        "Calder Mills",
                        "Company",
                        "founded in",
                        "1911",
                        true,
                        "Calder Mills was founded in 1911.",
                    ),
                    entity(
                        "Calder Mills",
                        "Company",
                        "based in",
                        "Lowmarsh",
                        "Place",
                        true,
                        "It is based in Lowmarsh.",
                    ),
                ],
            ),
            (
                &b,
                vec![
                    value(
                        "Calder Mills",
                        "Company",
                        "established in",
                        "1911",
                        true,
                        "Calder Mills was established in 1911.",
                    ),
                    entity(
                        "Calder Mills",
                        "Company",
                        "head office",
                        "Tarnby",
                        "Place",
                        true,
                        "Its head office is in Tarnby.",
                    ),
                ],
            ),
        ],
        Some(
            r#"{"relations": [{"canonical": "founded in", "members": ["founded in", "established in"]}, {"canonical": "based in", "members": ["based in", "head office"]}]}"#,
        ),
    );
    let cs = store::conflicts(&g).unwrap();
    assert_eq!(
        cs.len(),
        1,
        "the same year worded two ways is not a contradiction: {cs:?}"
    );
    assert_eq!(cs[0].predicate, "based in");
    assert_eq!(cs[0].rests_on.len(), 1);
    assert_eq!(cs[0].rests_on[0].term, "head office");
    assert!(!cs[0].rests_on[0].inverse);
    let ns = ns();
    assert_eq!(
        rows(&g, &format!("<{BASE}calder-mills> <{ns}foundedIn> ?y")),
        1
    );
    assert!(!ask(&g, &format!("?s <{ns}establishedIn> ?o")));
}

#[test]
fn a_name_with_a_legal_form_and_the_same_name_without_one_are_one_entity() {
    // One document at a time, as an agent over MCP adds them: the name read
    // first keeps its IRI, and the later one goes under it.
    let dir = tempfile::tempdir().unwrap();
    let a = write(dir.path(), "a.txt", "Brindle Works was founded in 1911.");
    let b = write(
        dir.path(),
        "b.txt",
        "Brindle Works Ltd. was founded in 1912.",
    );
    let g = Arc::new(GraphStore::new());
    let cache = ChunkCache::new();
    let vocab = Vocabulary::load(&g, &ns()).unwrap();
    for (p, name, year, quote) in [
        (
            &a,
            "Brindle Works",
            "1911",
            "Brindle Works was founded in 1911.",
        ),
        (
            &b,
            "Brindle Works Ltd.",
            "1912",
            "Brindle Works Ltd. was founded in 1912.",
        ),
    ] {
        let o = session::open(&g, &cache, p).unwrap();
        store::add_chunk(
            &g,
            &vocab,
            BASE,
            &o.record,
            &o.extracted.chunks[0],
            &[value(name, "Company", "founded in", year, true, quote)],
        )
        .unwrap();
    }
    let ns = ns();
    assert_eq!(
        rows(&g, &format!("<{BASE}brindle-works> <{ns}foundedIn> ?y")),
        2
    );
    assert!(!ask(&g, &format!("<{BASE}brindle-works-ltd> ?p ?o")));
    assert_eq!(
        rows(
            &g,
            &format!("<{BASE}brindle-works> <http://www.w3.org/2000/01/rdf-schema#label> ?l")
        ),
        2,
        "every surface form is kept"
    );
    let cs = store::conflicts(&g).unwrap();
    assert_eq!(cs.len(), 1);
    assert_eq!(cs[0].subject, "Brindle Works");
    assert_eq!(cs[0].rests_on.len(), 1);
    let m = &cs[0].rests_on[0];
    assert_eq!(
        (
            m.kind.as_str(),
            m.term.as_str(),
            m.canonical.as_str(),
            m.basis.as_str(),
            m.inverse
        ),
        (
            "entity",
            "Brindle Works Ltd.",
            "Brindle Works",
            BASIS_LEGAL_FORM,
            false
        )
    );
    assert_eq!(m.term_iri, format!("{BASE}brindle-works-ltd"));
    assert_eq!(m.canonical_iri, format!("{BASE}brindle-works"));
    let summary = store_report(&g).unwrap()["summary"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        summary.starts_with("Treated 2 names as the same entity, listed below."),
        "{summary}"
    );
}

#[test]
fn in_one_reading_a_name_settles_on_its_form_with_a_legal_form_in_either_order() {
    for order in [[0, 1], [1, 0]] {
        let dir = tempfile::tempdir().unwrap();
        let docs = [
            (
                write(
                    dir.path(),
                    "a.txt",
                    "Pellingham Freight carries cargo for Quenby Agritech.",
                ),
                entity(
                    "Pellingham Freight",
                    "Company",
                    "carries cargo for",
                    "Quenby Agritech",
                    "Company",
                    false,
                    "Pellingham Freight carries cargo for Quenby Agritech.",
                ),
            ),
            (
                write(
                    dir.path(),
                    "b.txt",
                    "Pellingham Freight LLP carries cargo for Quenby Agritech Limited.",
                ),
                entity(
                    "Pellingham Freight LLP",
                    "Company",
                    "carries cargo for",
                    "Quenby Agritech Limited",
                    "Company",
                    false,
                    "Pellingham Freight LLP carries cargo for Quenby Agritech Limited.",
                ),
            ),
        ];
        let g = Arc::new(GraphStore::new());
        let list: Vec<(&Path, Vec<Value>)> = order
            .iter()
            .map(|&i| (docs[i].0.as_path(), vec![docs[i].1.clone()]))
            .collect();
        read_settled(&g, &list, None);
        let ns = ns();
        assert_eq!(
            rows(
                &g,
                &format!(
                    "<{BASE}pellingham-freight-llp> <{ns}carriesCargoFor> <{BASE}quenby-agritech-limited>"
                )
            ),
            1,
            "{order:?}"
        );
        assert!(
            !ask(&g, &format!("<{BASE}pellingham-freight> ?p ?o")),
            "{order:?}"
        );
        assert!(
            store::conflicts(&g).unwrap().is_empty(),
            "several values of a list are not a contradiction"
        );
        let settled = store::settled(&g).unwrap();
        let terms: Vec<(&str, &str)> = settled
            .iter()
            .map(|s| (s.merge.term.as_str(), s.merge.canonical.as_str()))
            .collect();
        assert_eq!(
            terms,
            [
                ("Pellingham Freight", "Pellingham Freight LLP"),
                ("Quenby Agritech", "Quenby Agritech Limited")
            ],
            "{order:?}"
        );
    }
}

#[test]
fn an_entity_group_puts_both_names_under_the_canonical_one() {
    let dir = tempfile::tempdir().unwrap();
    let a = write(
        dir.path(),
        "a.txt",
        "Dr Ada Quill chairs the board of Brindle Works Ltd.",
    );
    let b = write(
        dir.path(),
        "b.txt",
        "The chair of Brindle Works Ltd is Ada Quill.",
    );
    let g = Arc::new(GraphStore::new());
    read_settled(
        &g,
        &[
            (
                &a,
                vec![entity(
                    "Brindle Works Ltd",
                    "Company",
                    "chair",
                    "Dr Ada Quill",
                    "Person",
                    true,
                    "Dr Ada Quill chairs the board of Brindle Works Ltd.",
                )],
            ),
            (
                &b,
                vec![entity(
                    "Brindle Works Ltd",
                    "Company",
                    "chair",
                    "Ada Quill",
                    "Person",
                    true,
                    "The chair of Brindle Works Ltd is Ada Quill.",
                )],
            ),
        ],
        Some(
            r#"{"relations": [], "entities": [{"canonical": "Ada Quill", "members": ["Ada Quill", "Dr Ada Quill"]}]}"#,
        ),
    );
    assert!(
        store::conflicts(&g).unwrap().is_empty(),
        "one person named two ways"
    );
    let ns = ns();
    assert_eq!(
        rows(&g, &format!("<{BASE}brindle-works-ltd> <{ns}chair> ?o")),
        1
    );
    let settled = store::settled(&g).unwrap();
    assert_eq!(settled.len(), 1);
    assert_eq!(settled[0].merge.basis, BASIS_EXTRACTOR);
    assert_eq!(settled[0].merge.term, "Dr Ada Quill");
    assert_eq!(settled[0].merge.canonical, "Ada Quill");
}

#[test]
fn a_false_merge_of_an_entity_valued_predicate_with_a_value_valued_one_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let a = write(dir.path(), "a.txt", "Calder Mills is based in Lowmarsh.");
    let b = write(dir.path(), "b.txt", "Calder Mills was founded in 1911.");
    let g = Arc::new(GraphStore::new());
    let gated = read_settled(
        &g,
        &[
            (
                &a,
                vec![entity(
                    "Calder Mills",
                    "Company",
                    "based in",
                    "Lowmarsh",
                    "Place",
                    true,
                    "Calder Mills is based in Lowmarsh.",
                )],
            ),
            (
                &b,
                vec![value(
                    "Calder Mills",
                    "Company",
                    "founded in",
                    "1911",
                    true,
                    "Calder Mills was founded in 1911.",
                )],
            ),
        ],
        Some(
            r#"{"relations": [{"canonical": "based in", "members": ["based in", "founded in"]}]}"#,
        ),
    );
    assert!(gated.relations.is_empty());
    assert_eq!(gated.refused.len(), 1);
    assert_eq!(gated.refused[0].reason, KINDS_DIFFER);
    assert_eq!(gated.refused[0].canonical, "based in");
    assert!(store::conflicts(&g).unwrap().is_empty());
    assert!(store::settled(&g).unwrap().is_empty());
    let ns = ns();
    assert!(ask(
        &g,
        &format!("<{BASE}calder-mills> <{ns}foundedIn> \"1911\"")
    ));
}

#[test]
fn a_merge_goes_when_the_last_fact_resting_on_it_goes() {
    let dir = tempfile::tempdir().unwrap();
    let a = write(dir.path(), "a.txt", "Calder Mills is based in Lowmarsh.");
    let b = write(dir.path(), "b.txt", "Its head office is in Tarnby.");
    let g = Arc::new(GraphStore::new());
    let reply =
        r#"{"relations": [{"canonical": "based in", "members": ["based in", "head office"]}]}"#;
    read_settled(
        &g,
        &[
            (
                &a,
                vec![entity(
                    "Calder Mills",
                    "Company",
                    "based in",
                    "Lowmarsh",
                    "Place",
                    true,
                    "Calder Mills is based in Lowmarsh.",
                )],
            ),
            (
                &b,
                vec![entity(
                    "Calder Mills",
                    "Company",
                    "head office",
                    "Tarnby",
                    "Place",
                    true,
                    "Its head office is in Tarnby.",
                )],
            ),
        ],
        Some(reply),
    );
    assert_eq!(store::settled(&g).unwrap().len(), 1);
    assert_eq!(store::conflicts(&g).unwrap().len(), 1);
    // The second document changes and says nothing any more.
    std::fs::write(&b, "Nothing to report.").unwrap();
    read_settled(&g, &[(&b, vec![])], Some(reply));
    assert!(store::settled(&g).unwrap().is_empty());
    assert!(!ask(
        &g,
        &format!("GRAPH <{SOURCES_GRAPH}> {{ ?m a <{OOP}Merge> }}")
    ));
    assert!(store::conflicts(&g).unwrap().is_empty());
}

#[test]
fn the_terms_in_use_are_listed_most_used_first_within_the_cap() {
    let dir = tempfile::tempdir().unwrap();
    let a = write(
        dir.path(),
        "a.txt",
        "Calder Mills is based in Lowmarsh. Calder Mills makes looms. Calder Mills makes shuttles.",
    );
    let g = Arc::new(GraphStore::new());
    read_settled(
        &g,
        &[(
            &a,
            vec![
                entity(
                    "Calder Mills",
                    "Company",
                    "based in",
                    "Lowmarsh",
                    "Place",
                    true,
                    "Calder Mills is based in Lowmarsh.",
                ),
                value(
                    "Calder Mills",
                    "Company",
                    "makes",
                    "looms",
                    false,
                    "Calder Mills makes looms.",
                ),
                value(
                    "Calder Mills",
                    "Company",
                    "makes",
                    "shuttles",
                    false,
                    "Calder Mills makes shuttles.",
                ),
            ],
        )],
        None,
    );
    let terms = Terms::from_store(&g).unwrap();
    let section = extract::terms_section(&terms);
    assert!(section.contains("Terms already in use."), "{section}");
    let makes = section.find("- \"makes\" (object_kind value)").unwrap();
    let based = section.find("- \"based in\" (object_kind entity)").unwrap();
    assert!(makes < based, "the most used first: {section}");
    assert!(
        section.contains("- \"Calder Mills\" (Company)"),
        "{section}"
    );
    assert!(section.contains("- \"Lowmarsh\" (Place)"), "{section}");
    let j = terms.to_json();
    assert_eq!(
        j["predicates"][0],
        json!({"predicate": "makes", "object_kind": "value", "facts": 2})
    );
    assert_eq!(j["entities"][0]["name"], "Calder Mills");
    assert!(j.get("note").is_none());
    assert_eq!(extract::terms_section(&Terms::default()), "");

    // More than the cap: the most used are listed and the count is given.
    let mut many = Terms::default();
    for i in 0..300 {
        let p = PredicateEntry {
            iri: format!("{}p{i}", ns()),
            label: format!("p{i}"),
            entity_facts: i,
            ..Default::default()
        };
        many.predicates.insert(p.iri.clone(), p);
        let e = EntityEntry {
            key: format!("e{i}"),
            names: [format!("E{i}")].into(),
            facts: i,
            ..Default::default()
        };
        many.entities.insert(e.key.clone(), e);
    }
    let (ps, es) = many.listed();
    assert_eq!(ps.len() + es.len(), extract::PROMPT_TERMS);
    assert_eq!(ps[0].label, "p299");
    assert_eq!(es[0].name(), "E299");
    assert_eq!(
        many.to_json()["note"],
        "600 terms are in use and the 400 most used are listed."
    );
    assert!(
        extract::terms_section(&many)
            .contains("600 terms are in use and the 400 most used are listed.")
    );
}
