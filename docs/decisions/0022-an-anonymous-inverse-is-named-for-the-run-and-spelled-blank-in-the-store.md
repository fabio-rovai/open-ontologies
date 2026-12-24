# 0022 · An anonymous inverse is named for the run and spelled blank in the store

- **Status**: implemented · `src/anonymous_inverse.rs`, `src/reason.rs` (`run_in_scope`,
  `asserted_digest`, `certificate_binds_to_store`), `src/truth_maintenance.rs` (`Ledger::record`,
  `Ledger::export_certificate`), `src/projection_entailment.rs` (`CertificateIndex`),
  `src/pack.rs`, `src/dlp.rs`, `src/reason_incremental.rs`, `src/graph.rs`
  (`triples_outside_matching`) · `tests/anonymous_inverse_test.rs`,
  `tests/dlp_boundary_test.rs`, `tests/reason_unwritable_predicate_test.rs`,
  `tests/incremental_anonymous_inverse_test.rs` · issues #512, #528, #559
- **Written**: 2026-12-23
- **Related**: decision 0001 (an inference is not an assertion), decision 0002 (an inference
  carries a certificate), the skolemised reading of blank nodes in `lean/OOCert/Triple.lean`,
  DECISION M4 in `isabelle/OO_Semantics.thy`

## The problem

An OWL 2 axiom says that the inverse of `:r` is a sub-property of `:t`:
`SubObjectPropertyOf(ObjectInverseOf(:r) :t)`. In RDF, the inverse becomes a blank node `_:x`
(`_:x owl:inverseOf :r . _:x rdfs:subPropertyOf :t`). Take the triple `:b :r :a`. Based on it, the
first conclusion is `:a _:x :b`. The second conclusion is `:a :t :b`. The first conclusion cannot
be a valid triple in RDF because the predicate is a blank node.

> The rules are given as universally quantified first-order implications over a ternary predicate
> T. This predicate represents a generalization of RDF triples in which bnodes and literals are
> allowed in all positions

OWL 2 Web Ontology Language Profiles, section 4.3.

The engine refused every conclusion with a blank node as its predicate. The engine counted each
one in `skipped_unserialisable` and did not use it as a premise. Therefore, the axiom concluded
nothing. Issue #512 listed these axioms in `onto_dlp_boundary` and instructed users to name the
inverse.

There were two ways to fix this. One was to carry such triples through the engine, the
certificate and the checkers. That would change the certificate format, three checkers and the
writer boundary that Aeneas translates into Lean (`boundary_core::writable_triple_bytes`). The
other was to give the blank node an IRI for the run.

The second was chosen.

## The rule

**A blank node on either side of an asserted `owl:inverseOf` triple is named for the run with a
Skolem IRI, and every term the run writes back is spelled with the store's blank node again.**

1. The following nodes get a name: a blank node that is the subject or the object of an asserted
   `owl:inverseOf` triple, and no other. The OWL 2 mapping writes `ObjectInverseOf( OP )` as
   `_:x owl:inverseOf T(OP)`, and it is the only property expression that becomes a blank node.
   `InverseObjectProperties( OPE1 OPE2 )` puts such a node in the object position. `prp-inv1`
   and `prp-inv2` read both positions as properties.
2. Chains, equivalent properties, domains, ranges, property characteristics, and an inverse of an
   inverse all work with no code of their own, because the node has its name wherever it stands.
3. In some graphs a blank node is used as a property without ever saying what it is the inverse
   of, as in `:q rdfs:subPropertyOf _:b`. This has no OWL 2 reading, so it is not given a name.
   The engine still refuses the conclusions that need it as a predicate and counts them in
   `skipped_unserialisable`.
4. Only the asserted triples are read. If a node is an inverse only because of a conclusion, it
   remains blank. The run concludes less, but never more than it would have if it had read all of
   the triples.
5. The name is a fixed prefix followed by the store's own label for the node. The prefix is
   located under the well-known genid path that RDF 1.1 reserves for Skolem IRIs. Because the name
   is solely based on the store, the same store will produce the same certificate bytes for every
   run. A blank node label never contains a slash, so these names cannot collide with the names
   that the projection check gives to a whole store.
