// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The incremental reasoner over a store that holds an anonymous inverse
//! property (#559, decision 0022).
//!
//! `onto_reason` names a blank node on either side of an asserted
//! `owl:inverseOf` triple for the run (#528), concludes through it, and never
//! writes a triple whose predicate is one of those names. Before #559 the
//! incremental path emitted `:a _:inv :b`, the store refused the write, and
//! `onto_reason_incremental` failed with "The predicate of a triple must be an
//! IRI".
//!
//! The incremental path joins a delta against the STORED closure, and the
//! stored closure never holds a triple whose predicate is a named inverse. So
//! the question is not only whether the error is gone but whether the answer
//! is the full closure. The differential test below compares every incremental
//! run with a full `onto_reason` over the same final store and fails on any
//! difference; where the incremental path cannot reach the full closure it must
//! refuse and name `onto_reason`, and the test checks the refusal is not hiding
//! nothing.

use open_ontologies::anonymous_inverse::AnonymousInverses;
use open_ontologies::config::{CacheConfig, EmbeddingsConfig};
use open_ontologies::graph::{GraphStore, ReadScope};
use open_ontologies::reason::{INFERRED_GRAPH, InferenceTarget, Reasoner, Spelled};
use open_ontologies::reason_incremental::IncrementalReasoner;
use open_ontologies::server::OpenOntologiesServer;
use open_ontologies::state::StateDb;
use open_ontologies::temporal::ScopeRequest;
use open_ontologies::toolfilter::ToolFilter;
use rmcp::ServiceExt;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

const GENID: &str = "https://open-ontologies.org/.well-known/genid/";
const INVERSE: &str = "<http://www.w3.org/2002/07/owl#inverseOf>";
const SUBPROP: &str = "<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>";
const EQUIVALENT: &str = "<http://www.w3.org/2002/07/owl#equivalentProperty>";
const DOMAIN: &str = "<http://www.w3.org/2000/01/rdf-schema#domain>";
const RANGE: &str = "<http://www.w3.org/2000/01/rdf-schema#range>";
const SUBCLASS: &str = "<http://www.w3.org/2000/01/rdf-schema#subClassOf>";
const TYPE: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>";
const TRANSITIVE: &str = "<http://www.w3.org/2002/07/owl#TransitiveProperty>";
const SYMMETRIC: &str = "<http://www.w3.org/2002/07/owl#SymmetricProperty>";
const CHAIN: &str = "<http://www.w3.org/2002/07/owl#propertyChainAxiom>";
const FIRST: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#first>";
const REST: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#rest>";
const NIL: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#nil>";

fn ex(local: &str) -> String {
    format!("<http://e/{local}>")
}

fn t(s: &str, p: &str, o: &str) -> Spelled {
    (s.to_string(), p.to_string(), o.to_string())
}

