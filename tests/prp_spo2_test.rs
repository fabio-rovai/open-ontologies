// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! `prp-spo2`, the property-chain rule of OWL 2 RL (#504).
//!
//! `p owl:propertyChainAxiom ( p1 ... pn )` with a path `u1 p1 u2`, ...,
//! `un pn un+1` gives `u1 p un+1`. The engine did not have the rule, so a
//! `SubObjectPropertyOf(ObjectPropertyChain(...) ...)` axiom was loaded and
//! then ignored at every profile.
//!
//! Three things are pinned here.
//!
//!   1. What the rule derives: the issue's own ontology, chains of one, two and
//!      three members, a chain that mentions its own property, and a conclusion
//!      that other rules go on to use.
//!   2. What it does not derive: nothing from an empty chain, nothing from an
//!      axiom triple or a list cell that exists only as a conclusion, nothing
//!      at the `rdfs` profile, nothing with a literal subject.
//!   3. That the certificate checker agrees with the engine about the premise
//!      order, and can say no: four hand-forged steps are each rejected.
//!
//! The third group needs a Lean toolchain (`lake`). Without one those tests
//! skip loudly through `common::skip_unless`; the CI job that installs Lean
//! runs them with `OO_REQUIRE_FIXTURES=1`, which turns that skip into a failure.

mod common;

use open_ontologies::graph::GraphStore;
use open_ontologies::reason::{CHAINED_RULES, InferenceTarget, RULES_EVALUATED, Reasoner};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, OnceLock};

const PREFIXES: &str = r#"
    @prefix : <http://ex.org/> .
    @prefix owl: <http://www.w3.org/2002/07/owl#> .
    @prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
    @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
"#;

const RDF_TYPE: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>";
const RDF_FIRST: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#first>";
const RDF_REST: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#rest>";
const RDF_NIL: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#nil>";
const CHAIN: &str = "<http://www.w3.org/2002/07/owl#propertyChainAxiom>";

type Triple = (String, String, String);

fn ex(local: &str) -> String {
    format!("<http://ex.org/{local}>")
}

