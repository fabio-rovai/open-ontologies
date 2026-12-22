// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The producer for `oo-refute/1`, end to end.
//!
//! `lean/OOCert/Refute.lean` has checked refutations since the day it landed,
//! and until now nothing in `src/` wrote one: a checker with no producer, which
//! is the same shape of defect as a gate that cannot fail. `Reasoner::run_full`
//! now looks for a contradiction in the closure it reached and writes
//! `refutation.tsv` beside `asserted.tsv` and `derivations.tsv`.
//!
//! # The three things this file exists to protect
//!
//! **A produced refutation must actually check.** The format is defined by the
//! Lean parser and the hand-written fixtures in `tests/fixtures/refute`, not by
//! this producer, so the round trip is the only thing that settles whether the
//! two agree. `the_produced_refutation_is_accepted_by_the_checker` runs
//! `oo-refute` on the engine's own output.
//!
//! **An uncertified inconsistency must never look certified.** Seventeen rules
//! of OWL 2 RL conclude `false`; `OOCert.RefuteConditions` carries twelve
//! semantic conditions and the engine detects ten of them, so a refutation is
//! written for a clash of one of those ten. For any other rule it says it found
//! a clash and says nothing else, because a file naming a rule the checker has
//! no condition for is refused with exit 2 and would be a certificate-shaped
//! object that certifies nothing. Since R1 the run also RUNS the checker over
//! the pair it wrote, and an accepting run mints the token behind
//! `refutation_accepted_by_this_machines_checker`. The laundering guard
//! `the_engine_never_states_the_checkers_verdict` still holds: the engine's own
//! word never becomes the checker's `unsatisfiable_under_disjointness`, and no
//! engine field copies the theorem name. It is written to the pattern
//! `tests/lean_horn_certificate_test.rs` set for the Horn layer.
//!
//! **A consistent ontology must never be refutable.** A refutation checker that
//! can be made to accept a refutation of a consistent ontology is worse than no
//! checker at all, and a producer that writes one is how that would happen.
//! `a_consistent_ontology_is_not_refuted` is that test, and
//! `a_forged_refutation_is_rejected` closes the other end by checking a valid
//! refutation of one graph against a different graph's asserted triples.
//!
//! # The limit, which is real and is not a bug
//!
//! `cax-dw` needs an INDIVIDUAL in two disjoint classes. A TBox that is
//! unsatisfiable with no individual asserted is invisible to the rule-based
//! route entirely. `the_tbox_only_case_is_invisible_here_and_the_tableau_sees_it`
//! computes that boundary rather than asserting it in a docstring: the same
//! ontology yields no clash under `owl-rl` and an unsatisfiable class under
//! `owl-dl`. The tableau's finding carries no certificate of its own, which is
//! what its report already says, so the more valuable half of this layer is
//! still missing and is named rather than hidden.

mod common;

use open_ontologies::graph::GraphStore;
use open_ontologies::reason::{InferenceTarget, Reasoner};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, OnceLock};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn lean_dir() -> PathBuf {
    repo().join("lean")
}

fn lake_available() -> bool {
    // `.current_dir(lean_dir())`: elan resolves the toolchain from the working
    // directory, and the crate root has no `lean-toolchain` in its ancestry.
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

/// Build once per test binary. `oo-refute` IS in the lakefile's
/// `defaultTargets`, and naming it here still builds exactly the executable
/// this file runs — and, with it, the `#guard_msgs` axiom tripwires in
/// `OOCert/Refute.lean` and `OOCert/RefuteWitness.lean` — without depending on
/// the whole default build having been run first.
fn refute_bin() -> &'static Path {
    static BUILT: OnceLock<PathBuf> = OnceLock::new();
    BUILT.get_or_init(|| {
        let out = Command::new("lake")
            .arg("build")
            .arg("oo-refute")
            .current_dir(lean_dir())
            .output()
            .expect("run lake build oo-refute");
        assert!(
            out.status.success(),
            "lake build oo-refute failed:\n{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let exe = lean_dir().join(".lake").join("build").join("bin").join("oo-refute");
        assert!(exe.exists(), "binary missing at {}", exe.display());
        exe
    })
}

/// Returns (exit code, stdout, stderr).
fn run_refute(args: &[&Path]) -> (i32, String, String) {
    let mut cmd = Command::new(refute_bin());
    for a in args {
        cmd.arg(a);
    }
    let out = cmd.output().expect("run oo-refute");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).to_string(),
        String::from_utf8_lossy(&out.stderr).to_string(),
    )
}

