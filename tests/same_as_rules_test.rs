// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The three OWL 2 RL rules that conclude `owl:sameAs` from something other
//! than an identity: `prp-fp` (#505), `cls-maxqc3` (#506) and `prp-key` (#503).
//!
//! The engine had none of them. A functional property with two values, a
//! qualified maximum of one with two fillers and a key shared by two instances
//! were each loaded and then ignored, so two issues were a clash the run did
//! not report and the third was an identity it did not infer.
//!
//! Four things are pinned here.
//!
//!   1. The three issues, each through the command line it was reported with.
//!   2. The certificate text each rule writes, premise by premise, in the order
//!      the checkers match positionally.
//!   3. What the rules do not write: a reflexive identity, a triple with a
//!      literal subject, anything from a cardinality that is not the canonical
//!      `"1"^^xsd:nonNegativeInteger`, anything from an empty key or from a
//!      key list that exists only as a conclusion.
//!   4. That the work stays polynomial: a few hundred values, a few hundred
//!      keyed instances, and key properties with many values each.
//!
//! The tests that run a checker need a Lean toolchain (`lake`). Without one
//! they skip loudly through `common::skip_unless`; the CI job that installs
//! Lean runs them with `OO_REQUIRE_FIXTURES=1`, which turns that skip into a
//! failure.

mod common;

use open_ontologies::graph::GraphStore;
use open_ontologies::reason::{CHAINED_RULES, InferenceTarget, RULES_EVALUATED, Reasoner};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, OnceLock};

const PREFIXES: &str = r#"
    @prefix : <http://ex.org/> .
    @prefix owl: <http://www.w3.org/2002/07/owl#> .
    @prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
    @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
    @prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
"#;

const RDF_TYPE: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>";
const RDF_FIRST: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#first>";
const RDF_REST: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#rest>";
const RDF_NIL: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#nil>";
const SAME: &str = "<http://www.w3.org/2002/07/owl#sameAs>";
const DIFFERENT: &str = "<http://www.w3.org/2002/07/owl#differentFrom>";
const FUNCTIONAL: &str = "<http://www.w3.org/2002/07/owl#FunctionalProperty>";
const HAS_KEY: &str = "<http://www.w3.org/2002/07/owl#hasKey>";
const MAX_QC: &str = "<http://www.w3.org/2002/07/owl#maxQualifiedCardinality>";
const ON_PROPERTY: &str = "<http://www.w3.org/2002/07/owl#onProperty>";
const ON_CLASS: &str = "<http://www.w3.org/2002/07/owl#onClass>";
/// The one spelling of the cardinality `cls-maxqc3` fires on.
const ONE: &str = "\"1\"^^<http://www.w3.org/2001/XMLSchema#nonNegativeInteger>";

type Triple = (String, String, String);

fn ex(local: &str) -> String {
    format!("<http://ex.org/{local}>")
}

fn same(a: &str, b: &str) -> Triple {
    (ex(a), SAME.to_string(), ex(b))
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("oo-sameas-{}-{}", name, std::process::id()));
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

/// The identities of a closure, without the asserted ones a test names.
fn identities(all: &[Triple]) -> BTreeSet<Triple> {
    all.iter().filter(|(_, p, _)| p == SAME).cloned().collect()
}

/// The lines of a certificate that `rule` wrote, sorted. The order of the
/// lines follows the store's own numbering of the terms; the premises inside
/// a line are in the checkers' order, and that is what a test compares.
fn lines_of(dir: &Path, rule: &str) -> Vec<String> {
    let mut lines: Vec<String> = std::fs::read_to_string(dir.join("derivations.tsv"))
        .unwrap()
        .lines()
        .filter(|l| l.starts_with(&format!("{rule}\t")))
        .map(str::to_string)
        .collect();
    lines.sort();
    lines
}

/// A certificate line, written out: the rule, its conclusion, its premises.
fn line(rule: &str, triples: &[[&str; 3]]) -> String {
    let mut out = String::from(rule);
    for t in triples {
        for term in t {
            out.push('\t');
            out.push_str(term);
        }
    }
    out
}

/// Every premise of every step is asserted or concluded by an earlier step,
/// which is the order every checker requires of a certificate.
fn assert_every_premise_is_grounded(dir: &Path) {
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap();
    let mut known: BTreeSet<String> = read("asserted.tsv").lines().map(str::to_string).collect();
    for (n, step) in read("derivations.tsv").lines().enumerate() {
        let f: Vec<&str> = step.split('\t').collect();
        assert_eq!((f.len() - 1) % 3, 0, "line {}: {step}", n + 1);
        for premise in f[4..].chunks(3) {
            let premise = premise.join("\t");
            assert!(
                known.contains(&premise),
                "line {} cites a premise that is neither asserted nor concluded earlier:\n  \
                 {premise}\n  in {step}",
                n + 1
            );
        }
        known.insert(f[1..4].join("\t"));
    }
}

// ── The three issues, through the command line they were reported with ──

/// What one `batch` run printed and left behind.
struct Batch {
    code: i32,
    /// The `result` of the `reason` command.
    reason: serde_json::Value,
    cert: PathBuf,
    stdout: String,
}

/// The commands of the issues, verbatim: a `premise.ofn`, a `cmds.txt` with
/// `load premise.ofn` and `reason --profile P --certificate cert`, and
/// `open-ontologies --data-dir dd batch cmds.txt` run beside them.
fn batch(name: &str, ofn: &str, profile: &str) -> Batch {
    let dir = scratch(name);
    std::fs::write(dir.join("premise.ofn"), ofn).unwrap();
    std::fs::write(
        dir.join("cmds.txt"),
        format!("load premise.ofn\nreason --profile {profile} --certificate cert\n"),
    )
    .unwrap();
    let out = {
        let _gate = common::exec_gate();
        Command::new(env!("CARGO_BIN_EXE_open-ontologies"))
            .current_dir(&dir)
            .args(["--data-dir", "dd", "batch", "cmds.txt"])
            .env_remove("OPEN_ONTOLOGIES_TOKEN")
            .env_remove("OPEN_ONTOLOGIES_STORAGE_MODE")
            .env_remove("GOVERNANCE_WEBHOOK")
            .env("RUST_LOG", "warn")
            .output()
            .expect("the binary should run")
    };
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let reason = stdout
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .find(|v| v["command"] == "reason")
        .unwrap_or_else(|| {
            panic!("no reason line in:\n{stdout}\n{}", String::from_utf8_lossy(&out.stderr))
        });
    Batch {
        code: out.status.code().unwrap_or(-1),
        reason: reason["result"].clone(),
        cert: dir.join("cert"),
        stdout,
    }
}

fn eg(local: &str) -> String {
    format!("<http://example.org/{local}>")
}

/// The asserted triples of a certificate, split.
fn asserted(cert: &Path) -> Vec<Vec<String>> {
    std::fs::read_to_string(cert.join("asserted.tsv"))
        .unwrap()
        .lines()
        .map(|l| l.split('\t').map(str::to_string).collect())
        .collect()
}

const ISSUE_503: &str = "Prefix(:=<http://example.org/>)\n\
    Ontology(\n\
    Declaration(Class(:C))\n\
    Declaration(ObjectProperty(:r))\n\
    HasKey(:C (:r) ())\n\
    ClassAssertion(:C :a)\n\
    ClassAssertion(:C :b)\n\
    ObjectPropertyAssertion(:r :a :v)\n\
    ObjectPropertyAssertion(:r :b :v)\n\
    )\n";

const ISSUE_505: &str = "Prefix(:=<http://example.org/>)\n\
    Ontology(\n\
    Declaration(ObjectProperty(:p))\n\
    FunctionalObjectProperty(:p)\n\
    ObjectPropertyAssertion(:p :x :a)\n\
    ObjectPropertyAssertion(:p :x :b)\n\
    DifferentIndividuals(:a :b)\n\
    )\n";

const ISSUE_506: &str = "Prefix(:=<http://example.org/>)\n\
    Ontology(\n\
    Declaration(Class(:C))\n\
    Declaration(ObjectProperty(:p))\n\
    ClassAssertion(ObjectMaxCardinality(1 :p :C) :x)\n\
    ObjectPropertyAssertion(:p :x :a)\n\
    ObjectPropertyAssertion(:p :x :b)\n\
    ClassAssertion(:C :a)\n\
    ClassAssertion(:C :b)\n\
    DifferentIndividuals(:a :b)\n\
    )\n";

/// #503. `HasKey(:C (:r) ())` with `:a` and `:b` in `:C` and both `:r`-linked
/// to `:v`: `prp-key` gives `:a owl:sameAs :b`. The run inferred nothing.
#[test]
fn issue_503_a_shared_key_infers_the_identity_at_owl_rl() {
    let b = batch("i503", ISSUE_503, "owl-rl");
    let r = &b.reason;
    assert_eq!(b.code, 0, "an identity is not a clash:\n{}", b.stdout);
    assert_eq!(r["profile_used"], "owl-rl", "{r}");
    assert_eq!(r["inferred_count"], 2, "the pair, in both directions, and nothing else: {r}");
    assert_eq!(r["certificate"]["derivations"], 2, "{r}");
    assert_eq!(r["certificate"]["by_rule"]["prp-key"], 2, "the rule is named in the summary: {r}");
    assert!(r.get("inconsistency").is_none(), "{r}");

    // The list node is a blank node the reader labels afresh on every load.
    let (c, a, b_, rr, v) = (eg("C"), eg("a"), eg("b"), eg("r"), eg("v"));
    let list = asserted(&b.cert)
        .into_iter()
        .find(|t| t[0] == c && t[1] == HAS_KEY)
        .expect("the key axiom is asserted")[2]
        .clone();
    let l = list.as_str();
    let wanted = vec![
        line(
            "prp-key",
            &[
                [&a, SAME, &b_],
                [&c, HAS_KEY, l],
                [l, RDF_FIRST, &rr],
                [l, RDF_REST, RDF_NIL],
                [&a, RDF_TYPE, &c],
                [&a, &rr, &v],
                [&b_, RDF_TYPE, &c],
                [&b_, &rr, &v],
            ],
        ),
        line(
            "prp-key",
            &[
                [&b_, SAME, &a],
                [&c, HAS_KEY, l],
                [l, RDF_FIRST, &rr],
                [l, RDF_REST, RDF_NIL],
                [&b_, RDF_TYPE, &c],
                [&b_, &rr, &v],
                [&a, RDF_TYPE, &c],
                [&a, &rr, &v],
            ],
        ),
    ];
    assert_eq!(lines_of(&b.cert, "prp-key"), wanted);
}

