// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! An anonymous inverse property concludes what OWL 2 RL says it does (#528).
//!
//! `SubObjectPropertyOf(ObjectInverseOf(:r) :t)` reaches RDF as
//! `_:x owl:inverseOf :r . _:x rdfs:subPropertyOf :t`. From `:b :r :a` the
//! OWL 2 RL rules conclude `:a :t :b`, through `:a _:x :b`, which has a blank
//! node for its predicate and is no RDF triple. The engine refused that triple
//! and so concluded nothing (#512 listed the axiom and said to name the
//! inverse).
//!
//! Decision 0022: a blank node that stands on either side of an asserted
//! `owl:inverseOf` triple is given a reserved IRI for the run, under
//! `https://open-ontologies.org/.well-known/genid/inverse/`. The fixpoint and
//! the certificate are over that copy, so `:a <iri> :b` is an ordinary triple
//! and the checkers, the format and the writer boundary are unchanged. What
//! reaches the store is spelled with the store's own blank nodes, and a
//! conclusion whose predicate is one of the reserved IRIs is never written.
//!
//! The checker tests need a Lean toolchain (`lake`). Without one they skip
//! loudly through `common::skip_unless`; `OO_REQUIRE_FIXTURES=1` turns that
//! skip into a failure.

mod common;

use open_ontologies::graph::GraphStore;
use open_ontologies::pack::{PackRequest, Packer, UnpackOptions};
use open_ontologies::reason::{INFERRED_GRAPH, InferenceTarget, Reasoner};
use open_ontologies::temporal::ScopeRequest;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, OnceLock};

type Triple = (String, String, String);

const NAMED: &str = "https://open-ontologies.org/.well-known/genid/inverse/";
const GENID: &str = "https://open-ontologies.org/.well-known/genid/";
const INVERSE: &str = "<http://www.w3.org/2002/07/owl#inverseOf>";
const SUBPROP: &str = "<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>";
const CHAIN: &str = "<http://www.w3.org/2002/07/owl#propertyChainAxiom>";
const FIRST: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#first>";
const REST: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#rest>";
const NIL: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#nil>";
const TYPE: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>";
const IRREFLEXIVE: &str = "<http://www.w3.org/2002/07/owl#IrreflexiveProperty>";
const EQUIVALENT: &str = "<http://www.w3.org/2002/07/owl#equivalentProperty>";
const DOMAIN: &str = "<http://www.w3.org/2000/01/rdf-schema#domain>";
const RANGE: &str = "<http://www.w3.org/2000/01/rdf-schema#range>";

fn ex(local: &str) -> String {
    format!("<http://ex.org/{local}>")
}

fn t(s: &str, p: &str, o: &str) -> Triple {
    (s.to_string(), p.to_string(), o.to_string())
}

/// One N-Triples line.
fn line(s: &str, p: &str, o: &str) -> String {
    format!("{s} {p} {o} .\n")
}