/// An edge between two `http://e/` names.
fn e(s: &str, p: &str, o: &str) -> Spelled {
    t(&ex(s), &ex(p), &ex(o))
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

/// Load `delta` as assertions and reason over it incrementally. An `Err` comes
/// back as `{"error": ...}` so a test can say what it got.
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

fn holds(g: &GraphStore, triple: &Spelled) -> bool {
    triples(g).contains(triple)
}

/// No triple in the store mentions a reserved name, and every blank node in it
/// is one the fixture wrote.
fn spelled_as_the_store(g: &GraphStore, what: &str) {
    let leaked: Vec<Spelled> = triples(g)
        .into_iter()
        .filter(|(s, p, o)| [s, p, o].iter().any(|x| x.contains(GENID)))
        .collect();
    assert!(
        leaked.is_empty(),
        "{what}: a reserved name reached the store: {leaked:?}"
    );
}

fn the_issue() -> Vec<Spelled> {
    vec![
        t("_:inv", INVERSE, &ex("r")),
        t("_:inv", SUBPROP, &ex("t")),
        e("b", "r", "a"),
    ]
}

/// `SubObjectPropertyOf(ObjectPropertyChain(:p ObjectInverseOf(:r)) :t)`.
fn a_chain_through_an_inverse() -> Vec<Spelled> {
    vec![
        t(&ex("t"), CHAIN, "_:l1"),
        t("_:l1", FIRST, &ex("p")),
        t("_:l1", REST, "_:l2"),
        t("_:l2", FIRST, "_:inv"),
        t("_:l2", REST, NIL),
        t("_:inv", INVERSE, &ex("r")),
        e("z", "r", "y"),
    ]
}

/// `TransitiveObjectProperty(ObjectInverseOf(:r))` and
/// `SubObjectPropertyOf(ObjectInverseOf(:r) :t)`.
fn a_transitive_inverse() -> Vec<Spelled> {
    vec![
        t("_:i", INVERSE, &ex("r")),
        t("_:i", TYPE, TRANSITIVE),
        t("_:i", SUBPROP, &ex("t")),
        e("b", "r", "a"),
        e("c", "r", "b"),
    ]
}

// ── The issue ───────────────────────────────────────────────────────────

/// The issue's reproduction through the MCP tool, as it was filed: a Turtle
/// store, a fresh server, `onto_reason_incremental` with the delta.
#[tokio::test]
async fn the_issue_reproduction_through_the_tool_concludes_a_t_b() {
    let g = Arc::new(GraphStore::new());
    g.load_turtle(
        "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
         @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n\
         _:inv owl:inverseOf <http://e/r> .\n\
         _:inv rdfs:subPropertyOf <http://e/t> .\n\
         <http://e/b> <http://e/r> <http://e/a> .\n",
        None,
    )
    .unwrap();
    let result = call(
        &g,
        json!({"delta": "<http://e/b> <http://e/r> <http://e/a> ."}),
    )
    .await;
    assert!(result.get("error").is_none(), "{result}");
    assert_eq!(result["ok"], true, "{result}");
    assert_eq!(result["complete"], true, "{result}");
    assert!(
        holds(&g, &e("a", "t", "b")),
        "no :a :t :b in the store: {result}"
    );
    assert!(
        !holds(&g, &e("b", "t", "a")),
        "read the wrong way round: {result}"
    );
    assert_eq!(
        result["anonymous_inverse_properties"]["named"], 1,
        "the run does not say it named the inverse: {result}"
    );
    spelled_as_the_store(&g, "the tool");
}

/// The same through `IncrementalReasoner::run`, with tracking off and on, and
/// with a new edge rather than the one the store already holds.
#[test]
fn a_new_edge_concludes_through_the_inverse_with_and_without_support() {
    for tracking in [false, true] {
        let g = prepared(&the_issue(), tracking);
        let r = incremental(&g, &[e("d", "r", "c")], tracking);
        assert_eq!(r["ok"], true, "tracking {tracking}: {r}");
        assert_eq!(r["complete"], true, "tracking {tracking}: {r}");
        assert!(
            holds(&g, &e("c", "t", "d")),
            "tracking {tracking}: no :c :t :d: {r}"
        );
        assert!(
            !holds(&g, &e("d", "t", "c")),
            "tracking {tracking}: wrong way round: {r}"
        );
        assert_eq!(
            r["anonymous_inverse_properties"]["conclusions_with_one_as_predicate"], 1,
            "tracking {tracking}: {r}"
        );
        spelled_as_the_store(&g, "run");
        let blank = triples(&g)
            .into_iter()
            .any(|(s, p, o)| s == "_:inv" && p == SUBPROP && o == ex("t"));
        assert!(blank, "tracking {tracking}: the store lost its blank node");
    }
}

/// A dry run writes nothing, and its report says what a run would have
/// written: `:c :t :d`, and not the step through the inverse.
#[test]
fn a_dry_run_through_the_inverse_writes_nothing() {
    let g = prepared(&the_issue(), false);
    let delta = [e("d", "r", "c")];
    g.load_ntriples(&nt(&delta)).unwrap();
    let before = triples(&g);
    let r: Value = serde_json::from_str(
        &IncrementalReasoner::run_scoped_with_tracking(&g, &delta, false, false, false)
            .expect("the dry run completes"),
    )
    .unwrap();
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["materialized"], false, "{r}");
    assert_eq!(triples(&g), before, "a dry run wrote to the store: {r}");
    let sample: Vec<&str> = r["sample_inferences"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap())
        .collect();
    let would_write = format!("{} {} {}", ex("c"), ex("t"), ex("d"));
    assert!(sample.contains(&would_write.as_str()), "{r}");
    assert!(
        sample.iter().all(|s| !s.contains("_:inv")),
        "the sample offers a triple with no RDF spelling: {r}"
    );
    assert_eq!(
        r["anonymous_inverse_properties"]["conclusions_with_one_as_predicate"], 1,
        "{r}"
    );
}

