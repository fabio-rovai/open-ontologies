# Ontology Lifecycle

Production ontologies change over time. Open Ontologies provides Terraform-style lifecycle management.

```mermaid
flowchart LR
    Plan["onto_plan"]
    Enforce["onto_enforce"]
    Apply["onto_apply"]
    Monitor["onto_monitor"]
    Drift["onto_drift"]

    Plan -->|"risk score"| Enforce
    Enforce -->|"compliance"| Apply
    Apply -->|"safe / migrate"| Monitor
    Monitor -->|"watchers"| Drift
    Drift -->|"velocity"| Plan
```

## Plan

Diffs current vs proposed ontology. Reports added/removed classes, properties
and **individuals**, the triple-level delta, blast radius, and a risk score
(`low`/`medium`/`high`). A lock (`onto_lock`) covers the locked IRI and the
statements it is the subject of. A locked IRI that the change removes is listed
under `locked_violations`. A locked IRI that the change keeps but whose own
statements it alters (a different `rdfs:subClassOf` parent, a different
`rdfs:comment`) is listed under `locked_changes`, with the statements the change
removes and adds, and the risk is at least `medium`. `apply` refuses a plan with
either (see Apply).

`locked_changes` compares the statements whose subject is the locked IRI, in the
store and in the proposed graph. An IRI or literal object is compared exactly; a
blank-node object, such as a restriction hanging off a locked class, is compared
by the structure it heads, so restating the same restriction is no change and
changing its filler is one. Statements in which the locked IRI is only the
object or the predicate (`ex:B rdfs:subClassOf ex:A`, a restriction on another
class whose filler is `ex:A`) belong to other terms and are not covered, and
neither are conclusions in the inference graph. A locked IRI the change removes
is reported under `locked_violations` only, not a second time here.

The proposed Turtle is the complete desired state, as in Terraform: anything
absent from it is removed. The plan therefore reports instance data as well as
the TBox, because an apply deletes both — a removal of any kind is at least
`medium` risk, and `high` once other triples reference it.

Every plan is persisted in the state database and returned as a `plan_id`. Plans
therefore survive the process that computed them: `plan` and `apply` are
separate CLI invocations and separate MCP calls, and neither shares memory with
the other. The 100 most recent plans are retained.

### Conservativity: what the change means

Everything above is about SHAPE. A change that adds one `rdfs:domain` triple adds
no class, removes nothing, has a blast radius of zero and scores `low`, while
retyping every existing individual of that property. The `conservativity` block
reports whether the change alters any consequence over the names the store
already uses, with the rule and the premises the base lacked behind every row.

It is on by default since #196 and costs a fixpoint over both graphs; skip it with
`--no-conservativity` (CLI and `batch`) or `check_conservativity: false`
(`onto_plan`). When it is off the `conservativity` block is still there and reads
`ran: false` with the reason: a missing block and a clean block look the same to a
dashboard. It is never fatal; a check that cannot run leaves
`conservativity.skipped` set and the plan is still returned. The verdict is a WORD
rather than a boolean, and it is conservativity with respect to a Horn rule table
rather than in a description logic, which
[docs/modules-and-conservativity.md](modules-and-conservativity.md) states in
full.

### Logic: what the change breaks

