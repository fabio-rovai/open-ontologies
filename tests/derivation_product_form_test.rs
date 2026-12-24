// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! **A key's and a chain's support is recorded as the product it is (#529).**
//!
//! `reason --track-derivations` used to record every instance of `prp-key`
//! and `prp-spo2`, and the instances of one conclusion are a product: one per
//! choice of a shared value at every key property, one per path through the
//! chain. Since #518 a run past 10,000 instances of one conclusion was refused.
//!
//! The ledger now records a key as one record per key property, pair and
//! shared value, plus one record joining the properties, and a chain as one
//! record per link reached from a start, plus one record per conclusion. The
//! count is a sum, and a graph that was refused is tracked.
//!
//! What must not change is what a withdrawal leaves standing. Every test here
//! compares the store after a withdrawal with a fresh run over the assertions
//! that are left, which is the closure the ledger has to keep.

mod product_form;

use open_ontologies::graph::GraphStore;
use open_ontologies::reason::{InferenceTarget, Reasoner};
use open_ontologies::reason_incremental::IncrementalReasoner;
use open_ontologies::temporal::ScopeRequest;
use product_form::*;
use proptest::prelude::*;
use std::collections::BTreeSet;
use std::sync::Arc;

fn tracked(g: &Arc<GraphStore>, profile: &str) -> anyhow::Result<serde_json::Value> {
    let out = Reasoner::run_scoped_with_tracking(
        g,
        profile,
        true,
        InferenceTarget::DefaultGraph,
        None,
        &ScopeRequest::Unscoped,
        true,
    )?;
    Ok(serde_json::from_str(&out).expect("the result is JSON"))
}

fn held(g: &GraphStore) -> BTreeSet<Spelled> {
    g.all_triples()
        .expect("the store reads back")
        .into_iter()
        .collect()
}

fn records_of(g: &GraphStore, rule: &str) -> usize {
    g.ledger()
        .expect("the ledger reads")
        .expect("a tracked run left a ledger")
        .derivations
        .values()
        .filter(|d| d.rule == rule)
        .count()
}

/// Withdraw `gone` from the store one at a time, and after each compare what
/// the store holds with a fresh run over what is still asserted.
fn withdraw_and_compare(
    g: &GraphStore,
    asserted: &mut Vec<Spelled>,
    gone: &[Spelled],
    profile: &str,
) {
    for triple in gone {
        g.retract_assertions(std::slice::from_ref(triple))
            .expect("the withdrawal commits");
        asserted.retain(|a| a != triple);
        assert_eq!(
            held(g),
            closure_of(asserted, profile),
            "after withdrawing {triple:?}, the store and a fresh run over the rest disagree"
        );
    }
}

#[test]
fn a_key_past_the_old_limit_is_tracked_and_withdrawn_exactly() {
    let mut asserted = wide_key(8);
    let g = store(&asserted);
    let run = tracked(&g, "owl-rl").expect("262,144 instances a direction are now a sum");
    assert!(held(&g).contains(&t(&ex("x"), SAME_AS, &ex("y"))), "{run}");
    // One record per key property and shared value, and one joining record,
    // in each direction.
    assert_eq!(
        records_of(&g, "prp-key"),
        2 * (6 * 8 + 1),
        "{}",
        run["truth_maintenance"]
    );

    // One of eight shared values goes and the identity stands; the other seven
    // go and it falls.
    let at_p0: Vec<Spelled> = (0..8)
        .map(|v| t(&ex("x"), &ex("p0"), &ex(&format!("v0_{v}"))))
        .collect();
    withdraw_and_compare(&g, &mut asserted, &at_p0[..1], "owl-rl");
    assert!(held(&g).contains(&t(&ex("x"), SAME_AS, &ex("y"))));
    withdraw_and_compare(&g, &mut asserted, &at_p0[1..], "owl-rl");
    assert!(!held(&g).contains(&t(&ex("x"), SAME_AS, &ex("y"))));
    assert!(!held(&g).contains(&t(&ex("y"), SAME_AS, &ex("x"))));
}

