# 0021 · A rule that concludes an identity assumes it at the one pair it proves

- **Status**: implemented · `src/reason.rs` (`prp-fp`, `cls-maxqc3`, `prp-key`),
  `src/reason_incremental.rs` (a functional property, a key or a qualified maximum of one handed to
  the full reasoner), the oo-cert, oo-horn and oo-refute checkers in `lean/OOCert/`, the second
  kernel in `isabelle/`, the third in `rocq/` · `tests/same_as_rules_test.rs` · issues #503, #505,
  #506
- **Written**: 2026-12-21
- **Related**: decision 0018 (conformance is not truth), decision 0020 (an identity carries every
  statement), DECISION M12 in `isabelle/OO_Semantics.thy`

## The problem

Three OWL 2 RL rules conclude that two things are the same from something other than an identity.
`prp-fp` does it from a functional property with two values, `cls-maxqc3` from a qualified maximum
cardinality of one with two fillers, and `prp-key` from two members of a class that agree on its
key. The engine ran none of them.

In the case of issues #505 and #506, the engine missed a contradiction: a functional property with
two values declared different, and the same through a qualified maximum cardinality of one. In the
case of issue #503, the engine missed an entailment: two members of a keyed class sharing the same
key value were not concluded the same.

The rules were out for a recorded reason. Table 5.9 of the RDF-Based Semantics states that a pair
is in `owl:sameAs` if and only if its two elements are equal. The Lean and Isabelle checkers
assumed the left-to-right half only (DECISION M12). The other half makes every element
`owl:sameAs` itself across the entire universe, and no rule needed it.

The table cell behind each of the three rules is a demonstration that two elements are equal. The
rule then writes an `owl:sameAs` triple. Going from the equality to the triple is the other half
of Table 5.9. A checker that assumes only the left-to-right half cannot prove these three rules.
The engine won't run a rule that the checkers can't prove, so the three stayed out.

## The rule

**A rule that concludes an identity assumes the other half of Table 5.9 at the one pair its own
table cell proves equal, and at no other pair.**

1. Each of the three rules has one condition in each checker that carries it. When the rule's own
   table cell proves a pair equal, that pair is in `owl:sameAs`. The cells are the
   `owl:FunctionalProperty` row of Table 5.13, the qualified maximum row of Table 5.6 and
   Table 5.14. The conditions are `Conditions.fp`, `Conditions.maxqc3` and `Model.key` in Lean,
   `c_fp` and `c_maxqc3` in Isabelle, and `C_fp` and `C_maxqc3` in Rocq. `prp-key` is a list rule
   and not a row of the built-in table, so Lean alone carries it.
2. No condition says an element is `owl:sameAs` itself. An interpretation where `owl:sameAs` holds
   no pair at all is still a model in Lean and in Isabelle, and both kernels prove it
   (`the_w3c_conditions_do_not_make_sameAs_reflexive`, `M3_refutes_sameAs`).
3. The Rocq kernel is different, and was before this change. It has read Table 5.9 as the whole
   if and only if since it was written (`C_sameAs` in `rocq/theories/Interp.v`). Its two new arms
   use only their own condition. A witness there has both rows firing while one element is not
   `owl:sameAs` itself (`the_two_new_conditions_do_not_make_sameAs_reflexive`), and the same
   theorem says that interpretation is not a model in Rocq's sense.
4. The assumption is sound because every OWL 2 RDF-Based interpretation satisfies the whole of
   Table 5.9 and each of the three cells, therefore it satisfies each condition. A rule proved
   sound over the larger class is sound under the specification.
5. The literal in `cls-maxqc3` is compared by spelling: `"1"^^xsd:nonNegativeInteger` fires the
   rule and `"1"^^xsd:integer` does not. That the literal denotes the number one is argued in a
   comment and is not formalised.
6. `prp-key` reads its key from the asserted triples and refuses an empty key. With no key
   property there is no way to tie two instances together, and the step would make every two
   members of the class the same.
7. The engine does not write `x owl:sameAs x`. The checkers accept this step because the W3C rule
   allows it.
8. `prp-fp` and `prp-key` run at `owl-rl`. `cls-maxqc3` runs at `owl-rl-ext`, with the other
   `cls-*` rules.
9. An identity one of the three derives is an identity like any other. If the graph also says the
   two are different, the reasoner reports the clash and writes a refutation, and `oo-refute`
   checks it.
10. The incremental reasoner does not evaluate the three rules. A store that declares a functional
    property, a key or a qualified maximum of one is handed over to the full reasoner.
11. A conclusion whose subject is a literal cannot be written. Two literal values of a functional
    data property give two refused conclusions, counted in `skipped_unserialisable`, and no clash.

## What it costs

Decision 0020 states that a graph that states no identity pays nothing for the equality rules. An
identity can now be derived. A graph where a functional property has two values for one subject
pays the replacement cost for that identity.

The rule table grows from 34 to 37 of OWL 2 RL's 78 rules. The built-in Horn table grows from 31
to 33 rows. The list rules grow from five to six. Three siblings are left out: `prp-ifp`,
`cls-maxc2` and `cls-maxqc4`. Each of these rules would require a separate condition and proof.

The Python engine cannot fire `cls-maxqc3`. Its store rewrites `"1"^^xsd:nonNegativeInteger` to
`"1"^^xsd:integer` when it loads a file, so the rule never sees the literal it needs.

## Since written

The Python engine now fires `cls-maxqc3` (#515). It loads a document through `AsWrittenStore`,
which keeps each literal as the document wrote it. The graph that the two engines are compared
on for this rule is `tests/fixtures/horn-coverage/cls-maxqc3.ttl`.