// ── What it does not conclude ───────────────────────────────────────────

/// A delta over a property the inverse is not about concludes nothing about
/// `:t`, and a delta over `:r` concludes `:t` one way round only and nothing
/// that is not licensed.
#[test]
fn nothing_is_concluded_through_the_inverse_where_nothing_follows() {
    let g = prepared(&the_issue(), false);
    let before = triples(&g);
    let r = incremental(&g, &[e("y", "s", "x")], false);
    assert_eq!(r["ok"], true, "{r}");
    let mut expected = before.clone();
    expected.insert(e("y", "s", "x"));
    assert_eq!(
        triples(&g),
        expected,
        "an unrelated delta concluded something: {r}"
    );

    let r = incremental(&g, &[e("d", "r", "c")], false);
    assert_eq!(r["ok"], true, "{r}");
    let added: BTreeSet<Spelled> = triples(&g).difference(&expected).cloned().collect();
    let licensed: BTreeSet<Spelled> = [e("d", "r", "c"), e("c", "t", "d")].into_iter().collect();
    assert_eq!(
        added, licensed,
        "the delta concluded more or less than :c :t :d: {r}"
    );
}

// ── Retraction ──────────────────────────────────────────────────────────

/// With support recorded, withdrawing the edge withdraws what followed from it
/// through the inverse, and leaves what the store's own edge supports.
#[test]
fn withdrawing_the_edge_withdraws_the_conclusion_through_the_inverse() {
    let g = prepared(&the_issue(), true);
    let r = incremental(&g, &[e("d", "r", "c")], true);
    assert_eq!(r["ok"], true, "{r}");
    assert!(holds(&g, &e("c", "t", "d")), "{r}");

    let ledger = g.ledger().unwrap().expect("support was recorded");
    assert!(
        ledger
            .materializations
            .iter()
            .all(|m| m.triple.1.starts_with('<') && !m.triple.1.contains(GENID)),
        "the ledger would write a triple with no RDF spelling"
    );
    assert!(
        ledger
            .derivations
            .values()
            // A conclusion is a triple or, since #529, a support node: either
            // way none of its terms may be a reserved name.
            .all(|d| !serde_json::to_string(&d.conclusion).unwrap().contains(GENID)),
        "the ledger holds a reserved name"
    );

    g.retract_assertions(&[e("d", "r", "c")]).unwrap();
    assert!(
        !holds(&g, &e("c", "t", "d")),
        "the conclusion outlived its premise"
    );
    assert!(
        holds(&g, &e("a", "t", "b")),
        "the store's own conclusion was withdrawn"
    );
    spelled_as_the_store(&g, "after withdrawal");
}

// ── Where the incremental path cannot reach the full closure ────────────

/// The chain in the issue's discussion: `:x :p :y` and the OLD `:z :r :y`
/// conclude `:x :t :z` through `:y <inv> :z`, which the store never holds. The
/// path refuses (it refuses any store with a chain) and names `onto_reason`,
/// and the refusal is not hiding nothing: the full run concludes `:x :t :z`.
#[test]
fn a_chain_through_an_inverse_is_handed_to_the_full_reasoner() {
    let g = prepared(&a_chain_through_an_inverse(), false);
    let delta = [e("x", "p", "y")];
    g.load_ntriples(&nt(&delta)).unwrap();
    let before = triples(&g);
    let r: Value = serde_json::from_str(
        &IncrementalReasoner::run_scoped_with_tracking(&g, &delta, true, false, false).unwrap(),
    )
    .unwrap();
    assert_eq!(r["ok"], false, "{r}");
    assert!(r["reason"].as_str().unwrap().contains("onto_reason"), "{r}");
    assert_eq!(triples(&g), before, "a refusal wrote to the store");

    let mut whole = a_chain_through_an_inverse();
    whole.extend(delta);
    assert!(full_closure(&whole).contains(&e("x", "t", "z")));
}

