# 0020 · An identity carries every statement, and the graph that states one pays for it

- **Status**: implemented · `src/reason.rs` (`eq-trans`, `eq-rep-s`, `eq-rep-p`, `eq-rep-o`),
  `src/reason_incremental.rs` (identity handed to the full reasoner), the oo-cert and oo-horn
  checkers in `lean/OOCert/`, the second kernel in `isabelle/`, the third in `rocq/` ·
  `tests/equality_rules_test.rs` · issue #454
- **Written**: 2026-12-04
- **Related**: decision 0002 (an inference carries a certificate), decision 0003 (a rule is data)

## The problem

`owl-rl` evaluated one of the five OWL 2 RL equality rules, `eq-sym`. The other four were a
recorded exclusion: `eq-ref` as trivia, and `eq-trans` with the `eq-rep-*` family because they are
quadratic in the size of an `owl:sameAs` clique and the corpus asserted no `owl:sameAs` at all, so
the cost was certain and the benefit nothing.

Issue #454 was a user's graph that asserted one. From `a sameAs c` and `c sameAs b` the closure
held the symmetric pairs and not `a sameAs b`. From `x a A`, `x sameAs y` and `y a B`, it held no
`y a A`, so an `owl:disjointWith` between `A` and `B` was never reported: the engine missed a
contradiction because it did not carry a statement across an identity.

## The rule

**An identity carries every statement about one name to the other, in each position, and the
cost of that is paid by the graph that states the identity and by no other graph.**

1. `eq-trans`, `eq-rep-s`, `eq-rep-p` and `eq-rep-o` run under `owl-rl` and `owl-rl-ext`. Each
   conclusion is a certificate line under its own W3C name, with its premises in the W3C order.
2. They need no new semantic condition. Every checker already reads `owl:sameAs` as identity of
   denotation (`OOCert.Conditions.same` in Lean, `c_sameAs_fwd` in Isabelle, `C_sameAs` in Rocq),
   which is what made `eq-sym` sound, and each of the four follows from it: equal denotations,
   then a rewrite of the other premise. Each checker carries a proof per rule.
3. Without an `owl:sameAs` triple the index the four rules read is empty and nothing runs. The
   quadratic cost is real and it is the identity's own: a clique of `k` names holding `n`
   statements becomes `k·n` statements, because that is what the identity means.
4. `eq-ref` stays out. It adds `x owl:sameAs x` for every term and nothing else, and no
   reflexive identity is concluded by the other four either.
5. The incremental reasoner does not evaluate identity a second way. A delta that states one, or a
   store that holds one, is handed to the full reasoner, so the two paths cannot compute different
   closures.
6. An RDF list is syntax and is read from the asserted graph. `eq-rep-o` puts `cell rdf:first b`
   in the closure beside the asserted `cell rdf:first a` whenever `a owl:sameAs b`, so a list read
   from the closure has cells with two members. The clash detector reads the list-shaped axioms
   (`cax-adc`, `prp-adp`, `eq-diff2`, `eq-diff3`: the list cells, `owl:members`,
   `owl:distinctMembers` and the node's type) from the asserted triples, and the facts it tests them
   against from the closure. Read from the closure, two equal members of an `owl:AllDifferent` read
   as the same member and the clash was lost; `tests/list_clash_rules_test.rs` pins both that case
   and a member replaced by its alias.

## What it costs

A reader of the old exclusion was told the corpus had no `owl:sameAs`, which stays true; what was
wrong was treating the corpus as the whole of the input. The rule table grows from 29 to 33 of OWL
2 RL's 78 rules, the built-in Horn table from 27 to 31 rows, and every place that states either
figure says so.