#[test]
fn a_chain_past_the_old_limit_is_tracked_and_withdrawn_exactly() {
    let mut asserted = wide_chain(8);
    let g = store(&asserted);
    let run = tracked(&g, "owl-rl").expect("32,768 paths are now a sum");
    let conclusion = t(&ex("a"), &ex("t"), &ex("z"));
    assert!(held(&g).contains(&conclusion), "{run}");
    // One record per link reached from `:a` on the way to a completed path:
    // 8 first links, 64 at each of the four middle layers, 8 last links, and
    // one record for the conclusion.
    assert_eq!(
        records_of(&g, "prp-spo2"),
        8 + 4 * 64 + 8 + 1,
        "{}",
        run["truth_maintenance"]
    );

    // Seven of the eight first links go and the conclusion stands on the
    // eighth; that goes too and it falls.
    let first: Vec<Spelled> = (0..8)
        .map(|j| t(&ex("a"), &ex("r"), &ex(&format!("m1_{j}"))))
        .collect();
    withdraw_and_compare(&g, &mut asserted, &first[..7], "owl-rl");
    assert!(held(&g).contains(&conclusion));
    withdraw_and_compare(&g, &mut asserted, &first[7..], "owl-rl");
    assert!(!held(&g).contains(&conclusion));
}

/// An ordinary key, well inside the old limit: 3 shared values at each of six
/// properties was 729 records a direction, and is now 19.
#[test]
fn an_ordinary_key_records_the_sum_of_its_shared_values() {
    let g = store(&wide_key(3));
    tracked(&g, "owl-rl").expect("the run commits");
    assert_eq!(records_of(&g, "prp-key"), 2 * (6 * 3 + 1));
}

/// An ordinary chain: 3 nodes a layer was 243 paths, and is now 3 + 4 * 9 + 3
/// links and one conclusion.
#[test]
fn an_ordinary_chain_records_the_links_reached_from_its_start() {
    let g = store(&wide_chain(3));
    tracked(&g, "owl-rl").expect("the run commits");
    assert_eq!(records_of(&g, "prp-spo2"), 3 + 4 * 9 + 3 + 1);
}

/// Two paths to one conclusion are two supports, and withdrawing either
/// leaves the other.
#[test]
fn a_chain_conclusion_with_two_paths_survives_the_withdrawal_of_one() {
    let (head, cells) = list("chain", &[ex("r"), ex("r")]);
    let mut asserted = vec![t(&ex("t"), CHAIN, &head)];
    asserted.extend(cells);
    for m in ["m1", "m2"] {
        asserted.push(t(&ex("a"), &ex("r"), &ex(m)));
        asserted.push(t(&ex(m), &ex("r"), &ex("z")));
    }
    let g = store(&asserted);
    tracked(&g, "owl-rl").expect("the run commits");
    let conclusion = t(&ex("a"), &ex("t"), &ex("z"));
    assert!(held(&g).contains(&conclusion));
    withdraw_and_compare(
        &g,
        &mut asserted,
        &[t(&ex("a"), &ex("r"), &ex("m1"))],
        "owl-rl",
    );
    assert!(
        held(&g).contains(&conclusion),
        "the path through :m2 still stands"
    );
    withdraw_and_compare(
        &g,
        &mut asserted,
        &[t(&ex("m2"), &ex("r"), &ex("z"))],
        "owl-rl",
    );
    assert!(!held(&g).contains(&conclusion), "no path is left");
}

/// Two shared values at a key property are two supports of the identity.
#[test]
fn a_key_conclusion_with_two_shared_values_survives_the_withdrawal_of_one() {
    let (head, cells) = list("key", &[ex("k")]);
    let mut asserted = vec![t(&ex("C"), HAS_KEY, &head)];
    asserted.extend(cells);
    for x in ["x", "y"] {
        asserted.push(t(&ex(x), RDF_TYPE, &ex("C")));
        for v in ["v1", "v2"] {
            asserted.push(t(&ex(x), &ex("k"), &ex(v)));
        }
    }
    let g = store(&asserted);
    tracked(&g, "owl-rl").expect("the run commits");
    let same = t(&ex("x"), SAME_AS, &ex("y"));
    assert!(held(&g).contains(&same));
    withdraw_and_compare(
        &g,
        &mut asserted,
        &[t(&ex("x"), &ex("k"), &ex("v1"))],
        "owl-rl",
    );
    assert!(held(&g).contains(&same), "v2 is still shared");
    withdraw_and_compare(
        &g,
        &mut asserted,
        &[t(&ex("y"), &ex("k"), &ex("v2"))],
        "owl-rl",
    );
    assert!(!held(&g).contains(&same), "nothing is shared");
}

