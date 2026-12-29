# OWL 2 DL Reasoning

Native Rust tableaux reasoner for OWL 2 DL. No JVM is required.

The logic is SROIQ(D), the description logic of OWL 2 DL: ALC with transitive
roles, role hierarchies, inverse roles, nominals and qualified number
restrictions, with property chains, reflexive, irreflexive and asymmetric
roles, disjoint roles and self restrictions, and datatypes. A `owl:oneOf` over individuals and
an object `owl:hasValue` are read as nominals, and so are `owl:sameAs`,
`owl:differentFrom` and `owl:AllDifferent` on named individuals. The tableau
reads `owl:hasSelf`, reflexive, irreflexive, and asymmetric
properties, as well as disjoint object properties, negative object property
assertions and property chains. The rules of Horrocks, Kutz and Sattler (KR 2006) are used to reason
about these constructs. It also reads data properties and the datatypes and
facets of the OWL 2 datatype map, a data `owl:hasValue` and a data `owl:oneOf`
included, with each data value a node of its own (Horrocks and Sattler, IJCAI
2001). The `xsd:pattern` and `rdf:langRange` facets are read with automata
over character sets, exactly where HermiT reads them as XML Schema 1.1 and
RFC 4647 do. A string datatype defined by a pattern, a pattern construct
HermiT reads another way, a pattern past the automaton allowance, a language
range of more than one sub-tag, a pattern or language range beside the whole
of `rdf:PlainLiteral`, and an `rdf:XMLLiteral` constant are read approximately
and listed in `constructs_not_modelled`. It applies `owl:hasKey` to named
individuals, for a key on a named class, its complement or `owl:Thing` over
simple object properties and data properties. A key on a class expression, on
a non-simple property or on `owl:topObjectProperty` is listed in
`constructs_not_modelled`. No model certificate is written when
an axiom uses a nominal, a self restriction, disjoint properties, a property
chain, a data range or a data value, because the Lean model has none of them,
and no model of the individuals is written when the ontology has a key. A
refutation still is, and when none is found its reason says how many keys were
left out. Reading a nominal as a
plain class is weaker, so a clash found under that reading still holds. The
measurements of the engine before nominals are in
[benchmark/reasoner/regressions/README.md](../benchmark/reasoner/regressions/README.md).

An `owl-dl` report lists constructs it does not model in
`constructs_not_modelled`. If the search finds no clash while that list is
non-empty, the whole-graph `consistent` value is `null`: the search only
established that no clash was found in the weaker axiom set it handled. A
proved clash still returns `false`. Check `complete` and
`constructs_not_modelled` alongside `consistent` before treating a positive
result as a statement about the whole ontology.

Every `owl-dl` report has a section named `owl2_dl`. This section says if the
graph is inside OWL 2 DL. If there are violations, it says what restriction is
broken, the section of the OWL 2 Structural Specification, and the entities.
When the graph is outside OWL 2 DL, `complete` is false, and instead of a
`consistent` value of `true` the report returns `null`. If a clash is proved,
it still returns `false`.

If the only problems are missing declarations, or a blank-node restriction
without its `rdf:type owl:Restriction` triple, the reasoner reads the missing
typing from how each entity is used. Each added triple is listed in
`inferred_declarations`, the tableau runs on that reading in memory, and the
added triples are never written to the store. If an entity's use does not
settle its kind, nothing is inferred and the answer is withheld as before.

| DL Feature | Symbol | OWL Construct |
| ---------- | ------ | ------------- |
| Atomic negation | not A | complementOf |
| Conjunction | C and D | intersectionOf |
| Disjunction | C or D | unionOf |
| Existential | exists R.C | someValuesFrom |
| Universal | forall R.C | allValuesFrom |
| Min cardinality | >=n R.C | minQualifiedCardinality |
| Max cardinality | <=n R.C | maxQualifiedCardinality |
| Role hierarchy | R subprop S | subPropertyOf |
| Transitive roles | Trans(R) | TransitiveProperty |
| Inverse roles | R inverse | inverseOf |
| Symmetric roles | Sym(R) | SymmetricProperty |
| Universal role | U | topObjectProperty |
| Empty roles | ⊥ | bottomObjectProperty, bottomDataProperty |
| Functional | Fun(R) | FunctionalProperty |
| ABox reasoning | a:C | NamedIndividual |
| Nominals | {a} | oneOf over individuals |
| Nominal in a restriction | exists R.{a} | object hasValue |
| Datatypes | d | The OWL 2 datatype map and its facets, data oneOf, data hasValue |

