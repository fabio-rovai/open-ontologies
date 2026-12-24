// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! **A ledger written as `oo-derivation-ledger/1` still reads, and still
//! withdraws as it did (#529).**
//!
//! The two fixtures under `tests/fixtures/derivation-ledger-v1/` were written
//! by the engine at commit 1c0e9476, before the ledger recorded a key or a
//! chain in product form, from `source.ttl` there: a key of one property with
//! two shared values, a chain of two links with two paths, and one subclass
//! axiom. `per-record.nq` is the dataset backup that `snapshot("nquads")`
//! writes, one quad per ledger record, and `single-literal.nq` is the older
//! backup that carries the whole ledger as one literal. Both hold every `prp-key`
//! and `prp-spo2` instance expanded, which is what /1 did.

use open_ontologies::graph::GraphStore;
use open_ontologies::truth_maintenance::LEDGER_GRAPH;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

type Spelled = (String, String, String);

const SAME_AS: &str = "<http://www.w3.org/2002/07/owl#sameAs>";

fn fixture(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/derivation-ledger-v1")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn ex(local: &str) -> String {
    format!("<http://example.org/{local}>")
}

fn t(s: &str, p: &str, o: &str) -> Spelled {
    (s.to_string(), p.to_string(), o.to_string())
}

fn restore(name: &str) -> Arc<GraphStore> {
    let g = Arc::new(GraphStore::new());
    g.load_nquads(&fixture(name))
        .expect("the /1 backup restores");
    g
}

fn held(g: &GraphStore) -> BTreeSet<Spelled> {
    g.all_triples().unwrap().into_iter().collect()
}

/// The derivation records in the per-record backup, counted from its bytes.
fn records_in_fixture() -> usize {
    fixture("per-record.nq")
        .lines()
        .filter(|l| l.contains("<https://open-ontologies.org/provenance#derivation>"))
        .count()
}

#[test]
fn a_per_record_v1_ledger_decodes_with_every_record() {
    let g = restore("per-record.nq");
    let ledger = g.ledger().unwrap().expect("the backup carries a ledger");
    assert_eq!(ledger.format, "oo-derivation-ledger/1");
    assert_eq!(
        ledger.derivations.len(),
        records_in_fixture(),
        "no record was dropped"
    );
    assert_eq!(records_in_fixture(), 15);
    let by_rule = |rule: &str| {
        ledger
            .derivations
            .values()
            .filter(|d| d.rule == rule)
            .count()
    };
    assert_eq!(
        by_rule("prp-key"),
        4,
        "two values in each direction, expanded"
    );
    assert_eq!(by_rule("prp-spo2"), 2, "two paths, expanded");
    // Every data triple of the backup is grounded by the records read back.
    let grounded = ledger.grounded();
    assert_eq!(grounded, held(&g));
}

fn withdraws_as_before(g: &GraphStore) {
    let same = t(&ex("x"), SAME_AS, &ex("y"));
    let chained = t(&ex("a"), &ex("t"), &ex("z"));
    assert!(held(g).contains(&same) && held(g).contains(&chained));

    g.retract_assertions(&[t(&ex("x"), &ex("k"), &ex("v1"))])
        .unwrap();
    assert!(held(g).contains(&same), "v2 is still shared");
    g.retract_assertions(&[t(&ex("y"), &ex("k"), &ex("v2"))])
        .unwrap();
    assert!(!held(g).contains(&same), "nothing is shared");
    assert!(!held(g).contains(&t(&ex("y"), SAME_AS, &ex("x"))));

    g.retract_assertions(&[t(&ex("a"), &ex("r"), &ex("m1"))])
        .unwrap();
    assert!(held(g).contains(&chained), "the path through :m2 stands");
    g.retract_assertions(&[t(&ex("m2"), &ex("r"), &ex("z"))])
        .unwrap();
    assert!(!held(g).contains(&chained), "no path is left");

    g.retract_assertions(&[t(
        &ex("w"),
        "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>",
        &ex("A"),
    )])
    .unwrap();
    assert!(!held(g).contains(&t(
        &ex("w"),
        "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>",
        &ex("B")
    )));
}

#[test]
fn a_per_record_v1_ledger_withdraws_as_it_did() {
    withdraws_as_before(&restore("per-record.nq"));
}

#[test]
fn a_single_literal_v1_ledger_migrates_and_withdraws_as_it_did() {
    let g = restore("single-literal.nq");
    let ledger = g.ledger().unwrap().expect("the backup carries a ledger");
    assert_eq!(ledger.derivations.len(), records_in_fixture());
    assert!(
        !g.snapshot("nquads").unwrap().contains("provenance#ledger>"),
        "the single literal was migrated to records"
    );
    withdraws_as_before(&g);
}

/// A /1 store that a tracked run reasons over again keeps working: the run
/// writes its own records beside the old ones, and withdrawal is exact.
#[test]
fn a_v1_store_reasoned_over_again_still_withdraws_exactly() {
    let g = restore("per-record.nq");
    open_ontologies::reason::Reasoner::run_scoped_with_tracking(
        &g,
        "owl-rl",
        true,
        open_ontologies::reason::InferenceTarget::DefaultGraph,
        None,
        &open_ontologies::temporal::ScopeRequest::Unscoped,
        true,
    )
    .expect("a tracked run over a /1 store commits");
    withdraws_as_before(&g);
    assert!(
        g.snapshot("nquads").unwrap().contains(LEDGER_GRAPH),
        "the ledger is still there"
    );
}