/// N-Triples, so every blank node keeps the label written here and a test
/// can name it.
fn store(nt: &str) -> Arc<GraphStore> {
    let g = Arc::new(GraphStore::new());
    g.load_ntriples(nt).expect("the fixture is N-Triples");
    g
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("oo-anon-inverse-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(
    g: &Arc<GraphStore>,
    profile: &str,
    materialise: bool,
    dir: Option<&Path>,
) -> serde_json::Value {
    let out = Reasoner::run_full(g, profile, materialise, InferenceTarget::DefaultGraph, dir)
        .expect("the run completes");
    serde_json::from_str(&out).expect("the report is JSON")
}

fn holds(g: &Arc<GraphStore>, s: &str, p: &str, o: &str) -> bool {
    g.all_triples().unwrap().contains(&t(s, p, o))
}

/// The reserved IRI a run gives the blank node `_:label`.
fn named(label: &str) -> String {
    format!("<{NAMED}{label}>")
}

/// `SubObjectPropertyOf(ObjectInverseOf(:r) :t)` and `:b :r :a`, the issue's
/// example, with the inverse labelled `_:inv`.
fn issue_example() -> String {
    [
        line("_:inv", INVERSE, &ex("r")),
        line("_:inv", SUBPROP, &ex("t")),
        line(&ex("b"), &ex("r"), &ex("a")),
    ]
    .concat()
}

/// Every term of the store, in every graph the engine writes to.
fn every_term(g: &Arc<GraphStore>) -> Vec<String> {
    g.all_quads()
        .unwrap()
        .into_iter()
        .flat_map(|(s, p, o, graph)| [s, p, o, graph])
        .collect()
}

fn no_reserved_iri_in(g: &Arc<GraphStore>, what: &str) {
    let leaked: Vec<String> = every_term(g)
        .into_iter()
        .filter(|x| x.contains(GENID))
        .collect();
    assert!(
        leaked.is_empty(),
        "{what}: the store holds a reserved IRI: {leaked:?}"
    );
}

// ── What it concludes ───────────────────────────────────────────────────

/// The issue, end to end: `:a :t :b` is materialised and certified, and the
/// direction is the right one.
#[test]
fn the_issue_example_concludes_through_the_anonymous_inverse() {
    let g = store(&issue_example());
    let dir = scratch("issue");
    let r = run(&g, "owl-rl", true, Some(&dir));

    assert!(
        holds(&g, &ex("a"), &ex("t"), &ex("b")),
        "no :a :t :b in the store: {r}"
    );
    assert!(
        !holds(&g, &ex("b"), &ex("t"), &ex("a")),
        "the inverse was read the wrong way round: {r}"
    );
    assert!(
        r.get("skipped_unserialisable").is_none(),
        "nothing is refused now: {r}"
    );

    // The certificate carries the step through the named inverse, and the
    // step that concludes `:a :t :b` cites it.
    let derivations = std::fs::read_to_string(dir.join("derivations.tsv")).unwrap();
    let via = format!("{}\t{}\t{}", ex("a"), named("inv"), ex("b"));
    assert!(
        derivations
            .lines()
            .any(|l| l.starts_with("prp-inv2\t") && l.contains(&via)),
        "no prp-inv2 step concludes {via}:\n{derivations}"
    );
    let concl = format!("\t{}\t{}\t{}\t", ex("a"), ex("t"), ex("b"));
    assert!(
        derivations
            .lines()
            .any(|l| l.starts_with("rdfs7\t") && l.contains(&concl) && l.contains(&via)),
        "no rdfs7 step concludes :a :t :b from {via}:\n{derivations}"
    );
}

/// `SubObjectPropertyOf(ObjectPropertyChain(:p ObjectInverseOf(:q)) :t)`, the
/// chain #504 left concluding nothing.
#[test]
fn a_property_chain_through_an_inverse_concludes() {
    let nt = [
        line(&ex("t"), CHAIN, "_:l1"),
        line("_:l1", FIRST, &ex("p")),
        line("_:l1", REST, "_:l2"),
        line("_:l2", FIRST, "_:inv"),
        line("_:l2", REST, NIL),
        line("_:inv", INVERSE, &ex("q")),
        line(&ex("a"), &ex("p"), &ex("b")),
        line(&ex("c"), &ex("q"), &ex("b")),
    ]
    .concat();
    let g = store(&nt);
    let dir = scratch("chain");
    let r = run(&g, "owl-rl", true, Some(&dir));
    assert!(holds(&g, &ex("a"), &ex("t"), &ex("c")), "no :a :t :c: {r}");
    assert!(
        !holds(&g, &ex("c"), &ex("t"), &ex("a")),
        "the chain ran backwards: {r}"
    );
    let derivations = std::fs::read_to_string(dir.join("derivations.tsv")).unwrap();
    assert!(
        derivations
            .lines()
            .any(|l| l.starts_with("prp-spo2\t") && l.contains(&named("inv"))),
        "no prp-spo2 step walks the named inverse:\n{derivations}"
    );
}

/// `EquivalentObjectProperties(ObjectInverseOf(:r) :e)`,
/// `ObjectPropertyDomain(ObjectInverseOf(:r) :D)` and
/// `ObjectPropertyRange(ObjectInverseOf(:r) :R)` over `:b :r :a`.
fn equivalent_domain_range() -> String {
    [
        line("_:inv", INVERSE, &ex("r")),
        line("_:inv", EQUIVALENT, &ex("e")),
        line("_:inv", DOMAIN, &ex("D")),
        line("_:inv", RANGE, &ex("R")),
        line(&ex("b"), &ex("r"), &ex("a")),
    ]
    .concat()
}

/// An equivalent property, a domain and a range stated on the inverse all
/// conclude through the named step `:a <iri> :b`, each the right way round.
#[test]
fn an_equivalent_property_a_domain_and_a_range_on_an_inverse_conclude() {
    let g = store(&equivalent_domain_range());
    let r = run(&g, "owl-rl", true, None);
    assert!(holds(&g, &ex("a"), &ex("e"), &ex("b")), "no :a :e :b: {r}");
    assert!(holds(&g, &ex("a"), TYPE, &ex("D")), "no :a a :D: {r}");
    assert!(holds(&g, &ex("b"), TYPE, &ex("R")), "no :b a :R: {r}");
    assert!(
        !holds(&g, &ex("b"), &ex("e"), &ex("a")),
        "the equivalence was read the wrong way round: {r}"
    );
    assert!(
        !holds(&g, &ex("b"), TYPE, &ex("D")) && !holds(&g, &ex("a"), TYPE, &ex("R")),
        "the domain and range were swapped: {r}"
    );
    no_reserved_iri_in(&g, "equivalent, domain and range");
}

/// `InverseObjectProperties(:p ObjectInverseOf(...))` puts the blank node in
/// the OBJECT of `owl:inverseOf`, and `prp-inv1` reads that position as a
/// property just as `prp-inv2` reads the subject. An inverse of an inverse is
/// two such nodes, each the subject of one triple and one the object of the
/// other.
#[test]
fn the_object_of_owl_inverse_of_is_named_too() {
    // `:p owl:inverseOf _:y` and nothing else about `_:y` but a super-property.
    let g = store(
        &[
            line(&ex("p"), INVERSE, "_:y"),
            line("_:y", SUBPROP, &ex("t")),
            line(&ex("a"), &ex("p"), &ex("b")),
        ]
        .concat(),
    );
    let r = run(&g, "owl-rl", true, None);
    assert!(holds(&g, &ex("b"), &ex("t"), &ex("a")), "no :b :t :a: {r}");

    // `_:a` is the inverse of the inverse of :q, which is :q.
    let g = store(
        &[
            line("_:a", INVERSE, "_:b"),
            line("_:b", INVERSE, &ex("q")),
            line("_:a", SUBPROP, &ex("t")),
            line(&ex("x"), &ex("q"), &ex("y")),
        ]
        .concat(),
    );
    let r = run(&g, "owl-rl", true, None);
    assert!(holds(&g, &ex("x"), &ex("t"), &ex("y")), "no :x :t :y: {r}");
    assert!(
        !holds(&g, &ex("y"), &ex("t"), &ex("x")),
        "one inversion too many: {r}"
    );
}

/// A clash through an inverse is found and written as a refutation over the
/// named IRI. `IrreflexiveObjectProperty(ObjectInverseOf(:r))` with `:a :r :a`.
#[test]
fn a_clash_through_an_inverse_is_found() {
    let g = store(
        &[
            line("_:inv", INVERSE, &ex("r")),
            line("_:inv", TYPE, IRREFLEXIVE),
            line(&ex("a"), &ex("r"), &ex("a")),
        ]
        .concat(),
    );
    let dir = scratch("clash");
    let r = run(&g, "owl-rl", false, Some(&dir));
    assert_eq!(r["inconsistency"]["by_rule"]["prp-irp"], 1, "{r}");
    let refutation = std::fs::read_to_string(dir.join("refutation.tsv")).expect("a refutation");
    assert!(refutation.contains(&named("inv")), "{refutation}");
}

// ── What it does not conclude ───────────────────────────────────────────

/// Nothing about `:r`, so nothing about `:t`, although the node IS named. A
/// rdfs run has no inverse rule, so the inverse concludes nothing there
/// either. A blank node that is a property and is NOT an inverse has no OWL 2
/// reading and is still refused.
#[test]
fn nothing_is_concluded_where_nothing_follows() {
    let g = store(
        &[
            line("_:inv", INVERSE, &ex("r")),
            line("_:inv", SUBPROP, &ex("t")),
            line(&ex("b"), &ex("s"), &ex("a")),
        ]
        .concat(),
    );
    let before = g.triple_count();
    let r = run(&g, "owl-rl", true, None);
    assert_eq!(
        r["anonymous_inverse_properties"]["named"], 1,
        "the control must be named: {r}"
    );
    let with_t: Vec<Triple> = g
        .all_triples()
        .unwrap()
        .into_iter()
        .filter(|x| x.1 == ex("t"))
        .collect();
    assert!(with_t.is_empty(), "{with_t:?}: {r}");
    assert_eq!(g.triple_count(), before, "something was materialised: {r}");
    no_reserved_iri_in(&g, "the control");

    let g = store(&issue_example());
    let r = run(&g, "rdfs", true, None);
    assert_eq!(r["anonymous_inverse_properties"]["named"], 1, "{r}");
    assert!(
        !holds(&g, &ex("a"), &ex("t"), &ex("b")),
        "rdfs has no prp-inv2: {r}"
    );

    // `:q rdfs:subPropertyOf _:b0` and nothing says what `_:b0` is.
    let g = store(
        &[
            line(&ex("A"), &ex("q"), &ex("A")),
            line(&ex("q"), SUBPROP, "_:b0"),
        ]
        .concat(),
    );
    let dir = scratch("bare");
    let r = run(&g, "owl-rl", true, Some(&dir));
    assert_eq!(r["skipped_unserialisable"], 1, "{r}");
    assert!(r.get("anonymous_inverse_properties").is_none(), "{r}");
    let asserted = std::fs::read_to_string(dir.join("asserted.tsv")).unwrap();
    assert!(
        asserted.contains("\t_:b0\n"),
        "a bare blank node was renamed:\n{asserted}"
    );
    assert!(
        !dir.join("skolem.tsv").exists(),
        "a map was written for nothing"
    );
}

/// A store that already holds the IRI the run would mint for a node keeps that
/// node blank. Two different things under one name would be a merge, and a
/// merge is not a skolemisation.
#[test]
fn a_name_already_in_use_is_not_reused() {
    let mut nt = issue_example();
    nt.push_str(&line(&named("inv"), &ex("p"), &ex("o")));
    let g = store(&nt);
    let r = run(&g, "owl-rl", true, None);
    assert!(
        !holds(&g, &ex("a"), &ex("t"), &ex("b")),
        "the node was named with an IRI the store already used: {r}"
    );
    assert_eq!(r["skipped_unserialisable"], 1, "{r}");
    assert_eq!(
        r["anonymous_inverse_properties"]["left_blank_because_the_iri_is_in_use"], 1,
        "{r}"
    );
}

// ── The store keeps its blank nodes ─────────────────────────────────────

/// After a materialising run, and after a save and a reload, the store is
/// spelled with its own blank nodes, a conclusion about the blank node is
/// written with that node, and no reserved IRI appears anywhere.
#[test]
fn the_store_keeps_its_blank_nodes_after_reasoning_and_after_save() {
    let mut nt = issue_example();
    nt.push_str(&line(&ex("t"), SUBPROP, &ex("u")));
    let g = store(&nt);
    let r = run(&g, "owl-rl", true, None);
    no_reserved_iri_in(&g, "after reasoning");
    assert!(
        holds(&g, "_:inv", INVERSE, &ex("r")),
        "the asserted blank node lost its label"
    );
    assert!(
        holds(&g, "_:inv", SUBPROP, &ex("u")),
        "rdfs5 over the blank node is written with the blank node: {r}"
    );
    assert!(holds(&g, &ex("a"), &ex("u"), &ex("b")), "{r}");

    for format in ["turtle", "ntriples", "rdfxml"] {
        let text = g.serialize(format).unwrap();
        assert!(
            !text.contains(GENID),
            "{format} save carries a reserved IRI:\n{text}"
        );
        let back = GraphStore::new();
        back.load_content(
            &text,
            match format {
                "turtle" => oxigraph::io::RdfFormat::Turtle,
                "ntriples" => oxigraph::io::RdfFormat::NTriples,
                _ => oxigraph::io::RdfFormat::RdfXml,
            },
        )
        .unwrap();
        assert_eq!(back.triple_count(), g.triple_count(), "{format} round trip");
    }
}

/// The same with the inferences kept in the inference graph.
#[test]
fn the_inference_graph_holds_no_reserved_iri() {
    let g = store(&issue_example());
    let out = Reasoner::run_with_target(&g, "owl-rl", true, InferenceTarget::Inferred).unwrap();
    let inferred = g.graph_triples(INFERRED_GRAPH).unwrap();
    assert!(
        inferred.contains(&t(&ex("a"), &ex("t"), &ex("b"))),
        "{out}\n{inferred:?}"
    );
    no_reserved_iri_in(&g, "after reasoning into the inference graph");
}

/// `--track-derivations`. The ledger stores premises as RDF terms, so it is
/// spelled with the store's blank nodes, and a conclusion whose support runs
/// through `:a _:inv :b` is withdrawn when its source is.
#[test]
fn the_derivation_ledger_holds_the_store_spelling_and_retracts_through_the_inverse() {
    let g = store(&issue_example());
    let out = Reasoner::run_scoped_with_tracking(
        &g,
        "owl-rl",
        true,
        InferenceTarget::DefaultGraph,
        None,
        &ScopeRequest::Unscoped,
        true,
    )
    .expect("a tracked run completes");
    assert!(holds(&g, &ex("a"), &ex("t"), &ex("b")), "{out}");
    no_reserved_iri_in(&g, "after a tracked run");
    let ledger = serde_json::to_string(&g.ledger().unwrap().expect("a ledger")).unwrap();
    assert!(!ledger.contains(GENID), "the ledger carries a reserved IRI");
    let generalised = format!("[\"{}\",\"_:inv\",\"{}\"]", ex("a"), ex("b"));
    assert!(
        ledger.contains(&generalised),
        "the ledger does not record the step through :a _:inv :b"
    );

    g.retract_assertions(&[t(&ex("b"), &ex("r"), &ex("a"))])
        .unwrap();
    assert!(
        !holds(&g, &ex("a"), &ex("t"), &ex("b")),
        "the conclusion outlived its only source"
    );
}

// ── Determinism ─────────────────────────────────────────────────────────

fn certificate_bytes(dir: &Path) -> Vec<(String, Vec<u8>)> {
    [
        "asserted.tsv",
        "derivations.tsv",
        "skolem.tsv",
        "asserted.sha256",
    ]
    .iter()
    .map(|f| {
        (
            f.to_string(),
            std::fs::read(dir.join(f)).unwrap_or_default(),
        )
    })
    .collect()
}

/// The name is a function of the blank node's label and nothing else, so two
/// runs over one store, and two stores loaded from one file, write the same
/// certificate bytes.
#[test]
fn the_names_and_the_certificate_bytes_are_deterministic() {
    let nt = issue_example();
    let g = store(&nt);
    let (a, b) = (scratch("det-a"), scratch("det-b"));
    run(&g, "owl-rl", false, Some(&a));
    run(&g, "owl-rl", false, Some(&b));
    let other = store(&nt);
    let c = scratch("det-c");
    run(&other, "owl-rl", false, Some(&c));
    assert_eq!(
        certificate_bytes(&a),
        certificate_bytes(&b),
        "two runs over one store"
    );
    assert_eq!(
        certificate_bytes(&a),
        certificate_bytes(&c),
        "two loads of one file"
    );

    let asserted = std::fs::read_to_string(a.join("asserted.tsv")).unwrap();
    assert!(
        asserted
            .lines()
            .any(|l| l == format!("{}\t{INVERSE}\t{}", named("inv"), ex("r"))),
        "asserted.tsv does not carry the named node:\n{asserted}"
    );
    assert!(
        !asserted.contains("_:inv"),
        "asserted.tsv still carries the blank node:\n{asserted}"
    );
    let map = std::fs::read_to_string(a.join("skolem.tsv")).expect("skolem.tsv");
    assert_eq!(map, format!("_:inv\t{}\n", named("inv")));
}

// ── The certificate ─────────────────────────────────────────────────────

/// A holder of the store recomputes the digest the certificate recorded. The
/// store has the blank node and the certificate the IRI, so the recomputation
/// has to name the node the way the run did, or every such certificate would
/// read as "about a different graph".
#[test]
fn the_certificate_still_binds_to_its_store() {
    let g = store(&issue_example());
    let dir = scratch("binds");
    run(&g, "owl-rl", false, Some(&dir));
    let asserted = std::fs::read_to_string(dir.join("asserted.tsv")).unwrap();
    assert!(
        asserted.contains(&named("inv")),
        "the certificate is not the named copy:\n{asserted}"
    );
    let r = open_ontologies::reason::certificate_binds_to_store(&g, &dir, &ScopeRequest::Unscoped)
        .expect("the check runs");
    assert_eq!(r["matches"], true, "{r}");
    let (digest, _) =
        open_ontologies::reason::asserted_digest(&g, &ScopeRequest::Unscoped).unwrap();
    let recorded = std::fs::read_to_string(dir.join("asserted.sha256")).unwrap();
    assert_eq!(
        recorded.trim(),
        digest,
        "asserted_digest disagrees with the file"
    );
}

/// The certificate index a projection or closure diff compares is read in the
/// store's spelling, so a graph that holds `_:inv rdfs:subPropertyOf :u` and
/// not the `owl:inverseOf` triple compares equal on it to one that holds both.
#[test]
fn the_certificate_index_reads_back_in_the_store_spelling() {
    let mut nt = issue_example();
    nt.push_str(&line(&ex("t"), SUBPROP, &ex("u")));
    let g = store(&nt);
    let dir = scratch("index");
    run(&g, "owl-rl", false, Some(&dir));
    let index = open_ontologies::projection_entailment::CertificateIndex::read(&dir).unwrap();
    let closure = index.closure();
    assert!(
        closure.contains(&t("_:inv", SUBPROP, &ex("u"))),
        "{closure:?}"
    );
    assert!(
        closure
            .iter()
            .all(|x| ![&x.0, &x.1, &x.2].iter().any(|y| y.contains(GENID)))
    );
    assert_eq!(
        index.membership(&t(&ex("a"), &ex("t"), &ex("b"))),
        open_ontologies::projection_entailment::Membership::Derived
    );
}

/// A pack carries `skolem.tsv` with the certificate. The sender's coverage
/// check names the packed graph the way the run did, so it does not refuse its
/// own certificate as resting on assertions the graph lacks, and the step whose
/// predicate is a named inverse is not counted as a conclusion missing from the
/// pack, because no pack can hold it. The receiver's checker run is below, with
/// the other checker runs.
#[test]
fn a_pack_carries_the_map_and_its_certificate_is_about_the_pack() {
    let path = packed("pack");
    let pack: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let files = &pack["manifest"]["certificate"]["files"];
    assert_eq!(
        files["skolem.tsv"],
        format!("_:inv\t{}\n", named("inv")),
        "{files}"
    );
    assert!(
        files["asserted.tsv"]
            .as_str()
            .unwrap()
            .contains(&named("inv")),
        "{files}"
    );
}

/// The issue example, reasoned with materialisation and a certificate, then
/// packed with that certificate. The pack's path.
fn packed(name: &str) -> PathBuf {
    let g = store(&issue_example());
    let dir = scratch(&format!("{name}-cert"));
    run(&g, "owl-rl", true, Some(&dir));
    let path = scratch(&format!("{name}-out")).join("inverse.oopack");
    Packer::new(g)
        .pack(&PackRequest {
            path: path.to_str().unwrap(),
            name: "inverse",
            version: "1.0.0",
            evidence: None,
            certificate_dir: Some(&dir),
            profile_claimed: Some("owl-rl"),
        })
        .expect("the sender accepts its own certificate");
    path
}

// ── The checker ─────────────────────────────────────────────────────────

fn lean_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("lean")
}

