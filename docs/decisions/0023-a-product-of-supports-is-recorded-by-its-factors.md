# 0023 · A product of supports is recorded by its factors

- **Status**: implemented · `src/reason.rs` (`SupportNode`, `Node`, `SupportRecord`,
  `expand_product`, `Reasoner::tracked_derivation_graph`, `run_in_scope`),
  `src/truth_maintenance.rs` (`LEDGER_FORMAT`, `Ledger::record`, `Ledger::grounded`,
  `Ledger::explain`, `Ledger::export_certificate`), `src/truth_maintenance/storage.rs`,
  `src/reason_incremental.rs` · `tests/derivation_product_form_test.rs`,
  `tests/derivation_product_form_differential_test.rs`, `tests/derivation_ledger_v1_test.rs`,
  `tests/derivation_capture_limit_test.rs`, `tests/lean_certificate_test.rs`
  (`durable_proof_forest_over_a_product_checks_whole_steps`),
  `tests/derivation_product_form_measure_test.rs` · issues #518, #529
- **Written**: 2026-12-24
- **Related**: decision 0001 (an inference is not an assertion), decision 0002 (an inference
  carries a certificate), decision 0021 (a rule that concludes an identity assumes it at the one
  pair it proves)

## The problem

A tracked run keeps a ledger of the instances of the rules. When an assertion is withdrawn, a
conclusion remains only if one of its recorded instances still stands. This means that the ledger
must contain every instance of a conclusion.

For `prp-key`, the instances of one conclusion are a product. There is one for every choice of a
shared value at each key property. Six properties with eight shared values each give 262,144
instances.

For `prp-spo2`, it is the same. There is one instance for every path through a property chain.
Six links through layers of eight nodes give 32,768 instances.

From issue #518 until this change, a tracked run was refused when one conclusion had more than
10,000 instances. Issue #529 asks for the support to be recorded as the product it is. A partial
ledger is not allowed. A missing instance is a support that the withdrawal cannot see.

## The rule

**A tracked run records the support of `prp-key` and `prp-spo2` by its factors, joined through
support nodes that are not triples. Every other rule is recorded one instance at a time, as
before.**

1. For `prp-key` there is one record per key property, pair of individuals and shared value. It
   concludes a node, `shared_value`, from `x p z` and `y p z`. One joining record then concludes
   `x owl:sameAs y` from the `owl:hasKey` triple, its list cells, the two typings and one node per
   key property. The count is a sum, not a product.
2. For `prp-spo2`, there is one record for each link a start reaches on a path to an end. The
   record concludes a node, `chain_prefix`, from the link and the node one link shorter. One record
   for each conclusion then concludes `start p end` from the `owl:propertyChainAxiom` triple, the
   list cells and the last node. If the link does not lead to an end, it is not recorded.
3. The expanded form leaves out an instance that cites its own conclusion. For a key, a value that
   is `y` itself at an `owl:sameAs` position is left out of its node, which leaves out exactly
   those instances. A chain keeps such a path, because other paths share its nodes. The records
   need the conclusion to ground the conclusion, so they ground nothing.
4. `Ledger::grounded` starts from active evidence and grounds triples and support nodes alike. A
   node is grounded when one of its records is. Unfolded through its nodes, each record gives back
   the expanded instances. So both ledgers ground the same triples after any withdrawal.
5. `export_certificate` writes no step for a node. For each conclusion of a joining record, it
   expands one witness, through the record that grounded each node first, in the premise order the
   expanded rule uses. The certificate format and the checkers (Lean, Isabelle and Rocq) are
   unchanged and the checkers check each step whole.
6. `Ledger::explain` treats a support node like a triple. For a product it also returns
   `witnesses`. A witness gives the rule, the conclusion and one instance whose premises are all
   triples.
7. The ledger format is now `oo-derivation-ledger/2`. A record can conclude a node and has a
   support list. This support list is not included when it is empty. The ledger written as /1 will
   still be readable and the meaning of the records will not change. The triple conclusion will be
   written the same way in both the `oo-derivation-ledger/1` and the `oo-derivation-ledger/2`. The
   index keys will not change.