/// #505. A functional property with two values that are stated different:
/// `prp-fp` gives `:a owl:sameAs :b` and `eq-diff1` fires on it. The run
/// inferred nothing, exited 0 and wrote no refutation.
#[test]
fn issue_505_two_values_of_a_functional_property_clash_at_owl_rl() {
    let b = batch("i505", ISSUE_505, "owl-rl");
    let r = &b.reason;
    assert_eq!(b.code, 1, "a batch that found a clash exits 1:\n{}", b.stdout);
    assert_eq!(r["certificate"]["by_rule"]["prp-fp"], 2, "{r}");
    assert_eq!(r["inconsistency"]["found"], true, "{r}");
    assert!(r["inconsistency"]["by_rule"]["eq-diff1"].as_u64().unwrap_or(0) >= 1, "{r}");
    assert_eq!(r["inconsistency"]["refutation"]["written"], true, "{r}");
    assert_eq!(r["inconsistency"]["refutation"]["rule"], "eq-diff1", "{r}");
    assert_eq!(
        r["inconsistency"]["refutation"]["prefix"], 1,
        "the identity is not asserted, so the refutation carries the step that reached it: {r}"
    );

    let (a, b_, p, x) = (eg("a"), eg("b"), eg("p"), eg("x"));
    let step = [
        [a.as_str(), SAME, b_.as_str()],
        [&p, RDF_TYPE, FUNCTIONAL],
        [&x, &p, &a],
        [&x, &p, &b_],
    ];
    let wanted = format!(
        "oo-refute/1\n{}\n{}\n",
        line("prp-fp", &step),
        line("refute\teq-diff1", &[[&a, SAME, &b_], [&a, DIFFERENT, &b_]]),
    );
    let refutation = std::fs::read_to_string(b.cert.join("refutation.tsv"))
        .expect("refutation.tsv is written beside the certificate");
    assert_eq!(refutation, wanted);

    // The same step is the first line the rule wrote in the certificate.
    let both = lines_of(&b.cert, "prp-fp");
    assert_eq!(both.len(), 2, "{both:?}");
    assert_eq!(both[0], line("prp-fp", &step));
    assert_eq!(
        both[1],
        line("prp-fp", &[[&b_, SAME, &a], [&p, RDF_TYPE, FUNCTIONAL], [&x, &p, &b_], [&x, &p, &a]])
    );
}

/// #506. `:x` is in `ObjectMaxCardinality(1 :p :C)` with two fillers in `:C`
/// that are stated different: `cls-maxqc3` gives `:a owl:sameAs :b` and
/// `eq-diff1` fires on it. The rule reads a restriction, and every rule that
/// does runs at `owl-rl-ext`.
#[test]
fn issue_506_two_fillers_of_a_qualified_maximum_of_one_clash_at_owl_rl_ext() {
    let b = batch("i506-ext", ISSUE_506, "owl-rl-ext");
    let r = &b.reason;
    assert_eq!(b.code, 1, "a batch that found a clash exits 1:\n{}", b.stdout);
    assert_eq!(r["profile_used"], "owl-rl-ext", "{r}");
    assert_eq!(r["certificate"]["by_rule"]["cls-maxqc3"], 2, "{r}");
    assert_eq!(r["inconsistency"]["found"], true, "{r}");
    assert!(r["inconsistency"]["by_rule"]["eq-diff1"].as_u64().unwrap_or(0) >= 1, "{r}");
    assert_eq!(r["inconsistency"]["refutation"]["written"], true, "{r}");
    assert_eq!(r["inconsistency"]["refutation"]["rule"], "eq-diff1", "{r}");
    assert_eq!(r["inconsistency"]["refutation"]["prefix"], 1, "{r}");

    // The restriction is a blank node the reader labels afresh on every load.
    let (a, b_, c, p, x) = (eg("a"), eg("b"), eg("C"), eg("p"), eg("x"));
    let restriction = asserted(&b.cert)
        .into_iter()
        .find(|t| t[1] == MAX_QC)
        .expect("the restriction is asserted");
    assert_eq!(restriction[2], ONE, "the functional-syntax reader writes the canonical literal");
    let n = restriction[0].as_str();
    let step = [
        [a.as_str(), SAME, b_.as_str()],
        [n, MAX_QC, ONE],
        [n, ON_PROPERTY, &p],
        [n, ON_CLASS, &c],
        [&x, RDF_TYPE, n],
        [&x, &p, &a],
        [&a, RDF_TYPE, &c],
        [&x, &p, &b_],
        [&b_, RDF_TYPE, &c],
    ];
    let wanted = format!(
        "oo-refute/1\n{}\n{}\n",
        line("cls-maxqc3", &step),
        line("refute\teq-diff1", &[[&a, SAME, &b_], [&a, DIFFERENT, &b_]]),
    );
    let refutation = std::fs::read_to_string(b.cert.join("refutation.tsv"))
        .expect("refutation.tsv is written beside the certificate");
    assert_eq!(refutation, wanted);
    assert_eq!(lines_of(&b.cert, "cls-maxqc3")[0], line("cls-maxqc3", &step));
}

/// The command line of #506 itself names `--profile owl-rl`, and `cls-maxqc3`
/// is not in that profile: like every rule that reads an `owl:Restriction` it
/// runs at `owl-rl-ext`. So that command still infers nothing, reports no
/// clash and exits 0. This pins it, so that the day the rule moves profile the
/// change is seen here and in the rule table together.
#[test]
fn issue_506_at_owl_rl_the_restriction_is_not_read() {
    assert!(RULES_EVALUATED.contains(&("cls-maxqc3", "owl-rl-ext")));
    let b = batch("i506-rl", ISSUE_506, "owl-rl");
    let r = &b.reason;
    assert_eq!(b.code, 0, "{}", b.stdout);
    assert_eq!(r["profile_used"], "owl-rl", "{r}");
    assert_eq!(r["inferred_count"], 0, "{r}");
    assert_eq!(r["certificate"]["derivations"], 0, "{r}");
    assert!(r.get("inconsistency").is_none(), "no clash is reported at owl-rl: {r}");
    assert!(!b.cert.join("refutation.tsv").exists(), "no refutation is written at owl-rl");
}

// ── The rule table ──────────────────────────────────────────────────────

#[test]
fn the_three_rules_are_declared_at_their_profiles() {
    assert!(RULES_EVALUATED.contains(&("prp-fp", "owl-rl")));
    assert!(RULES_EVALUATED.contains(&("prp-key", "owl-rl")));
    assert!(RULES_EVALUATED.contains(&("cls-maxqc3", "owl-rl-ext")));
    assert!(
        CHAINED_RULES.contains(&"prp-key"),
        "its premise list is as long as the key, so it is not a fixed-arity rule"
    );
    for sibling in ["prp-ifp", "cls-maxc2", "cls-maxqc4", "eq-ref"] {
        assert!(
            !RULES_EVALUATED.iter().any(|&(r, _)| r == sibling),
            "{sibling} is not one of the three and is not evaluated"
        );
    }
}

#[test]
fn none_of_them_runs_at_rdfs_and_cls_maxqc3_only_at_owl_rl_ext() {
    let fp = ":p a owl:FunctionalProperty . :x :p :a , :b .";
    let key = ":C owl:hasKey ( :k ) . :x a :C ; :k :z . :y a :C ; :k :z .";
    let qc = ":R owl:maxQualifiedCardinality \"1\"^^xsd:nonNegativeInteger ;
                 owl:onProperty :p ; owl:onClass :C .
              :u a :R ; :p :a , :b . :a a :C . :b a :C .";
    for (ttl, rdfs, rl, ext) in [(fp, 0, 2, 2), (key, 0, 2, 2), (qc, 0, 0, 2)] {
        for (profile, wanted) in [("rdfs", rdfs), ("owl-rl", rl), ("owl-rl-ext", ext)] {
            let (r, all) = closure(ttl, profile);
            assert_eq!(identities(&all).len(), wanted, "{profile}: {ttl}\n{r}");
            assert_eq!(r["inferred_count"], wanted, "{profile}: {ttl}\n{r}");
        }
    }
}

// ── The certificate each rule writes ────────────────────────────────────

/// `prp-fp`: `p rdf:type owl:FunctionalProperty`, `x p y1`, `x p y2`.
#[test]
fn prp_fp_writes_the_declaration_then_the_two_values() {
    let dir = scratch("fp-order");
    let (r, all) = certified(":p a owl:FunctionalProperty . :x :p :a , :b .", "owl-rl", &dir);
    assert_eq!(identities(&all), BTreeSet::from([same("a", "b"), same("b", "a")]), "{r}");
    let (a, b, p, x) = (ex("a"), ex("b"), ex("p"), ex("x"));
    let wanted = vec![
        line("prp-fp", &[[&a, SAME, &b], [&p, RDF_TYPE, FUNCTIONAL], [&x, &p, &a], [&x, &p, &b]]),
        line("prp-fp", &[[&b, SAME, &a], [&p, RDF_TYPE, FUNCTIONAL], [&x, &p, &b], [&x, &p, &a]]),
    ];
    assert_eq!(lines_of(&dir, "prp-fp"), wanted);
    assert_eq!(r["certificate"]["derivations"], 2, "{r}");
}

