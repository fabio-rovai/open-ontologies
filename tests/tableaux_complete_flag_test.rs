// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! When the tableau's entry points may say `complete: true`.
//!
//! `complete: true` claims an answer as a proof: the search finished, and it
//! ran over every axiom the ontology states. This file pins the cases where
//! that claim used to be made, or could not be told apart, when it did not
//! hold:
//!
//! - `onto_dl_check` and `onto_dl_explain` gave an answer with no completeness
//!   field at all, so a subsumption the search gave up on read as refuted and
//!   an undecided class read as satisfiable;
//! - a cardinality restriction on a non-simple role is outside SHIQ, where the
//!   calculus is not known to be sound or complete, and every entry point
//!   reported it as an ordinary input;
//! - a model certificate the emitter refused, because the folded completion
//!   graph does not satisfy an axiom, sat beside `complete: true`.
//!
//! Every expected answer is HermiT 1.4.3.456's (OWL API 4.5.29), run on
//! 2026-12-23 over the same Turtle through `benchmark/reasoner/JavaReasoner.java`.
//! For a non-simple role HermiT gives no answer: it refuses the ontology, and
//! each test quotes the refusal.
//!
//! Every test takes `LOCK`, because some of them set the process-wide step
//! budget or `OO_DL_MODEL_DIR`, and both would change what the others see.

use open_ontologies::graph::GraphStore;
use open_ontologies::tableaux::DlReasoner;
use std::sync::{Arc, Mutex, MutexGuard};

static LOCK: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    let guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    open_ontologies::runtime::set_tableaux_test_timeout_ms(0);
    open_ontologies::runtime::set_classify_timeout_ms(0);
    open_ontologies::runtime::set_tableaux_max_steps(0);
    guard
}

const PREFIXES: &str = r#"
@prefix ex: <http://example.org/> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
"#;

fn store(body: &str) -> Arc<GraphStore> {
    let store = Arc::new(GraphStore::new());
    store
        .load_turtle(&format!("{PREFIXES}{body}"), None)
        .unwrap();
    store
}

fn ex(name: &str) -> String {
    format!("<http://example.org/{name}>")
}

// ── onto_dl_check and onto_dl_explain say whether the answer is complete ──

fn dl_check(body: &str, sub: &str, sup: &str) -> serde_json::Value {
    let out = DlReasoner::check_subsumption(&store(body), &ex(sub), &ex(sup)).unwrap();
    serde_json::from_str(&out).unwrap()
}

fn dl_explain(body: &str, class: &str) -> serde_json::Value {
    let out = DlReasoner::explain_class(&store(body), &ex(class)).unwrap();
    serde_json::from_str(&out).unwrap()
}

fn not_modelled(v: &serde_json::Value) -> Vec<(String, u64)> {
    v["constructs_not_modelled"]
        .as_array()
        .unwrap_or_else(|| panic!("no constructs_not_modelled in {v}"))
        .iter()
        .map(|c| {
            (
                c["construct"].as_str().unwrap().to_string(),
                c["occurrences"].as_u64().unwrap(),
            )
        })
        .collect()
}

/// `Q ≡ ∃s.∃s.N`, `P ≡ ∃r.N`, `Trans(s)`, `s ⊑ r`. HermiT: Q ⊑ P.
const SUBSUMPTION: &str = r#"
    ex:r a owl:ObjectProperty .
    ex:s a owl:ObjectProperty, owl:TransitiveProperty ; rdfs:subPropertyOf ex:r .
    ex:N a owl:Class .
    ex:Q a owl:Class ; owl:equivalentClass
      [ a owl:Restriction ; owl:onProperty ex:s ; owl:someValuesFrom
        [ a owl:Restriction ; owl:onProperty ex:s ; owl:someValuesFrom ex:N ] ] .
    ex:P a owl:Class ; owl:equivalentClass
      [ a owl:Restriction ; owl:onProperty ex:r ; owl:someValuesFrom ex:N ] .
"#;

/// `X ⊑ A`, `X ⊑ ¬A`. HermiT: X unsatisfiable.
const CONTRADICTION: &str = r#"
    ex:A a owl:Class .
    ex:X a owl:Class ; rdfs:subClassOf ex:A , [ a owl:Class ; owl:complementOf ex:A ] .