6. In the case where the store already uses the IRI, the node stays blank. The run counts it as
   `left_blank_because_the_iri_is_in_use`. Two nodes can never be given the same name, as this
   would result in the nodes being merged.
7. The fixpoint and the certificate use the named copy. The named triples are in `asserted.tsv`.
   The named copy is cited in `derivations.tsv`. A new file, `skolem.tsv`, maps each name back to
   its blank node, one line per node. The format, the Lean, Isabelle and Rocq checkers, and the
   writer boundary are unchanged.
8. The store, the inference graph and the derivation ledger all keep the store's blank nodes. The
   conclusion about the node, such as `_:x rdfs:subPropertyOf :u`, is written with the blank
   node. The conclusion with the name as its predicate, such as `:a _:x :b`, is used as a premise
   and certified, but never written, because the store cannot hold it. The ledger records the
   step through the blank node as support. Therefore, retracting `:b :r :a` also withdraws
   `:a :t :b`.
9. A reader who holds the store can still recompute the certificate digest. `asserted_digest`
   names the store's anonymous inverses in the same way the run does. `certificate_binds_to_store` names
   them only when `skolem.tsv` is present. For example, a certificate from `reason --rules`, or
   one that was written before this change, is compared as before. The certificate index reads
   `skolem.tsv` and gives the triples back with the blank nodes. So projection checks and closure
   diffs compare like with like.
10. `reason --rules` and the Python engine do not change. A supplied rule table can name a blank
    node as a constant. Renaming that node would change what the rule matches. The three-way
    differential runs the same engines on the same inputs as before. A supplied table still
    cannot step through an anonymous inverse.

| | Spelled in the store | Spelled in the certificate | Written to the store |
| --- | --- | --- | --- |
| the axiom | `_:x owl:inverseOf :r` | `<…/genid/inverse/x> owl:inverseOf :r` | asserted |
| a conclusion about the node | `_:x rdfs:subPropertyOf :u` | `<…/genid/inverse/x> rdfs:subPropertyOf :u` | yes |
| the step through the node | `:a _:x :b` | `:a <…/genid/inverse/x> :b` | never |
| what follows from it | `:a :t :b` | `:a :t :b` | yes |

`<…/genid/inverse/x>` is `<https://open-ontologies.org/.well-known/genid/inverse/x>`.

## What it rests on

RDF 1.1 Concepts, section 3.5, permits a system to replace blank nodes with new Skolem IRIs. This
does not appreciably change the meaning of the graph, provided that the new IRIs do not appear
anywhere else. The well-known path for Skolem IRIs is the genid path, and the engine uses it.

> In situations where stronger identification is needed, systems MAY systematically replace some
> or all of the blank nodes in an RDF graph with IRIs. Systems wishing to do this SHOULD mint a
> new, globally unique IRI (a Skolem IRI) for each blank node so replaced. This transformation does
> not appreciably change the meaning of an RDF graph, provided that the Skolem IRIs do not occur
> anywhere else. [...] Systems may wish to mint Skolem IRIs in such a way that they can recognize
> the IRIs as having been introduced solely to replace blank nodes. This allows a system to map
> IRIs back to blank nodes if needed. Systems that want Skolem IRIs to be recognizable outside of
> the system boundaries SHOULD use a well-known IRI [RFC5785] with the registered name genid.

RDF 1.1 Concepts and Abstract Syntax, section 3.5, "Replacing Blank Nodes with IRIs".

RDF 1.1 Semantics, section 6, states the properties of skolemization. This section is marked as
informative, and Appendix C proves them for simple entailment only.