/// `cls-maxqc3`: the cardinality, the property, the class, the membership of
/// the subject, then each filler followed by its own typing.
#[test]
fn cls_maxqc3_writes_its_eight_premises_in_the_table_order() {
    let dir = scratch("qc-order");
    let ttl = ":R owl:maxQualifiedCardinality \"1\"^^xsd:nonNegativeInteger ;
                  owl:onProperty :p ; owl:onClass :C .
               :u a :R ; :p :a , :b . :a a :C . :b a :C .";
    let (r, all) = certified(ttl, "owl-rl-ext", &dir);
    assert_eq!(identities(&all), BTreeSet::from([same("a", "b"), same("b", "a")]), "{r}");
    let (a, b, c, p, rr, u) = (ex("a"), ex("b"), ex("C"), ex("p"), ex("R"), ex("u"));
    let step = |y1: &str, y2: &str| {
        line(
            "cls-maxqc3",
            &[
                [y1, SAME, y2],
                [&rr, MAX_QC, ONE],
                [&rr, ON_PROPERTY, &p],
                [&rr, ON_CLASS, &c],
                [&u, RDF_TYPE, &rr],
                [&u, &p, y1],
                [y1, RDF_TYPE, &c],
                [&u, &p, y2],
                [y2, RDF_TYPE, &c],
            ],
        )
    };
    assert_eq!(lines_of(&dir, "cls-maxqc3"), vec![step(&a, &b), step(&b, &a)]);
    assert_eq!(r["certificate"]["derivations"], 2, "{r}");
}

/// `prp-key`: the axiom, the list cells from its head to `rdf:nil`, then the
/// typing and the key values of the one instance, then those of the other,
/// with the same value at each position of the key.
#[test]
fn prp_key_writes_the_axiom_the_list_and_then_each_instance() {
    let dir = scratch("key-order");
    let ttl = ":C owl:hasKey :l0 .
               :l0 rdf:first :k1 ; rdf:rest :l1 . :l1 rdf:first :k2 ; rdf:rest rdf:nil .
               :x a :C ; :k1 :z1 ; :k2 :z2 .
               :y a :C ; :k1 :z1 ; :k2 :z2 .";
    let (r, all) = certified(ttl, "owl-rl", &dir);
    assert_eq!(identities(&all), BTreeSet::from([same("x", "y"), same("y", "x")]), "{r}");
    let (c, l0, l1) = (ex("C"), ex("l0"), ex("l1"));
    let (k1, k2, z1, z2) = (ex("k1"), ex("k2"), ex("z1"), ex("z2"));
    let (x, y) = (ex("x"), ex("y"));
    let step = |x: &str, y: &str| {
        line(
            "prp-key",
            &[
                [x, SAME, y],
                [&c, HAS_KEY, &l0],
                [&l0, RDF_FIRST, &k1],
                [&l0, RDF_REST, &l1],
                [&l1, RDF_FIRST, &k2],
                [&l1, RDF_REST, RDF_NIL],
                [x, RDF_TYPE, &c],
                [x, &k1, &z1],
                [x, &k2, &z2],
                [y, RDF_TYPE, &c],
                [y, &k1, &z1],
                [y, &k2, &z2],
            ],
        )
    };
    assert_eq!(lines_of(&dir, "prp-key"), vec![step(&x, &y), step(&y, &x)]);
    assert_eq!(r["certificate"]["derivations"], 2, "{r}");
}

// ── What the rules do not write ─────────────────────────────────────────

/// `y owl:sameAs y` is what each rule concludes when its two values are one.
/// That is eq-ref's conclusion, which the engine leaves out.
#[test]
fn no_rule_writes_a_reflexive_identity() {
    let qc = ":R owl:maxQualifiedCardinality \"1\"^^xsd:nonNegativeInteger ;
                 owl:onProperty :p ; owl:onClass :C .";
    for (name, ttl, profile, wanted) in [
        ("one value", ":p a owl:FunctionalProperty . :x :p :a .".to_string(), "owl-rl", 0),
        ("two values", ":p a owl:FunctionalProperty . :x :p :a , :b .".to_string(), "owl-rl", 2),
        ("one filler", format!("{qc} :u a :R ; :p :a . :a a :C ."), "owl-rl-ext", 0),
        ("two fillers", format!("{qc} :u a :R ; :p :a , :b . :a a :C . :b a :C ."), "owl-rl-ext", 2),
        ("one instance", ":C owl:hasKey ( :k ) . :x a :C ; :k :z .".to_string(), "owl-rl", 0),
        (
            "two instances",
            ":C owl:hasKey ( :k ) . :x a :C ; :k :z . :y a :C ; :k :z .".to_string(),
            "owl-rl",
            2,
        ),
    ] {
        let (r, all) = closure(&ttl, profile);
        let found = identities(&all);
        assert!(found.iter().all(|(s, _, o)| s != o), "{name}: a reflexive identity: {found:?}");
        assert_eq!(found.len(), wanted, "{name}: {found:?}\n{r}");
        assert_eq!(r["inferred_count"], wanted, "{name}: {r}");
        assert!(r.get("skipped_unserialisable").is_none(), "{name}: {r}");
    }
}

/// A functional DATA property with two values concludes an identity between
/// two literals, which no RDF serialiser can write in either direction. The
/// run writes nothing, says how many conclusions it refused, and carries on.
#[test]
fn two_literal_values_of_a_functional_property_are_refused_and_reported() {
    let dir = scratch("fp-literals");
    let ttl = ":age a owl:FunctionalProperty . :x :age \"41\" , \"42\" . :x a :Person .
               :Person rdfs:subClassOf :Agent .";
    let (r, all) = certified(ttl, "owl-rl", &dir);
    assert!(identities(&all).is_empty(), "{all:?}");
    assert!(all.iter().all(|(s, _, _)| !s.starts_with('"')), "a literal subject: {all:?}");
    assert_eq!(r["skipped_unserialisable"], 2, "one per direction: {r}");
    assert!(
        r["skipped_examples"].to_string().contains("(by prp-fp)"),
        "the refusal names the rule: {r}"
    );
    assert_eq!(r["inferred_count"], 1, "the rest of the run is untouched: {r}");
    assert!(all.contains(&(ex("x"), RDF_TYPE.to_string(), ex("Agent"))), "{r}");
    assert!(lines_of(&dir, "prp-fp").is_empty(), "nothing unwritable reaches the certificate");
}

/// One value an IRI and the other a literal: the identity can be written with
/// the IRI as its subject and cannot be written the other way round.
#[test]
fn a_literal_and_an_iri_value_give_the_one_writable_direction() {
    let dir = scratch("fp-mixed");
    let (r, all) = certified(":p a owl:FunctionalProperty . :x :p :a , \"a\" .", "owl-rl", &dir);
    let wanted = (ex("a"), SAME.to_string(), "\"a\"".to_string());
    assert_eq!(identities(&all), BTreeSet::from([wanted]), "{r}");
    assert_eq!(r["skipped_unserialisable"], 1, "the direction with the literal first: {r}");
    assert_eq!(r["inferred_count"], 1, "{r}");
    assert_eq!(lines_of(&dir, "prp-fp").len(), 1);
    assert!(all.iter().all(|(s, _, _)| !s.starts_with('"')), "a literal subject: {all:?}");

    // The same for a qualified maximum of one. A literal has no typing triple,
    // so it is never a filler of the class and the rule does not reach it.
    let ttl = ":R owl:maxQualifiedCardinality \"1\"^^xsd:nonNegativeInteger ;
                  owl:onProperty :p ; owl:onClass :C .
               :u a :R ; :p :a , \"a\" . :a a :C .";
    let (r, all) = closure(ttl, "owl-rl-ext");
    assert!(identities(&all).is_empty(), "{r}");
    assert!(r.get("skipped_unserialisable").is_none(), "{r}");
}

/// `cls-maxqc3` compares the cardinality by its spelling, as the checkers do.
/// One spelling fires it: the canonical `"1"^^xsd:nonNegativeInteger`.
#[test]
fn cls_maxqc3_fires_on_the_canonical_one_and_on_nothing_else() {
    let graph = |restriction: &str, data: &str| format!(":R {restriction} . {data}");
    let data = ":u a :R ; :p :a , :b . :a a :C . :b a :C .";
    let full = |n: &str| {
        format!("owl:maxQualifiedCardinality {n} ; owl:onProperty :p ; owl:onClass :C")
    };
    let (r, all) = closure(&graph(&full("\"1\"^^xsd:nonNegativeInteger"), data), "owl-rl-ext");
    assert_eq!(identities(&all).len(), 2, "the control: {r}");

    for (why, restriction, data) in [
        ("typed xsd:integer", full("\"1\"^^xsd:integer"), data),
        ("a plain 1", full("1"), data),
        ("not in canonical form", full("\"01\"^^xsd:nonNegativeInteger"), data),
        ("a maximum of zero", full("\"0\"^^xsd:nonNegativeInteger"), data),
        ("a maximum of two", full("\"2\"^^xsd:nonNegativeInteger"), data),
        (
            "no owl:onClass",
            "owl:maxQualifiedCardinality \"1\"^^xsd:nonNegativeInteger ; owl:onProperty :p".into(),
            data,
        ),
        (
            "no owl:onProperty",
            "owl:maxQualifiedCardinality \"1\"^^xsd:nonNegativeInteger ; owl:onClass :C".into(),
            data,
        ),
        (
            "an unqualified maximum",
            "owl:maxCardinality \"1\"^^xsd:nonNegativeInteger ; owl:onProperty :p".into(),
            data,
        ),
        (
            "one filler is not typed with the class",
            full("\"1\"^^xsd:nonNegativeInteger"),
            ":u a :R ; :p :a , :b . :a a :C . :b a :D .",
        ),
        (
            "the subject is not in the restriction",
            full("\"1\"^^xsd:nonNegativeInteger"),
            ":u :p :a , :b . :a a :C . :b a :C .",
        ),
        (
            "the fillers are values of another property",
            full("\"1\"^^xsd:nonNegativeInteger"),
            ":u a :R ; :q :a , :b . :a a :C . :b a :C .",
        ),
    ] {
        let (r, all) = closure(&graph(&restriction, data), "owl-rl-ext");
        assert!(identities(&all).is_empty(), "{why}: {r}");
        assert_eq!(r["inferred_count"], 0, "{why}: {r}");
    }
}