/// `TransitiveObjectProperty(ObjectInverseOf(:r))`. A new `:d :r :c` joins the
/// OLD `:a <inv> :b` and `:b <inv> :c`, which the store does not hold, so the
/// path refuses rather than answer without them. The full run concludes
/// `:a :t :d` and `:d :r :a` from them.
#[test]
fn a_transitive_anonymous_inverse_is_handed_to_the_full_reasoner() {
    for tracking in [false, true] {
        let g = prepared(&a_transitive_inverse(), tracking);
        let delta = [e("d", "r", "c")];
        g.load_ntriples(&nt(&delta)).unwrap();
        let before = triples(&g);
        let r: Value = serde_json::from_str(
            &IncrementalReasoner::run_scoped_with_tracking(&g, &delta, true, false, tracking)
                .unwrap(),
        )
        .unwrap();
        assert_eq!(r["ok"], false, "tracking {tracking}: {r}");
        assert_eq!(r["incremental"], false, "tracking {tracking}: {r}");
        let reason = r["reason"].as_str().unwrap();
        assert!(reason.contains("onto_reason"), "{r}");
        assert!(reason.contains("TransitiveProperty"), "{r}");
        assert_eq!(
            triples(&g),
            before,
            "tracking {tracking}: a refusal wrote to the store"
        );
    }
    let mut whole = a_transitive_inverse();
    whole.push(e("d", "r", "c"));
    let full = full_closure(&whole);
    assert!(full.contains(&e("a", "t", "d")) && full.contains(&e("d", "r", "a")));
}

/// A blank node whose name the store already uses stays blank, as it does for
/// `onto_reason`, and a blank node used as a property that is the inverse of
/// nothing has no name at all. Both runs refuse the conclusions that need them
/// as a predicate and count them; neither fails.
#[test]
fn a_property_left_blank_is_refused_and_counted() {
    let in_use = vec![
        t("_:inv", INVERSE, &ex("r")),
        t("_:inv", SUBPROP, &ex("t")),
        t(&ex("z"), &ex("says"), &format!("<{GENID}inverse/inv>")),
    ];
    let bare = vec![t(&ex("q"), SUBPROP, "_:b"), t("_:b", SUBPROP, &ex("t"))];
    for (name, ontology, delta) in [
        ("in use", in_use, e("b", "r", "a")),
        ("bare", bare, e("x", "q", "y")),
    ] {
        for tracking in [false, true] {
            let g = prepared(&ontology, tracking);
            let r = incremental(&g, std::slice::from_ref(&delta), tracking);
            assert_eq!(r["ok"], true, "{name} tracking {tracking}: {r}");
            assert!(
                r["skipped_unserialisable"].as_u64() >= Some(1),
                "{name} tracking {tracking}: {r}"
            );
            let mut whole = ontology.clone();
            whole.push(delta.clone());
            assert_eq!(
                triples(&g),
                full_closure(&whole),
                "{name} tracking {tracking}: {r}"
            );
        }
    }
}

// ── The differential ────────────────────────────────────────────────────