> Skolemization (Informative)
>
> This section is non-normative. [...]
>
> - sk(G) simply entails G (since sk(G) is an instance of G.)
> - G does not simply entail sk(G) (since sk(G) contains IRIs not in G.)
> - For any graph H, if sk(G) simply entails H then there is a graph H' such that G entails H' and
>   H=sk(H') .
> - For any graph H which does not contain any of the "new" IRIs introduced into sk(G), sk(G)
>   simply entails H if and only if G simply entails H.

RDF 1.1 Semantics, section 6. Appendix C proves the third and fourth properties from the
interpolation lemma, "G simply entails a graph E if and only if a subgraph of G is an instance of
E".

The third property covers a conclusion that mentions a Skolem IRI: what the skolemised graph
entails, the original graph entails with the blank nodes put back in place.

The W3C result does not cover this change on its own. The appendix proves it from the
interpolation lemma, which is about simple entailment only. It says nothing about RDFS, OWL 2 RL
or the OWL 2 RDF-Based Semantics. The engine's conclusions are about those.

The change is based on a renaming argument about the semantics of the checker. It is not
machine-checked. The argument is written here. In the Lean checker, an interpretation gives a
meaning to every term through one map (`Interp.ι` in `lean/OOCert/Semantics.lean`). The
conditions only mention the vocabulary terms. The list conditions read the graph's syntax.

Take a model of the store's graph and give each minted IRI the meaning of its blank node. This is a
model of the named graph. The soundness theorem (`OOCert.certificate_sound`) states that this model
satisfies each certified conclusion, so the original model satisfies the same conclusion with the
blank node put back. This works only if each new IRI appears nowhere else in the graph and is not an
RDF or OWL vocabulary term. The check for an IRI already in use gives the first. The reserved
prefix gives the second.

The argument reads blank nodes the way the checkers do. Each blank node is a constant within one
certificate. The step from that reading to RDF's reading is a step that the project has already
stated. This change does not add anything to that step.

Only the Lean semantics was checked line by line. Isabelle keeps separate maps for IRIs and blank
nodes, and Rocq keeps one map for every term. The argument has the same shape there and was not
written out.

## What it costs

`inferred_count` and `final_triples` still count the closure, so they include the conclusions
with a name as their predicate, which are never written. A run says how many under
`anonymous_inverse_properties`, so `inferred_count` can be larger than the number of triples
written.

The certificate gains one file, `skolem.tsv`, and a pack carries it.

## The incremental path

Since issue #559 the incremental reasoner, `onto_reason_incremental`, names the same blank nodes
as `onto_reason`, with the same function, `AnonymousInverses::of`. One node has one name on both
paths. A conclusion whose predicate is a name is a premise for the rest of the run and is not
written to the store.

When support is not recorded, the path is able to find the names without reading the whole store
(`AnonymousInverses::of_store`). It asks for the `owl:inverseOf` triples and for any triple that
already uses one of the names. A test checks this on ten different stores, and the names are the
same as if it read every triple.

We timed it. The store is 2 million triples, with one anonymous inverse, in a release build.
Reading every triple took 1.35 seconds. The lookup brings a run down to less than a millisecond. A
full `onto_reason` run on the same store takes 3.8 seconds.

Support is recorded in the store's spelling, with the blank node, as `onto_reason` records it. So
withdrawing `:b :r :a` with the `removed` argument also withdraws `:a :t :b`, which followed from
it through the inverse.

The incremental path joins new triples with the closure in the store. The store never holds a
step whose predicate is a name. That doesn't matter for most of the rules here. Every rule except
`prp-trp` has one instance premise, so it only needs the steps from the same run.

`prp-trp` joins a new edge with the old edges of the same property. If a named node is declared
transitive, the old edges are not in the store. The path refuses the store and says to run
`onto_reason`. It already refused any store with a property chain or an identity.

The transitive join used to write the term into the query text. A blank node written into a
SPARQL query is a variable, so a blank node joined with every edge of the property. The term is
now bound to the query as the node it is. This was wrong before #559.

A test compares each incremental run with a full `onto_reason` run over the same final store. It
covers eight different ontologies with an anonymous inverse and two deltas for each. It runs with
and without recorded support, and fails on any difference.

## What this does not claim

The renaming step is a paper argument that is not machine checked. The W3C skolemization lemma
holds only for simple entailment, and this change does not rest on it.
