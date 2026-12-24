// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! **The product-form ledger keeps exactly what the expanded one keeps (#529).**
//!
//! A tracked run records `prp-key` and `prp-spo2` in product form: a key as
//! one record per key property, pair and shared value plus one record joining
//! the properties, a chain as one record per link reached from a start plus
//! one record per conclusion. [`Reasoner::derivation_graph`] still records
//! every instance expanded, so on a graph small enough to expand the two can
//! be put side by side.
//!
//! Each test builds a ledger from each, gives both the same evidence, and
//! withdraws the same assertions from both. After every withdrawal the two
//! must ground the same triples, and both must ground what a fresh run over
//! the remaining assertions concludes. The withdrawals reach every kind of
//! assertion: a single edge, a key value, a typing, a list cell, the
//! `owl:hasKey` or `owl:propertyChainAxiom` triple, a subclass or sub-property
//! axiom.

mod product_form;

use open_ontologies::reason::{DerivationGraph, Node, Reasoner, SupportNode, SupportRecord};
use open_ontologies::truth_maintenance::{Evidence, Ledger, SourceQuad};
use product_form::*;
use proptest::prelude::*;
use std::collections::{BTreeSet, HashMap};

const PRODUCT_RULES: [&str; 2] = ["prp-key", "prp-spo2"];

fn ledger(dag: &DerivationGraph) -> Ledger {
    let mut ledger = Ledger::default();
    for a in &dag.asserted {
        let source = SourceQuad {
            triple: a.clone(),
            graph: String::new(),
        };
        let id = source.id();
        ledger.evidence.insert(
            id.clone(),
            Evidence {
                id,
                source,
                active: true,
            },
        );
    }
    ledger.record(dag, "");
    ledger
}

fn withdraw(ledger: &mut Ledger, triple: &Spelled) {
    let id = SourceQuad {
        triple: triple.clone(),
        graph: String::new(),
    }
    .id();
    ledger
        .evidence
        .get_mut(&id)
        .expect("every withdrawal names an asserted triple")
        .active = false;
}

/// The two graphs of one store: every instance, and the product form.
fn both(triples: &[Spelled]) -> (DerivationGraph, DerivationGraph) {
    let g = store(triples);
    let expanded = Reasoner::derivation_graph(&g, "owl-rl").expect("small enough to expand");
    let product = Reasoner::tracked_derivation_graph(&g, "owl-rl").expect("the product form");
    (expanded, product)
}

fn same_shape(expanded: &DerivationGraph, product: &DerivationGraph) {
    assert_eq!(
        expanded.closure, product.closure,
        "the two captures reached different closures"
    );
    assert!(
        expanded.supports.is_empty(),
        "derivation_graph records every instance expanded"
    );
    assert!(
        product
            .instances
            .iter()
            .all(|i| !PRODUCT_RULES.contains(&i.rule)),
        "the product form records no expanded prp-key or prp-spo2 instance"
    );
}

type Instance = (Spelled, Vec<Spelled>);

/// Every instance of `rule` the product form stands for: each node unfolded
/// into the records that conclude it, and the premises put in the order the
/// expanded rule cites them.
fn unfold(product: &DerivationGraph, rule: &str) -> BTreeSet<Instance> {
    let mut of: HashMap<&SupportNode, Vec<&SupportRecord>> = HashMap::new();
    for s in &product.supports {
        if let Node::Support(n) = &s.concludes {
            of.entry(n).or_default().push(s);
        }
    }
    let records = |n: &SupportNode| of.get(n).cloned().unwrap_or_default();
    fn paths<'a>(
        n: &SupportNode,
        records: &dyn Fn(&SupportNode) -> Vec<&'a SupportRecord>,
    ) -> Vec<Vec<Spelled>> {
        let mut out = Vec::new();
        for r in records(n) {
            let link = r.premises[0].clone();
            match r.support.first() {
                None => out.push(vec![link]),
                Some(shorter) => {
                    for mut p in paths(shorter, records) {
                        p.push(link.clone());
                        out.push(p);
                    }
                }
            }
        }
        out
    }
    let mut out = BTreeSet::new();
    for s in product.supports.iter().filter(|s| s.rule == rule) {
        let Node::Triple(conclusion) = &s.concludes else {
            continue;
        };
        if rule == "prp-key" {
            let (fixed, typings) = s.premises.split_at(s.premises.len() - 2);
            let mut tuples: Vec<Vec<(Spelled, Spelled)>> = vec![Vec::new()];
            for n in &s.support {
                let values: Vec<(Spelled, Spelled)> = records(n)
                    .iter()
                    .map(|r| (r.premises[0].clone(), r.premises[1].clone()))
                    .collect();
                tuples = tuples
                    .into_iter()
                    .flat_map(|t| {
                        values.iter().map(move |v| {
                            let mut t = t.clone();
                            t.push(v.clone());
                            t
                        })
                    })
                    .collect();
            }
            for tuple in tuples {
                let mut premises = fixed.to_vec();
                premises.push(typings[0].clone());
                premises.extend(tuple.iter().map(|(x_side, _)| x_side.clone()));
                premises.push(typings[1].clone());
                premises.extend(tuple.iter().map(|(_, y_side)| y_side.clone()));
                out.insert((conclusion.clone(), premises));
            }
        } else {
            for path in paths(&s.support[0], &records) {
                let mut premises = s.premises.clone();
                premises.extend(path);
                out.insert((conclusion.clone(), premises));
            }
        }
    }
    out
}