/// A named ontology and the deltas added to it one after the other.
type Case = (&'static str, Vec<Spelled>, Vec<Vec<Spelled>>);

/// Ontologies inside the rules this path evaluates, each with an anonymous
/// inverse, and the deltas added to each one after the other.
fn cases() -> Vec<Case> {
    let mut about_the_node = the_issue();
    about_the_node.push(t(&ex("Annotated"), SUBCLASS, &ex("Noted")));
    about_the_node.push(t(&ex("about"), RANGE, &ex("Mentioned")));
    let mut on_a_transitive_edge = the_issue();
    on_a_transitive_edge.push(t(&ex("anc"), TYPE, TRANSITIVE));
    on_a_transitive_edge.push(t(&ex("c"), &ex("anc"), "_:inv"));
    vec![
        (
            // The node is the subject or object of what the delta says, so a
            // conclusion written to the store has it in that position.
            "a statement about the inverse node itself",
            about_the_node,
            vec![
                vec![t("_:inv", TYPE, &ex("Annotated")), e("d", "r", "c")],
                vec![t(&ex("z"), &ex("about"), "_:inv"), e("f", "r", "d")],
            ],
        ),
        (
            // The node is an endpoint of a transitive edge, so the join asks
            // the store for the edges into it, which the store spells with the
            // blank node and not with the name.
            "the inverse node on a transitive edge",
            on_a_transitive_edge,
            vec![
                vec![t("_:inv", &ex("anc"), &ex("d")), e("d", "r", "c")],
                vec![e("d", "anc", "f"), e("f", "r", "d")],
            ],
        ),
        (
            "the issue",
            the_issue(),
            vec![
                vec![e("d", "r", "c")],
                vec![e("c", "r", "b"), e("f", "r", "d")],
            ],
        ),
        (
            "the object end, with a domain and a range",
            vec![
                t(&ex("p"), INVERSE, "_:y"),
                t("_:y", SUBPROP, &ex("t")),
                t("_:y", DOMAIN, &ex("D")),
                t("_:y", RANGE, &ex("R")),
                e("a", "p", "b"),
            ],
            vec![
                vec![e("c", "p", "d")],
                vec![e("e", "p", "c"), e("c", "p", "a")],
            ],
        ),
        (
            "an inverse of an inverse, and an equivalent property",
            vec![
                t("_:a", INVERSE, "_:b"),
                t("_:b", INVERSE, &ex("q")),
                t("_:a", SUBPROP, &ex("t")),
                t("_:b", EQUIVALENT, &ex("e")),
                e("x", "q", "y"),
            ],
            vec![
                vec![e("u", "q", "v")],
                vec![e("v", "q", "w"), e("w", "e", "u")],
            ],
        ),
        (
            "a sub-property into the inverse, and a class hierarchy",
            vec![
                t(&ex("s"), SUBPROP, "_:i"),
                t("_:i", INVERSE, &ex("r")),
                t("_:i", DOMAIN, &ex("D")),
                t(&ex("D"), SUBCLASS, &ex("E")),
                t(&ex("r"), RANGE, &ex("R")),
            ],
            vec![
                vec![e("a", "s", "b")],
                vec![e("c", "r", "d"), t(&ex("c"), TYPE, &ex("D"))],
            ],
        ),
        (
            "a transitive named property with an anonymous inverse",
            vec![
                t(&ex("anc"), TYPE, TRANSITIVE),
                t("_:i", INVERSE, &ex("anc")),
                t("_:i", SUBPROP, &ex("desc")),
                e("b", "anc", "c"),
            ],
            vec![vec![e("a", "anc", "b")], vec![e("c", "anc", "d")]],
        ),
        (
            "a symmetric anonymous inverse",
            vec![
                t("_:i", INVERSE, &ex("r")),
                t("_:i", TYPE, SYMMETRIC),
                t("_:i", SUBPROP, &ex("t")),
            ],
            vec![vec![e("b", "r", "a")], vec![e("c", "r", "b")]],
        ),
    ]
}

/// Every incremental run, tracked and not, leaves the store holding exactly
/// what a full `onto_reason` over the same final store holds.
#[test]
fn every_incremental_run_ends_where_the_full_reasoner_ends() {
    let mut compared = 0;
    for (name, ontology, deltas) in cases() {
        for tracking in [false, true] {
            let g = prepared(&ontology, tracking);
            let mut whole = ontology.clone();
            for (i, delta) in deltas.iter().enumerate() {
                let before = triples(&g);
                let r = incremental(&g, delta, tracking);
                // Not a vacuous comparison: every delta here steps through a
                // named inverse and concludes something it did not state.
                assert!(
                    r["anonymous_inverse_properties"]["conclusions_with_one_as_predicate"].as_u64()
                        >= Some(1),
                    "{name} delta {i}: no step through the inverse: {r}"
                );
                let stated: BTreeSet<Spelled> = delta.iter().cloned().collect();
                assert!(
                    triples(&g).difference(&before).any(|t| !stated.contains(t)),
                    "{name} delta {i}: nothing was concluded: {r}"
                );
                assert_eq!(r["ok"], true, "{name} delta {i} tracking {tracking}: {r}");
                assert_eq!(
                    r["complete"], true,
                    "{name} delta {i} tracking {tracking}: {r}"
                );
                whole.extend(delta.iter().cloned());
                let full = full_closure(&whole);
                let got = triples(&g);
                let missing: Vec<_> = full.difference(&got).collect();
                let extra: Vec<_> = got.difference(&full).collect();
                assert!(
                    missing.is_empty() && extra.is_empty(),
                    "{name} delta {i} tracking {tracking}: the incremental store differs from the \
                     full closure.\nmissing: {missing:?}\nextra: {extra:?}\n{r}"
                );
                spelled_as_the_store(&g, name);
                compared += 1;
            }
        }
    }
    assert_eq!(compared, 32);
}

/// The transitive join asks the store for the edges into and out of a term.
/// Written into the query text, a blank node is a SPARQL variable, so before
/// #559 the edge `_:m :anc :d` joined with EVERY `:anc` edge and concluded
/// `:a :anc :d` from `:a :anc :b`. The term is now bound to the query as the
/// node it is. This predates #559 and has nothing to do with inverses; it is
/// fixed here because naming the inverse sends its blank node down the same
/// query.
#[test]
fn a_blank_individual_on_a_transitive_property_joins_only_its_own_edges() {
    let ontology = vec![
        t(&ex("anc"), TYPE, TRANSITIVE),
        e("a", "anc", "b"),
        t(&ex("c"), &ex("anc"), "_:m"),
    ];
    for tracking in [false, true] {
        let g = prepared(&ontology, tracking);
        let delta = t("_:m", &ex("anc"), &ex("d"));
        let r = incremental(&g, std::slice::from_ref(&delta), tracking);
        assert_eq!(r["ok"], true, "tracking {tracking}: {r}");
        assert!(holds(&g, &e("c", "anc", "d")), "tracking {tracking}: {r}");
        assert!(
            !holds(&g, &e("a", "anc", "d")),
            "tracking {tracking}: joined with an edge that does not touch _:m: {r}"
        );
        let mut whole = ontology.clone();
        whole.push(delta);
        assert_eq!(
            triples(&g),
            full_closure(&whole),
            "tracking {tracking}: {r}"
        );
    }
}

// ── The names, without reading the store ────────────────────────────────

/// An untracked incremental run looks up the triples that decide the names
/// instead of reading every triple (`AnonymousInverses::of_store`). It must
/// give what `onto_reason` gives over its whole read: the same nodes, the same
/// names, the same nodes left blank. The stores below are the ones where the
/// two readers could part: a name already in use, a triple in a named graph or
/// only in the inference graph, and an `owl:inverseOf` triple the support
/// ledger holds as a conclusion.
#[test]
fn the_names_looked_up_are_the_names_a_whole_read_gives() {
    let inferred = format!("<{INFERRED_GRAPH}>");
    let reserved = format!("<{GENID}inverse/inv>");
    let my_inverse = ex("myInverse");
    let derived = [
        t(&my_inverse, SUBPROP, INVERSE),
        t("_:x", &my_inverse, &ex("r")),
    ];
    let mut checked = 0;
    for (name, nquads, tracked_run, named) in [
        ("the issue", nt(&the_issue()), None, 1),
        (
            "a name in use",
            format!(
                "{}{} {} {reserved} .\n",
                nt(&the_issue()),
                ex("z"),
                ex("says")
            ),
            None,
            0,
        ),
        (
            "a name in use as a subject",
            format!(
                "{}{reserved} {} {} .\n",
                nt(&the_issue()),
                ex("says"),
                ex("z")
            ),
            None,
            0,
        ),
        (
            "a name in use as a predicate",
            format!("{}{} {reserved} {} .\n", nt(&the_issue()), ex("y"), ex("z")),
            None,
            0,
        ),
        (
            "two inverses, the name of one in use",
            format!(
                "{}_:other {INVERSE} {} .\n{} {} <{GENID}inverse/other> .\n",
                nt(&the_issue()),
                ex("q"),
                ex("z"),
                ex("says")
            ),
            None,
            1,
        ),
        (
            "a name used only in the inference graph",
            format!(
                "{}{} {} {reserved} {inferred} .\n",
                nt(&the_issue()),
                ex("z"),
                ex("says")
            ),
            None,
            1,
        ),
        (
            "an inverse in a named graph",
            format!("_:inv {INVERSE} {} {} .\n", ex("r"), ex("g")),
            None,
            1,
        ),
        (
            "an inverse only in the inference graph",
            format!("_:inv {INVERSE} {} {inferred} .\n", ex("r")),
            None,
            0,
        ),
        ("an inverse the ledger derived", nt(&derived), Some(true), 0),
        (
            "an inverse an untracked run wrote",
            nt(&derived),
            Some(false),
            1,
        ),
    ] {
        let g = Arc::new(GraphStore::new());
        g.load_nquads(&nquads).unwrap();
        if let Some(tracking) = tracked_run {
            Reasoner::run_scoped_with_tracking(
                &g,
                "owl-rl",
                true,
                InferenceTarget::DefaultGraph,
                None,
                &ScopeRequest::Unscoped,
                tracking,
            )
            .unwrap();
        }
        let whole = AnonymousInverses::of(&g.triples_in_scope(&ReadScope::AllGraphs).unwrap().0);
        let looked_up = AnonymousInverses::of_store(&g).unwrap();
        assert_eq!(looked_up, whole, "{name}");
        assert_eq!(
            whole.named(),
            named,
            "{name}: the case is not the one described"
        );
        checked += 1;
    }
    assert_eq!(checked, 10);
}

// ── The MCP harness ─────────────────────────────────────────────────────

async fn call(graph: &Arc<GraphStore>, arguments: Value) -> Value {
    let tmp = tempfile::tempdir().unwrap();
    let server = OpenOntologiesServer::new_with_registry_options(
        StateDb::open(&tmp.path().join("state.db")).unwrap(),
        graph.clone(),
        None,
        EmbeddingsConfig {
            model_path: Some(
                tmp.path()
                    .join("absent.onnx")
                    .to_string_lossy()
                    .into_owned(),
            ),
            tokenizer_path: Some(
                tmp.path()
                    .join("absent.json")
                    .to_string_lossy()
                    .into_owned(),
            ),
            ..Default::default()
        },
        CacheConfig {
            dir: tmp.path().join("cache").to_string_lossy().into_owned(),
            ..Default::default()
        },
        ToolFilter::default(),
    );
    let (mut client, pipe) = tokio::io::duplex(64 * 1024);
    for message in [
        json!({"jsonrpc":"2.0", "id":1, "method":"initialize", "params":{
            "protocolVersion":"2025-06-18", "capabilities":{},
            "clientInfo":{"name":"incremental-inverse-test", "version":"1"}
        }}),
        json!({"jsonrpc":"2.0", "method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0", "id":2, "method":"tools/call", "params":{
            "name":"onto_reason_incremental", "arguments":arguments
        }}),
    ] {
        client
            .write_all(message.to_string().as_bytes())
            .await
            .unwrap();
        client.write_all(b"\n").await.unwrap();
    }
    client.flush().await.unwrap();
    let service = server.serve(pipe).await.unwrap();
    let mut reader = BufReader::new(client).lines();
    let result = loop {
        let line = tokio::time::timeout(std::time::Duration::from_secs(10), reader.next_line())
            .await
            .expect("MCP response timeout")
            .unwrap()
            .expect("MCP output closed");
        let response: Value = serde_json::from_str(&line).unwrap();
        if response["id"] == 2 {
            assert!(response.get("error").is_none(), "{response}");
            break serde_json::from_str(response["result"]["content"][0]["text"].as_str().unwrap())
                .unwrap();
        }
    };
    drop(service);
    result
}
