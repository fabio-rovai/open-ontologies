// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! #454, second part: the OWL 2 RL equality rules.
//!
//! `eq-trans`, `eq-rep-s`, `eq-rep-p` and `eq-rep-o` were a recorded exclusion,
//! on the argument that the corpus held no `owl:sameAs` and the rules were
//! quadratic in a clique. A user's graph does hold it, and without the rules
//! `owl-rl` closed `a sameAs c, c sameAs b` without `a sameAs b`, carried no
//! statement across an identity, and so missed the `cax-dw` clash an identity
//! between members of two disjoint classes is. They are evaluated now, each
//! conclusion is a certificate line under its own W3C name, and the cost is
//! paid only by a graph that states an identity.

use open_ontologies::graph::GraphStore;
use open_ontologies::reason::{InferenceTarget, Reasoner, RULES_EVALUATED};
use std::sync::Arc;

const PREFIXES: &str = "@prefix ex: <http://example.org/> .\n\
                        @prefix owl: <http://www.w3.org/2002/07/owl#> .\n";
const EQ: [&str; 4] = ["eq-trans", "eq-rep-s", "eq-rep-p", "eq-rep-o"];

fn reason(ttl: &str, profile: &str, dir: Option<&std::path::Path>) -> (Arc<GraphStore>, serde_json::Value) {
    let g = Arc::new(GraphStore::new());
    g.load_turtle(&format!("{PREFIXES}{ttl}"), None).expect("fixture parses");
    let out = Reasoner::run_full(&g, profile, true, InferenceTarget::DefaultGraph, dir).expect("reason");
    (g.clone(), serde_json::from_str(&out).expect("json"))
}

fn holds(g: &GraphStore, s: &str, p: &str, o: &str) -> bool {
    g.sparql_select(&format!("ASK {{ {s} {p} {o} }}"))
        .unwrap()
        .contains("true")
}

const SAME: &str = "<http://www.w3.org/2002/07/owl#sameAs>";
const TYPE: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>";
fn ex(local: &str) -> String {
    format!("<http://example.org/{local}>")
}

#[test]
fn the_equality_rules_are_evaluated_under_owl_rl() {
    for rule in EQ {
        assert!(
            RULES_EVALUATED.iter().any(|&(r, p)| r == rule && p == "owl-rl"),
            "{rule} is not in the rule table under owl-rl"
        );
    }
    assert!(
        !RULES_EVALUATED.iter().any(|&(r, _)| r == "eq-ref"),
        "eq-ref stays out: it adds `x owl:sameAs x` for every term and nothing else"
    );
}

/// The issue's first case: the closure held the symmetric pairs and not the
/// transitive one.
#[test]
fn an_identity_is_transitive() {
    let (g, r) = reason("ex:a owl:sameAs ex:c . ex:c owl:sameAs ex:b .", "owl-rl", None);
    assert!(holds(&g, &ex("a"), SAME, &ex("b")), "{r}");
    assert!(holds(&g, &ex("b"), SAME, &ex("a")), "{r}");
}

/// Every statement about one name holds of the other, in each position.
#[test]
fn an_identity_carries_every_statement_across() {
    let (g, r) = reason(
        "ex:x a ex:A ; owl:sameAs ex:y . ex:y a ex:B .\n\
         ex:z ex:knows ex:x .\n\
         ex:p owl:sameAs ex:q . ex:s ex:p ex:o .",
        "owl-rl",
        None,
    );
    assert!(holds(&g, &ex("y"), TYPE, &ex("A")), "eq-rep-s: {r}");
    assert!(holds(&g, &ex("x"), TYPE, &ex("B")), "eq-rep-s, the other way: {r}");
    assert!(holds(&g, &ex("z"), &ex("knows"), &ex("y")), "eq-rep-o: {r}");
    assert!(holds(&g, &ex("s"), &ex("q"), &ex("o")), "eq-rep-p: {r}");
}

/// The issue's second case: an identity between members of two disjoint
/// classes is a contradiction, and it was not reported.
#[test]
fn a_disjointness_is_violated_through_an_identity() {
    let (_, r) = reason(
        "ex:A owl:disjointWith ex:B .\n\
         ex:x a ex:A ; owl:sameAs ex:y . ex:y a ex:B .",
        "owl-rl",
        None,
    );
    assert_eq!(r["inconsistency"]["found"], true, "{r}");
    assert!(r["inconsistency"]["by_rule"]["cax-dw"].as_u64().unwrap_or(0) >= 1, "{r}");
}