/// Three fillers of the class and one value outside it: the three are
/// identified with each other, in every ordered pair, and the fourth is left
/// alone.
#[test]
fn cls_maxqc3_identifies_the_fillers_of_the_class_and_no_other_value() {
    let ttl = ":R owl:maxQualifiedCardinality \"1\"^^xsd:nonNegativeInteger ;
                  owl:onProperty :p ; owl:onClass :C .
               :u a :R ; :p :a , :b , :c , :d . :a a :C . :b a :C . :c a :C . :d a :D .";
    let (r, all) = closure(ttl, "owl-rl-ext");
    let found = identities(&all);
    assert_eq!(found.len(), 6, "{found:?}\n{r}");
    assert!(found.iter().all(|(s, _, o)| *s != ex("d") && *o != ex("d")), "{found:?}");
}

/// A key of two properties needs both to agree. One shared value is not a key.
#[test]
fn a_key_of_two_properties_needs_both_to_agree() {
    let key = ":C owl:hasKey ( :k1 :k2 ) .";
    let (r, all) =
        closure(&format!("{key} :x a :C ; :k1 :z1 ; :k2 :z2 . :y a :C ; :k1 :z1 ; :k2 :other ."), "owl-rl");
    assert!(identities(&all).is_empty(), "only :k1 agrees: {r}");

    let (r, all) = closure(&format!("{key} :x a :C ; :k1 :z1 ; :k2 :z2 . :y a :C ; :k1 :z1 ."), "owl-rl");
    assert!(identities(&all).is_empty(), ":y has no :k2 at all: {r}");

    let (r, all) = closure(&format!("{key} :x a :C ; :k1 :z1 ; :k2 :z2 . :y a :D ; :k1 :z1 ; :k2 :z2 ."), "owl-rl");
    assert!(identities(&all).is_empty(), ":y is not in the keyed class: {r}");

    let (r, all) =
        closure(&format!("{key} :x a :C ; :k1 :z1 ; :k2 :z2 . :y a :C ; :k1 :z1 ; :k2 :z2 ."), "owl-rl");
    assert_eq!(identities(&all).len(), 2, "the control: {r}");
}

/// A key property may have several values. Two instances agree on it when
/// they share one, and the certificate cites the same value on both sides.
#[test]
fn a_key_property_with_several_values_agrees_on_a_shared_one() {
    let dir = scratch("key-multi");
    let ttl = ":C owl:hasKey ( :k1 :k2 ) .
               :x a :C ; :k1 :m1 , :m2 ; :k2 :n1 , :n2 .
               :y a :C ; :k1 :m2 , :m3 ; :k2 :n2 , :n3 .
               :w a :C ; :k1 :m1 , :m3 ; :k2 :n1 .";
    let (r, all) = certified(ttl, "owl-rl", &dir);
    // :x and :y share :m2 and :n2. :w shares :m1 and :n1 with :x. :w and :y
    // share :m3 and no value of :k2, and are identified only through :x.
    let found = identities(&all);
    for (a, b) in [("x", "y"), ("y", "x"), ("x", "w"), ("w", "x"), ("y", "w"), ("w", "y")] {
        assert!(found.contains(&same(a, b)), ":{a} owl:sameAs :{b} is missing: {r}");
    }
    let lines = lines_of(&dir, "prp-key");
    assert_eq!(lines.len(), 4, "the key itself gives :x = :y and :x = :w, each way: {lines:?}");
    for l in &lines {
        let f: Vec<&str> = l.split('\t').collect();
        // rule, conclusion, axiom, two cells of two triples, then two blocks of
        // a typing and two values.
        assert_eq!(f.len(), 1 + 3 * (1 + 1 + 4 + 3 + 3), "{l}");
        let (first, second) = (&f[19..28], &f[28..37]);
        assert_eq!(first[0], f[1], "the first block is about the conclusion's subject: {l}");
        assert_eq!(second[0], f[3], "the second block is about its object: {l}");
        assert_eq!(first[5], second[5], "the same value of :k1 on both sides: {l}");
        assert_eq!(first[8], second[8], "the same value of :k2 on both sides: {l}");
    }
    assert_every_premise_is_grounded(&dir);

    // Every shared value is its own way of reaching the pair, and the
    // derivation DAG keeps them all: :p and :q share two values of the key.
    let store = Arc::new(GraphStore::new());
    store
        .load_turtle(
            &format!("{PREFIXES}:C owl:hasKey ( :k ) . :p a :C ; :k :v1 , :v2 . :q a :C ; :k :v1 , :v2 ."),
            None,
        )
        .unwrap();
    let dag = Reasoner::derivation_graph(&store, "owl-rl").unwrap();
    let ways: Vec<_> = dag
        .instances
        .iter()
        .filter(|i| i.rule == "prp-key" && i.conclusion == same("p", "q"))
        .collect();
    assert_eq!(ways.len(), 2, "one instance per shared value: {ways:?}");
}

/// `:C owl:hasKey ()`. With no key property nothing ties one instance to
/// another, and a rule that fired would identify every two members of the
/// class. The engine concludes nothing from it.
#[test]
fn an_empty_key_concludes_nothing() {
    let (r, all) = closure(":C owl:hasKey () . :x a :C . :y a :C . :z a :C .", "owl-rl");
    assert!(identities(&all).is_empty(), "{r}");
    assert_eq!(r["inferred_count"], 0, "{r}");

    let (r, all) = closure(":C owl:hasKey rdf:nil . :x a :C ; :k :v . :y a :C ; :k :v .", "owl-rl");
    assert!(identities(&all).is_empty(), "{r}");
    assert_eq!(r["inferred_count"], 0, "{r}");
}

/// The key axiom is syntax and is read from the asserted graph. Here it is
/// only a conclusion (of `rdfs7`, through a subproperty of `owl:hasKey`), and
/// the rule does not fire on it.
#[test]
fn a_key_axiom_that_is_only_derived_is_not_used() {
    let ttl = ":keyOf rdfs:subPropertyOf owl:hasKey .
               :C :keyOf ( :k ) . :x a :C ; :k :z . :y a :C ; :k :z .";
    let (r, all) = closure(ttl, "owl-rl");
    let derived_axiom = all.iter().any(|(s, p, _)| *s == ex("C") && p == HAS_KEY);
    assert!(derived_axiom, "rdfs7 should have concluded the axiom triple: {r}");
    assert!(identities(&all).is_empty(), "the rule read a derived axiom triple: {r}");
}

/// The same for a list cell. `:l0` has no asserted `rdf:first`; `rdfs7`
/// supplies one, and the list is still not a list anyone wrote. Likewise a
/// cell whose `rdf:rest` is only a conclusion.
#[test]
fn a_key_list_cell_that_is_only_derived_is_not_read() {
    let ttl = ":firstOf rdfs:subPropertyOf rdf:first .
               :C owl:hasKey :l0 . :l0 :firstOf :k ; rdf:rest rdf:nil .
               :x a :C ; :k :z . :y a :C ; :k :z .";
    let (r, all) = closure(ttl, "owl-rl");
    let derived_cell = all.contains(&(ex("l0"), RDF_FIRST.to_string(), ex("k")));
    assert!(derived_cell, "rdfs7 should have concluded the cell: {r}");
    assert!(identities(&all).is_empty(), "the rule read a derived rdf:first: {r}");

    let ttl = ":restOf rdfs:subPropertyOf rdf:rest .
               :C owl:hasKey :l0 . :l0 rdf:first :k ; :restOf rdf:nil .
               :x a :C ; :k :z . :y a :C ; :k :z .";
    let (r, all) = closure(ttl, "owl-rl");
    let derived_cell = all.contains(&(ex("l0"), RDF_REST.to_string(), RDF_NIL.to_string()));
    assert!(derived_cell, "rdfs7 should have concluded the cell: {r}");
    assert!(identities(&all).is_empty(), "the rule read a derived rdf:rest: {r}");
}

/// A list that never reaches `rdf:nil` is not a list, and neither is one whose
/// `rdf:rest` comes back to itself.
#[test]
fn a_malformed_key_list_is_not_read() {
    let data = ":x a :C ; :k :z . :y a :C ; :k :z .";
    let open = format!(":C owl:hasKey :l0 . :l0 rdf:first :k ; rdf:rest :l1 . :l1 rdf:first :k2 . {data}");
    let (r, all) = closure(&open, "owl-rl");
    assert!(identities(&all).is_empty(), "an unterminated list was read: {r}");

    let cyclic = format!(":C owl:hasKey :l0 . :l0 rdf:first :k ; rdf:rest :l0 . {data}");
    let (r, all) = closure(&cyclic, "owl-rl");
    assert!(identities(&all).is_empty(), "a cyclic list was read: {r}");
}