fn skip() -> bool {
    let lake = Command::new("lake")
        .arg("--version")
        .current_dir(lean_dir())
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    common::skip_unless(
        lake,
        "lake (the Lean 4 build tool)",
        "install elan from https://github.com/leanprover/elan; lean/lean-toolchain pins the version",
    )
}

/// Build `oo-cert` and `oo-refute` once per test binary. The proofs are part of
/// the build, so a failure here is a failure, never a skip.
fn checker() -> &'static Path {
    static BUILT: OnceLock<PathBuf> = OnceLock::new();
    BUILT.get_or_init(|| {
        let out = Command::new("lake")
            .args(["build", "oo-cert", "oo-refute"])
            .current_dir(lean_dir())
            .output()
            .expect("run lake build");
        assert!(
            out.status.success(),
            "lake build failed:\n{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let exe = lean_dir()
            .join(".lake")
            .join("build")
            .join("bin")
            .join("oo-cert");
        assert!(exe.exists(), "checker binary missing at {}", exe.display());
        exe
    })
}

fn check(dir: &Path) -> (bool, String) {
    let out = Command::new(checker())
        .arg(dir.join("asserted.tsv"))
        .arg(dir.join("derivations.tsv"))
        .output()
        .expect("run oo-cert");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.success(), text)
}

