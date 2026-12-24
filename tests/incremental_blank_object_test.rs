// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The incremental reasoner when the object of a new edge is a blank node
//! (#562).
//!
//! Three rules put the object of their premise in subject position: `rdfs3`
//! (`:a :p _:b` and a range give `_:b a R`), `prp-symp` (`_:b :s :a`) and
//! `prp-inv1` / `prp-inv2` (`_:b :qi :a`). A literal cannot be a subject, so
//! the incremental path guarded the three with "the object is an IRI". That
//! also kept out blank nodes, which can be subjects, and the run still said
//! `complete: true` while the full reasoner concluded all three.
//!
//! Every test compares an incremental run with a full `onto_reason` over the
//! same final store, with and without recorded support, and fails on any
//! difference.

use open_ontologies::graph::GraphStore;
use open_ontologies::reason::{InferenceTarget, Reasoner, Spelled};
use open_ontologies::reason_incremental::IncrementalReasoner;
use open_ontologies::temporal::ScopeRequest;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::Arc;

const TYPE: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>";
const RANGE: &str = "<http://www.w3.org/2000/01/rdf-schema#range>";
const DOMAIN: &str = "<http://www.w3.org/2000/01/rdf-schema#domain>";
const SUBCLASS: &str = "<http://www.w3.org/2000/01/rdf-schema#subClassOf>";
const SUBPROP: &str = "<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>";
const INVERSE: &str = "<http://www.w3.org/2002/07/owl#inverseOf>";
const SYMMETRIC: &str = "<http://www.w3.org/2002/07/owl#SymmetricProperty>";
const XSD_STRING: &str = "<http://www.w3.org/2001/XMLSchema#string>";

fn ex(local: &str) -> String {
    format!("<http://e/{local}>")
}

fn t(s: &str, p: &str, o: &str) -> Spelled {
    (s.to_string(), p.to_string(), o.to_string())
}

fn nt(triples: &[Spelled]) -> String {
    triples
        .iter()
        .map(|(s, p, o)| format!("{s} {p} {o} .\n"))
        .collect()
}

/// N-Triples, so every blank node keeps the label written here.
fn store(triples: &[Spelled]) -> Arc<GraphStore> {
    let g = Arc::new(GraphStore::new());
    g.load_ntriples(&nt(triples))
        .expect("the fixture is N-Triples");
    g
}

/// A store whose closure is the full one, as `onto_reason` leaves it.
fn prepared(triples: &[Spelled], tracking: bool) -> Arc<GraphStore> {
    let g = store(triples);
    Reasoner::run_scoped_with_tracking(
        &g,
        "owl-rl",
        true,
        InferenceTarget::DefaultGraph,
        None,
        &ScopeRequest::Unscoped,
        tracking,
    )
    .expect("the full run completes");
    g
}

/// Load `delta` as assertions and reason over it incrementally.
fn incremental(g: &Arc<GraphStore>, delta: &[Spelled], tracking: bool) -> Value {
    g.load_ntriples(&nt(delta)).unwrap();
    match IncrementalReasoner::run_scoped_with_tracking(g, delta, true, false, tracking) {
        Ok(out) => serde_json::from_str(&out).expect("the report is JSON"),
        Err(e) => json!({ "error": e.to_string() }),
    }
}

fn triples(g: &GraphStore) -> BTreeSet<Spelled> {
    g.all_triples().unwrap().into_iter().collect()
}

/// What a full `onto_reason` concludes over `triples`.
fn full_closure(triples: &[Spelled]) -> BTreeSet<Spelled> {
    let g = store(triples);
    Reasoner::run(&g, "owl-rl", true).expect("the full run completes");
    self::triples(&g)
}

/// Run `delta` over `schema` incrementally, with and without support, and
/// require the full closure. Returns the incremental store of the untracked
/// run so a test can name what it expects there.
fn ends_where_the_full_reasoner_ends(
    name: &str,
    schema: &[Spelled],
    delta: &[Spelled],
) -> BTreeSet<Spelled> {
    let mut whole = schema.to_vec();
    whole.extend(delta.iter().cloned());
    let full = full_closure(&whole);
    let mut untracked = BTreeSet::new();
    for tracking in [false, true] {
        let g = prepared(schema, tracking);
        let r = incremental(&g, delta, tracking);
        assert_eq!(r["ok"], true, "{name} tracking {tracking}: {r}");
        assert_eq!(r["complete"], true, "{name} tracking {tracking}: {r}");
        let got = triples(&g);
        let missing: Vec<_> = full.difference(&got).collect();
        let extra: Vec<_> = got.difference(&full).collect();
        assert!(
            missing.is_empty() && extra.is_empty(),
            "{name} tracking {tracking}: the incremental store differs from the full \
             closure.\nmissing: {missing:?}\nextra: {extra:?}\n{r}"
        );
        if !tracking {
            untracked = got;
        }
    }
    untracked
}