/// Each rule writes certificate lines under its own W3C name, with the
/// premises in the order the rule table states them.
#[test]
fn every_conclusion_is_a_certificate_line_under_its_own_name() {
    let dir = std::env::temp_dir().join(format!("oo-eq-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (_, r) = reason(
        "ex:a owl:sameAs ex:b . ex:b owl:sameAs ex:c .\n\
         ex:a a ex:A . ex:z ex:knows ex:a .\n\
         ex:p owl:sameAs ex:q . ex:s ex:p ex:o .",
        "owl-rl",
        Some(&dir),
    );
    let by_rule = r["certificate"]["by_rule"].as_object().expect("by_rule");
    for rule in EQ {
        assert!(by_rule.get(rule).and_then(|n| n.as_u64()).unwrap_or(0) > 0, "{rule}: {by_rule:?}");
    }
    let lines = std::fs::read_to_string(dir.join("derivations.tsv")).unwrap();
    let trans = lines
        .lines()
        .find(|l| l.starts_with("eq-trans\t"))
        .expect("an eq-trans line");
    let cols: Vec<&str> = trans.split('\t').collect();
    // rule, conclusion (3), then the two premises (3 each), in table order.
    assert_eq!(cols.len(), 1 + 3 + 6, "{trans}");
    assert_eq!(cols[2], SAME, "{trans}");
    assert_eq!((cols[4], cols[5], cols[6]), (cols[1], SAME, cols[6]), "{trans}");
    assert_eq!(cols[8], SAME, "{trans}");
    assert_eq!((cols[7], cols[9]), (cols[6], cols[3]), "the chain x=y, y=z gives x=z: {trans}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// What OWL 2 RL scopes out stays out: no statement is carried onto a literal
/// subject or a literal predicate, and no `x owl:sameAs x` is concluded.
#[test]
fn no_unwritable_and_no_reflexive_conclusion() {
    let (g, r) = reason(
        "ex:a owl:sameAs \"a literal\" . ex:a ex:p ex:o .\n\
         ex:q owl:sameAs \"a predicate\" . ex:s ex:q ex:o .\n\
         ex:m owl:sameAs ex:n .",
        "owl-rl",
        None,
    );
    assert!(holds(&g, &ex("s"), &ex("q"), &ex("o")));
    let reflexive = g
        .sparql_select("ASK { ?x <http://www.w3.org/2002/07/owl#sameAs> ?x }")
        .unwrap();
    assert!(!reflexive.contains("true"), "a reflexive identity was concluded: {r}");
    let literal_subjects = g
        .sparql_select("ASK { ?s ?p ?o FILTER(isLiteral(?s)) }")
        .unwrap();
    assert!(!literal_subjects.contains("true"), "{r}");
    assert!(
        r.get("skipped_unserialisable").is_none() || r["skipped_unserialisable"] == 0,
        "the guard is applied before a conclusion is formed, not by refusing it: {r}"
    );
}

/// The RDFS profile does not evaluate identity, and a graph with no identity
/// in it fires none of the four rules.
#[test]
fn the_rules_fire_only_under_owl_rl_and_only_on_an_identity() {
    let dir = std::env::temp_dir().join(format!("oo-eq-rdfs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (g, _) = reason("ex:a owl:sameAs ex:b . ex:a a ex:A .", "rdfs", Some(&dir));
    assert!(!holds(&g, &ex("b"), TYPE, &ex("A")));
    let _ = std::fs::remove_dir_all(&dir);

    let dir = std::env::temp_dir().join(format!("oo-eq-none-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (_, r) = reason("ex:a a ex:A . ex:A <http://www.w3.org/2000/01/rdf-schema#subClassOf> ex:B .", "owl-rl", Some(&dir));
    let by_rule = r["certificate"]["by_rule"].as_object().expect("by_rule");
    for rule in EQ {
        assert!(!by_rule.contains_key(rule), "{rule} fired with no owl:sameAs in the graph: {r}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The incremental path joins a delta against the closure and does not
/// evaluate identity, so it must not produce a different closure from the full
/// reasoner. A delta that states an identity, or a delta added to a store that
/// already holds one (the new statement would have to be carried across it),
/// is handed to the full reasoner instead.
#[test]
fn the_incremental_path_hands_an_identity_to_the_full_reasoner() {
    use open_ontologies::reason_incremental::IncrementalReasoner;
    let t = |s: &str, p: &str, o: &str| (s.to_string(), p.to_string(), o.to_string());

    assert!(IncrementalReasoner::applies_to(&[t(&ex("a"), SAME, &ex("b"))]).is_err());
    assert!(IncrementalReasoner::applies_to(&[t(&ex("a"), TYPE, &ex("A"))]).is_ok());

    let g = Arc::new(GraphStore::new());
    g.load_turtle(&format!("{PREFIXES}ex:a owl:sameAs ex:b ."), None).unwrap();
    let out: serde_json::Value = serde_json::from_str(
        &IncrementalReasoner::run(&g, &[t(&ex("a"), TYPE, &ex("A"))], false).unwrap(),
    )
    .unwrap();
    assert_eq!(out["incremental"], false, "{out}");
    assert!(out["reason"].as_str().unwrap_or("").contains("owl:sameAs"), "{out}");
}