/// Unfolded, the product form is the expansion: every `prp-key` instance and
/// no other, every `prp-spo2` instance and otherwise only paths that cite
/// their own conclusion as a link, which the expansion leaves out.
fn unfolds_to_the_expansion(expanded: &DerivationGraph, product: &DerivationGraph) {
    for rule in PRODUCT_RULES {
        let whole: BTreeSet<Instance> = expanded
            .instances
            .iter()
            .filter(|i| i.rule == rule)
            .map(|i| (i.conclusion.clone(), i.premises.clone()))
            .collect();
        let mut unfolded = unfold(product, rule);
        if rule == "prp-spo2" {
            unfolded.retain(|(conclusion, premises)| !premises.contains(conclusion));
        }
        assert_eq!(
            unfolded, whole,
            "{rule}: the unfolded product form is not the expansion"
        );
    }
}

/// Withdraw `picks` one after another from both ledgers and compare.
fn compare(triples: &[Spelled], picks: &[Spelled]) -> Result<(), TestCaseError> {
    let (expanded, product) = both(triples);
    same_shape(&expanded, &product);
    unfolds_to_the_expansion(&expanded, &product);
    let (mut le, mut lp) = (ledger(&expanded), ledger(&product));
    let closure: BTreeSet<Spelled> = expanded.closure.iter().cloned().collect();
    prop_assert_eq!(&le.grounded(), &closure);
    prop_assert_eq!(&lp.grounded(), &closure);
    let mut remaining: Vec<Spelled> = triples.to_vec();
    for triple in picks {
        withdraw(&mut le, triple);
        withdraw(&mut lp, triple);
        remaining.retain(|a| a != triple);
        let (ge, gp) = (le.grounded(), lp.grounded());
        prop_assert_eq!(
            &gp,
            &ge,
            "product and expanded disagree after withdrawing {:?}",
            triple
        );
        prop_assert_eq!(
            &ge,
            &closure_of(&remaining, "owl-rl"),
            "after withdrawing {:?}",
            triple
        );
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 256, ..ProptestConfig::default() })]

    #[test]
    fn product_and_expanded_ledgers_withdraw_alike(c in choices(), gone in withdrawals()) {
        let triples = build(&c);
        let picks: Vec<Spelled> = {
            let mut seen = BTreeSet::new();
            gone.iter()
                .map(|i| triples[i % triples.len()].clone())
                .filter(|p| seen.insert(p.clone()))
                .collect()
        };
        compare(&triples, &picks)?;
    }
}

/// A graph with a key, a chain, a typing through a subclass and a key value
/// through a sub-property, each assertion withdrawn on its own.
#[test]
fn every_single_withdrawal_of_a_mixed_graph() {
    let c = Choices {
        key_len: 2,
        key_members: vec![0, 1],
        individuals: vec![0b11_11_01, 0b01_11_10, 0b11_10_01],
        through_sub_property: true,
        chain_len: 3,
        chain_members: vec![0, 1, 0],
        edges: (0..32).map(|e| e % 3 != 1).collect(),
    };
    let triples = build(&c);
    assert!(triples.len() > 30, "{}", triples.len());
    for triple in &triples {
        compare(&triples, std::slice::from_ref(triple)).unwrap();
    }
}