/// The issue's reproduction, one edge per rule.
#[test]
fn a_blank_object_gets_the_range_symmetric_and_inverse_conclusions() {
    let schema = vec![
        t(&ex("p"), RANGE, &ex("R")),
        t(&ex("s"), TYPE, SYMMETRIC),
        t(&ex("q"), INVERSE, &ex("qi")),
    ];
    let delta = vec![
        t(&ex("a"), &ex("p"), "_:b1"),
        t(&ex("a"), &ex("s"), "_:b2"),
        t(&ex("a"), &ex("q"), "_:b3"),
    ];
    let got = ends_where_the_full_reasoner_ends("the issue", &schema, &delta);
    for expected in [
        t("_:b1", TYPE, &ex("R")),
        t("_:b2", &ex("s"), &ex("a")),
        t("_:b3", &ex("qi"), &ex("a")),
    ] {
        assert!(got.contains(&expected), "missing {expected:?}");
    }
}

/// `prp-inv2`: the edge is on the right-hand side of the `owl:inverseOf`.
#[test]
fn a_blank_object_gets_the_inverse_from_either_side_of_the_axiom() {
    let schema = vec![t(&ex("qi"), INVERSE, &ex("q"))];
    let delta = vec![t(&ex("a"), &ex("q"), "_:b")];
    let got = ends_where_the_full_reasoner_ends("prp-inv2", &schema, &delta);
    assert!(got.contains(&t("_:b", &ex("qi"), &ex("a"))));
}

/// What a blank subject concludes feeds the rest of the run: its type has a
/// superclass, the swapped edge has a domain, the inverse edge has a
/// super-property.
#[test]
fn what_a_blank_object_concludes_is_a_premise_for_the_rest_of_the_run() {
    let schema = vec![
        t(&ex("p"), RANGE, &ex("R")),
        t(&ex("R"), SUBCLASS, &ex("S")),
        t(&ex("s"), TYPE, SYMMETRIC),
        t(&ex("s"), DOMAIN, &ex("D")),
        t(&ex("q"), INVERSE, &ex("qi")),
        t(&ex("qi"), SUBPROP, &ex("t")),
    ];
    let delta = vec![
        t(&ex("a"), &ex("p"), "_:b1"),
        t(&ex("a"), &ex("s"), "_:b2"),
        t(&ex("a"), &ex("q"), "_:b3"),
    ];
    let got = ends_where_the_full_reasoner_ends("chained", &schema, &delta);
    for expected in [
        t("_:b1", TYPE, &ex("S")),
        t("_:b2", TYPE, &ex("D")),
        t("_:b3", &ex("t"), &ex("a")),
    ] {
        assert!(got.contains(&expected), "missing {expected:?}");
    }
}

/// Both ends blank.
#[test]
fn an_edge_between_two_blank_nodes_concludes_in_both_directions() {
    let schema = vec![
        t(&ex("p"), RANGE, &ex("R")),
        t(&ex("s"), TYPE, SYMMETRIC),
        t(&ex("q"), INVERSE, &ex("qi")),
    ];
    let delta = vec![
        t("_:x", &ex("p"), "_:y"),
        t("_:x", &ex("s"), "_:y"),
        t("_:x", &ex("q"), "_:y"),
    ];
    let got = ends_where_the_full_reasoner_ends("blank to blank", &schema, &delta);
    for expected in [
        t("_:y", TYPE, &ex("R")),
        t("_:y", &ex("s"), "_:x"),
        t("_:y", &ex("qi"), "_:x"),
    ] {
        assert!(got.contains(&expected), "missing {expected:?}");
    }
}

/// The guard was there for literals, and a literal still never reaches subject
/// position: nothing is concluded from it, and nothing is reported as skipped,
/// as before.
#[test]
fn a_literal_object_is_still_kept_out_of_subject_position() {
    let schema = vec![
        t(&ex("name"), RANGE, XSD_STRING),
        t(&ex("s"), TYPE, SYMMETRIC),
        t(&ex("q"), INVERSE, &ex("qi")),
    ];
    let delta = vec![
        t(&ex("a"), &ex("name"), "\"x\""),
        t(&ex("a"), &ex("s"), "\"y\""),
        t(&ex("a"), &ex("q"), "\"z\""),
    ];
    let got = ends_where_the_full_reasoner_ends("literal", &schema, &delta);
    assert!(
        got.iter().all(|(s, _, _)| !s.starts_with('"')),
        "a literal reached subject position: {got:?}"
    );
    for tracking in [false, true] {
        let g = prepared(&schema, tracking);
        let r = incremental(&g, &delta, tracking);
        assert_eq!(r["inferred_count"], 0, "tracking {tracking}: {r}");
        assert!(
            r.get("skipped_unserialisable").is_none(),
            "tracking {tracking}: {r}"
        );
    }
}