/// The typings and the key values are read from the closure. `:x` is in `:C`
/// only through `rdfs9`, and `:y` has its key value only through `rdfs7`.
#[test]
fn an_instance_typed_or_keyed_by_inference_is_keyed() {
    let dir = scratch("key-inferred");
    let ttl = ":C owl:hasKey ( :k ) .
               :Sub rdfs:subClassOf :C . :x a :Sub ; :k :z .
               :kk rdfs:subPropertyOf :k . :y a :C ; :kk :z .";
    let (r, all) = certified(ttl, "owl-rl", &dir);
    assert_eq!(identities(&all), BTreeSet::from([same("x", "y"), same("y", "x")]), "{r}");
    assert!(r["iterations"].as_u64().unwrap() >= 3, "the key is met in the second round: {r}");
    assert_every_premise_is_grounded(&dir);
}

/// A key that names `owl:sameAs` as its property can meet its own conclusion
/// as a key value. That instance concludes a triple from itself, and the
/// derivation DAG must not carry it.
#[test]
fn a_key_step_never_cites_its_own_conclusion() {
    let ttl = ":C owl:hasKey ( owl:sameAs ) . :x a :C . :y a :C .
               :x owl:sameAs :y . :y owl:sameAs :y .";
    let store = Arc::new(GraphStore::new());
    store.load_turtle(&format!("{PREFIXES}{ttl}"), None).unwrap();
    let dag = Reasoner::derivation_graph(&store, "owl-rl").unwrap();
    let circular: Vec<_> = dag
        .instances
        .iter()
        .filter(|i| i.rule == "prp-key" && i.premises.contains(&i.conclusion))
        .collect();
    assert!(circular.is_empty(), "{circular:?}");
}

// ── The derived identity is an ordinary triple of the closure ───────────

/// The identity `prp-fp` concludes is read by every equality rule in the same
/// run: `eq-trans` joins it to an asserted identity, `eq-rep-s` and `eq-rep-o`
/// carry statements across it, and `eq-rep-p` across an identity between two
/// properties. `eq-sym` has nothing to add to the pair itself, because the
/// rule writes both directions; it fires here on an identity that exists only
/// downstream of one.
#[test]
fn the_derived_identity_feeds_the_equality_rules_in_the_same_run() {
    let dir = scratch("feeds");
    let ttl = ":f a owl:FunctionalProperty .
               :x :f :a , :b .
               :b owl:sameAs :c .
               :a a :A . :z :knows :a .
               :y :f :p1 , :p2 . :s :p1 :o .
               :p2 rdfs:subPropertyOf owl:sameAs .";
    let (r, all) = certified(ttl, "owl-rl", &dir);
    let has = |s: &str, p: &str, o: &str| all.contains(&(ex(s), p.to_string(), ex(o)));
    assert!(has("a", SAME, "b") && has("b", SAME, "a"), "prp-fp: {r}");
    assert!(has("a", SAME, "c") && has("c", SAME, "a"), "eq-trans over the derived pair: {r}");
    assert!(has("b", RDF_TYPE, "A") && has("c", RDF_TYPE, "A"), "eq-rep-s: {r}");
    assert!(has("z", &ex("knows"), "b") && has("z", &ex("knows"), "c"), "eq-rep-o: {r}");
    assert!(has("s", &ex("p2"), "o"), "eq-rep-p across the two properties: {r}");
    assert!(has("s", SAME, "o"), "rdfs7 over what eq-rep-p concluded: {r}");
    assert!(has("o", SAME, "s"), "eq-sym over that: {r}");
    assert_eq!(r["fixpoint_reached"], true, "{r}");

    let by_rule = r["certificate"]["by_rule"].as_object().expect("by_rule");
    for rule in ["prp-fp", "eq-sym", "eq-trans", "eq-rep-s", "eq-rep-p", "eq-rep-o"] {
        assert!(by_rule.get(rule).and_then(|n| n.as_u64()).unwrap_or(0) > 0, "{rule}: {by_rule:?}");
    }
    assert_eq!(r["certificate"]["derivations"], r["inferred_count"], "{r}");
    assert_every_premise_is_grounded(&dir);

    // One run is the whole closure: a second one over its output adds nothing.
    let store = Arc::new(GraphStore::new());
    store.load_turtle(&format!("{PREFIXES}{ttl}"), None).unwrap();
    Reasoner::run(&store, "owl-rl", true).unwrap();
    let again: serde_json::Value =
        serde_json::from_str(&Reasoner::run(&store, "owl-rl", true).unwrap()).unwrap();
    assert_eq!(again["inferred_count"], 0, "{again}");
}

/// The same for the other two rules, and for a rule fed BY the equality
/// rules: `:y2` reaches the keyed class and its key value only across the
/// identity `cls-maxqc3` concluded.
#[test]
fn the_three_rules_feed_each_other_through_the_equality_rules() {
    let dir = scratch("feeds-all");
    let ttl = ":R owl:maxQualifiedCardinality \"1\"^^xsd:nonNegativeInteger ;
                  owl:onProperty :p ; owl:onClass :F .
               :u a :R ; :p :y1 , :y2 . :y1 a :F . :y2 a :F .
               :K owl:hasKey ( :id ) .
               :y1 a :K ; :id :n .
               :other a :K ; :id :n .
               :y2 :g :g1 . :other :g :g2 . :g a owl:FunctionalProperty .";
    let (r, all) = certified(ttl, "owl-rl-ext", &dir);
    let found = identities(&all);
    for (a, b) in [("y1", "y2"), ("y1", "other"), ("y2", "other"), ("g1", "g2")] {
        assert!(found.contains(&same(a, b)) && found.contains(&same(b, a)), ":{a} = :{b}: {r}");
    }
    let by_rule = r["certificate"]["by_rule"].as_object().expect("by_rule");
    for rule in ["cls-maxqc3", "prp-key", "prp-fp"] {
        assert!(by_rule.get(rule).and_then(|n| n.as_u64()).unwrap_or(0) > 0, "{rule}: {by_rule:?}");
    }
    assert_eq!(r["fixpoint_reached"], true, "{r}");
    assert_every_premise_is_grounded(&dir);
}

/// A clash reached through a derived identity is refuted with the step that
/// derived it: the prefix of the refutation is that step and no other.
#[test]
fn a_clash_through_a_derived_identity_carries_the_step_that_derived_it() {
    for (name, rule, profile, ttl) in [
        (
            "fp",
            "prp-fp",
            "owl-rl",
            ":p a owl:FunctionalProperty . :x :p :a , :b . :a owl:differentFrom :b .",
        ),
        (
            "key",
            "prp-key",
            "owl-rl",
            ":C owl:hasKey ( :k ) . :a a :C ; :k :z . :b a :C ; :k :z . :a owl:differentFrom :b .",
        ),
        (
            "qc",
            "cls-maxqc3",
            "owl-rl-ext",
            ":R owl:maxQualifiedCardinality \"1\"^^xsd:nonNegativeInteger ;
                owl:onProperty :p ; owl:onClass :C .
             :u a :R ; :p :a , :b . :a a :C . :b a :C . :a owl:differentFrom :b .",
        ),
    ] {
        let dir = scratch(&format!("clash-{name}"));
        let store = Arc::new(GraphStore::new());
        store.load_turtle(&format!("{PREFIXES}{ttl}"), None).unwrap();
        let out =
            Reasoner::run_full(&store, profile, false, InferenceTarget::DefaultGraph, Some(&dir))
                .unwrap();
        let r: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(r["inconsistency"]["found"], true, "{name}: {r}");
        assert_eq!(r["inconsistency"]["refutation"]["written"], true, "{name}: {r}");
        assert_eq!(r["inconsistency"]["refutation"]["rule"], "eq-diff1", "{name}: {r}");
        assert_eq!(r["inconsistency"]["refutation"]["prefix"], 1, "{name}: {r}");
        let text = std::fs::read_to_string(dir.join("refutation.tsv")).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 3, "{name}: {text}");
        assert_eq!(lines[0], "oo-refute/1");
        let conclusion = format!("{rule}\t{}\t{SAME}\t{}\t", ex("a"), ex("b"));
        assert!(lines[1].starts_with(&conclusion), "{name}: {text}");
        assert_eq!(
            lines[2],
            line("refute\teq-diff1", &[[&ex("a"), SAME, &ex("b")], [&ex("a"), DIFFERENT, &ex("b")]]),
            "{name}"
        );
        // The step in the refutation is a step of the certificate, unchanged.
        assert!(lines_of(&dir, rule).iter().any(|l| l == lines[1]), "{name}: {text}");
    }
}

/// An identity between members of two disjoint classes, reached through a
/// key: the `cax-dw` clash needs `eq-rep-s` over the derived pair, so the
/// prefix of the refutation is the `prp-key` step and then that one.
#[test]
fn a_disjointness_is_violated_through_a_key() {
    let dir = scratch("clash-dw");
    let ttl = ":C owl:hasKey ( :k ) . :a a :C ; :k :z . :b a :C ; :k :z .
               :A owl:disjointWith :B . :a a :A . :b a :B .";
    let store = Arc::new(GraphStore::new());
    store.load_turtle(&format!("{PREFIXES}{ttl}"), None).unwrap();
    let out = Reasoner::run_full(&store, "owl-rl", false, InferenceTarget::DefaultGraph, Some(&dir))
        .unwrap();
    let r: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(r["inconsistency"]["by_rule"]["cax-dw"].as_u64().unwrap_or(0) >= 1, "{r}");
    assert_eq!(r["inconsistency"]["refutation"]["rule"], "cax-dw", "{r}");
    assert_eq!(r["inconsistency"]["refutation"]["prefix"], 2, "{r}");
    let text = std::fs::read_to_string(dir.join("refutation.tsv")).unwrap();
    let rules: Vec<&str> = text.lines().skip(1).map(|l| l.split('\t').next().unwrap()).collect();
    assert_eq!(rules, ["prp-key", "eq-rep-s", "refute"], "{text}");
}

// ── The incremental path ────────────────────────────────────────────────