Conservativity does not see a change that breaks the ontology. Adding
`Manager rdfs:subClassOf Person` and `Manager owl:disjointWith Agent`, where
every `Person` is an `Agent`, leaves `Manager` with no possible instance; adding
`Machine owl:disjointWith Person` and `alice a Machine`, where `alice` is a
`Person`, makes the ABox inconsistent. Both remove nothing and both used to score
`low` (#336). The `logic` block answers this, relative to the store, so a defect
the store already had is never charged to the change:

| field | meaning |
|---|---|
| `new_defects` | findings of the eight `defects` kinds in the proposed graph that the store did not have; `null` if the check could not run |
| `new_defects_by_severity`, `new_defect_findings` | the same, by severity, and listed (at most 50) |
| `abox_consistent` | the owl-dl tableaux on the proposed graph: `false` on a clash it found, `true` only when the search finished and the graph uses no construct the tableaux does not model, otherwise `null` |
| `abox_consistent_before` | the same question of the store, asked only when the proposed graph is inconsistent; `null` otherwise |
| `checked_by`, `reason` | what ran, and in words why each answer is what it is; `not_checked` when skipped |

A new `error` or `warning` defect, or an inconsistency the store was not proven to
have, sets `risk_score` to `high`, and `risk_reasons` says which. An `info`
finding is listed and does not move the score. The consistency half runs under
the `[reasoner]` budget (`tableaux_test_timeout_ms` per phase, under
`classify_timeout_ms`), and a run that exhausts it reports `null` with the reason,
never `true`. Skip the whole block with `--no-logic-check` or
`check_logic: false`.

The exit code of `plan` does not change with the verdict: it is 1 on an error and
0 otherwise, as it always was for a `high` score from removals. A pipeline gates
on `risk_score` or `logic`.

## Enforce

Design pattern checks. Built-in packs: `generic`, `boro` (IES4/BORO compliance), `value_partition` (disjointness), `hierarchy` and `ies4`. Custom SPARQL rules are supported, and a custom pack exists once a rule is stored under its name; any other pack name is refused rather than scored as a pass.

`generic` reports two structural faults at `error` severity, so `enforce` exits 1 on them: an `rdfs:subClassOf` cycle (OOPS! P06), and a superclass that is never declared as `owl:Class` or `rdfs:Class`. The cycle check merges classes joined by `owl:equivalentClass` first, so an equivalence, and the mutual subclass triples OWL-RL reasoning writes for it, is not a cycle. Its other rules (orphan classes, missing domain, range and label, competing patterns) are warnings and infos.

## Apply

Two modes: `safe` (write the delta) or `migrate` (same, plus
owl:equivalentClass/Property bridges for consumers).

Apply does not re-judge the plan. It applies a plan whatever its `risk_score` or
`logic` block said. It has two gates, and both are standing instructions rather
than opinions about the change: the monitor, and a lock on an IRI the plan
removes or whose own statements it changes. A plan that removes a locked IRI or
changes a statement a locked IRI is the subject of is refused with `ok: false`,
`locked_violations`, `locked_changes`, a message naming each IRI and statement,
and exit 1, whatever the mode; `force` overrides both gates and lists the locks
it overrode under `overrode_locks` (removals) and `overrode_locked_changes`
(changed statements). A
change that removes terms on purpose has always been applicable at `high`, and an
apply that began refusing on a field it never read would break the pipelines
built on it without a word.

Apply writes only the triples that differ, so an unchanged graph costs nothing
and a one-instance change touches one triple. `strategy` reports `delta`, or
`reload` when blank nodes are present anywhere in either graph: bnode labels are
store-local, so a set difference over them is meaningless and `DELETE DATA` /
`INSERT DATA` cannot carry them at all. Either way the store ends up holding the
proposed triples and no others. A `delta` deletes a triple from every graph that
holds it, named graphs and the inference graph included, and leaves one the
change keeps in the graph it is in. Neither touches the graph that records where
document facts came from. When `apply` takes out a fact that came from a
document, its source stays in the record, and `onto_documents_report` counts it
as removed until a later change puts the fact back in. A triple the store had
only inferred is inserted when the proposal states it.

Applies the most recent plan by default. Pass a `plan_id` (`--plan-id` on the
CLI, `plan_id` to `onto_apply`) to apply a specific one; an id that does not
match a stored plan is an error rather than a silent fall-back to the latest.

"Most recent" is scoped to whoever computed the plan: one MCP session, or the
CLI as a whole. A single state db is shared by every session in HTTP mode, so an
unscoped default would let one session apply changes another was still
reviewing. Naming a `plan_id` still reaches across deliberately, and the error
says so when plans exist but belong to someone else.

```bash
oo plan proposed.ttl                    # prints plan_id
oo apply safe --plan-id plan-0a1b2c3d…  # or just: oo apply safe
```

### Rename bridges

`migrate` pairs each removed term with a replacement using `DriftDetector`, the
same calibrated rename detector `onto_drift` uses, assigned one-to-one so no
addition can be declared the replacement for two different removals. Pairs below
a name/label similarity of 0.6 are declined.

`owl:equivalentClass` is a hard logical assertion, so a wrong bridge is worse
than a missing one. Every bridge is reported with its similarity score in
`bridges`, and every removal the matcher declined is named in
`unbridged_removals` — check both before trusting a migration.

## Monitor

SPARQL watchers with threshold alerts. Actions: `notify`, `block_next_apply`, `auto_rollback`, `log`.

A watcher's query is a `SELECT` that returns `?count`; a query with no rows counts as 0. A watcher that cannot run (a syntax error, no numeric `?count`, an unknown `check_type`) is listed under `errors` with the reason. It has not passed, and a `notify`, `log` or `auto_rollback` action does not fire. The status is then `error`, unless another watcher blocked or rolled back, and `open-ontologies monitor` exits 2 when it does not go through a daemon.

A `block_next_apply` watcher that cannot run blocks the next apply, as if it had passed its threshold: the status is `blocked` and the exit code is 1. To lift the block, add a corrected watcher with the same `id`, then run `monitor-clear`.

## Drift

Compares versions, detects renames via Jaro-Winkler similarity, computes drift velocity. Labels are compared within each language that both terms have, and the languages are averaged; terms with no language in common are compared by their closest pair of labels. Self-calibrating confidence via SQLite feedback loop.

## Lineage

Append-only audit trail of all lifecycle operations.

## Feedback

Lint and enforce learn from your decisions. Dismiss a warning 3 times and it's suppressed; accept it once and it sticks. Same self-calibrating pattern used by `align` and `drift`.