fn triple(s: &str, p: &str, o: &str) -> Triple {
    (ex(s), ex(p), ex(o))
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("oo-spo2-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Reason over `ttl` at `profile`, materialise, and hand back the report and
/// the closure.
fn closure(ttl: &str, profile: &str) -> (serde_json::Value, Vec<Triple>) {
    let store = Arc::new(GraphStore::new());
    store.load_turtle(&format!("{PREFIXES}{ttl}"), None).unwrap();
    let out = Reasoner::run(&store, profile, true).unwrap();
    (serde_json::from_str(&out).unwrap(), store.all_triples().unwrap())
}

/// The same, with a certificate written to `dir`.
fn certified(ttl: &str, profile: &str, dir: &Path) -> (serde_json::Value, Vec<Triple>) {
    let store = Arc::new(GraphStore::new());
    store.load_turtle(&format!("{PREFIXES}{ttl}"), None).unwrap();
    let out =
        Reasoner::run_full(&store, profile, true, InferenceTarget::DefaultGraph, Some(dir)).unwrap();
    (serde_json::from_str(&out).unwrap(), store.all_triples().unwrap())
}

/// The `prp-spo2` lines of a certificate.
fn chain_lines(dir: &Path) -> Vec<String> {
    std::fs::read_to_string(dir.join("derivations.tsv"))
        .unwrap()
        .lines()
        .filter(|l| l.starts_with("prp-spo2\t"))
        .map(str::to_string)
        .collect()
}

// ── What the rule derives ───────────────────────────────────────────────

#[test]
fn the_rule_is_declared_at_owl_rl() {
    assert!(
        RULES_EVALUATED.contains(&("prp-spo2", "owl-rl")),
        "prp-spo2 is an OWL 2 RL rule and runs at the owl-rl profile"
    );
    assert!(
        CHAINED_RULES.contains(&"prp-spo2"),
        "its premise list is as long as the chain, so it is not a fixed-arity rule"
    );
}

/// The ontology of issue #504, in the functional syntax it was reported in.
#[test]
fn the_ontology_of_the_issue_infers_the_chained_pair() {
    let dir = scratch("issue");
    let ofn = dir.join("premise.ofn");
    std::fs::write(
        &ofn,
        "Prefix(:=<http://example.org/>)\n\
         Ontology(\n\
         Declaration(ObjectProperty(:r)) Declaration(ObjectProperty(:s)) Declaration(ObjectProperty(:t))\n\
         SubObjectPropertyOf(ObjectPropertyChain(:r :s) :t)\n\
         ObjectPropertyAssertion(:r :a :b)\n\
         ObjectPropertyAssertion(:s :b :c)\n\
         )\n",
    )
    .unwrap();
    let store = Arc::new(GraphStore::new());
    store.load_file(ofn.to_str().unwrap()).unwrap();
    let cert = dir.join("cert");
    let out =
        Reasoner::run_full(&store, "owl-rl", true, InferenceTarget::DefaultGraph, Some(&cert)).unwrap();
    let r: serde_json::Value = serde_json::from_str(&out).unwrap();

    assert_eq!(r["inferred_count"], 1, "one pair, and nothing else: {r}");
    assert_eq!(r["certificate"]["derivations"], 1, "{r}");
    assert_eq!(r["certificate"]["by_rule"]["prp-spo2"], 1, "the rule is named in the summary: {r}");
    let wanted = (
        "<http://example.org/a>".to_string(),
        "<http://example.org/t>".to_string(),
        "<http://example.org/c>".to_string(),
    );
    assert!(store.all_triples().unwrap().contains(&wanted), ":a :t :c is not in the closure");
}

#[test]
fn a_chain_of_one_two_and_three_members() {
    let (r, all) = closure(":p owl:propertyChainAxiom ( :q ) . :x :q :y .", "owl-rl");
    assert_eq!(r["inferred_count"], 1, "{r}");
    assert!(all.contains(&triple("x", "p", "y")), "a one-member chain is a subproperty");

    let (r, all) = closure(":t owl:propertyChainAxiom ( :r :s ) . :a :r :b . :b :s :c .", "owl-rl");
    assert_eq!(r["inferred_count"], 1, "{r}");
    assert!(all.contains(&triple("a", "t", "c")));

    let (r, all) = closure(
        ":t owl:propertyChainAxiom ( :r :s :u ) . :a :r :b . :b :s :c . :c :u :d .",
        "owl-rl",
    );
    assert_eq!(r["inferred_count"], 1, "the two-link prefix concludes nothing: {r}");
    assert!(all.contains(&triple("a", "t", "d")));
    assert!(!all.contains(&triple("a", "t", "c")));
}

#[test]
fn it_runs_at_owl_rl_ext_and_not_at_rdfs() {
    let ttl = ":t owl:propertyChainAxiom ( :r :s ) . :a :r :b . :b :s :c .";
    let (r, all) = closure(ttl, "owl-rl-ext");
    assert_eq!(r["inferred_count"], 1, "{r}");
    assert!(all.contains(&triple("a", "t", "c")));

    let (r, all) = closure(ttl, "rdfs");
    assert_eq!(r["inferred_count"], 0, "prp-spo2 is not an RDFS rule: {r}");
    assert!(!all.contains(&triple("a", "t", "c")));
}

/// Two paths lead to the same pair. The closure holds it once, the certificate
/// justifies it once, and the derivation DAG keeps both ways of reaching it.
#[test]
fn a_second_path_to_the_same_pair_is_recorded_once_in_the_certificate() {
    let ttl = ":t owl:propertyChainAxiom ( :r :s ) .
               :a :r :b1 . :b1 :s :c .
               :a :r :b2 . :b2 :s :c .";
    let dir = scratch("two-paths");
    let (r, all) = certified(ttl, "owl-rl", &dir);
    assert_eq!(r["inferred_count"], 1, "{r}");
    assert_eq!(r["certificate"]["derivations"], 1, "{r}");
    assert!(all.contains(&triple("a", "t", "c")));
    assert_eq!(chain_lines(&dir).len(), 1, "one line per inferred triple");

    let store = Arc::new(GraphStore::new());
    store.load_turtle(&format!("{PREFIXES}{ttl}"), None).unwrap();
    let dag = Reasoner::derivation_graph(&store, "owl-rl").unwrap();
    let ways: Vec<_> = dag.instances.iter().filter(|i| i.rule == "prp-spo2").collect();
    assert_eq!(ways.len(), 2, "every path is a rule instance: {ways:?}");
    assert!(ways.iter().all(|i| i.conclusion == triple("a", "t", "c")));
    let through = |b: &str| ways.iter().any(|i| i.premises.contains(&triple("a", "r", b)));
    assert!(through("b1") && through("b2"), "one instance per middle node: {ways:?}");
}

/// A path is not followed twice from one start. The number of paths along a
/// chain is the product of the fan-out at each link, so following every one
/// costs nodes to the power of the chain's length: fourteen nodes joined in
/// every direction under a chain of six took over a minute, and under this
/// chain of twelve the run did not end. Only the derivation DAG needs every
/// path. Without it a node reached a second time at the same depth from the
/// same start is not expanded again, because every end below it has been
/// concluded already.
#[test]
fn a_long_chain_over_a_dense_graph_ends() {
    let n = 14;
    let mut ttl = format!(":t owl:propertyChainAxiom ( {}) .\n", ":q ".repeat(12));
    for i in 0..n {
        for j in 0..n {
            ttl.push_str(&format!(":n{i} :q :n{j} .\n"));
        }
    }
    let (r, all) = closure(&ttl, "owl-rl");
    assert_eq!(r["inferred_count"], n * n, "{r}");
    for i in 0..n {
        for j in 0..n {
            assert!(all.contains(&triple(&format!("n{i}"), "t", &format!("n{j}"))));
        }
    }
}

/// Not expanding a node twice loses no conclusion, and what has been seen
/// from one start says nothing about another. `:c` is reached from `:a`
/// through `:b1` and again through `:b2`; both ends beyond it are concluded
/// once. `:a2` reaches `:c` through `:b2` alone, a node `:a` had already
/// passed, and still gets both ends. The derivation DAG keeps all six paths.
#[test]
fn a_node_reached_twice_keeps_every_conclusion_beyond_it() {
    let ttl = ":t owl:propertyChainAxiom ( :r :s :u ) .
               :a :r :b1 . :a :r :b2 . :a2 :r :b2 .
               :b1 :s :c . :b2 :s :c .
               :c :u :d1 . :c :u :d2 .";
    let dir = scratch("twice");
    let (r, all) = certified(ttl, "owl-rl", &dir);
    assert_eq!(r["inferred_count"], 4, "{r}");
    for (from, to) in [("a", "d1"), ("a", "d2"), ("a2", "d1"), ("a2", "d2")] {
        assert!(all.contains(&triple(from, "t", to)), "{from} t {to} is missing");
    }
    assert_eq!(chain_lines(&dir).len(), 4, "one line per inferred triple");
    // Both lines for `:a` record the first path met, so they pass through the
    // same middle node. Which of the two that is depends on the store's order.
    let lines = chain_lines(&dir);
    let through = |b: &str| {
        lines.iter().filter(|l| l.contains(&format!("{}\t{}\t{}", ex("a"), ex("r"), ex(b)))).count()
    };
    assert_eq!(through("b1") + through("b2"), 2, "{lines:?}");
    assert!(through("b1") == 0 || through("b2") == 0, "{lines:?}");

    let store = Arc::new(GraphStore::new());
    store.load_turtle(&format!("{PREFIXES}{ttl}"), None).unwrap();
    let dag = Reasoner::derivation_graph(&store, "owl-rl").unwrap();
    let ways = dag.instances.iter().filter(|i| i.rule == "prp-spo2").count();
    assert_eq!(ways, 6, "the derivation DAG keeps every path");
}

/// The premises of a step, in the order the checker reads them: the axiom
/// triple, the list cells from its head to `rdf:nil`, then the path.
#[test]
fn the_certificate_line_lists_the_axiom_the_list_and_then_the_path() {
    let dir = scratch("order");
    certified(":t owl:propertyChainAxiom ( :r :s ) . :a :r :b . :b :s :c .", "owl-rl", &dir);
    let lines = chain_lines(&dir);
    assert_eq!(lines.len(), 1);
    let f: Vec<&str> = lines[0].split('\t').collect();
    assert_eq!(f.len(), 1 + 3 + 3 * 7, "rule, conclusion, seven premises: {f:?}");
    let (t, r, s) = (ex("t"), ex("r"), ex("s"));
    let (a, b, c) = (ex("a"), ex("b"), ex("c"));
    assert_eq!(&f[1..4], [a.as_str(), t.as_str(), c.as_str()], "the conclusion");
    let (l0, l1) = (f[6], f[12]);
    let wanted: Vec<&str> = vec![
        &t, CHAIN, l0, //
        l0, RDF_FIRST, &r, //
        l0, RDF_REST, l1, //
        l1, RDF_FIRST, &s, //
        l1, RDF_REST, RDF_NIL, //
        &a, &r, &b, //
        &b, &s, &c,
    ];
    assert_eq!(&f[4..], wanted.as_slice());
}

/// The conclusion is an ordinary triple of the closure: `rdfs2` types its
/// subject, and a second chain reads it as a link.
#[test]
fn the_conclusion_feeds_the_other_rules_to_a_fixpoint() {
    let ttl = ":t owl:propertyChainAxiom ( :r :s ) . :a :r :b . :b :s :c .
               :t rdfs:domain :D .
               :w owl:propertyChainAxiom ( :t :v ) . :c :v :e .";
    let (r, all) = closure(ttl, "owl-rl");
    assert!(all.contains(&triple("a", "t", "c")), "{r}");
    assert!(all.contains(&(ex("a"), RDF_TYPE.to_string(), ex("D"))), "rdfs2 over the conclusion");
    assert!(all.contains(&triple("a", "w", "e")), "a chain over a chained pair");
    assert_eq!(r["inferred_count"], 3, "{r}");
    assert_eq!(r["fixpoint_reached"], true, "{r}");

    // One run is the whole closure: a second one over its output adds nothing.
    let store = Arc::new(GraphStore::new());
    store.load_turtle(&format!("{PREFIXES}{ttl}"), None).unwrap();
    Reasoner::run(&store, "owl-rl", true).unwrap();
    let again: serde_json::Value =
        serde_json::from_str(&Reasoner::run(&store, "owl-rl", true).unwrap()).unwrap();
    assert_eq!(again["inferred_count"], 0, "{again}");
}

/// A chain may name its own property. `:t` is then closed under following one
/// more `:r`, which takes one round per link.
#[test]
fn a_chain_that_mentions_its_own_property_runs_to_the_end() {
    let ttl = ":t owl:propertyChainAxiom ( :t :r ) .
               :a :t :b . :b :r :c . :c :r :d . :d :r :e .";
    let (r, all) = closure(ttl, "owl-rl");
    for end in ["c", "d", "e"] {
        assert!(all.contains(&triple("a", "t", end)), ":a :t :{end} is missing: {r}");
    }
    assert_eq!(r["inferred_count"], 3, "{r}");
    assert_eq!(r["fixpoint_reached"], true, "{r}");
}

/// A chain that names its own property can meet its own conclusion as a link:
/// `( :p )` over `:x :p :y`, or `( :t :r )` where `:r` loops at the end of a
/// `:t` pair. That instance concludes a triple from itself, and the derivation
/// DAG must not carry it, because a justification that cites its own conclusion
/// justifies nothing.
#[test]
fn a_step_never_cites_its_own_conclusion() {
    for ttl in [
        ":p owl:propertyChainAxiom ( :p ) . :x :p :y .",
        ":t owl:propertyChainAxiom ( :t :r ) . :a :t :b . :b :r :b .",
    ] {
        let (r, _) = closure(ttl, "owl-rl");
        assert_eq!(r["inferred_count"], 0, "{ttl}: {r}");
        let store = Arc::new(GraphStore::new());
        store.load_turtle(&format!("{PREFIXES}{ttl}"), None).unwrap();
        let dag = Reasoner::derivation_graph(&store, "owl-rl").unwrap();
        let circular: Vec<_> =
            dag.instances.iter().filter(|i| i.premises.contains(&i.conclusion)).collect();
        assert!(circular.is_empty(), "{ttl}: {circular:?}");
    }
}

// ── What the rule does not derive ───────────────────────────────────────

/// `:t owl:propertyChainAxiom ()`. Read literally, the specification's condition
/// for a chain of no properties would make `:t` reflexive on everything. The
/// engine concludes nothing from it, and the checker has no step for it.
#[test]
fn an_empty_chain_concludes_nothing() {
    let (r, all) = closure(":t owl:propertyChainAxiom () . :a :r :b . :b :s :c .", "owl-rl");
    assert_eq!(r["inferred_count"], 0, "{r}");
    assert!(all.iter().all(|(_, p, _)| *p != ex("t")), "no :t pair may appear: {all:?}");
}

/// The axiom triple is syntax and is read from the asserted graph. Here it is
/// only a conclusion (of `rdfs7`, through a subproperty of
/// `owl:propertyChainAxiom`), and the rule does not fire on it.
#[test]
fn an_axiom_triple_that_is_only_derived_is_not_used() {
    let ttl = ":chainOf rdfs:subPropertyOf owl:propertyChainAxiom .
               :t :chainOf ( :r :s ) . :a :r :b . :b :s :c .";
    let (r, all) = closure(ttl, "owl-rl");
    let derived_axiom = all.iter().any(|(s, p, _)| *s == ex("t") && p == CHAIN);
    assert!(derived_axiom, "rdfs7 should have concluded the axiom triple: {r}");
    assert!(!all.contains(&triple("a", "t", "c")), "the rule read a derived axiom triple");
}

/// The same for a list cell. `:l0` has no asserted `rdf:first`; `rdfs7` supplies
/// one, and the list is still not a list anyone wrote.
#[test]
fn a_list_cell_that_is_only_derived_is_not_used() {
    let ttl = ":firstOf rdfs:subPropertyOf rdf:first .
               :t owl:propertyChainAxiom :l0 .
               :l0 :firstOf :r ; rdf:rest :l1 .
               :l1 rdf:first :s ; rdf:rest rdf:nil .
               :a :r :b . :b :s :c .";
    let (r, all) = closure(ttl, "owl-rl");
    let derived_cell = all.contains(&(ex("l0"), RDF_FIRST.to_string(), ex("r")));
    assert!(derived_cell, "rdfs7 should have concluded the cell: {r}");
    assert!(!all.contains(&triple("a", "t", "c")), "the rule read a derived list cell");
}

/// A list that never reaches `rdf:nil` is not a list, and neither is one whose
/// `rdf:rest` comes back to itself.
#[test]
fn a_malformed_list_is_not_read() {
    let open = ":t owl:propertyChainAxiom :l0 . :l0 rdf:first :r ; rdf:rest :l1 .
                :l1 rdf:first :s . :a :r :b . :b :s :c .";
    let (r, all) = closure(open, "owl-rl");
    assert!(!all.contains(&triple("a", "t", "c")), "an unterminated list was read: {r}");

    let cyclic = ":t owl:propertyChainAxiom :l0 . :l0 rdf:first :r ; rdf:rest :l0 .
                  :a :r :b . :b :r :c .";
    let (r, all) = closure(cyclic, "owl-rl");
    assert!(all.iter().all(|(_, p, _)| *p != ex("t")), "a cyclic list was read: {r}");
}

/// A literal can end a path and cannot start or continue one, because a literal
/// is never the subject of a triple. So the conclusion's subject is always the
/// subject of the first link, and the run refuses nothing.
#[test]
fn a_literal_may_end_a_path_and_never_starts_one() {
    let ttl = r#":t owl:propertyChainAxiom ( :r :s ) .
               :a :r :b . :b :s "the end" .
               :c :r "a dead end" . :d :s :e .
               :p owl:propertyChainAxiom ( :q ) . :x :q "one link" ."#;
    let (r, all) = closure(ttl, "owl-rl");
    assert!(all.contains(&(ex("a"), ex("t"), "\"the end\"".to_string())), "{r}\n{all:?}");
    assert!(all.contains(&(ex("x"), ex("p"), "\"one link\"".to_string())), "{r}\n{all:?}");
    assert_eq!(r["inferred_count"], 2, "the path through a literal goes nowhere: {r}");
    assert!(
        r.get("skipped_unserialisable").is_none(),
        "no conclusion had to be refused, because none has a literal subject: {r}"
    );
    assert!(all.iter().all(|(s, _, _)| !s.starts_with('"')), "{all:?}");
}

/// The incremental path joins a delta against the closure and does not follow
/// chains, so it must not produce a different closure from the full reasoner.
/// A delta that states a chain, or a delta added to a store that already holds
/// one (the new link may complete a path), is handed to the full reasoner.
#[test]
fn the_incremental_path_hands_a_property_chain_to_the_full_reasoner() {
    use open_ontologies::reason_incremental::IncrementalReasoner;
    let t = |s: &str, p: &str, o: &str| (s.to_string(), p.to_string(), o.to_string());

    assert!(IncrementalReasoner::applies_to(&[t(&ex("t"), CHAIN, "_:l")]).is_err());
    assert!(IncrementalReasoner::applies_to(&[t(&ex("a"), &ex("r"), &ex("b"))]).is_ok());

    let store = Arc::new(GraphStore::new());
    store
        .load_turtle(&format!("{PREFIXES}:t owl:propertyChainAxiom ( :r :s ) . :b :s :c ."), None)
        .unwrap();
    let out: serde_json::Value = serde_json::from_str(
        &IncrementalReasoner::run(&store, &[t(&ex("a"), &ex("r"), &ex("b"))], false).unwrap(),
    )
    .unwrap();
    assert_eq!(out["incremental"], false, "{out}");
    assert!(out["reason"].as_str().unwrap_or("").contains("owl:propertyChainAxiom"), "{out}");

    // The control: with no chain in the store the same delta is incremental.
    let plain = Arc::new(GraphStore::new());
    plain.load_turtle(&format!("{PREFIXES}:b :s :c ."), None).unwrap();
    let out: serde_json::Value = serde_json::from_str(
        &IncrementalReasoner::run(&plain, &[t(&ex("a"), &ex("r"), &ex("b"))], false).unwrap(),
    )
    .unwrap();
    assert_ne!(out["incremental"], false, "{out}");
}

// ── The checker ─────────────────────────────────────────────────────────

fn lean_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("lean")
}

fn lake_available() -> bool {
    // Run from `lean/`: elan resolves the toolchain from the working
    // directory's `lean-toolchain`, and the crate root has none.
    Command::new("lake")
        .arg("--version")
        .current_dir(lean_dir())
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn skip() -> bool {
    common::skip_unless(
        lake_available(),
        "lake (the Lean 4 build tool)",
        "install elan from https://github.com/leanprover/elan; lean/lean-toolchain pins the version",
    )
}

/// Build the checker once per test binary. The proofs are part of the build,
/// so a failure here is a failure, never a skip.
fn checker() -> &'static Path {
    static BUILT: OnceLock<PathBuf> = OnceLock::new();
    BUILT.get_or_init(|| {
        let out = Command::new("lake")
            .arg("build")
            .current_dir(lean_dir())
            .output()
            .expect("run lake build");
        assert!(
            out.status.success(),
            "lake build failed:\n{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let exe = lean_dir().join(".lake").join("build").join("bin").join("oo-cert");
        assert!(exe.exists(), "checker binary missing at {}", exe.display());
        exe
    })
}

/// Run the checker on a certificate directory. Returns (accepted, output).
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

/// Every shape above that fires the rule, checked by the Lean checker: the
/// engine and the checker agree on the premise order at every chain length.
#[test]
fn the_checker_accepts_every_chain_the_engine_follows() {
    if skip() {
        return;
    }
    let cases = [
        ("issue", ":t owl:propertyChainAxiom ( :r :s ) . :a :r :b . :b :s :c .", 1),
        ("one", ":p owl:propertyChainAxiom ( :q ) . :x :q :y .", 1),
        (
            "three",
            ":t owl:propertyChainAxiom ( :r :s :u ) . :a :r :b . :b :s :c . :c :u :d .",
            1,
        ),
        (
            "two-paths",
            ":t owl:propertyChainAxiom ( :r :s ) . :a :r :b1 . :b1 :s :c . :a :r :b2 . :b2 :s :c .",
            1,
        ),
        (
            "literal-end",
            ":t owl:propertyChainAxiom ( :r :s ) . :a :r :b . :b :s \"the end\" .",
            1,
        ),
        (
            "own-property",
            ":t owl:propertyChainAxiom ( :t :r ) . :a :t :b . :b :r :c . :c :r :d . :d :r :e .",
            3,
        ),
        (
            "feeds",
            ":t owl:propertyChainAxiom ( :r :s ) . :a :r :b . :b :s :c . :t rdfs:domain :D .
             :w owl:propertyChainAxiom ( :t :v ) . :c :v :e .",
            2,
        ),
    ];
    for profile in ["owl-rl", "owl-rl-ext"] {
        for (name, ttl, chained) in cases {
            let dir = scratch(&format!("accept-{profile}-{name}"));
            let (r, _) = certified(ttl, profile, &dir);
            assert_eq!(
                r["certificate"]["by_rule"]["prp-spo2"], chained,
                "{profile} {name}: {r}"
            );
            assert_eq!(r["certificate"]["derivations"], r["inferred_count"], "{profile} {name}: {r}");
            let (ok, out) = check(&dir);
            assert!(ok, "{profile} {name}: the checker refused the engine's own certificate:\n{out}");
            assert!(out.contains("\"ok\":true"), "{profile} {name}: {out}");
        }
    }
}

/// The list is cited as it was asserted (#509), also when the rule first fires
/// in the second round. `:q owl:sameAs :q2` makes eq-rep-o write
/// `cell rdf:first :q2` beside the asserted cell, and `:p owl:sameAs :p2` makes
/// eq-rep-s write `:p2 owl:propertyChainAxiom l` beside the asserted axiom. Both
/// are in the closure by the time the path is complete, because its first link
/// is itself a conclusion of rdfs7.
#[test]
fn the_chain_is_cited_as_it_was_asserted_when_the_rule_fires_late() {
    if skip() {
        return;
    }
    let cases = [
        (
            "member-alias",
            ":p owl:propertyChainAxiom ( :q :r ) . :q owl:sameAs :q2 .
             :sub rdfs:subPropertyOf :q . :a :sub :b . :b :r :c .",
            "p",
        ),
        (
            "property-alias",
            ":p owl:propertyChainAxiom ( :q :r ) . :p owl:sameAs :p2 .
             :sub rdfs:subPropertyOf :q . :a :sub :b . :b :r :c .",
            "p2",
        ),
        (
            "aliased-link",
            ":p owl:propertyChainAxiom ( :q :r ) . :q owl:sameAs :q2 .
             :a :q2 :b . :b :r :c .",
            "p",
        ),
    ];
    for (name, ttl, property) in cases {
        let dir = scratch(&format!("late-{name}"));
        let (r, all) = certified(ttl, "owl-rl", &dir);
        assert!(r["iterations"].as_u64().unwrap() >= 3, "{name}: the rule should fire in round 2: {r}");
        let (ok, out) = check(&dir);
        assert!(ok, "{name}: the checker refused the engine's own certificate:\n{out}");
        assert!(
            all.contains(&triple("a", property, "c")),
            "{name}: the closure does not hold :a :{property} :c"
        );
        for line in chain_lines(&dir) {
            assert!(
                !line.contains("q2>\t") && !line.contains("<http://ex.org/p2>\t<http://www.w3.org/2002/07/owl#propertyChainAxiom>"),
                "{name}: a chain step cites an alias the list never named: {line}"
            );
        }
    }
}

/// A hand-written certificate over the issue's graph, with one `prp-spo2` line.
fn forged(name: &str, asserted: &[[&str; 3]], line: &str) -> (bool, String) {
    let dir = scratch(&format!("forged-{name}"));
    let graph: String = asserted.iter().map(|t| format!("{}\t{}\t{}\n", t[0], t[1], t[2])).collect();
    std::fs::write(dir.join("asserted.tsv"), graph).unwrap();
    std::fs::write(dir.join("derivations.tsv"), format!("{line}\n")).unwrap();
    check(&dir)
}

/// The checker can say no to a chain step. Each forged line differs from the
/// honest one in a single respect, and the honest one is accepted first, so a
/// rejection below is about that respect and not about the fixture.
#[test]
fn forged_chain_steps_are_rejected() {
    if skip() {
        return;
    }
    let (a, b, c, d) = ("<http://ex.org/a>", "<http://ex.org/b>", "<http://ex.org/c>", "<http://ex.org/d>");
    let (r, s, t) = ("<http://ex.org/r>", "<http://ex.org/s>", "<http://ex.org/t>");
    let (l0, l1) = ("_:l0", "_:l1");
    let graph = [
        [t, CHAIN, l0],
        [l0, RDF_FIRST, r],
        [l0, RDF_REST, l1],
        [l1, RDF_FIRST, s],
        [l1, RDF_REST, RDF_NIL],
        [a, r, b],
        [b, s, c],
        // Two more links that are in the graph and on no path from `a`.
        [d, s, c],
        [a, r, a],
    ];
    let list = format!(
        "{t}\t{CHAIN}\t{l0}\t{l0}\t{RDF_FIRST}\t{r}\t{l0}\t{RDF_REST}\t{l1}\t{l1}\t{RDF_FIRST}\t{s}\t{l1}\t{RDF_REST}\t{RDF_NIL}"
    );

    let honest = format!("prp-spo2\t{a}\t{t}\t{c}\t{list}\t{a}\t{r}\t{b}\t{b}\t{s}\t{c}");
    let (ok, out) = forged("honest", &graph, &honest);
    assert!(ok, "the honest step must pass first:\n{out}");

    let cases = [
        (
            "wrong-order",
            "the path triples in the wrong order",
            format!("prp-spo2\t{a}\t{t}\t{c}\t{list}\t{b}\t{s}\t{c}\t{a}\t{r}\t{b}"),
        ),
        (
            "missing-link",
            "a path with a link missing",
            format!("prp-spo2\t{a}\t{t}\t{c}\t{list}\t{a}\t{r}\t{b}"),
        ),
        (
            "prefix",
            "the first link alone, concluding the pair it reaches",
            format!("prp-spo2\t{a}\t{t}\t{b}\t{list}\t{a}\t{r}\t{b}"),
        ),
        (
            "wrong-end",
            "a path that does not end at the conclusion's object",
            format!("prp-spo2\t{a}\t{t}\t{d}\t{list}\t{a}\t{r}\t{b}\t{b}\t{s}\t{c}"),
        ),
        (
            "wrong-start",
            "a path that does not start at the conclusion's subject",
            format!("prp-spo2\t{d}\t{t}\t{c}\t{list}\t{a}\t{r}\t{b}\t{b}\t{s}\t{c}"),
        ),
        (
            "broken",
            "two asserted links that do not meet",
            format!("prp-spo2\t{a}\t{t}\t{c}\t{list}\t{a}\t{r}\t{b}\t{d}\t{s}\t{c}"),
        ),
        (
            "unasserted-link",
            "a link nobody asserted or derived",
            format!("prp-spo2\t{a}\t{t}\t{c}\t{list}\t{a}\t{r}\t{d}\t{d}\t{s}\t{c}"),
        ),
        (
            "wrong-property",
            "a conclusion on a property the axiom does not name",
            format!("prp-spo2\t{a}\t{r}\t{c}\t{list}\t{a}\t{r}\t{b}\t{b}\t{s}\t{c}"),
        ),
        (
            "extra-link",
            "a path longer than the chain",
            format!("prp-spo2\t{a}\t{t}\t{c}\t{list}\t{a}\t{r}\t{a}\t{a}\t{r}\t{b}\t{b}\t{s}\t{c}"),
        ),
    ];
    for (name, what, line) in cases {
        let (ok, out) = forged(name, &graph, &line);
        assert!(!ok, "{what} must be rejected:\n{out}");
        assert!(out.contains("\"ok\":false") && out.contains("prp-spo2"), "{name}: {out}");
    }
}

/// `t owl:propertyChainAxiom rdf:nil` has no member, so a step over it cites no
/// path triple and would relate a term to itself, or to anything a forger
/// writes. The engine never writes the step, so the certificate is written by
/// hand, as an attacker would.
#[test]
fn a_chain_step_over_the_empty_list_is_rejected() {
    if skip() {
        return;
    }
    let (a, c, r, t) = ("<http://ex.org/a>", "<http://ex.org/c>", "<http://ex.org/r>", "<http://ex.org/t>");
    let graph = [[t, CHAIN, RDF_NIL], [a, r, c]];
    for (name, line) in [
        ("nil-reflexive", format!("prp-spo2\t{a}\t{t}\t{a}\t{t}\t{CHAIN}\t{RDF_NIL}")),
        ("nil-pair", format!("prp-spo2\t{a}\t{t}\t{c}\t{t}\t{CHAIN}\t{RDF_NIL}")),
        (
            "nil-with-a-link",
            format!("prp-spo2\t{a}\t{t}\t{c}\t{t}\t{CHAIN}\t{RDF_NIL}\t{a}\t{r}\t{c}"),
        ),
    ] {
        let (ok, out) = forged(name, &graph, &line);
        assert!(!ok, "{name}: a chain of no properties licenses no step:\n{out}");
        assert!(out.contains("\"ok\":false") && out.contains("prp-spo2"), "{name}: {out}");
    }

    // The control: the same property with a one-member chain is the rule itself.
    let l = "_:l";
    let graph = [[t, CHAIN, l], [l, RDF_FIRST, r], [l, RDF_REST, RDF_NIL], [a, r, c]];
    let line = format!(
        "prp-spo2\t{a}\t{t}\t{c}\t{t}\t{CHAIN}\t{l}\t{l}\t{RDF_FIRST}\t{r}\t{l}\t{RDF_REST}\t{RDF_NIL}\t{a}\t{r}\t{c}"
    );
    let (ok, out) = forged("one-member", &graph, &line);
    assert!(ok, "a one-member chain is the rule itself:\n{out}");
}