fn check_refutation(asserted: &Path, refutation: &Path) -> (i32, String, String) {
    run_refute(&[Path::new("check"), asserted, refutation])
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("oo-refute-prod-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Load Turtle, reason with a certificate, return the response. `materialize`
/// is false so the store is never written back into and `asserted.tsv` is the
/// file, not the file plus a previous run's conclusions.
fn reason(ttl: &str, profile: &str, dir: Option<&Path>) -> serde_json::Value {
    let store = Arc::new(GraphStore::new());
    store.load_turtle(ttl, None).unwrap();
    let out =
        Reasoner::run_full(&store, profile, false, InferenceTarget::DefaultGraph, dir).unwrap();
    serde_json::from_str(&out).unwrap()
}

const PREFIXES: &str = "@prefix : <http://ex.org/> .\n\
    @prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
    @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n";

/// `leo` is a Lion, Lions are BigCats, BigCats are Carnivores, and `leo` is
/// also a Herbivore. The clash is two `rdfs9` hops away from what is asserted,
/// so a refutation over it CANNOT be written without a derivation prefix, which
/// is the half of the format a producer is most likely to get wrong.
const INCONSISTENT: &str = ":Herbivore owl:disjointWith :Carnivore .\n\
    :Lion rdfs:subClassOf :BigCat . :BigCat rdfs:subClassOf :Carnivore .\n\
    :leo a :Lion ; a :Herbivore .\n";

/// The same schema with the one assertion that clashes removed. Every other
/// triple, and the whole disjointness axiom, is still there.
const CONSISTENT: &str = ":Herbivore owl:disjointWith :Carnivore .\n\
    :Lion rdfs:subClassOf :BigCat . :BigCat rdfs:subClassOf :Carnivore .\n\
    :leo a :Lion .\n";

/// `:Lion` is an unsatisfiable CLASS and no individual is asserted. The
/// ontology is consistent, `:Lion` is not, and `cax-dw` has nothing to fire on
/// because it needs an individual.
const TBOX_ONLY: &str = ":Herbivore owl:disjointWith :Carnivore .\n\
    :Lion rdfs:subClassOf :Carnivore . :Lion rdfs:subClassOf :Herbivore .\n";

/// Contradictions of three rules the Lean checker DOES have a condition for,
/// none of them `cax-dw`. Each is a real inconsistency and each is certifiable
/// since `RefuteConditions` grew past the single `cax-dw` field.
const CERTIFIABLE_WITHOUT_CAX_DW: &str = ":parentOf a owl:IrreflexiveProperty . :bob :parentOf :bob .\n\
    :alice owl:sameAs :bob . :alice owl:differentFrom :bob .\n\
    :ghost a owl:Nothing .\n";

fn ontology(body: &str) -> String {
    format!("{PREFIXES}{body}")
}

/// Every string value anywhere in a JSON document, so a verdict cannot hide in
/// a nested object.
fn string_values(v: &serde_json::Value, out: &mut Vec<String>) {
    match v {
        serde_json::Value::String(s) => out.push(s.clone()),
        serde_json::Value::Array(a) => a.iter().for_each(|x| string_values(x, out)),
        serde_json::Value::Object(o) => o.values().for_each(|x| string_values(x, out)),
        _ => {}
    }
}

#[test]
fn the_produced_refutation_is_accepted_by_the_checker() {
    if skip() {
        return;
    }
    let dir = scratch("accepted");
    let r = reason(&ontology(INCONSISTENT), "owl-rl", Some(&dir));

    assert_eq!(r["inconsistency"]["found"], true, "{r}");
    assert_eq!(r["inconsistency"]["refutation"]["written"], true, "{r}");
    assert_eq!(r["inconsistency"]["refutation"]["rule"], "cax-dw", "{r}");
    // The run wired the checker itself: `skip()` proved the binary is present,
    // so this is the accepting arm of the report and not the absent one.
    assert_eq!(
        r["inconsistency"]["verdict"], "refutation_accepted_by_this_machines_checker",
        "a present, accepting checker must mint the certified word: {r}"
    );
    assert_eq!(r["inconsistency"]["checked_by_lean"], true, "{r}");
    assert_eq!(
        r["inconsistency"]["refutation"]["verdict"],
        "refutation_accepted_by_this_machines_checker",
        "{r}"
    );
    assert_eq!(r["inconsistency"]["refutation"]["checker"]["status"], "accepted", "{r}");
    // The clash is not in the asserted triples. If the prefix were empty the
    // producer would have cited a premise it never derived.
    assert!(
        r["inconsistency"]["refutation"]["prefix"].as_u64().unwrap() >= 1,
        "the refutation must carry the derivation that reached the clash: {r}"
    );

    let (code, out, err) = check_refutation(&dir.join("asserted.tsv"), &dir.join("refutation.tsv"));
    assert_eq!(code, 0, "the checker rejected the engine's own refutation:\n{out}{err}");
    assert!(out.contains("\"ok\":true"), "{out}");
    assert!(out.contains("\"verdict\":\"unsatisfiable_under_disjointness\""), "{out}");
    assert!(out.contains("\"theorem\":\"OOCert.refutation_fast_sound\""), "{out}");
    println!("ACCEPTED: {out}");
}

#[test]
fn the_guard_refuses_the_derivation_certificate_over_the_graph_the_engine_refuted() {
    // The trap `oo-refute guard` exists for. The derivation certificate from
    // the same run still checks, and `oo-cert` would accept it and be telling
    // the truth; over a refuted graph it carries no information, which is
    // `OOCert.a_certificate_adds_nothing_when_the_graph_is_refuted`.
    if skip() {
        return;
    }
    let dir = scratch("guard");
    let r = reason(&ontology(INCONSISTENT), "owl-rl", Some(&dir));
    // The engine's own certificate block must carry the warning, or a consumer
    // reads `by_rule` counts off a graph where every triple is entailed.
    assert_eq!(r["certificate"]["graph_has_a_clash"], true, "{r}");

    let (code, out, err) = run_refute(&[
        Path::new("guard"),
        &dir.join("asserted.tsv"),
        &dir.join("derivations.tsv"),
        &dir.join("refutation.tsv"),
    ]);
    assert_eq!(code, 1, "the guard must refuse: {out}{err}");
    assert!(out.contains("\"certificate_ok\":true"), "{out}");
    assert!(out.contains("\"refuted\":true"), "{out}");
    assert!(
        out.contains("\"verdict\":\"certificate_refused_graph_is_unsatisfiable\""),
        "{out}"
    );
    println!("GUARD: {out}");
}

#[test]
fn a_consistent_ontology_is_not_refuted() {
    // THE test. A producer that writes a refutation for a consistent ontology
    // turns a verified checker into a machine for laundering a false claim, and
    // it is worse than having no checker at all.
    let dir = scratch("consistent");
    let r = reason(&ontology(CONSISTENT), "owl-rl", Some(&dir));

    assert!(
        r.get("inconsistency").is_none(),
        "a consistent ontology must report no clash at all: {r}"
    );
    assert!(
        !dir.join("refutation.tsv").exists(),
        "no refutation file may be written for a consistent ontology"
    );
    assert!(dir.join("derivations.tsv").exists(), "the ordinary certificate is still written");
    // And the certificate over it carries no clash warning, because there is
    // nothing to warn about.
    assert!(r["certificate"]["graph_has_a_clash"].is_null(), "{r}");

    if skip() {
        return;
    }
    // The checker must also reject a refutation built by hand over this graph.
    // `OOCert.feed_is_not_refuted` proves that rejection is correct rather than
    // a gap: the consistent graph really does have a model satisfying both
    // `Model` and `RefuteConditions`.
    let ex = "<http://ex.org/";
    let ty = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>";
    let sc = "<http://www.w3.org/2000/01/rdf-schema#subClassOf>";
    let dw = "<http://www.w3.org/2002/07/owl#disjointWith>";
    let attempt = format!(
        "oo-refute/1\n\
         rdfs9\t{ex}leo>\t{ty}\t{ex}Carnivore>\t{ex}leo>\t{ty}\t{ex}Lion>\t{ex}Lion>\t{sc}\t{ex}Carnivore>\n\
         refute\tcax-dw\t{ex}Herbivore>\t{dw}\t{ex}Carnivore>\t{ex}leo>\t{ty}\t{ex}Herbivore>\t\
         {ex}leo>\t{ty}\t{ex}Carnivore>\n"
    );
    let path = dir.join("hand_written_attempt.tsv");
    std::fs::write(&path, attempt).unwrap();
    let (code, out, err) = check_refutation(&dir.join("asserted.tsv"), &path);
    assert_eq!(code, 1, "a consistent graph must not be refutable: {out}{err}");
    assert!(out.contains("\"ok\":false"), "{out}");
    println!("CONSISTENT ONTOLOGY, REFUTATION REJECTED: {out}");
}

#[test]
fn a_forged_refutation_is_rejected() {
    // Three ways to lie about a graph the engine really can refute. Each has to
    // be caught on its own, and the honest refutation from the same run has to
    // pass first, or the test would be green because nothing works.
    if skip() {
        return;
    }
    let dir = scratch("forgery");
    reason(&ontology(INCONSISTENT), "owl-rl", Some(&dir));
    let asserted = dir.join("asserted.tsv");
    let honest = std::fs::read_to_string(dir.join("refutation.tsv")).unwrap();
    let (code, _, _) = check_refutation(&asserted, &dir.join("refutation.tsv"));
    assert_eq!(code, 0, "the honest refutation must be accepted first");

    let ex = "<http://ex.org/";
    let ty = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>";
    let sc = "<http://www.w3.org/2000/01/rdf-schema#subClassOf>";

    // 1. Premises that do not yield a contradiction. All three triples are
    //    ASSERTED, so nothing is missing from the graph and nothing is missing
    //    from the prefix; `:Lion rdfs:subClassOf :BigCat` is simply not a
    //    disjointness axiom, so no contradiction follows from the three.
    let mut lines: Vec<&str> = honest.lines().collect();
    let no_contradiction = format!(
        "refute\tcax-dw\t{ex}Lion>\t{sc}\t{ex}BigCat>\t{ex}leo>\t{ty}\t{ex}Lion>\t\
         {ex}leo>\t{ty}\t{ex}Herbivore>"
    );
    lines.pop();
    let mut forged = lines.join("\n");
    forged.push('\n');
    forged.push_str(&no_contradiction);
    forged.push('\n');

    // 2. A premise no step ever concluded. The prefix is dropped, so
    //    `:leo a :Carnivore` is neither asserted nor derived by this file.
    let refute_line = honest.lines().next_back().unwrap();
    let missing_step = format!("oo-refute/1\n{refute_line}\n");

    let cases = [
        (
            "premises that do not yield a contradiction",
            forged,
            "the first premise is a subClassOf triple, so cax-dw's shape does not match",
        ),
        (
            "a premise no derivation step concluded",
            missing_step,
            "the derivation prefix that reached the clash was removed",
        ),
    ];
    for (name, content, why) in cases {
        let path = dir.join("forged.tsv");
        std::fs::write(&path, &content).unwrap();
        let (code, out, err) = check_refutation(&asserted, &path);
        assert_eq!(code, 1, "{name} must be rejected because {why}: {out}{err}");
        assert!(out.contains("\"ok\":false"), "{name}: {out}");
        assert!(
            out.contains("not a proof of consistency"),
            "{name}: a rejection says nothing about consistency and the report must say so: {out}"
        );
        println!("REJECTED ({name}): {out}");
    }

    // 3. A refutation for a DIFFERENT graph: the honest one, checked against
    //    the consistent ontology's asserted triples.
    let other = scratch("forgery-other");
    reason(&ontology(CONSISTENT), "owl-rl", Some(&other));
    let (code, out, err) =
        check_refutation(&other.join("asserted.tsv"), &dir.join("refutation.tsv"));
    assert_eq!(
        code, 1,
        "a refutation of one graph must not check against another: {out}{err}"
    );
    assert!(out.contains("\"ok\":false"), "{out}");
    println!("REJECTED (a refutation of a different graph): {out}");
}

#[test]
fn every_clash_this_engine_finds_is_now_one_the_checker_can_judge() {
    // THIS TEST CHANGED MEANING UNDER #163, and the change is the result.
    //
    // It used to assert that a graph clashing by `prp-irp`, `eq-diff1` and
    // `cls-nothing2` produced NO refutation file, because `RefuteConditions`
    // carried one field and `oo-refute` exited 2 on any other rule name. All
    // three now have conditions, so the same graph is certified rather than
    // merely reported, and there is no detectable-but-unjudgeable clash left to
    // point the old assertion at: the ten rules this engine detects are exactly
    // the ten it can certify.
    //
    // So the assertion is inverted rather than deleted, and it still guards the
    // same failure. If a future detector is added without a condition in the
    // Lean, `uncertifiable_rules_found` becomes non-empty, no file is written
    // for it, and this test says which rule it was.
    let dir = scratch("uncertifiable");
    let r = reason(&ontology(CERTIFIABLE_WITHOUT_CAX_DW), "owl-rl", Some(&dir));

    assert_eq!(r["inconsistency"]["found"], true, "{r}");
    let by_rule = r["inconsistency"]["by_rule"].as_object().unwrap();
    for rule in ["prp-irp", "eq-diff1", "cls-nothing2"] {
        assert!(by_rule.contains_key(rule), "{rule} must be detected: {r}");
    }
    assert!(
        !by_rule.contains_key("cax-dw"),
        "this ontology has no disjointness clash, and the point is that it no longer needs \
         one to be certified: {r}"
    );
    for c in r["inconsistency"]["clashes"].as_array().unwrap() {
        assert_eq!(
            c["certifiable"], true,
            "a clash this engine detects and the Lean cannot judge would be written to no \
             file and reported under a different word. There is none today: {r}"
        );
    }
    assert_eq!(
        r["inconsistency"]["uncertifiable_rules_found"].as_array().map(|a| a.len()),
        Some(0),
        "{r}"
    );
    assert_eq!(r["inconsistency"]["refutation"]["written"], true, "{r}");
    assert!(
        dir.join("refutation.tsv").exists(),
        "a refutation must now be written for a clash the checker can judge"
    );
    // Everything above is about the ENGINE and runs wherever the suite runs.
    // Only the line below needs the Lean toolchain, so the guard is here rather
    // than at the top of the test: the old version of this test never called
    // the checker, and hoisting a `skip()` to cover one call would stop the
    // engine assertions running in the jobs that have no `lake` — which are the
    // jobs where a producer regression is otherwise invisible.
    if skip() {
        return;
    }
    let (code, out, err) =
        check_refutation(&dir.join("asserted.tsv"), &dir.join("refutation.tsv"));
    assert_eq!(code, 0, "the checker must accept it: {out}{err}");
    println!("CERTIFIED WITHOUT cax-dw: {}", r["inconsistency"]["by_rule"]);
}

#[test]
fn the_engine_never_states_the_checkers_verdict() {
    // The laundering guard, in the pattern
    // `tests/lean_horn_certificate_test.rs::a_user_rule_never_earns_the_absolute_verdict`
    // set for the Horn layer. `unsatisfiable_under_disjointness` is what
    // `oo-refute` prints when it has ACCEPTED a refutation, and
    // `OOCert.refutation_fast_sound` is the theorem behind it. Neither may
    // appear as a verdict this engine states about its own findings: an engine
    // opinion and a machine-checked result must never share a string, or a
    // consumer cannot tell them apart. Since R1 the report may say that THIS
    // machine's checker accepted the refutation, but it says so in its own WORD
    // (`refutation_accepted_by_this_machines_checker`), never in the checker's.
    let dir = scratch("laundering-cax-dw");
    let r = reason(&ontology(INCONSISTENT), "owl-rl", Some(&dir));
    let top = r["inconsistency"]["verdict"].as_str().unwrap_or_default();
    let accepted = top == "refutation_accepted_by_this_machines_checker";
    assert!(
        accepted || top == "clash_found_by_this_engine",
        "the engine states one of its own two words and nothing else: {r}"
    );
    // `checked_by_lean` is exactly the claim the certified word makes. It is
    // not a third opinion: it is true iff the token behind the word exists.
    assert_eq!(r["inconsistency"]["checked_by_lean"], accepted, "{r}");
    if accepted {
        assert_eq!(
            r["inconsistency"]["refutation"]["verdict"],
            "refutation_accepted_by_this_machines_checker",
            "{r}"
        );
        assert_eq!(
            r["inconsistency"]["refutation"]["checker"]["status"], "accepted",
            "{r}"
        );
    } else {
        // Not accepted. The nested word now depends on WHY: no checker on this
        // machine means the file really is written and unchecked; a checker
        // that answered did check it, so "not yet checked" would be false.
        let status = r["inconsistency"]["refutation"]["checker"]["status"]
            .as_str()
            .unwrap_or_default();
        let want = if status == "checker_absent_nothing_was_checked" {
            "refutation_written_not_yet_checked"
        } else {
            "clash_found_by_this_engine"
        };
        assert_eq!(
            r["inconsistency"]["refutation"]["verdict"], want,
            "status was {status}: {r}"
        );
    }

    // The same guarantee for a run certified through a DIFFERENT rule: the
    // engine must not have learned to name one particular rule's theorem, and
    // the word it states is its own either way.
    let dir = scratch("laundering-certifiable-no-cax-dw");
    let u = reason(&ontology(CERTIFIABLE_WITHOUT_CAX_DW), "owl-rl", Some(&dir));
    assert_eq!(u["inconsistency"]["refutation"]["written"], true, "{u}");
    let u_top = u["inconsistency"]["verdict"].as_str().unwrap_or_default();
    let u_accepted = u_top == "refutation_accepted_by_this_machines_checker";
    assert!(
        u_accepted || u_top == "clash_found_by_this_engine",
        "a clash outside cax-dw is still the engine's own word or the certified one: {u}"
    );
    assert_eq!(u["inconsistency"]["checked_by_lean"], u_accepted, "{u}");
    if u_accepted {
        assert_eq!(
            u["inconsistency"]["refutation"]["verdict"],
            "refutation_accepted_by_this_machines_checker",
            "{u}"
        );
        assert_eq!(
            u["inconsistency"]["refutation"]["checker"]["status"], "accepted",
            "{u}"
        );
    } else {
        let status = u["inconsistency"]["refutation"]["checker"]["status"]
            .as_str()
            .unwrap_or_default();
        let want = if status == "checker_absent_nothing_was_checked" {
            "refutation_written_not_yet_checked"
        } else {
            "clash_found_by_this_engine"
        };
        assert_eq!(
            u["inconsistency"]["refutation"]["verdict"], want,
            "status was {status}: {u}"
        );
    }

    for (name, report) in [("cax-dw", &r), ("certifiable-no-cax-dw", &u)] {
        let mut values = Vec::new();
        string_values(report, &mut values);
        for v in &values {
            assert_ne!(
                v, "unsatisfiable_under_disjointness",
                "{name}: that verdict is the CHECKER's, earned by an accepted refutation, and \
                 this engine must not state it: {report}"
            );
            assert!(
                !v.contains("OOCert.refutation_fast_sound"),
                "{name}: an engine field must not copy the soundness theorem's name: {report}"
            );
        }
    }
}

#[test]
fn the_tbox_only_case_is_invisible_here_and_the_tableau_sees_it() {
    // The documented boundary, computed rather than asserted. `cax-dw` needs an
    // individual in two disjoint classes. `:Lion` is unsatisfiable and nothing
    // is an instance of it, so the rule-based route sees nothing at all, and
    // the report must not pretend otherwise by staying silent about the limit
    // elsewhere. The SHIQ tableau does see it, and its finding carries no
    // certificate: that is the more valuable half of this layer and it is not
    // built.
    let dir = scratch("tbox-only");
    let rl = reason(&ontology(TBOX_ONLY), "owl-rl", Some(&dir));
    assert!(
        rl.get("inconsistency").is_none(),
        "an unsatisfiable class with no instance is invisible to cax-dw: {rl}"
    );
    assert!(!dir.join("refutation.tsv").exists());

    let store = Arc::new(GraphStore::new());
    store.load_turtle(&ontology(TBOX_ONLY), None).unwrap();
    let dl: serde_json::Value = serde_json::from_str(
        &Reasoner::run_full(&store, "owl-dl", false, InferenceTarget::DefaultGraph, None).unwrap(),
    )
    .unwrap();
    let unsat = dl["unsatisfiable_classes"].as_array().unwrap();
    assert!(
        unsat.iter().any(|c| c.as_str() == Some("<http://ex.org/Lion>")),
        "the tableau must see the case the rules cannot: {dl}"
    );
    // And it says, itself, that it certifies nothing when it answers this way.
    println!("owl-rl: no clash. owl-dl: unsatisfiable_classes = {unsat:?}, with no certificate.");

    // Add ONE individual and the same ontology becomes visible to cax-dw, which
    // is exactly what the boundary is.
    let dir2 = scratch("tbox-plus-one");
    let with_instance = reason(
        &ontology(&format!("{TBOX_ONLY}:leo a :Lion .\n")),
        "owl-rl",
        Some(&dir2),
    );
    assert_eq!(with_instance["inconsistency"]["refutation"]["written"], true, "{with_instance}");
}

#[test]
fn a_run_without_a_certificate_directory_reports_the_clash_and_writes_nothing() {
    // The finding is not conditional on being asked for a certificate, or an
    // ontology reasoned over without `--certificate` would be silently
    // contradictory. What IS conditional is the file, and the report says so
    // rather than leaving the caller to wonder where it went.
    let r = reason(&ontology(INCONSISTENT), "owl-rl", None);
    assert_eq!(r["inconsistency"]["found"], true, "{r}");
    assert_eq!(r["inconsistency"]["refutation"]["written"], false, "{r}");
    let why = r["inconsistency"]["refutation"]["why"].as_str().unwrap();
    assert!(why.contains("certificate"), "the report must say how to get one: {why}");
}

#[test]
fn a_stale_refutation_does_not_survive_a_run_that_finds_nothing() {
    // A refutation left in the directory by an earlier run would be checked
    // against THIS run's asserted.tsv, which is a different graph. It would
    // almost certainly be rejected, and "almost certainly" is not the standard:
    // a consumer reading the directory must not find a file describing a graph
    // that is no longer there.
    let dir = scratch("stale");
    reason(&ontology(INCONSISTENT), "owl-rl", Some(&dir));
    assert!(dir.join("refutation.tsv").exists(), "the first run must write one");

    reason(&ontology(CONSISTENT), "owl-rl", Some(&dir));
    assert!(
        !dir.join("refutation.tsv").exists(),
        "a run that finds no clash must leave no refutation behind it"
    );
}

#[test]
fn two_runs_reach_the_same_contradiction() {
    // The closure lives in a HashSet, so without an explicit order the CHOSEN
    // CLASH would depend on hash iteration and two runs over one ontology could
    // report different contradictions. `find_clashes` sorts on the N-Triples
    // spelling, so the `refute` line is the same every time.
    //
    // THE PREFIX IS NOT PINNED HERE, and the reason is not this producer's.
    // `:leo a :Carnivore` has two derivations in this ontology, one through
    // `:BigCat` and one through the `rdfs11` transitive subclass triple, and
    // which one the fixpoint records first depends on the same hash iteration
    // order that already decides the line order of `derivations.tsv`. Either is
    // a valid prefix and the checker accepts either. Claiming byte-for-byte
    // stability for the whole file would be claiming a property the engine's
    // derivation log does not have.
    let a = scratch("determinism-a");
    let b = scratch("determinism-b");
    reason(&ontology(INCONSISTENT), "owl-rl", Some(&a));
    reason(&ontology(INCONSISTENT), "owl-rl", Some(&b));
    let last = |d: &Path| {
        std::fs::read_to_string(d.join("refutation.tsv"))
            .unwrap()
            .lines()
            .next_back()
            .unwrap()
            .to_string()
    };
    assert_eq!(
        last(&a),
        last(&b),
        "two runs over one ontology must reach one contradiction"
    );
}

// ── What an accepted refutation rests on (#517) ────────────────────────
//
// `oo-refute check` used to describe every accepted refutation with one
// constant, "the reading of owl:disjointWith as disjointness", whatever rule
// closed it. That sentence is true of `cax-dw` and of no other rule: a clash by
// `eq-diff1` involves no `owl:disjointWith` triple at all. The verdict word is
// one stable word for every rule; `reading` and `condition` say which negative
// condition of `OOCert.RefuteConditions` the refutation rests on, and `means`
// states that reading in words.

/// One row per clash rule the Lean checker has a condition for: the rule, the
/// field of `OOCert.RefuteConditions` its case is discharged against, the
/// vocabulary that field reads, and an ontology whose only clash is by that
/// rule. The last two rows have no ontology: the engine does not look for
/// `cls-maxqc1` or `cls-maxqc2`, so their refutations are written by hand.
const READINGS: &[(&str, &str, &[&str], Option<&str>)] = &[
    (
        "cax-dw",
        "dw",
        &["owl:disjointWith"],
        Some(":A owl:disjointWith :B . :x a :A , :B .\n"),
    ),
    (
        "cls-com",
        "com",
        &["owl:complementOf"],
        Some(":A owl:complementOf :B . :x a :A , :B .\n"),
    ),
    ("cls-nothing2", "nothing", &["owl:Nothing"], Some(":x a owl:Nothing .\n")),
    (
        "prp-irp",
        "irp",
        &["owl:IrreflexiveProperty"],
        Some(":p a owl:IrreflexiveProperty . :x :p :x .\n"),
    ),
    (
        "prp-asyp",
        "asyp",
        &["owl:AsymmetricProperty"],
        Some(":p a owl:AsymmetricProperty . :x :p :y . :y :p :x .\n"),
    ),
    (
        "prp-pdw",
        "pdw",
        &["owl:propertyDisjointWith"],
        Some(":p owl:propertyDisjointWith :q . :x :p :y . :x :q :y .\n"),
    ),
    (
        "eq-diff1",
        "diff",
        &["owl:sameAs", "owl:differentFrom"],
        Some(":a owl:sameAs :b . :a owl:differentFrom :b .\n"),
    ),
    (
        "prp-npa1",
        "npa1",
        &["owl:sourceIndividual", "owl:assertionProperty", "owl:targetIndividual"],
        Some(
            ":n owl:sourceIndividual :i ; owl:assertionProperty :p ; owl:targetIndividual :j .\n\
             :i :p :j .\n",
        ),
    ),
    (
        "prp-npa2",
        "npa2",
        &["owl:sourceIndividual", "owl:assertionProperty", "owl:targetValue"],
        Some(
            ":n owl:sourceIndividual :i ; owl:assertionProperty :p ; owl:targetValue \"v\" .\n\
             :i :p \"v\" .\n",
        ),
    ),
    (
        "cls-maxc1",
        "maxc1",
        &["owl:maxCardinality", "owl:onProperty"],
        Some(
            "@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n\
             :R owl:maxCardinality \"0\"^^xsd:nonNegativeInteger ; owl:onProperty :p .\n\
             :u a :R ; :p :v .\n",
        ),
    ),
    (
        "cls-maxqc1",
        "maxqc1",
        &["owl:maxQualifiedCardinality", "owl:onProperty", "owl:onClass"],
        None,
    ),
    (
        "cls-maxqc2",
        "maxqc2",
        &["owl:maxQualifiedCardinality", "owl:onProperty", "owl:onClass", "owl:Thing"],
        None,
    ),
];

/// `asserted.tsv` and `refutation.tsv` for the two qualified zero-cardinality
/// rules, in the premise order `OOCert.checkRefuteStep` matches on.
fn hand_written_refutation(rule: &str, dir: &Path) {
    let ex = "<http://ex.org/";
    let owl = "<http://www.w3.org/2002/07/owl#";
    let ty = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>";
    let zero = "\"0\"^^<http://www.w3.org/2001/XMLSchema#nonNegativeInteger>";
    let mut premises = vec![
        format!("{ex}R>\t{owl}maxQualifiedCardinality>\t{zero}"),
        format!("{ex}R>\t{owl}onProperty>\t{ex}p>"),
    ];
    match rule {
        "cls-maxqc1" => {
            premises.push(format!("{ex}R>\t{owl}onClass>\t{ex}F>"));
            premises.push(format!("{ex}u>\t{ty}\t{ex}R>"));
            premises.push(format!("{ex}u>\t{ex}p>\t{ex}v>"));
            premises.push(format!("{ex}v>\t{ty}\t{ex}F>"));
        }
        "cls-maxqc2" => {
            premises.push(format!("{ex}R>\t{owl}onClass>\t{owl}Thing>"));
            premises.push(format!("{ex}u>\t{ty}\t{ex}R>"));
            premises.push(format!("{ex}u>\t{ex}p>\t{ex}v>"));
        }
        other => panic!("no hand-written refutation for {other}"),
    }
    std::fs::write(dir.join("asserted.tsv"), format!("{}\n", premises.join("\n"))).unwrap();
    std::fs::write(
        dir.join("refutation.tsv"),
        format!("oo-refute/1\nrefute\t{rule}\t{}\n", premises.join("\t")),
    )
    .unwrap();
}

/// The accepted `oo-refute check` report for each row of [`READINGS`], as JSON.
fn accepted_reports() -> Vec<(&'static str, &'static str, &'static [&'static str], serde_json::Value)>
{
    READINGS
        .iter()
        .map(|&(rule, field, vocabulary, body)| {
            let dir = scratch(&format!("reading-{rule}"));
            match body {
                Some(body) => {
                    let r = reason(&ontology(body), "owl-rl", Some(&dir));
                    assert_eq!(
                        r["inconsistency"]["refutation"]["rule"], rule,
                        "the ontology for {rule} must clash by {rule} and nothing else: {r}"
                    );
                }
                None => hand_written_refutation(rule, &dir),
            }
            let (code, out, err) =
                check_refutation(&dir.join("asserted.tsv"), &dir.join("refutation.tsv"));
            assert_eq!(code, 0, "{rule}: the checker must accept: {out}{err}");
            let v: serde_json::Value = serde_json::from_str(&out)
                .unwrap_or_else(|e| panic!("{rule}: the report is not JSON ({e}): {out}"));
            assert_eq!(v["rule"], rule, "{out}");
            (rule, field, vocabulary, v)
        })
        .collect()
}

#[test]
fn a_refutation_by_eq_diff1_is_not_said_to_rest_on_owl_disjoint_with() {
    // The report of #517, on its own three lines.
    if skip() {
        return;
    }
    let dir = scratch("issue-517");
    let r = reason(
        "@prefix : <http://example.org/> .\n\
         @prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
         :a owl:sameAs :b . :a owl:differentFrom :b .\n",
        "owl-rl",
        Some(&dir),
    );
    assert_eq!(r["inconsistency"]["refutation"]["rule"], "eq-diff1", "{r}");
    let (code, out, err) = check_refutation(&dir.join("asserted.tsv"), &dir.join("refutation.tsv"));
    assert_eq!(code, 0, "{out}{err}");
    let v: serde_json::Value = serde_json::from_str(&out).expect("the report is JSON");
    let means = v["means"].as_str().expect("means");
    assert!(
        !means.contains("owl:disjointWith"),
        "the graph holds no owl:disjointWith triple and the refutation uses none, and the \
         checker says it rests on one: {means}"
    );
    for term in ["owl:sameAs", "owl:differentFrom"] {
        assert!(means.contains(term), "the reading is of {term}, and `means` must say so: {means}");
    }
}

#[test]
fn the_checker_names_the_reading_each_refutation_rests_on() {
    if skip() {
        return;
    }
    let lean = lean_conditions();
    let covered: Vec<&str> = READINGS.iter().map(|r| r.0).collect();
    for rule in &lean {
        assert!(
            covered.contains(&rule.as_str()),
            "the checker accepts {rule} and READINGS has no row for it, so nothing checks \
             what `oo-refute` says a refutation by {rule} rests on"
        );
    }
    assert_eq!(covered.len(), lean.len(), "READINGS names a rule the checker does not have");

    let mut seen = std::collections::BTreeSet::new();
    for (rule, field, vocabulary, v) in accepted_reports() {
        // The contract that does not move: one verdict word and one theorem for
        // every rule, because `src/refute.rs` requires that theorem by name and
        // `src/verdict.rs` lists that word as the checker's.
        assert_eq!(v["verdict"], "unsatisfiable_under_disjointness", "{rule}: {v}");
        assert_eq!(v["theorem"], "OOCert.refutation_fast_sound", "{rule}: {v}");

        assert_eq!(
            v["condition"],
            format!("OOCert.RefuteConditions.{field}"),
            "{rule}: `condition` must name the field the rule's case is discharged against: {v}"
        );
        assert_eq!(v["reading_theorem"], "OOCert.refutation_fast_sound_reading", "{rule}: {v}");
        let reading = v["reading"]
            .as_str()
            .unwrap_or_else(|| panic!("{rule}: the report has no `reading`: {v}"));
        let means = v["means"].as_str().unwrap_or_else(|| panic!("{rule}: no `means`: {v}"));
        for term in vocabulary {
            assert!(
                reading.contains(term),
                "{rule}: the reading must name {term}, which the condition reads: {reading}"
            );
        }
        assert!(
            means.contains(reading),
            "{rule}: `means` must state the reading in words, not point at another field: {means}"
        );
        assert!(means.contains("RELATIVE TO"), "{rule}: {means}");
        if rule == "cax-dw" {
            assert!(means.contains("owl:disjointWith"), "{rule}: {means}");
        } else {
            for text in [reading, means] {
                assert!(
                    !text.contains("owl:disjointWith"),
                    "{rule}: no owl:disjointWith triple is involved in a clash by {rule}, and \
                     the report says the refutation rests on one: {text}"
                );
            }
        }
        assert!(
            seen.insert(reading.to_string()),
            "{rule}: two rules are described by one reading: {reading}"
        );
        println!("READING {rule}: {reading}");
    }
}

#[test]
fn the_guard_names_the_reading_it_refuses_under() {
    // `guard` refuses a derivation certificate over a refuted graph because
    // every triple is entailed there. Entailed under WHAT is the same question
    // `check` answers, and it has the same answer.
    if skip() {
        return;
    }
    for (rule, body) in READINGS.iter().filter_map(|r| r.3.map(|b| (r.0, b))) {
        if rule != "cax-dw" && rule != "eq-diff1" {
            continue;
        }
        let dir = scratch(&format!("guard-reading-{rule}"));
        reason(&ontology(body), "owl-rl", Some(&dir));
        let (_, checked, _) =
            check_refutation(&dir.join("asserted.tsv"), &dir.join("refutation.tsv"));
        let checked: serde_json::Value = serde_json::from_str(&checked).unwrap();
        let (code, out, err) = run_refute(&[
            Path::new("guard"),
            &dir.join("asserted.tsv"),
            &dir.join("derivations.tsv"),
            &dir.join("refutation.tsv"),
        ]);
        assert_eq!(code, 1, "{rule}: the guard must refuse: {out}{err}");
        let v: serde_json::Value = serde_json::from_str(&out)
            .unwrap_or_else(|e| panic!("{rule}: the report is not JSON ({e}): {out}"));
        assert_eq!(v["verdict"], "certificate_refused_graph_is_unsatisfiable", "{rule}: {v}");
        assert_eq!(v["rule"], rule, "{rule}: {v}");
        assert_eq!(v["reading"], checked["reading"], "{rule}: {v}");
        assert_eq!(v["condition"], checked["condition"], "{rule}: {v}");
        let means = v["means"].as_str().unwrap();
        assert!(
            means.contains(v["reading"].as_str().unwrap()),
            "{rule}: the refusal must say which reading entails every triple: {means}"
        );
        if rule != "cax-dw" {
            assert!(!means.contains("owl:disjointWith"), "{rule}: {means}");
        }
    }
}

// ── The two lists must agree (#163) ────────────────────────────────────
//
// The producer's gate and the checker's conditions are two lists in two
// languages, and they were both length one, so nothing could drift. Widening
// the checker to twelve rules and the producer to ten creates exactly the
// failure this layer exists to prevent: a name in the Rust list with no field
// in the Lean makes the engine write a file `oo-refute` exits 2 on.
//
// Read out of the source rather than restated here, so these tests measure the
// code instead of a copy of it.

/// A source file with CRLF folded to LF. Git checks text out with CRLF on
/// Windows, and `lean_conditions` ends its slice at `"\n\ndef "`, which a CRLF
/// file never contains: the slice then ran to the end of `Refute.lean` and read
/// the arms of `RefuteRule.field`, such as `"dw"`, as rule names.
fn source(rel: &str) -> String {
    std::fs::read_to_string(repo().join(rel)).expect(rel).replace("\r\n", "\n")
}

fn rust_certifiable() -> Vec<String> {
    let src = source("src/reason.rs");
    let i = src
        .find("const CLASH_RULES_CERTIFIABLE")
        .expect("the producer's gate");
    // From the `= &[`, not from the first `[`: the first one is inside the
    // type annotation `&[&str]`, and reading that gave the list one member
    // called "&str".
    let eq = src[i..].find("= &[").expect("the list literal") + i;
    let open = eq + 3;
    let close = src[open..].find(']').expect("an end") + open;
    src[open + 1..close]
        .split(',')
        .filter_map(|p| {
            let p = p.trim().trim_matches('"');
            (!p.is_empty()).then(|| p.to_string())
        })
        .collect()
}

fn lean_conditions() -> Vec<String> {
    let src = source("lean/OOCert/Refute.lean");
    // `RefuteRule.name` is the mapping from constructor to the W3C rule name,
    // and it is the thing `oo-refute` parses, so it is the authority here.
    let i = src.find("def RefuteRule.name").expect("the rule names");
    let end = src[i..].find("\n\ndef ").map(|e| e + i).unwrap_or(src.len());
    src[i..end]
        .lines()
        .filter_map(|l| {
            let l = l.trim();
            let q = l.find("=> \"")? + 4;
            let r = l[q..].find('"')? + q;
            Some(l[q..r].to_string())
        })
        .collect()
}

#[test]
fn every_rule_the_producer_certifies_has_a_condition_in_the_lean() {
    let (rust, lean) = (rust_certifiable(), lean_conditions());
    assert!(!rust.is_empty() && !lean.is_empty(), "the lists were not found: {rust:?} {lean:?}");
    let missing: Vec<_> = rust.iter().filter(|r| !lean.contains(r)).collect();
    assert!(
        missing.is_empty(),
        "the producer would write a refutation naming {missing:?}, and the Lean checker has \
         no condition for it, so `oo-refute` would exit 2 on a file this engine wrote. Add \
         the field to OOCert.RefuteConditions and the arm to OOCert.checkRefuteStep, or take \
         the name out of CLASH_RULES_CERTIFIABLE."
    );
}

/// The other direction is NOT an error, and the test says so rather than
/// asserting equality: the Lean may hold a condition this engine never finds.
/// `cls-maxqc1` and `cls-maxqc2` are exactly that today.
#[test]
fn a_rule_the_lean_can_check_but_the_producer_never_finds_is_declared() {
    let (rust, lean) = (rust_certifiable(), lean_conditions());
    let checkable_unfound: Vec<_> = lean.iter().filter(|l| !rust.contains(l)).collect();
    let src = std::fs::read_to_string(repo().join("src/reason.rs")).expect("src/reason.rs");
    for rule in &checkable_unfound {
        assert!(
            src.contains(&format!("(\"{rule}\"")),
            "the Lean holds a condition for {rule} and this engine does not certify it, and \
             CLASH_RULES_NOT_DETECTED does not say why. A capability nobody can reach and \
             nobody has written down is indistinguishable from one that does not exist."
        );
    }
    assert_eq!(
        lean.len(),
        12,
        "the checker is meant to hold twelve conditions; it holds {}",
        lean.len()
    );
    assert_eq!(
        rust.len(),
        10,
        "the producer is meant to certify ten; it certifies {}",
        rust.len()
    );
}