/// The Lean checkers accept every certificate above that concludes through a
/// named inverse, unchanged: the IRI is an IRI to them like any other. `oo-cert`
/// for the three derivation certificates, and `oo-refute` for the refutation of
/// an irreflexive inverse.
#[test]
fn the_lean_checker_accepts_the_certificates() {
    if skip() {
        return;
    }
    checker();

    // The receiver of a pack: the checker accepts, and the certificate is
    // about the pack, every conclusion but the named step in its graph.
    let path = packed("pack-lean");
    let r: serde_json::Value = serde_json::from_str(
        &Packer::new(Arc::new(GraphStore::new()))
            .unpack(
                path.to_str().unwrap(),
                &UnpackOptions {
                    verify_only: false,
                    check_certificate: true,
                    checker: Some(checker().to_path_buf()),
                    refute_checker: None,
                    certificate_out_dir: None,
                    load_even_if_refused: false,
                },
            )
            .expect("unpack reports"),
    )
    .unwrap();
    assert_eq!(r["certificate"]["verdict"], "certificate_accepted", "{r:#}");
    assert_eq!(
        r["certificate"]["coverage"]["in_certificate_only"], 0,
        "{r:#}"
    );
    assert_eq!(
        r["certificate"]["coverage"]["conclusions_not_in_pack"], 0,
        "{r:#}"
    );
    assert_eq!(r["loaded"], true, "{r:#}");

    let g = store(
        &[
            line("_:inv", INVERSE, &ex("r")),
            line("_:inv", TYPE, IRREFLEXIVE),
            line(&ex("a"), &ex("r"), &ex("a")),
        ]
        .concat(),
    );
    let dir = scratch("lean-clash");
    let r = run(&g, "owl-rl", false, Some(&dir));
    assert_eq!(
        r["inconsistency"]["refutation"]["checker"]["status"], "accepted",
        "oo-refute did not accept the refutation through the named inverse: {r}"
    );
    assert_eq!(r["inconsistency"]["checked_by_lean"], true, "{r}");

    let chain = [
        line(&ex("t"), CHAIN, "_:l1"),
        line("_:l1", FIRST, &ex("p")),
        line("_:l1", REST, "_:l2"),
        line("_:l2", FIRST, "_:inv"),
        line("_:l2", REST, NIL),
        line("_:inv", INVERSE, &ex("q")),
        line(&ex("a"), &ex("p"), &ex("b")),
        line(&ex("c"), &ex("q"), &ex("b")),
    ]
    .concat();
    let object = [
        line(&ex("p"), INVERSE, "_:y"),
        line("_:y", SUBPROP, &ex("t")),
        line(&ex("a"), &ex("p"), &ex("b")),
    ]
    .concat();
    for (name, nt, goal) in [
        ("issue", issue_example(), t(&ex("a"), &ex("t"), &ex("b"))),
        ("chain", chain, t(&ex("a"), &ex("t"), &ex("c"))),
        ("object", object, t(&ex("b"), &ex("t"), &ex("a"))),
        (
            "equivalent",
            equivalent_domain_range(),
            t(&ex("a"), &ex("e"), &ex("b")),
        ),
    ] {
        let g = store(&nt);
        let dir = scratch(&format!("lean-{name}"));
        run(&g, "owl-rl-ext", false, Some(&dir));
        let derivations = std::fs::read_to_string(dir.join("derivations.tsv")).unwrap();
        let goal_line = format!("\t{}\t{}\t{}\t", goal.0, goal.1, goal.2);
        assert!(
            derivations.contains(&goal_line),
            "{name}: the goal is not derived:\n{derivations}"
        );
        let (ok, text) = check(&dir);
        assert!(
            ok,
            "{name}: oo-cert rejected the certificate:\n{text}\n{derivations}"
        );
    }
}