/// The incremental path joins a delta against the closure and evaluates none
/// of the three rules, so it must not produce a different closure from the
/// full reasoner. A delta that states a functional property, a key or a
/// qualified maximum, and any delta added to a store that already states one
/// (the new value may be the second one), is handed to the full reasoner.
#[test]
fn the_incremental_path_hands_the_three_axioms_to_the_full_reasoner() {
    use open_ontologies::reason_incremental::IncrementalReasoner;
    let t = |s: &str, p: &str, o: &str| (s.to_string(), p.to_string(), o.to_string());

    assert!(IncrementalReasoner::applies_to(&[t(&ex("p"), RDF_TYPE, FUNCTIONAL)]).is_err());
    assert!(IncrementalReasoner::applies_to(&[t(&ex("C"), HAS_KEY, "_:l")]).is_err());
    assert!(IncrementalReasoner::applies_to(&[t("_:r", MAX_QC, ONE)]).is_err());
    assert!(IncrementalReasoner::applies_to(&[t(&ex("x"), &ex("p"), &ex("b"))]).is_ok());

    let delta = [t(&ex("x"), &ex("p"), &ex("b"))];
    for (word, ttl) in [
        ("owl:FunctionalProperty", ":p a owl:FunctionalProperty . :x :p :a ."),
        ("owl:hasKey", ":C owl:hasKey ( :p ) . :x a :C . :y a :C ; :p :b ."),
        (
            "owl:maxQualifiedCardinality",
            ":R owl:maxQualifiedCardinality \"1\"^^xsd:nonNegativeInteger ;
                owl:onProperty :p ; owl:onClass :C .
             :x a :R ; :p :a . :a a :C . :b a :C .",
        ),
    ] {
        let store = Arc::new(GraphStore::new());
        store.load_turtle(&format!("{PREFIXES}{ttl}"), None).unwrap();
        let out: serde_json::Value =
            serde_json::from_str(&IncrementalReasoner::run(&store, &delta, false).unwrap()).unwrap();
        assert_eq!(out["incremental"], false, "{word}: {out}");
        assert!(out["reason"].as_str().unwrap_or("").contains(word), "{word}: {out}");
    }

    // The control: with none of the three in the store the same delta is
    // incremental.
    let plain = Arc::new(GraphStore::new());
    plain.load_turtle(&format!("{PREFIXES}:x :p :a . :a a :C ."), None).unwrap();
    let out: serde_json::Value =
        serde_json::from_str(&IncrementalReasoner::run(&plain, &delta, false).unwrap()).unwrap();
    assert_ne!(out["incremental"], false, "{out}");
}

// ── The work stays polynomial ───────────────────────────────────────────

/// A functional property with a few hundred values on one subject. The
/// closure holds every ordered pair of them, which is the square of the
/// count, and the run has to end.
#[test]
fn a_functional_property_with_a_few_hundred_values_ends() {
    let n = 300;
    let mut ttl = String::from(":p a owl:FunctionalProperty .\n");
    for i in 0..n {
        ttl.push_str(&format!(":x :p :v{i} .\n"));
    }
    let (r, all) = closure(&ttl, "owl-rl");
    assert_eq!(identities(&all).len(), n * (n - 1), "{}", r["inferred_count"]);
    assert_eq!(r["inferred_count"], n * (n - 1), "nothing but the identities");
    assert_eq!(r["fixpoint_reached"], true);
}

/// A key shared by a few hundred instances: one bucket, every ordered pair.
/// And the usual case beside it, a few thousand instances with a key value
/// each of their own, where the rule has nothing to conclude and must not
/// compare every instance with every other to find that out.
#[test]
fn a_key_shared_by_a_few_hundred_instances_ends() {
    let n = 300;
    let mut ttl = String::from(":C owl:hasKey ( :k ) .\n");
    for i in 0..n {
        ttl.push_str(&format!(":i{i} a :C ; :k :shared .\n"));
    }
    let (r, all) = closure(&ttl, "owl-rl");
    assert_eq!(identities(&all).len(), n * (n - 1), "{}", r["inferred_count"]);
    assert_eq!(r["fixpoint_reached"], true);

    let n = 5000;
    let mut ttl = String::from(":C owl:hasKey ( :k1 :k2 ) .\n");
    for i in 0..n {
        ttl.push_str(&format!(":i{i} a :C ; :k1 :same ; :k2 :own{i} .\n"));
    }
    ttl.push_str(":twin a :C ; :k1 :same ; :k2 :own7 .\n");
    let (r, all) = closure(&ttl, "owl-rl");
    assert_eq!(identities(&all), BTreeSet::from([same("i7", "twin"), same("twin", "i7")]), "{r}");
}

/// Key properties with many values each. The instances of the rule over one
/// pair number the product of the shared values at each position of the key,
/// which is the count of values to the power of the key's length: eight
/// values under a key of twelve properties is 68 thousand million instances a
/// pair. Only the derivation DAG needs them all. Without it the rule takes the
/// least shared value at each position, and the work is the instances times
/// the values.
#[test]
fn key_properties_with_many_values_each_end() {
    let (instances, values, length) = (40, 8, 12);
    let keys: Vec<String> = (0..length).map(|k| format!(":k{k}")).collect();
    let mut ttl = format!(":C owl:hasKey ( {} ) .\n", keys.join(" "));
    for i in 0..instances {
        ttl.push_str(&format!(":i{i} a :C .\n"));
        for key in &keys {
            for v in 0..values {
                ttl.push_str(&format!(":i{i} {key} :v{v} .\n"));
            }
        }
    }
    let dir = scratch("key-many");
    let (r, all) = certified(&ttl, "owl-rl", &dir);
    assert_eq!(identities(&all).len(), instances * (instances - 1), "{}", r["inferred_count"]);
    assert_eq!(lines_of(&dir, "prp-key").len(), instances * (instances - 1));
    assert_eq!(r["fixpoint_reached"], true);

    // Many values on both sides and few of them shared: three instances in a
    // ring, each sharing one value of each key property with the next.
    let (values, length) = (200, 3);
    let keys: Vec<String> = (0..length).map(|k| format!(":k{k}")).collect();
    let mut ttl = format!(":C owl:hasKey ( {} ) .\n", keys.join(" "));
    for i in 0..3 {
        ttl.push_str(&format!(":i{i} a :C .\n"));
        for key in &keys {
            for v in 0..values {
                ttl.push_str(&format!(":i{i} {key} :own{i}v{v} .\n"));
            }
            ttl.push_str(&format!(":i{i} {key} :ring{i} , :ring{} .\n", (i + 1) % 3));
        }
    }
    let (r, all) = closure(&ttl, "owl-rl");
    assert_eq!(identities(&all).len(), 6, "{}", r["inferred_count"]);
}

/// A qualified maximum of one with a few hundred fillers on one subject, and
/// a few hundred subjects with two fillers each.
#[test]
fn a_qualified_maximum_with_many_fillers_and_many_subjects_ends() {
    let restriction = ":R owl:maxQualifiedCardinality \"1\"^^xsd:nonNegativeInteger ;
                          owl:onProperty :p ; owl:onClass :C .\n";
    let n = 200;
    let mut ttl = String::from(restriction);
    ttl.push_str(":u a :R .\n");
    for i in 0..n {
        ttl.push_str(&format!(":u :p :v{i} . :v{i} a :C .\n"));
    }
    let (r, all) = closure(&ttl, "owl-rl-ext");
    assert_eq!(identities(&all).len(), n * (n - 1), "{}", r["inferred_count"]);

    let n = 400;
    let mut ttl = String::from(restriction);
    for i in 0..n {
        ttl.push_str(&format!(":u{i} a :R ; :p :a{i} , :b{i} . :a{i} a :C . :b{i} a :C .\n"));
    }
    let (r, all) = closure(&ttl, "owl-rl-ext");
    assert_eq!(identities(&all).len(), 2 * n, "{}", r["inferred_count"]);
    assert_eq!(r["fixpoint_reached"], true);
}

// ── The checkers ────────────────────────────────────────────────────────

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

/// Build the checkers once per test binary. The proofs are part of the build,
/// so a failure here is a failure, never a skip.
fn checker(name: &str) -> PathBuf {
    static BUILT: OnceLock<PathBuf> = OnceLock::new();
    let bin = BUILT.get_or_init(|| {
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
        lean_dir().join(".lake").join("build").join("bin")
    });
    let exe = bin.join(name);
    assert!(exe.exists(), "checker binary missing at {}", exe.display());
    exe
}

/// Run `oo-cert` on a certificate directory. Returns (accepted, output).
fn check(dir: &Path) -> (bool, String) {
    let out = Command::new(checker("oo-cert"))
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

/// Run `oo-refute check` on a refutation. Returns (exit code, output).
fn check_refutation(dir: &Path) -> (i32, String) {
    let out = Command::new(checker("oo-refute"))
        .arg("check")
        .arg(dir.join("asserted.tsv"))
        .arg(dir.join("refutation.tsv"))
        .output()
        .expect("run oo-refute");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.code().unwrap_or(-1), text)
}

/// The certificate of each issue, as the command line wrote it, is accepted.
#[test]
fn the_checker_accepts_the_certificates_of_the_three_issues() {
    if skip() {
        return;
    }
    for (name, ofn, profile, rule) in [
        ("i503", ISSUE_503, "owl-rl", "prp-key"),
        ("i505", ISSUE_505, "owl-rl", "prp-fp"),
        ("i506", ISSUE_506, "owl-rl-ext", "cls-maxqc3"),
    ] {
        let b = batch(&format!("check-{name}"), ofn, profile);
        assert_eq!(b.reason["certificate"]["by_rule"][rule], 2, "{name}: {}", b.reason);
        let (ok, out) = check(&b.cert);
        assert!(ok, "{name}: the checker refused the engine's own certificate:\n{out}");
        assert!(out.contains("\"ok\":true"), "{name}: {out}");
    }
}