/// A conclusion that is also asserted stays when the assertion goes, because
/// the key or the chain still derives it.
#[test]
fn withdrawing_an_assertion_the_product_also_derives_leaves_the_inference() {
    let same = t(&ex("x"), SAME_AS, &ex("y"));
    let mut asserted = wide_key(2);
    asserted.push(same.clone());
    let g = store(&asserted);
    tracked(&g, "owl-rl").expect("the run commits");
    withdraw_and_compare(&g, &mut asserted, std::slice::from_ref(&same), "owl-rl");
    assert!(held(&g).contains(&same), "the key still ties :x and :y");

    let conclusion = t(&ex("a"), &ex("t"), &ex("z"));
    let mut asserted = wide_chain(2);
    asserted.push(conclusion.clone());
    let g = store(&asserted);
    tracked(&g, "owl-rl").expect("the run commits");
    withdraw_and_compare(
        &g,
        &mut asserted,
        std::slice::from_ref(&conclusion),
        "owl-rl",
    );
    assert!(held(&g).contains(&conclusion), "the chain still reaches :z");
}

/// A key whose list is withdrawn, and a chain whose axiom is, take every
/// conclusion with them.
#[test]
fn withdrawing_the_schema_withdraws_what_it_licensed() {
    let mut asserted = wide_key(2);
    let g = store(&asserted);
    tracked(&g, "owl-rl").expect("the run commits");
    withdraw_and_compare(
        &g,
        &mut asserted,
        &[t(&ex("key3"), RDF_FIRST, &ex("p3"))],
        "owl-rl",
    );
    assert!(!held(&g).contains(&t(&ex("x"), SAME_AS, &ex("y"))));

    let (head, _) = list("chain", &[ex("r")]);
    let mut asserted = wide_chain(2);
    let g = store(&asserted);
    tracked(&g, "owl-rl").expect("the run commits");
    withdraw_and_compare(&g, &mut asserted, &[t(&ex("t"), CHAIN, &head)], "owl-rl");
    assert!(!held(&g).contains(&t(&ex("a"), &ex("t"), &ex("z"))));
}

/// For a conclusion recorded in product form, `explain` hands back one
/// concrete instance of the rule: every premise a triple, in the order the
/// checker reads them, and every premise held.
#[test]
fn explain_gives_a_concrete_witness_for_a_product() {
    let g = store(&wide_key(3));
    tracked(&g, "owl-rl").expect("the run commits");
    let ledger = g.ledger().unwrap().unwrap();
    let grounded = ledger.grounded();
    let same = t(&ex("x"), SAME_AS, &ex("y"));
    let explained = ledger.explain(Some(&same));
    assert_eq!(explained["state"], "derived", "{explained}");
    let witnesses = explained["witnesses"].as_array().expect("a witness list");
    let witness = witnesses
        .iter()
        .find(|w| w["rule"] == "prp-key" && w["conclusion"] == serde_json::json!(same))
        .unwrap_or_else(|| panic!("no prp-key witness for the target: {explained}"));
    let premises: Vec<Spelled> = serde_json::from_value(witness["premises"].clone()).unwrap();
    // c hasKey l, two cells per member, then x's typing and six values, then
    // y's typing and the same six values.
    assert_eq!(premises.len(), 1 + 12 + 7 + 7, "{witness}");
    assert_eq!(premises[0], t(&ex("C"), HAS_KEY, &ex("key0")));
    assert_eq!(premises[13], t(&ex("x"), RDF_TYPE, &ex("C")));
    assert_eq!(premises[20], t(&ex("y"), RDF_TYPE, &ex("C")));
    for k in 0..6 {
        let (xv, yv) = (&premises[14 + k], &premises[21 + k]);
        assert_eq!(
            (xv.0.as_str(), xv.1.as_str()),
            (ex("x").as_str(), ex(&format!("p{k}")).as_str())
        );
        assert_eq!(
            (yv.0.as_str(), yv.1.as_str()),
            (ex("y").as_str(), ex(&format!("p{k}")).as_str())
        );
        assert_eq!(xv.2, yv.2, "the two sides share the value at position {k}");
    }
    assert!(premises.iter().all(|p| grounded.contains(p)), "{witness}");

    let g = store(&wide_chain(3));
    tracked(&g, "owl-rl").expect("the run commits");
    let ledger = g.ledger().unwrap().unwrap();
    let conclusion = t(&ex("a"), &ex("t"), &ex("z"));
    let explained = ledger.explain(Some(&conclusion));
    let witness = explained["witnesses"]
        .as_array()
        .expect("a witness list")
        .iter()
        .find(|w| w["rule"] == "prp-spo2")
        .unwrap_or_else(|| panic!("no prp-spo2 witness: {explained}"))
        .clone();
    let premises: Vec<Spelled> = serde_json::from_value(witness["premises"].clone()).unwrap();
    assert_eq!(premises.len(), 1 + 12 + 6, "{witness}");
    let path = &premises[13..];
    assert_eq!(path[0].0, ex("a"));
    assert_eq!(path[5].2, ex("z"));
    for w in path.windows(2) {
        assert_eq!(w[0].2, w[1].0, "the links join up: {witness}");
    }
}

