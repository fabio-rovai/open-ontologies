// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! `owl:sameAs`, `owl:differentFrom` and `owl:AllDifferent` on named
//! individuals.
//!
//! Every named individual is a nominal node, so `a = b` is `{b}` on `a`'s
//! node, which the o-rule then merges with `b`'s, and `a ≠ b` is `¬{b}` on
//! `a`'s node, which clashes with any merge of the two. `owl:AllDifferent`
//! is `a ≠ b` for every pair of its members. All three used to be reported
//! as not modelled and their effect on the answer left out.
//!
//! Every expected answer was produced by HermiT 1.4.3.456 (OWL API 4.5.29),
//! run on 2026-12-23 over the same Turtle through
//! `benchmark/reasoner/JavaReasoner.java`.

use open_ontologies::graph::GraphStore;
use open_ontologies::reason::Reasoner;
use std::sync::Arc;

const PREFIXES: &str = r#"
@prefix : <http://example.org/> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
"#;

fn owl_dl(body: &str) -> serde_json::Value {
    let store = Arc::new(GraphStore::new());
    store.load_turtle(&format!("{PREFIXES}{body}"), None).unwrap();
    serde_json::from_str(&Reasoner::run(&store, "owl-dl", false).unwrap()).unwrap()
}

fn decided_and_complete(v: &serde_json::Value) {
    assert_eq!(v["search_finished"], true, "{}", v["budget_exhausted_in"]);
    assert_eq!(v["complete"], true, "{}", v["constructs_not_modelled"]);
}

/// HermiT: inconsistent. `a` is a `B`, `b` is not, and they are one
/// individual.
#[test]
fn same_as_makes_two_individuals_one() {
    let v = owl_dl(":B a owl:Class . :a a owl:NamedIndividual , :B . :b a owl:NamedIndividual , [ owl:complementOf :B ] . :a owl:sameAs :b .");
    decided_and_complete(&v);
    assert_eq!(v["consistent"], false, "{v}");
}

/// HermiT: inconsistent. `f` is functional, so `c`'s two `f`-values are one
/// individual, and they are asserted different.
#[test]
fn different_from_forbids_the_merge_a_functional_role_needs() {
    let v = owl_dl(
        ":f a owl:ObjectProperty , owl:FunctionalProperty . :a a owl:NamedIndividual . :b a owl:NamedIndividual .\n\
         :c a owl:NamedIndividual ; :f :a , :b . :a owl:differentFrom :b .",
    );
    decided_and_complete(&v);
    assert_eq!(v["consistent"], false, "{v}");
}

/// HermiT: inconsistent. The same, with three values made pairwise
/// different by one `owl:AllDifferent`.
#[test]
fn all_different_makes_every_pair_of_its_members_different() {
    let v = owl_dl(
        ":f a owl:ObjectProperty , owl:FunctionalProperty . :c a owl:NamedIndividual ; :f :a , :b , :d .\n\
         :a a owl:NamedIndividual . :b a owl:NamedIndividual . :d a owl:NamedIndividual .\n\
         [ a owl:AllDifferent ; owl:distinctMembers ( :a :b :d ) ] .",
    );
    decided_and_complete(&v);
    assert_eq!(v["consistent"], false, "{v}");
}

/// HermiT: inconsistent. The OWL 2 spelling, `owl:members`, says the same.
#[test]
fn all_different_with_owl_members_says_the_same() {
    let v = owl_dl(
        ":f a owl:ObjectProperty , owl:FunctionalProperty . :c a owl:NamedIndividual ; :f :a , :b , :d .\n\
         :a a owl:NamedIndividual . :b a owl:NamedIndividual . :d a owl:NamedIndividual .\n\
         [ a owl:AllDifferent ; owl:members ( :a :b :d ) ] .",
    );
    decided_and_complete(&v);
    assert_eq!(v["consistent"], false, "{v}");
}

/// HermiT: consistent. Without `owl:differentFrom` the two values of the
/// functional role are simply the same individual.
#[test]
fn without_an_inequality_the_functional_role_merges_its_values() {
    let v = owl_dl(
        ":f a owl:ObjectProperty , owl:FunctionalProperty . :a a owl:NamedIndividual . :b a owl:NamedIndividual .\n\
         :c a owl:NamedIndividual ; :f :a , :b .",
    );
    decided_and_complete(&v);
    assert_eq!(v["consistent"], true, "{v}");
}

/// HermiT: inconsistent. `⊤ ⊑ {a}` leaves one element, and `b`, which is
/// only declared, has to be a second one. `b` is named by nothing but the
/// inequality, and that still gives it a node.
#[test]
fn an_individual_named_only_by_an_inequality_is_still_an_element() {
    let v = owl_dl(
        ":a a owl:NamedIndividual . :b a owl:NamedIndividual . :a owl:differentFrom :b .\n\
         owl:Thing rdfs:subClassOf [ a owl:Class ; owl:oneOf ( :a ) ] .",
    );
    decided_and_complete(&v);
    assert_eq!(v["consistent"], false, "{v}");
}

/// HermiT: consistent. The members of an `owl:AllDifferent` are a set, as
/// the OWL API reads them, so `( :a :b :a )` says only `a ≠ b`. Paired by
/// position, the list also said `a ≠ a`, and the ontology came back
/// inconsistent with `complete: true`.
#[test]
fn all_different_reads_its_members_as_a_set() {
    let v = owl_dl(
        ":a a owl:NamedIndividual . :b a owl:NamedIndividual .\n\
         [ a owl:AllDifferent ; owl:distinctMembers ( :a :b :a ) ] .",
    );
    decided_and_complete(&v);
    assert_eq!(v["consistent"], true, "{v}");
}

/// HermiT: inconsistent. The repeated member still leaves `a ≠ b`, which
/// forbids the merge the functional role needs.
#[test]
fn all_different_with_a_repeated_member_still_separates_the_others() {
    let v = owl_dl(
        ":f a owl:ObjectProperty , owl:FunctionalProperty . :c a owl:NamedIndividual ; :f :a , :b .\n\
         :a a owl:NamedIndividual . :b a owl:NamedIndividual .\n\
         [ a owl:AllDifferent ; owl:distinctMembers ( :a :b :a ) ] .",
    );
    decided_and_complete(&v);
    assert_eq!(v["consistent"], false, "{v}");
}

/// HermiT: consistent, for `a owl:differentFrom a` and for an
/// `owl:AllDifferent` whose only member is `a`, twice. The OWL API reads the
/// individuals as the set `{a}` and the statement says nothing, while the
/// RDF-Based Semantics reads `a ≠ a`, which no interpretation meets. Since the
/// two disagree, the statement adds nothing to the tableau and is reported,
/// and a run that left something out does not say `consistent: true`: the
/// answer is withheld (`null`) and not claimed complete. It was
/// `consistent: false` with `complete: true`.
#[test]
fn an_individual_different_from_itself_is_reported() {
    for body in [
        ":a a owl:NamedIndividual . :a owl:differentFrom :a .",
        ":a a owl:NamedIndividual . [ a owl:AllDifferent ; owl:distinctMembers ( :a :a ) ] .",
    ] {
        let v = owl_dl(body);
        assert_eq!(v["search_finished"], true, "{body}: {}", v["budget_exhausted_in"]);
        assert_eq!(v["consistent"], serde_json::Value::Null, "{body}: {v}");
        assert_eq!(v["complete"], false, "{body}: {v}");
        let constructs = v["constructs_not_modelled"].to_string();
        assert!(constructs.contains("an individual different from itself"), "{body}: {constructs}");
    }
}