/// A key that names `owl:sameAs` can read its own conclusion as a key value,
/// and a chain that names its own property can read its conclusion as a link.
/// The expanded form leaves those instances out. The product form cannot
/// always tell, and the records it keeps then need the conclusion to ground
/// the conclusion, which grounds nothing: the two still agree.
#[test]
fn a_rule_that_can_read_its_own_conclusion_withdraws_alike() {
    let key = Choices {
        key_len: 2,
        key_members: vec![2, 0],
        individuals: vec![0b11_11_01, 0b11_11_01, 0b01_01_01],
        through_sub_property: false,
        chain_len: 0,
        chain_members: vec![0, 0, 0],
        edges: vec![false; 32],
    };
    // `:t` is `:t` then `:r`, and `:t` then `:r` from `:a` back to `:b` is
    // `:a :t :b` again; `:r` then `:t` from `:a` round its own loop is too.
    let chain = |members: [&str; 2]| {
        let (head, cells) = list("chain", &members.map(ex));
        let mut out = vec![t(&ex("t"), CHAIN, &head)];
        out.extend(cells);
        for (s, p, o) in [
            ("a", "t", "b"),
            ("b", "r", "b"),
            ("b", "r", "c"),
            ("a", "r", "a"),
            ("c", "t", "a"),
        ] {
            out.push(t(&ex(s), &ex(p), &ex(o)));
        }
        out
    };
    // The case is reached: the only path to `:a :t :b` reads `:a :t :b`, so
    // the expansion records no instance of it and the product form records
    // one that cannot ground it.
    let ab = t(&ex("a"), &ex("t"), &ex("b"));
    let (expanded, product) = both(&chain(["t", "r"]));
    assert!(
        !expanded
            .instances
            .iter()
            .any(|i| i.rule == "prp-spo2" && i.conclusion == ab)
    );
    assert!(
        product
            .supports
            .iter()
            .any(|s| s.rule == "prp-spo2" && s.concludes == Node::Triple(ab.clone()))
    );
    for triples in [build(&key), chain(["t", "r"]), chain(["r", "t"])] {
        for triple in &triples {
            compare(&triples, std::slice::from_ref(triple)).unwrap();
        }
        compare(&triples, &triples).unwrap();
    }
}

/// The counts the issue asks for: a key is the sum of its shared values, a
/// chain the links reached from a start, where the expansion is the product.
#[test]
fn the_product_form_counts_a_sum_where_the_expansion_counts_a_product() {
    let count = |dag: &DerivationGraph, rule: &str| {
        dag.instances.iter().filter(|i| i.rule == rule).count()
            + dag.supports.iter().filter(|s| s.rule == rule).count()
    };
    let (expanded, product) = both(&wide_key(3));
    assert_eq!(count(&expanded, "prp-key"), 2 * 3usize.pow(6));
    assert_eq!(count(&product, "prp-key"), 2 * (6 * 3 + 1));
    // And the 38 records unfold to the 1,458 instances.
    assert_eq!(unfold(&product, "prp-key").len(), 2 * 3usize.pow(6));
    unfolds_to_the_expansion(&expanded, &product);
    let (expanded, product) = both(&wide_chain(3));
    assert_eq!(count(&expanded, "prp-spo2"), 3usize.pow(5));
    assert_eq!(count(&product, "prp-spo2"), 3 + 4 * 9 + 3 + 1);
    assert_eq!(unfold(&product, "prp-spo2").len(), 3usize.pow(5));
    unfolds_to_the_expansion(&expanded, &product);

    // A link that leads nowhere is on no path and is not recorded: `:a :r :d`
    // starts a path that stops at `:d`, and `:b :r :z` one that stops at
    // `:z`. Recorded are `:a :r :b`, `:b :r :z` after it, and `:a :t :z`.
    let (head, cells) = list("chain", &[ex("r"), ex("r")]);
    let mut dead_ends = vec![t(&ex("t"), CHAIN, &head)];
    dead_ends.extend(cells);
    for (s, o) in [("a", "b"), ("b", "z"), ("a", "d")] {
        dead_ends.push(t(&ex(s), &ex("r"), &ex(o)));
    }
    let (expanded, product) = both(&dead_ends);
    assert_eq!(count(&expanded, "prp-spo2"), 1);
    assert_eq!(count(&product, "prp-spo2"), 3);
}