/// The refutations of #505 and #506 are accepted, by `oo-refute` run on the
/// two files and by the run itself, which hands its own refutation to this
/// machine's checker and reports what the checker said.
#[test]
fn the_refutations_of_issues_505_and_506_are_accepted() {
    if skip() {
        return;
    }
    for (name, ofn, profile) in
        [("i505", ISSUE_505, "owl-rl"), ("i506", ISSUE_506, "owl-rl-ext")]
    {
        let b = batch(&format!("refute-{name}"), ofn, profile);
        let (code, out) = check_refutation(&b.cert);
        assert_eq!(code, 0, "{name}: the checker refused the engine's own refutation:\n{out}");
        assert!(out.contains("\"ok\":true"), "{name}: {out}");
        assert!(out.contains("\"verdict\":\"unsatisfiable_under_disjointness\""), "{name}: {out}");

        let r = &b.reason;
        assert_eq!(r["inconsistency"]["refutation"]["checker"]["status"], "accepted", "{name}: {r}");
        assert_eq!(r["inconsistency"]["checked_by_lean"], true, "{name}: {r}");
        assert_eq!(
            r["inconsistency"]["verdict"], "refutation_accepted_by_this_machines_checker",
            "{name}: {r}"
        );
    }
}

/// Every shape above that fires a rule, checked by the Lean checker: the
/// engine and the checker agree on the premise order of each rule, on a key
/// of one, two and twelve properties, and on what the equality rules go on to
/// conclude from the derived identity.
#[test]
fn the_checker_accepts_every_certificate_the_three_rules_write() {
    if skip() {
        return;
    }
    let qc = ":R owl:maxQualifiedCardinality \"1\"^^xsd:nonNegativeInteger ;
                 owl:onProperty :p ; owl:onClass :C .";
    let twelve: Vec<String> = (0..12).map(|k| format!(":k{k}")).collect();
    let mut long_key = format!(":C owl:hasKey ( {} ) . :x a :C . :y a :C .\n", twelve.join(" "));
    for k in &twelve {
        long_key.push_str(&format!(":x {k} :v1 , :v2 . :y {k} :v2 , :v3 .\n"));
    }
    let cases: Vec<(&str, String, &str, &str, u64)> = vec![
        ("fp", ":p a owl:FunctionalProperty . :x :p :a , :b .".into(), "owl-rl", "prp-fp", 2),
        ("fp-three", ":p a owl:FunctionalProperty . :x :p :a , :b , :c .".into(), "owl-rl", "prp-fp", 6),
        ("fp-literal", ":p a owl:FunctionalProperty . :x :p :a , \"a\" .".into(), "owl-rl", "prp-fp", 1),
        (
            "fp-feeds",
            ":f a owl:FunctionalProperty . :x :f :a , :b . :b owl:sameAs :c . :a a :A .
             :z :knows :a . :y :f :p1 , :p2 . :s :p1 :o . :p2 rdfs:subPropertyOf owl:sameAs ."
                .into(),
            "owl-rl",
            "prp-fp",
            4,
        ),
        ("qc", format!("{qc} :u a :R ; :p :a , :b . :a a :C . :b a :C ."), "owl-rl-ext", "cls-maxqc3", 2),
        (
            "qc-three",
            format!("{qc} :u a :R ; :p :a , :b , :c . :a a :C . :b a :C . :c a :C ."),
            "owl-rl-ext",
            "cls-maxqc3",
            6,
        ),
        ("key-one", ":C owl:hasKey ( :k ) . :x a :C ; :k :z . :y a :C ; :k :z .".into(), "owl-rl", "prp-key", 2),
        (
            "key-two",
            ":C owl:hasKey ( :k1 :k2 ) . :x a :C ; :k1 :m1 , :m2 ; :k2 :n1 , :n2 .
             :y a :C ; :k1 :m2 , :m3 ; :k2 :n2 , :n3 ."
                .into(),
            "owl-rl",
            "prp-key",
            2,
        ),
        ("key-twelve", long_key, "owl-rl", "prp-key", 2),
        (
            "key-literal",
            ":C owl:hasKey ( :k ) . :x a :C ; :k \"7\" . :y a :C ; :k \"7\" .".into(),
            "owl-rl",
            "prp-key",
            2,
        ),
        (
            "key-inferred",
            ":C owl:hasKey ( :k ) . :Sub rdfs:subClassOf :C . :x a :Sub ; :k :z .
             :kk rdfs:subPropertyOf :k . :y a :C ; :kk :z ."
                .into(),
            "owl-rl",
            "prp-key",
            2,
        ),
    ];
    for (name, ttl, profile, rule, fired) in &cases {
        for profile in [*profile, "owl-rl-ext"] {
            let dir = scratch(&format!("accept-{profile}-{name}"));
            let (r, _) = certified(ttl, profile, &dir);
            assert_eq!(r["certificate"]["by_rule"][*rule], *fired, "{profile} {name}: {r}");
            assert_eq!(r["certificate"]["derivations"], r["inferred_count"], "{profile} {name}: {r}");
            let (ok, out) = check(&dir);
            assert!(ok, "{profile} {name}: the checker refused the engine's own certificate:\n{out}");
            assert!(out.contains("\"ok\":true"), "{profile} {name}: {out}");
        }
    }
}

/// The key list is cited as it was asserted (#509), also when the rule first
/// fires in a later round. `:k owl:sameAs :k2` makes eq-rep-o write
/// `cell rdf:first :k2` beside the asserted cell, and `:C owl:sameAs :C2`
/// makes eq-rep-s write `:C2 owl:hasKey l` beside the asserted axiom. Both are
/// in the closure by the time the key is met, because `:x` is typed by rdfs9.
#[test]
fn the_key_is_cited_as_it_was_asserted_when_the_rule_fires_late() {
    if skip() {
        return;
    }
    for (name, ttl) in [
        (
            "member-alias",
            ":C owl:hasKey ( :k ) . :k owl:sameAs :k2 .
             :Sub rdfs:subClassOf :C . :x a :Sub ; :k :z . :y a :C ; :k2 :z .",
        ),
        (
            "class-alias",
            ":C owl:hasKey ( :k ) . :C owl:sameAs :C2 .
             :Sub rdfs:subClassOf :C . :x a :Sub ; :k :z . :y a :C2 ; :k :z .",
        ),
    ] {
        let dir = scratch(&format!("late-{name}"));
        let (r, all) = certified(ttl, "owl-rl", &dir);
        assert!(identities(&all).contains(&same("x", "y")), "{name}: {r}");
        let lines = lines_of(&dir, "prp-key");
        assert!(!lines.is_empty(), "{name}: {r}");
        for l in &lines {
            let f: Vec<&str> = l.split('\t').collect();
            assert_eq!(&f[4..7], [ex("C").as_str(), HAS_KEY, f[6]], "{name}: {l}");
            assert_eq!(f[9], ex("k"), "{name}: the cell names the member it was written with: {l}");
        }
        let (ok, out) = check(&dir);
        assert!(ok, "{name}: the checker refused the engine's own certificate:\n{out}");
    }
}

/// A hand-written certificate with one line.
fn forged(name: &str, asserted: &[[&str; 3]], step: &str) -> (bool, String) {
    let dir = scratch(&format!("forged-{name}"));
    let graph: String = asserted.iter().map(|t| format!("{}\t{}\t{}\n", t[0], t[1], t[2])).collect();
    std::fs::write(dir.join("asserted.tsv"), graph).unwrap();
    std::fs::write(dir.join("derivations.tsv"), format!("{step}\n")).unwrap();
    check(&dir)
}