/// The incremental path never writes a product record: it refuses a store
/// that states a key or a chain, tracked or not, and the ledger and the store
/// are as the full run left them.
#[test]
fn the_incremental_path_refuses_a_store_with_a_key_or_a_chain_and_writes_nothing() {
    // `:y` lacks its values at `:p5`, so nothing is tied yet and the delta
    // would tie `:x` and `:y` through 729 tuples.
    let untied: Vec<Spelled> = wide_key(3)
        .into_iter()
        .filter(|(s, p, _)| !(s == &ex("y") && p == &ex("p5")))
        .collect();
    let added_values: Vec<Spelled> = (0..3)
        .map(|v| t(&ex("y"), &ex("p5"), &ex(&format!("v5_{v}"))))
        .collect();
    let added_link = vec![t(&ex("a"), &ex("r"), &ex("m1_fresh"))];
    for (asserted, delta, said) in [
        (untied, added_values, "the store states a key"),
        (
            wide_chain(3),
            added_link,
            "the store states a property chain",
        ),
    ] {
        let g = store(&asserted);
        tracked(&g, "owl-rl").expect("the full run commits");
        let ledger_before = g.ledger().unwrap().unwrap();
        let held_before = held(&g);
        let out = IncrementalReasoner::run_scoped_with_tracking(&g, &delta, true, false, true)
            .expect("a refusal is an answer, not an error");
        let out: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(out["ok"], false, "{out}");
        assert!(out["reason"].as_str().unwrap().contains(said), "{out}");
        assert!(
            g.ledger().unwrap().unwrap() == ledger_before,
            "the ledger is unchanged"
        );
        assert_eq!(held(&g), held_before);
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    /// Any small key or chain, any withdrawals: the tracked store keeps what a
    /// fresh run over the remaining assertions concludes, and nothing else.
    #[test]
    fn withdrawal_leaves_what_a_fresh_run_concludes(c in choices(), gone in withdrawals()) {
        let mut asserted = build(&c);
        let g = store(&asserted);
        tracked(&g, "owl-rl").expect("the run commits");
        prop_assert_eq!(held(&g), closure_of(&asserted, "owl-rl"));
        let picks: Vec<Spelled> = {
            let mut seen = BTreeSet::new();
            gone.iter()
                .map(|i| asserted[i % asserted.len()].clone())
                .filter(|p| seen.insert(p.clone()))
                .collect()
        };
        for triple in &picks {
            g.retract_assertions(std::slice::from_ref(triple)).expect("the withdrawal commits");
            asserted.retain(|a| a != triple);
            prop_assert_eq!(held(&g), closure_of(&asserted, "owl-rl"), "after {:?}", triple);
        }
    }
}