## Agent-Based Parallel Classification

1. **Satisfiability Agent** — Tests each class in parallel using rayon
2. **Subsumption Agent** — Pairwise subsumption tests, pruned by told-subsumer closure
3. **Explanation Agent** — Traces clash derivations for unsatisfiable classes
4. **ABox Agent** — Individual consistency and type inference

| Reasoner | Language | JVM | Parallel | Logic |
| -------- | -------- | --- | -------- | ----- |
| **Open Ontologies** | Rust | No | Yes (rayon) | SROIQ(D) |
| HermiT | Java | Yes | No | SROIQ(D) |
| Pellet | Java | Yes | No | SROIQ(D) |

## Reasoning Profiles

| Profile | What it does |
| ------- | ------------ |
| `rdfs` | Subclass closure, domain/range inference. 6 of the 37 rules |
| `owl-rl` | + transitive/symmetric/inverse, property chains, sameAs, functional properties, keys, equivalentClass. 24 of the 37 |
| `owl-rl-ext` | + someValuesFrom, allValuesFrom, hasValue, intersectionOf, unionOf, a qualified maximum cardinality of one. All 37 |
| `owl-dl` | SROIQ(D) tableaux: satisfiability, classification, ABox reasoning, nominals, self restrictions, reflexive, irreflexive and asymmetric properties, disjoint properties, negative assertions, property chains, data properties and datatypes, keys. The graph is checked against OWL 2 DL first. |
| `owl-dl-sabrina` | The same task as `owl-dl`, answered by [SABRINA](https://github.com/TheHugoHypothesis/sabrina-reasoner): consistency, unsatisfiable classes and the class hierarchy. |

### SABRINA as an alternative reasoner

The `owl-dl-sabrina` profile uses SABRINA instead of the built-in tableau.
SABRINA is a separate OWL 2 DL reasoner written in Lean 4 by
[@TheHugoHypothesis](https://github.com/TheHugoHypothesis).

Download `sabrina-query` from the
[SABRINA releases page](https://github.com/TheHugoHypothesis/sabrina-reasoner/releases)
and put it on the `PATH`, or set `OO_SABRINA` to its path. Open Ontologies never
downloads it.

```sh
open-ontologies load ontology.ttl
open-ontologies reason --profile owl-dl-sabrina
```

SABRINA marks an answer as `lean_verified` when it has proved it. Open Ontologies
does not repeat that check, and reports an answer without the mark as undecided.
The run stops at the `classify_timeout_ms` ceiling, and is then undecided too.

Both reasoners were run on the 315 ontology files under 60 KB in this
repository, with SABRINA 1.5.1. A file counts as decided when the answer is
complete or a contradiction was proved. Both of them decided 137 and agreed on
all of those. SABRINA decided 33 that the tableau left open, and the tableau
decided 54 that SABRINA left open. Neither decided the other 91.

All of those 54 are SHACL files. SABRINA does not call an answer proved
when it could not map every triple, and `unmapped_triples` in the report says how
many were left. `ill_formed_literals` lists values outside their datatype.

## Durable derivation tracking

RDFS/OWL-RL materialisation can persist source evidence and rule instances with
`reason --track-derivations` (CLI or batch), or `track_derivations: true` on the
MCP reasoning tools. Tracking is disabled by default. Recorded dependencies
support explicit assertion withdrawal and proof export; ordinary SPARQL DELETE
does not automatically retract inferred triples.

Tracking has a substantial cost in reasoning time and storage. In the
maintainer's [PR #365 benchmark](https://github.com/fabio-rovai/open-ontologies/pull/365),
release builds on LUBM1 (100,866 input triples, RDFS) took 4.4 to 6.7 seconds
with tracking, compared with 0.41 seconds without it. The tracked store held
694,543 metadata quads, about 5.5 per data triple after materialisation; its
N-Quads dataset dump was about 328 MB for 126,760 data triples. These are
workload-specific measurements, not fixed overhead ratios or performance
guarantees. Rule applications and alternative supports determine ledger size.

A property chain (`prp-spo2`) has one instance per path and a key (`prp-key`)
has one per choice of shared values, so the count for one conclusion is a
product. A tracked run records the key in product form. It has one record for
each key property and each shared value, and one record that joins them. A
property chain is also recorded in product form. It gets one record per link
reached from a start, and one record per conclusion. The number of records is a
sum, not a product. Withdrawal keeps exactly what the full record kept.
`onto_provenance` and `onto_justify` still read every instance. They are refused
when one conclusion has more than 10,000 instances, and the error names the rule
and the conclusion. Decision 0023 gives the design
([#529](https://github.com/fabio-rovai/open-ontologies/issues/529)).

A tracked run rejects publication if a concurrent write changes its source
generation. Retry against the current dataset in that case. Untracked runs
retain the original snapshot materialisation behaviour, and updates on stores
without a ledger use Oxigraph's native SPARQL UPDATE executor.

## Tools

| Tool | Purpose |
| ---- | ------- |
| `onto_reason` | Run inference with selected profile |
| `onto_dlp_boundary` | Which of YOUR axioms the rule table can see. Run it BEFORE trusting a result |
| `onto_dl_explain` | Explain why a class is unsatisfiable (clash trace) |
| `onto_dl_check` | Check if one class is subsumed by another |

## Time budgets for `owl-dl`

An `owl-dl` run has two wall clocks. The phase budget bounds each of its five
phases (consistency, satisfiability, subsumption, ABox, explanation). The
ceiling bounds the whole run. `0` means no limit for either clock. Every
`owl-dl` report carries a `budget` block. It gives the values in force and
names the bound that actually stops the run.

| Setting | CLI flag (`reason`) | `[reasoner]` key in `config.toml` | Default |
| ------- | ------------------- | --------------------------------- | ------- |
| Phase budget | `--phase-timeout-ms` | `tableaux_test_timeout_ms` | 10000 |
| Ceiling | `--classify-timeout-ms` | `classify_timeout_ms` | 180000 |

The precedence is the flag, then the config file, then the default. No
environment variable sets either clock. One-shot CLI commands read
`<data-dir>/config.toml`, and the servers read the file given to `--config`.
Before #339, one-shot commands ignored `[reasoner]` and always reported the
defaults.

A running daemon fixes both clocks when it starts, from the `config.toml` in its
data directory. A proxied `reason` uses those values. A request cannot change
them, because the clocks are process-wide and the daemon serves every client.
For that reason, a `reason` that carries either flag is never proxied. If a
daemon is running, that command is refused. Pass `--no-connect` to run it
against the data directory's own store, or change `[reasoner]` and restart the
daemon.

## Which graphs a run reads

By default, all of them: the default graph and every named graph, flattened.
That is the right dataset for a store that holds one version of everything,
and the wrong one for a store that keeps several versions of an entity in
several named graphs, where the union is a state that held at no instant.

`reason` and `shacl` therefore take `--valid-at`, `--as-of` and
`--all-versions` (`valid_at`, `as_of`, `all_versions` over MCP). Over a store
that describes its named graphs with the temporal vocabulary
(`https://open-ontologies.org/temporal#`), a run that names none of them is
REFUSED rather than answered. A store that uses no temporal vocabulary is
unaffected.

A scoped run reads the in-scope named graphs plus the default graph and drops
any graph holding this engine's own materialised inferences. NO run over a
versioned store materialises, scoped or `--all-versions`: every graph it could
write to is in scope at every instant, so a conclusion written there becomes an
axiom of every snapshot. The CLI makes any run carrying a scope argument a dry
one; over MCP, pass `materialize: false`. Every report carries `scope`, naming
what was read. See [the temporal module](../src/temporal.rs) and issue #108.

## What the rule table cannot see, and the three reasons it cannot

A certificate from `onto_reason` is a sound proof about **the axioms the rules
read**. It says nothing about the ones no rule fires on. Both halves of that
sentence are true at once, which is why a green machine-checked certificate over
an ontology whose TBox is half invisible is misleading without being wrong.

`onto_dlp_boundary` is the report that closes the gap. It is the mirror of the
discipline `onto_rules_import` already applies on the way in: that tool refuses
a non-Horn SWRL or RIF construct by name and count, so nobody gets a certificate
over a rule set they did not write. This one says which of the axioms they DID
write the rule table never looked at.

**It separates four failures that a single "not covered" bucket would destroy.**
Two DIMENSIONS produce the first three: whether the axiom is Horn at all, and
whether this engine runs the rule for it. The fourth is about RDF, not about the
rules.

| bucket | what it means | what fixes it |
| ------ | ------------- | ------------- |
| `outside_the_fragment` | the axiom is not a Horn rule over triple patterns and no implementation makes it one. Disjunction in the consequent, existential in the head, cardinality restriction, negation in the antecedent | rewriting the ontology, or a different reasoner family |
| `inside_the_fragment_but_a_rule_is_not_implemented` | the axiom IS Horn and OWL 2 RL has a rule for it. This engine does not run that rule | a patch to `src/reason.rs`. Nothing about the ontology is wrong |
| `partially_inside_the_fragment` | part of it splits off soundly and is seen. `A ⊑ B ⊓ Out` keeps `A ⊑ B`; `A ≡ ∃r.B` keeps the direction `cls-svf1` evaluates | depends on which half you needed |
| `inside_the_fragment_but_a_property_is_a_blank_node` | the axiom IS Horn and this engine runs its rules, but a property in it is a blank node the run does not name: one that is the inverse of nothing, as in `:q rdfs:subPropertyOf [ ]`, or an inverse whose reserved IRI the store already uses. Each row names the rules that need that node as a predicate | naming the property in the ontology. Nothing about the engine is missing a rule |
| `inside_the_fragment_through_an_anonymous_inverse` | NOT a failure. The axiom uses an inverse property expression, as in `[ owl:inverseOf :r ] rdfs:subPropertyOf :t`, and the run names the blank node for itself (decision 0022). Its rules fire and it counts as seen. Each row gives the IRI under `named_for_the_run_as` | nothing |

`not_fully_seen_by_the_rule_table` is the headline. It counts each axiom once
and also has one figure for each of the four causes. One axiom can have two
causes, so the four figures can add up to more than the headline. The four
causes are fixed in different places and are not merged.

The OWL 2 mapping writes an inverse property expression, `ObjectInverseOf(:r)`,
as a blank node with `owl:inverseOf`. Since
[#528](https://github.com/fabio-rovai/open-ontologies/issues/528) a reasoning run
gives each such node an IRI under a reserved genid path, reasons and certifies
over that copy, and writes back with the store's own blank node. A conclusion
with that IRI as its predicate is used as a premise and certified. It is never
written to the store. Decision
[0022](decisions/0022-an-anonymous-inverse-is-named-for-the-run-and-spelled-blank-in-the-store.md)
has the details.

What stays in the blank property bucket is a blank node used as a property that
is the inverse of nothing, which has no OWL 2 reading, and an inverse whose IRI
the store already uses. The engine refuses those and counts them in
`skipped_unserialisable`.

`owl:InverseFunctionalProperty` and `owl:maxCardinality` are two examples: both
are Horn, OWL 2 RL has `prp-ifp` and `cls-maxc2` for them, and this engine has
neither. Calling those "outside the fragment" would send someone rewriting an
ontology that is already fine.

The splitting asymmetry is not decoration. A conjunction splits in a CONSEQUENT
and does not split in an ANTECEDENT, because dropping a conjunct from a rule
body makes the rule fire **more** often, which is unsound rather than merely
weaker. A disjunction splits the other way round, in an antecedent.

The line the classifier draws is OWL 2 RL's class grammar (OWL 2 Profiles
section 4.3), because OWL 2 RL is the standardised descendant of Description
Logic Programs that this rule table targets. Where the abstract DLP line and the
OWL 2 RL line differ, the difference is named rather than smoothed over:
`owl:ReflexiveProperty` is a Horn clause (`⊤(x) → r(x,x)`) that OWL 2 RL
excludes as an axiom form, and it carries `horn_but_outside_owl2_rl` saying so.

### Where the figures come from

`78`, `37`, `14`, `3` and `24` are derived, not typed. `OWL2_RL_RULES` in
`src/dlp.rs` is the profile's 78 inference rules; `reason::RULES_EVALUATED` is
the 37 the fixpoint runs and `reason::CLASH_RULES_NOT_DETECTED` is the 3 that
conclude `false` and are not looked for, and the rest falls out.

Three tests hold it together. `the_evaluated_rule_list_is_the_rules_this_file_emits`
greps `src/reason.rs` for its own `emit` calls and fails if the constant and the
code disagree. `the_seventeen_false_concluding_rules_agree_with_the_engine`
checks the rules marked as concluding `false` against the independently written
list in `src/reason.rs`'s own comment — a list that said SIXTEEN until it was
checked against the W3C source. `the_rule_table_adds_up` checks the partition.

## Certified inference

Every profile except `owl-dl` can emit a derivation certificate
(`reason --certificate DIR`) that the checker in `lean/` verifies against a
machine-checked soundness theorem. What is proved, what is not, and how to run
it: [lean-certificates.md](lean-certificates.md).

The certificate directory also gets `scope.tsv`, the record of which graphs
`asserted.tsv` was built from. The Lean checker does not read it and cannot:
it verifies the derivations against the triples in front of it, and cannot ask
whether those triples are the graph anyone meant.