"#;

/// The same axioms plus a key on a union, which the tableau does not model.
/// HermiT: the same answers. (This was a key on the named class `ex:N` until
/// the tableau read keys on named classes.)
fn with_has_key(body: &str) -> String {
    format!("{body}\n    [ owl:unionOf ( ex:N ex:Q ) ] owl:hasKey ( ex:r ) .\n")
}

/// HermiT: Q ⊑ P. A finished search over plain SHIQ is a proof.
#[test]
fn dl_check_says_a_finished_answer_is_complete() {
    let _g = lock();
    let v = dl_check(SUBSUMPTION, "Q", "P");
    assert_eq!(v["subsumed"], true, "{v}");
    assert_eq!(
        v["complete"], true,
        "onto_dl_check should say its answer is complete: {v}"
    );
    assert_eq!(v["search_finished"], true, "{v}");
    assert_eq!(not_modelled(&v), vec![], "{v}");
}

/// HermiT: Q ⊑ P, with the key or without it. The answer stands, but it was
/// reached over a weaker axiom set than the ontology states.
#[test]
fn dl_check_withholds_complete_over_a_construct_not_modelled() {
    let _g = lock();
    let v = dl_check(&with_has_key(SUBSUMPTION), "Q", "P");
    assert_eq!(v["subsumed"], true, "{v}");
    assert_eq!(v["complete"], false, "{v}");
    assert_eq!(not_modelled(&v), vec![("owl:hasKey on a class expression".to_string(), 1)], "{v}");
}

/// One step of budget, so the search stops before it decides. HermiT: Q ⊑ P.
/// `subsumed: false` here is "not shown", and the output has to say so.
#[test]
fn dl_check_withholds_complete_when_the_search_is_cut_short() {
    let _g = lock();
    open_ontologies::runtime::set_tableaux_max_steps(1);
    let v = dl_check(SUBSUMPTION, "Q", "P");
    open_ontologies::runtime::set_tableaux_max_steps(0);
    assert_eq!(v["subsumed"], false, "{v}");
    assert_eq!(v["search_finished"], false, "{v}");
    assert_eq!(v["complete"], false, "{v}");
}

/// HermiT: X unsatisfiable.
#[test]
fn dl_explain_says_a_finished_answer_is_complete() {
    let _g = lock();
    let v = dl_explain(CONTRADICTION, "X");
    assert_eq!(v["satisfiable"], false, "{v}");
    assert_eq!(
        v["complete"], true,
        "onto_dl_explain should say its answer is complete: {v}"
    );
    assert_eq!(v["search_finished"], true, "{v}");
}

/// HermiT: X unsatisfiable. With one step of budget no clash is found, which
/// used to be printed as `satisfiable: true`.
#[test]
fn dl_explain_does_not_call_an_undecided_class_satisfiable() {
    let _g = lock();
    open_ontologies::runtime::set_tableaux_max_steps(1);
    let v = dl_explain(CONTRADICTION, "X");
    open_ontologies::runtime::set_tableaux_max_steps(0);
    assert!(
        v["satisfiable"].is_null(),
        "an undecided class is not satisfiable: {v}"
    );
    assert_eq!(v["search_finished"], false, "{v}");
    assert_eq!(v["complete"], false, "{v}");
}

/// HermiT: X unsatisfiable, with the key or without it. The key is on a
/// union, which the tableau does not model (it was on the named class `ex:A`
/// until the tableau read keys on named classes).
#[test]
fn dl_explain_withholds_complete_over_a_construct_not_modelled() {
    let _g = lock();
    let body = format!(
        "{CONTRADICTION}\n    ex:r a owl:ObjectProperty .\n    [ owl:unionOf ( ex:A ex:X ) ] owl:hasKey ( ex:r ) .\n"
    );
    let v = dl_explain(&body, "X");
    assert_eq!(v["satisfiable"], false, "{v}");
    assert_eq!(v["complete"], false, "{v}");
    assert_eq!(not_modelled(&v), vec![("owl:hasKey on a class expression".to_string(), 1)], "{v}");
}