8. Provenance and justification read the graph of every instance, `Reasoner::derivation_graph`.
   This graph is still refused when one conclusion has more than 10,000 instances. A tracked run
   records the product form instead. It has no such limit for keys and chains.
9. A tracked run computes its closure and its certificate with the same walk as an untracked run.
   The only thing that is new is the records.
10. The incremental reasoner refuses a store that has a key or a chain, so it doesn't write these
    records. The test checks that the ledger and the store are still the same after the refusal.

| | Records it | Concludes | Reads |
| --- | --- | --- | --- |
| `prp-key`, one per key property, pair and shared value | `shared_value {property, x, y}` | the node | `x p z`, `y p z` |
| `prp-key`, one per pair | `x owl:sameAs y` | the triple | `c owl:hasKey l`, the cells of `l`, `x rdf:type c`, `y rdf:type c`, one `shared_value` per key property |
| `prp-spo2`, one per first link on a completed path | `chain_prefix {property, list, 1, start, end}` | the node | the link |
| `prp-spo2`, one per later link on a completed path | `chain_prefix {property, list, k + 1, start, end}` | the node | the link, `chain_prefix {property, list, k, start, its subject}` |
| `prp-spo2`, one per conclusion | `start p end` | the triple | `p owl:propertyChainAxiom l`, the cells of `l`, `chain_prefix {property, list, n, start, end}` |

## What it rests on

The ledger is an AND/OR graph. A record needs all of its premises and nodes, and a conclusion needs
one of its records. Splitting a product into nodes is the usual way to binarise a join.

The argument is that the two ledgers ground the same triples. It is written on paper, but it is
not machine-checked.

Tests check it. A differential test builds both ledgers from one graph and withdraws the same
assertions from both. It covers 256 random graphs with keys and chains, each single withdrawal from
a mixed graph, and the cases that cite their own conclusion.

It also unfolds the product records and compares them with the expanded instances.

We run 48 random graphs, each with up to five withdrawals. After each withdrawal, we compare the
store with a fresh run over what is still asserted. We have written a ledger fixture (written as
/1) to check that the old format still decodes and withdraws as it did.

## What it costs

| Graph | Asserted | Records before | Records after | Tracked run before | Tracked run after | One withdrawal before | One withdrawal after |
| --- | ---: | ---: | ---: | --- | --- | --- | --- |
| key, 3 shared values at 6 properties | 51 | 1,498 (1,458 `prp-key`) | 78 (38 `prp-key`) | 217 / 748 ms | 4.9 / 5.2 ms | 372 / 900 ms | 5.9 / 6.0 ms |
| key, 8 shared values | 111 | refused | 198 (98 `prp-key`) | refused in 0.2 ms | 8.8 / 10.3 ms | none | 11.6 / 14.2 ms |
| key, 16 shared values | 207 | refused | 390 (194 `prp-key`) | refused in 0.3 ms | 20.4 / 22.0 ms | none | 26.5 / 31.6 ms |
| chain of 6 links, 3 nodes a layer | 55 | 243 | 43 | 18.4 / 21.1 ms | 3.2 / 3.3 ms | 10.2 / 11.1 ms | 3.1 / 3.3 ms |
| chain, 8 nodes a layer | 285 | refused | 273 | refused in 13 ms | 14.3 / 16.7 ms | none | 14.3 / 14.8 ms |
| chain, 16 nodes a layer | 1,069 | refused | 1,057 | refused in 95 ms | 59.0 / 70.8 ms | none | 45.9 / 64.2 ms |

These are release builds on one machine. Each time is the fastest and the median of three runs. The
times vary by up to a factor of two between runs. The record counts do not vary.

The other rules record the same as before. The key graphs have 40 such records and the chain
graphs have none.

## What this does not claim

The two ledgers ground the same triples. This is argued on paper and checked by tests. No proof
assistant has checked this.

The checkers check each exported witness. They do not check the ledger.

`onto_provenance` and `onto_justify` are unchanged. They still refuse a graph where one conclusion
has more than 10,000 instances.
