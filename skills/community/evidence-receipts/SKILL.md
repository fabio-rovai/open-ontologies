---
name: evidence-receipts
description: Use when checking whether verification receipts support an outcome for a specific task and artifact version. Validate receipt structure and query matching evidence with Open Ontologies.
---

# Check verification receipts

Start with a task, an artifact version, and a Turtle graph of source receipts. Keep each receipt's source ID so the result can be traced to the originating record.

## Workflow

1. Call `onto_validate` with the Turtle input. If parsing fails, report the syntax error and correct the input before loading it. Use `onto_load` to load the resulting graph.
2. Call `onto_shacl` with the receipt shapes. Require a source ID, the observed task, artifact version, and outcome. Review any violation by receipt and withhold that receipt from the evidence query until it passes. If no exact artifact identity is available, report the outcome as unverified.
3. Call `onto_query` with a SPARQL join from the target task and artifact to the observed task and artifact on each well-formed receipt. Retain every matching source ID. Review the source record when the identity or outcome is ambiguous.
4. Report `verified` for matching passes, `failed` for matching failures, `conflict` when both exist for the same target, and `unverified` when neither exists. Include the source IDs for any verdict backed by receipts.

## Synthetic example

Load [receipts.ttl](references/receipts.ttl), validate it with [receipt-shapes.ttl](references/receipt-shapes.ttl), and run [evidence.rq](references/evidence.rq). The shape flags `incomplete` for its missing artifact. Its missing value also excludes it from this example's exact-match query. For other shape violations, filter the affected receipts before interpreting the query.

| Case | Verdict | Matching source IDs |
| --- | --- | --- |
| current | verified | current-pass |
| disputed | conflict | disputed-fail, disputed-pass |
| missing | unverified | — |

The `sibling-pass` receipt names a different task. The `stale-pass` receipt names an earlier artifact version. Both are well formed and the query excludes them. SHACL checks receipt structure. The originating evidence determines whether the recorded outcome is credible.