// ── a cardinality restriction on a non-simple role ──────────────────────

fn owl_dl(body: &str) -> serde_json::Value {
    let report = open_ontologies::reason::Reasoner::run(&store(body), "owl-dl", false).unwrap();
    serde_json::from_str(&report).unwrap()
}

/// The `logic` block of a plan that proposes `body` over an empty store.
fn plan_logic(body: &str) -> serde_json::Value {
    let tmp = tempfile::tempdir().unwrap();
    let db = open_ontologies::state::StateDb::open(&tmp.path().join("state.db")).unwrap();
    let planner = open_ontologies::plan::Planner::new(db, Arc::new(GraphStore::new()));
    let plan: serde_json::Value =
        serde_json::from_str(&planner.plan(&format!("{PREFIXES}{body}")).unwrap()).unwrap();
    plan["logic"].clone()
}

const NON_SIMPLE: &str = "cardinality restriction on a non-simple role";

/// The owl-dl report names the restriction, with its count, and withholds
/// `complete: true`. HermiT refuses every one of these ontologies.
fn assert_non_simple_reported(body: &str, occurrences: u64) {
    let v = owl_dl(body);
    assert!(
        not_modelled(&v).contains(&(NON_SIMPLE.to_string(), occurrences)),
        "HermiT refuses this ontology; the engine should report {occurrences} {NON_SIMPLE}, \
         and reports constructs_not_modelled {:?} with complete: {}",
        not_modelled(&v),
        v["complete"]
    );
    assert_eq!(v["complete"], false, "{v}");
    assert!(v["consistent"].is_null(), "{v}");
}

/// HermiT: "Non-simple property '<http://example.org/r>' or its inverse
/// appears in the cardinality restriction 'ObjectMaxCardinality(1
/// <http://example.org/r> owl:Thing)'" (IllegalArgumentException).
const TRANSITIVE_MAX: &str = r#"
    ex:r a owl:ObjectProperty, owl:TransitiveProperty .
    ex:X a owl:Class ; rdfs:subClassOf
      [ a owl:Restriction ; owl:onProperty ex:r ; owl:maxCardinality "1"^^xsd:nonNegativeInteger ] .
"#;

#[test]
fn an_unqualified_max_on_a_transitive_role_is_not_modelled() {
    let _g = lock();
    assert_non_simple_reported(TRANSITIVE_MAX, 1);
}

/// HermiT: "Non-simple property '<http://example.org/r>' ... in the
/// cardinality restriction 'ObjectMinCardinality(2 <http://example.org/r>
/// owl:Thing)'".
#[test]
fn an_unqualified_min_on_a_transitive_role_is_not_modelled() {
    let _g = lock();
    assert_non_simple_reported(
        r#"
        ex:r a owl:ObjectProperty, owl:TransitiveProperty .
        ex:X a owl:Class ; rdfs:subClassOf
          [ a owl:Restriction ; owl:onProperty ex:r ; owl:minCardinality "2"^^xsd:nonNegativeInteger ] .
        "#,
        1,
    );
}

/// HermiT: "Non-simple property '<http://example.org/r>' ... in the
/// cardinality restriction 'ObjectMaxCardinality(1 <http://example.org/r>
/// owl:Thing)'". An exact cardinality is one restriction, counted once.
#[test]
fn an_unqualified_exact_cardinality_on_a_transitive_role_is_not_modelled() {
    let _g = lock();
    assert_non_simple_reported(
        r#"
        ex:r a owl:ObjectProperty, owl:TransitiveProperty .
        ex:X a owl:Class ; rdfs:subClassOf
          [ a owl:Restriction ; owl:onProperty ex:r ; owl:cardinality "1"^^xsd:nonNegativeInteger ] .
        "#,
        1,
    );
}

/// HermiT: "Non-simple property '<http://example.org/r>' ... in the
/// cardinality restriction 'ObjectMaxCardinality(1 <http://example.org/r>
/// <http://example.org/A>)'".
#[test]
fn a_qualified_max_on_a_transitive_role_is_not_modelled() {
    let _g = lock();
    assert_non_simple_reported(
        r#"
        ex:r a owl:ObjectProperty, owl:TransitiveProperty .
        ex:A a owl:Class .
        ex:X a owl:Class ; rdfs:subClassOf
          [ a owl:Restriction ; owl:onProperty ex:r ;
            owl:maxQualifiedCardinality "1"^^xsd:nonNegativeInteger ; owl:onClass ex:A ] .
        "#,
        1,
    );
}