/// The checker can say no to each rule. Every forged line differs from the
/// honest one in a single respect, and the honest one is accepted first, so a
/// rejection below is about that respect and not about the fixture.
#[test]
fn forged_steps_are_rejected() {
    if skip() {
        return;
    }
    let (a, b, c, d) = ("<http://ex.org/a>", "<http://ex.org/b>", "<http://ex.org/c>", "<http://ex.org/d>");
    let (p, q, x, w) = ("<http://ex.org/p>", "<http://ex.org/q>", "<http://ex.org/x>", "<http://ex.org/w>");
    let (cls, r) = ("<http://ex.org/C>", "_:r");

    // prp-fp
    let graph = [[p, RDF_TYPE, FUNCTIONAL], [x, p, a], [x, p, b], [w, p, c], [x, q, d]];
    let honest = line("prp-fp", &[[a, SAME, b], [p, RDF_TYPE, FUNCTIONAL], [x, p, a], [x, p, b]]);
    let (ok, out) = forged("fp-honest", &graph, &honest);
    assert!(ok, "the honest prp-fp step must pass first:\n{out}");
    for (name, what, step) in [
        (
            "fp-order",
            "the declaration after the values",
            line("prp-fp", &[[a, SAME, b], [x, p, a], [x, p, b], [p, RDF_TYPE, FUNCTIONAL]]),
        ),
        (
            "fp-swapped",
            "the two values the other way round from the conclusion",
            line("prp-fp", &[[a, SAME, b], [p, RDF_TYPE, FUNCTIONAL], [x, p, b], [x, p, a]]),
        ),
        (
            "fp-two-subjects",
            "values of two different subjects",
            line("prp-fp", &[[a, SAME, c], [p, RDF_TYPE, FUNCTIONAL], [x, p, a], [w, p, c]]),
        ),
        (
            "fp-not-functional",
            "a property nobody declared functional",
            line("prp-fp", &[[a, SAME, d], [q, RDF_TYPE, FUNCTIONAL], [x, q, a], [x, q, d]]),
        ),
        (
            "fp-two-properties",
            "values of two different properties",
            line("prp-fp", &[[a, SAME, d], [p, RDF_TYPE, FUNCTIONAL], [x, p, a], [x, q, d]]),
        ),
        (
            "fp-missing",
            "one value only",
            line("prp-fp", &[[a, SAME, b], [p, RDF_TYPE, FUNCTIONAL], [x, p, a]]),
        ),
        (
            "fp-wrong-conclusion",
            "an identity with a term that is no value",
            line("prp-fp", &[[a, SAME, d], [p, RDF_TYPE, FUNCTIONAL], [x, p, a], [x, p, b]]),
        ),
    ] {
        let (ok, out) = forged(name, &graph, &step);
        assert!(!ok, "{what} must be rejected:\n{out}");
        assert!(out.contains("\"ok\":false") && out.contains("prp-fp"), "{name}: {out}");
    }

    // cls-maxqc3
    let integer_one = "\"1\"^^<http://www.w3.org/2001/XMLSchema#integer>";
    let graph = [
        [r, MAX_QC, ONE],
        [r, ON_PROPERTY, p],
        [r, ON_CLASS, cls],
        [x, RDF_TYPE, r],
        [x, p, a],
        [a, RDF_TYPE, cls],
        [x, p, b],
        [b, RDF_TYPE, cls],
        [x, p, d],
        ["_:i", MAX_QC, integer_one],
        ["_:i", ON_PROPERTY, p],
        ["_:i", ON_CLASS, cls],
        [x, RDF_TYPE, "_:i"],
    ];
    let step = |n: &str, one: &str, y1: &str, y2: &str| {
        line(
            "cls-maxqc3",
            &[
                [y1, SAME, y2],
                [n, MAX_QC, one],
                [n, ON_PROPERTY, p],
                [n, ON_CLASS, cls],
                [x, RDF_TYPE, n],
                [x, p, y1],
                [y1, RDF_TYPE, cls],
                [x, p, y2],
                [y2, RDF_TYPE, cls],
            ],
        )
    };
    let (ok, out) = forged("qc-honest", &graph, &step(r, ONE, a, b));
    assert!(ok, "the honest cls-maxqc3 step must pass first:\n{out}");
    for (name, what, forgery) in [
        (
            "qc-integer",
            "a cardinality typed xsd:integer, which is asserted and is not the canonical literal",
            step("_:i", integer_one, a, b),
        ),
        ("qc-untyped", "a filler with no typing in the class", step(r, ONE, a, d)),
        (
            "qc-order",
            "the two typings after the two values",
            line(
                "cls-maxqc3",
                &[
                    [a, SAME, b],
                    [r, MAX_QC, ONE],
                    [r, ON_PROPERTY, p],
                    [r, ON_CLASS, cls],
                    [x, RDF_TYPE, r],
                    [x, p, a],
                    [x, p, b],
                    [a, RDF_TYPE, cls],
                    [b, RDF_TYPE, cls],
                ],
            ),
        ),
        (
            "qc-no-class",
            "the owl:onClass premise left out",
            line(
                "cls-maxqc3",
                &[
                    [a, SAME, b],
                    [r, MAX_QC, ONE],
                    [r, ON_PROPERTY, p],
                    [x, RDF_TYPE, r],
                    [x, p, a],
                    [a, RDF_TYPE, cls],
                    [x, p, b],
                    [b, RDF_TYPE, cls],
                ],
            ),
        ),
    ] {
        let (ok, out) = forged(name, &graph, &forgery);
        assert!(!ok, "{what} must be rejected:\n{out}");
        assert!(out.contains("\"ok\":false") && out.contains("cls-maxqc3"), "{name}: {out}");
    }

    // prp-key
    let key = "<http://www.w3.org/2002/07/owl#hasKey>";
    let (k1, k2, z1, z2, z3) = (
        "<http://ex.org/k1>",
        "<http://ex.org/k2>",
        "<http://ex.org/z1>",
        "<http://ex.org/z2>",
        "<http://ex.org/z3>",
    );
    let (l0, l1) = ("_:l0", "_:l1");
    let graph = [
        [cls, key, l0],
        [l0, RDF_FIRST, k1],
        [l0, RDF_REST, l1],
        [l1, RDF_FIRST, k2],
        [l1, RDF_REST, RDF_NIL],
        [a, RDF_TYPE, cls],
        [a, k1, z1],
        [a, k2, z2],
        [b, RDF_TYPE, cls],
        [b, k1, z1],
        [b, k2, z2],
        // :c agrees on :k1 and not on :k2, and :d is outside the class.
        [c, RDF_TYPE, cls],
        [c, k1, z1],
        [c, k2, z3],
        [d, k1, z1],
        [d, k2, z2],
    ];
    let list = [[cls, key, l0], [l0, RDF_FIRST, k1], [l0, RDF_REST, l1], [l1, RDF_FIRST, k2], [l1, RDF_REST, RDF_NIL]];
    let with_list = |conclusion: [&str; 3], rest: &[[&str; 3]]| {
        let mut all = vec![conclusion];
        all.extend_from_slice(&list);
        all.extend_from_slice(rest);
        line("prp-key", &all)
    };
    let honest = with_list(
        [a, SAME, b],
        &[[a, RDF_TYPE, cls], [a, k1, z1], [a, k2, z2], [b, RDF_TYPE, cls], [b, k1, z1], [b, k2, z2]],
    );
    let (ok, out) = forged("key-honest", &graph, &honest);
    assert!(ok, "the honest prp-key step must pass first:\n{out}");
    for (name, what, step) in [
        (
            "key-blocks-swapped",
            "the block of the conclusion's object before the block of its subject",
            with_list(
                [a, SAME, b],
                &[[b, RDF_TYPE, cls], [b, k1, z1], [b, k2, z2], [a, RDF_TYPE, cls], [a, k1, z1], [a, k2, z2]],
            ),
        ),
        (
            "key-one-property",
            "agreement on the first key property only",
            with_list(
                [a, SAME, c],
                &[[a, RDF_TYPE, cls], [a, k1, z1], [c, RDF_TYPE, cls], [c, k1, z1]],
            ),
        ),
        (
            "key-different-values",
            "a different value on each side at one position",
            with_list(
                [a, SAME, c],
                &[[a, RDF_TYPE, cls], [a, k1, z1], [a, k2, z2], [c, RDF_TYPE, cls], [c, k1, z1], [c, k2, z3]],
            ),
        ),
        (
            "key-values-out-of-order",
            "the key values in another order than the list",
            with_list(
                [a, SAME, b],
                &[[a, RDF_TYPE, cls], [a, k2, z2], [a, k1, z1], [b, RDF_TYPE, cls], [b, k2, z2], [b, k1, z1]],
            ),
        ),
        (
            "key-untyped",
            "an instance that is not in the keyed class",
            with_list(
                [a, SAME, d],
                &[[a, RDF_TYPE, cls], [a, k1, z1], [a, k2, z2], [d, RDF_TYPE, cls], [d, k1, z1], [d, k2, z2]],
            ),
        ),
        (
            "key-no-typing",
            "the two typings left out",
            with_list([a, SAME, b], &[[a, k1, z1], [a, k2, z2], [b, k1, z1], [b, k2, z2]]),
        ),
        (
            "key-wrong-conclusion",
            "an identity with a term the premises do not name",
            with_list(
                [a, SAME, c],
                &[[a, RDF_TYPE, cls], [a, k1, z1], [a, k2, z2], [b, RDF_TYPE, cls], [b, k1, z1], [b, k2, z2]],
            ),
        ),
        (
            "key-no-list",
            "the list cells left out",
            line(
                "prp-key",
                &[
                    [a, SAME, b],
                    [cls, key, l0],
                    [a, RDF_TYPE, cls],
                    [a, k1, z1],
                    [a, k2, z2],
                    [b, RDF_TYPE, cls],
                    [b, k1, z1],
                    [b, k2, z2],
                ],
            ),
        ),
    ] {
        let (ok, out) = forged(name, &graph, &step);
        assert!(!ok, "{what} must be rejected:\n{out}");
        assert!(out.contains("\"ok\":false") && out.contains("prp-key"), "{name}: {out}");
    }
}

/// `C owl:hasKey rdf:nil` names no property, so a step over it cites two
/// typings and nothing that ties them, and would identify any two members of
/// the class. The engine never writes the step, so the certificate is written
/// by hand, as an attacker would.
#[test]
fn a_key_step_over_the_empty_list_is_rejected() {
    if skip() {
        return;
    }
    let (a, b, cls) = ("<http://ex.org/a>", "<http://ex.org/b>", "<http://ex.org/C>");
    let graph = [[cls, HAS_KEY, RDF_NIL], [a, RDF_TYPE, cls], [b, RDF_TYPE, cls]];
    let step = line(
        "prp-key",
        &[[a, SAME, b], [cls, HAS_KEY, RDF_NIL], [a, RDF_TYPE, cls], [b, RDF_TYPE, cls]],
    );
    let (ok, out) = forged("key-nil", &graph, &step);
    assert!(!ok, "a key of no properties licenses no step:\n{out}");
    assert!(out.contains("\"ok\":false") && out.contains("prp-key"), "{out}");

    // The control: the same class with a one-member key is the rule itself.
    let (l, k, z) = ("_:l", "<http://ex.org/k>", "<http://ex.org/z>");
    let graph = [
        [cls, HAS_KEY, l],
        [l, RDF_FIRST, k],
        [l, RDF_REST, RDF_NIL],
        [a, RDF_TYPE, cls],
        [a, k, z],
        [b, RDF_TYPE, cls],
        [b, k, z],
    ];
    let step = line(
        "prp-key",
        &[
            [a, SAME, b],
            [cls, HAS_KEY, l],
            [l, RDF_FIRST, k],
            [l, RDF_REST, RDF_NIL],
            [a, RDF_TYPE, cls],
            [a, k, z],
            [b, RDF_TYPE, cls],
            [b, k, z],
        ],
    );
    let (ok, out) = forged("key-one-member", &graph, &step);
    assert!(ok, "a one-member key is the rule itself:\n{out}");
}