/// HermiT: "Non-simple property '<http://example.org/r>' ... in the
/// cardinality restriction 'ObjectMinCardinality(2 <http://example.org/r>
/// <http://example.org/A>)'".
#[test]
fn a_qualified_min_on_a_transitive_role_is_not_modelled() {
    let _g = lock();
    assert_non_simple_reported(
        r#"
        ex:r a owl:ObjectProperty, owl:TransitiveProperty .
        ex:A a owl:Class .
        ex:X a owl:Class ; rdfs:subClassOf
          [ a owl:Restriction ; owl:onProperty ex:r ;
            owl:minQualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onClass ex:A ] .
        "#,
        1,
    );
}

/// HermiT: "Non-simple property '<http://example.org/r>' ... in the
/// cardinality restriction 'ObjectMaxCardinality(2 <http://example.org/r>
/// <http://example.org/A>)'".
#[test]
fn a_qualified_exact_cardinality_on_a_transitive_role_is_not_modelled() {
    let _g = lock();
    assert_non_simple_reported(
        r#"
        ex:r a owl:ObjectProperty, owl:TransitiveProperty .
        ex:A a owl:Class .
        ex:X a owl:Class ; rdfs:subClassOf
          [ a owl:Restriction ; owl:onProperty ex:r ;
            owl:qualifiedCardinality "2"^^xsd:nonNegativeInteger ; owl:onClass ex:A ] .
        "#,
        1,
    );
}

/// HermiT: "Non-simple property '<http://example.org/r>' ... in the
/// cardinality restriction 'ObjectMaxCardinality(1 <http://example.org/r>
/// owl:Thing)'", the restriction a functional property stands for.
#[test]
fn a_functional_transitive_role_is_not_modelled() {
    let _g = lock();
    assert_non_simple_reported(
        r#"
        ex:r a owl:ObjectProperty, owl:TransitiveProperty, owl:FunctionalProperty .
        ex:X a owl:Class .
        "#,
        1,
    );
}

/// HermiT: "Non-simple property 'ObjectInverseOf(<http://example.org/r>)' ...
/// in the cardinality restriction 'ObjectMaxCardinality(1
/// ObjectInverseOf(<http://example.org/r>) owl:Thing)'".
#[test]
fn an_inverse_functional_transitive_role_is_not_modelled() {
    let _g = lock();
    assert_non_simple_reported(
        r#"
        ex:r a owl:ObjectProperty, owl:TransitiveProperty, owl:InverseFunctionalProperty .
        ex:X a owl:Class .
        "#,
        1,
    );
}

/// `Trans(s)`, `s ⊑ r`: `r` is not simple because a sub-role is transitive.
/// HermiT: "Non-simple property '<http://example.org/r>' ... in the
/// cardinality restriction 'ObjectMaxCardinality(1 <http://example.org/r>
/// owl:Thing)'".
#[test]
fn a_role_with_a_transitive_sub_role_is_not_simple() {
    let _g = lock();
    assert_non_simple_reported(
        r#"
        ex:s a owl:ObjectProperty, owl:TransitiveProperty ; rdfs:subPropertyOf ex:r .
        ex:r a owl:ObjectProperty .
        ex:X a owl:Class ; rdfs:subClassOf
          [ a owl:Restriction ; owl:onProperty ex:r ; owl:maxCardinality "1"^^xsd:nonNegativeInteger ] .
        "#,
        1,
    );
}

/// `t` is the named inverse of a transitive `s`. HermiT: "Non-simple property
/// '<http://example.org/t>' ... in the cardinality restriction
/// 'ObjectMaxCardinality(1 <http://example.org/t> owl:Thing)'".
#[test]
fn the_named_inverse_of_a_transitive_role_is_not_simple() {
    let _g = lock();
    assert_non_simple_reported(
        r#"
        ex:s a owl:ObjectProperty, owl:TransitiveProperty .
        ex:t a owl:ObjectProperty ; owl:inverseOf ex:s .
        ex:X a owl:Class ; rdfs:subClassOf
          [ a owl:Restriction ; owl:onProperty ex:t ; owl:maxCardinality "1"^^xsd:nonNegativeInteger ] .
        "#,
        1,
    );
}

/// The restriction is on `[ owl:inverseOf s ]` with `s` transitive. HermiT:
/// "Non-simple property 'ObjectInverseOf(<http://example.org/s>)' ... in the
/// cardinality restriction 'ObjectMaxCardinality(1
/// ObjectInverseOf(<http://example.org/s>) owl:Thing)'".
#[test]
fn an_anonymous_inverse_of_a_transitive_role_is_not_simple() {
    let _g = lock();
    assert_non_simple_reported(
        r#"
        ex:s a owl:ObjectProperty, owl:TransitiveProperty .
        ex:X a owl:Class ; rdfs:subClassOf
          [ a owl:Restriction ; owl:onProperty [ owl:inverseOf ex:s ] ;
            owl:maxCardinality "1"^^xsd:nonNegativeInteger ] .
        "#,
        1,
    );
}

/// `q ⊑ r` and `t ≡ q⁻` transitive, so `q` is transitive and `r` is not
/// simple, through an inverse and a sub-role at once. HermiT: "Non-simple
/// property '<http://example.org/r>' ... in the cardinality restriction
/// 'ObjectMaxCardinality(1 <http://example.org/r> owl:Thing)'".
#[test]
fn a_role_whose_sub_role_has_a_transitive_inverse_is_not_simple() {
    let _g = lock();
    assert_non_simple_reported(
        r#"
        ex:q a owl:ObjectProperty ; rdfs:subPropertyOf ex:r .
        ex:r a owl:ObjectProperty .
        ex:t a owl:ObjectProperty, owl:TransitiveProperty ; owl:inverseOf ex:q .
        ex:X a owl:Class ; rdfs:subClassOf
          [ a owl:Restriction ; owl:onProperty ex:r ; owl:maxCardinality "1"^^xsd:nonNegativeInteger ] .
        "#,
        1,
    );
}

/// Control: `r ⊑ s` with `s` transitive leaves `r` simple, since only a
/// transitive SUB-role makes a role non-simple. HermiT accepts it, and every
/// class is satisfiable.
#[test]
fn control_a_transitive_super_role_leaves_a_role_simple() {
    let _g = lock();
    let v = owl_dl(
        r#"
        ex:s a owl:ObjectProperty, owl:TransitiveProperty .
        ex:r a owl:ObjectProperty ; rdfs:subPropertyOf ex:s .
        ex:X a owl:Class ; rdfs:subClassOf
          [ a owl:Restriction ; owl:onProperty ex:r ; owl:maxCardinality "1"^^xsd:nonNegativeInteger ] .
        "#,
    );
    assert_eq!(not_modelled(&v), vec![], "{v}");
    assert_eq!(v["complete"], true, "{v}");
}

/// Control: a transitive role used only in `∃`, beside a functional simple
/// role. HermiT accepts it, and every class is satisfiable.
#[test]
fn control_a_transitive_role_outside_any_cardinality() {
    let _g = lock();
    let v = owl_dl(
        r#"
        ex:r a owl:ObjectProperty, owl:TransitiveProperty .
        ex:p a owl:ObjectProperty, owl:FunctionalProperty .
        ex:X a owl:Class ; rdfs:subClassOf
          [ a owl:Restriction ; owl:onProperty ex:r ; owl:someValuesFrom ex:X ] ,
          [ a owl:Restriction ; owl:onProperty ex:p ; owl:maxCardinality "1"^^xsd:nonNegativeInteger ] .
        "#,
    );
    assert_eq!(not_modelled(&v), vec![], "{v}");
    assert_eq!(v["complete"], true, "{v}");
}

/// The other entry points read the same list. HermiT refuses the ontology
/// (see `TRANSITIVE_MAX`).
#[test]
fn every_entry_point_withholds_complete_over_a_non_simple_role() {
    let _g = lock();
    let check = dl_check(TRANSITIVE_MAX, "X", "X");
    assert_eq!(check["complete"], false, "onto_dl_check: {check}");
    assert!(
        not_modelled(&check).contains(&(NON_SIMPLE.to_string(), 1)),
        "{check}"
    );

    let explain = dl_explain(TRANSITIVE_MAX, "X");
    assert_eq!(explain["complete"], false, "onto_dl_explain: {explain}");
    assert!(
        not_modelled(&explain).contains(&(NON_SIMPLE.to_string(), 1)),
        "{explain}"
    );

    let logic = plan_logic(&format!("{TRANSITIVE_MAX}\n    ex:x a ex:X .\n"));
    assert!(
        logic["abox_consistent"].is_null(),
        "plan: abox_consistent should be null, not a verdict: {logic}"
    );
    assert!(
        logic["reason"]
            .as_str()
            .is_some_and(|r| r.contains(NON_SIMPLE)),
        "plan: the reason should name the construct: {logic}"
    );
}

// ── a refused model certificate ──────────────────────────────────────────

/// `s` inverse functional, `A ⊑ ∃s.A`, `C ≡ ¬A ⊓ ∃s.A`. HermiT: every class
/// satisfiable. C has only infinite models: a chain of A's, each with one
/// `s`-predecessor, that can never close. A has a finite one (a single element
/// that is its own `s`-successor), but folding the completion graph does not
/// find it. The tableau's answers are right; the folded graph gives the
/// blocker a second `s`-predecessor, so the emitter refuses it on
/// `invfunc s`.
const INFINITE_ONLY: &str = r#"
    ex:s a owl:ObjectProperty, owl:InverseFunctionalProperty .
    ex:A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty ex:s ; owl:someValuesFrom ex:A ] .
    ex:C a owl:Class ; owl:equivalentClass [ a owl:Class ; owl:intersectionOf (
      [ a owl:Class ; owl:complementOf ex:A ]
      [ a owl:Restriction ; owl:onProperty ex:s ; owl:someValuesFrom ex:A ] ) ] .
"#;

/// `owl-dl` with `OO_DL_MODEL_DIR` set to a fresh directory.
fn owl_dl_with_certificates(body: &str) -> serde_json::Value {
    let dir = tempfile::tempdir().unwrap();
    // SAFETY: every test in this file holds `LOCK`, so no other thread in
    // this process reads the environment while it changes.
    unsafe { std::env::set_var("OO_DL_MODEL_DIR", dir.path()) };
    let v = owl_dl(body);
    unsafe { std::env::remove_var("OO_DL_MODEL_DIR") };
    v
}

#[test]
fn a_refused_model_withholds_complete_and_names_the_axiom() {
    let _g = lock();
    let v = owl_dl_with_certificates(INFINITE_ONLY);
    assert_eq!(
        v["unsatisfiable_classes"],
        serde_json::json!([]),
        "HermiT: all satisfiable: {v}"
    );
    assert_eq!(v["search_finished"], true, "{v}");
    assert_eq!(
        v["complete"], false,
        "the emitter refused the model, so the answer is not claimed as a proof: {v}"
    );
    let refused = v["model_certificate_refused"]
        .as_array()
        .unwrap_or_else(|| panic!("no model_certificate_refused in {v}"));
    for class in ["A", "C"] {
        assert!(
            refused
                .iter()
                .any(|r| r["model_of"] == format!("class {}", ex(class))
                    && r["axiom"] == "invfunc <http://example.org/s>"),
            "the refusal for {class} should name `invfunc s`: {refused:?}"
        );
    }
}

/// Control: a model that folds. HermiT: X satisfiable.
#[test]
fn control_a_certified_model_leaves_complete_alone() {
    let _g = lock();
    let v = owl_dl_with_certificates(
        r#"
        ex:r a owl:ObjectProperty .
        ex:A a owl:Class .
        ex:X a owl:Class ; rdfs:subClassOf
          [ a owl:Restriction ; owl:onProperty ex:r ; owl:someValuesFrom ex:A ] .
        "#,
    );
    assert_eq!(v["complete"], true, "{v}");
    assert_eq!(v["model_certificate_refused"], serde_json::json!([]), "{v}");
}
