import Std.Data.HashSet
import OOCert.Semantics

/-!
# Rules and the checker

A certificate is a list of steps. Each step names a rule, lists the premises
the engine used, and states the conclusion. `checkStep` re-derives the
conclusion from the premises by pattern alone: it checks that the premises
have the shape the rule requires, that each is asserted or was concluded by an
earlier step, and that the conclusion is the one the rule produces from them.
It does no search. That is what keeps it small and what makes
`certificate_sound` (in `Soundness.lean`) a short proof.

## Premise order is part of the contract

The engine writes premises in the order listed with each rule below, and the
checker matches on that order. A certificate with the right triples in the
wrong order is rejected, which is a false alarm and never a false pass.

| rule       | premises                                                        | conclusion       |
|------------|-----------------------------------------------------------------|------------------|
| rdfs2      | `s p o`, `p rdfs:domain c`                                      | `s rdf:type c`   |
| rdfs3      | `s p o`, `p rdfs:range c`                                       | `o rdf:type c`   |
| rdfs5      | `a sp b`, `b sp c`                                              | `a sp c`         |
| rdfs7      | `s p o`, `p sp q`                                               | `s q o`          |
| rdfs9      | `x rdf:type a`, `a sc b`                                        | `x rdf:type b`   |
| rdfs11     | `a sc b`, `b sc c`                                              | `a sc c`         |
| prp-trp    | `p rdf:type owl:TransitiveProperty`, `x p y`, `y p z`           | `x p z`          |
| prp-symp   | `p rdf:type owl:SymmetricProperty`, `x p y`                     | `y p x`          |
| prp-inv1   | `p owl:inverseOf q`, `x p y`                                    | `y q x`          |
| prp-inv2   | `p owl:inverseOf q`, `x q y`                                    | `y p x`          |
| prp-spo2   | `p owl:propertyChainAxiom l`, the list chain of `l` (at least one member), then the path `u₁ m₁ u₂`, `u₂ m₂ u₃`, …, `uₙ mₙ uₙ₊₁` along the members `m₁ … mₙ` | `u₁ p uₙ₊₁` |
| prp-fp     | `p rdf:type owl:FunctionalProperty`, `x p y1`, `x p y2`         | `y1 owl:sameAs y2` |
| prp-key    | `c owl:hasKey l`, the list chain of `l` (at least one member), then `x rdf:type c`, `x m₁ z₁`, …, `x mₙ zₙ`, then `y rdf:type c`, `y m₁ z₁`, …, `y mₙ zₙ` along the members `m₁ … mₙ`, with the same `zₖ` on both sides | `x owl:sameAs y` |
| eq-sym     | `a owl:sameAs b`                                                | `b owl:sameAs a` |
| eq-trans   | `x owl:sameAs y`, `y owl:sameAs z`                              | `x owl:sameAs z` |
| eq-rep-s   | `s owl:sameAs s2`, `s p o`                                      | `s2 p o`         |
| eq-rep-p   | `p owl:sameAs p2`, `s p o`                                      | `s p2 o`         |
| eq-rep-o   | `o owl:sameAs o2`, `s p o`                                      | `s p o2`         |
| scm-eqc1   | `a owl:equivalentClass b`                                       | `a sc b` or `b sc a` |
| scm-eqp1   | `a owl:equivalentProperty b`                                    | `a sp b` or `b sp a` |
| cls-svf1   | `r owl:onProperty p`, `r owl:someValuesFrom c`, `x p y`, `y rdf:type c` | `x rdf:type r` |
| cls-avf    | `r owl:onProperty p`, `r owl:allValuesFrom c`, `x rdf:type r`, `x p y` | `y rdf:type c` |
| cls-hv1    | `r owl:onProperty p`, `r owl:hasValue v`, `x rdf:type r`        | `x p v`          |
| cls-hv2    | `r owl:onProperty p`, `r owl:hasValue v`, `x p v`               | `x rdf:type r`   |
| cls-int1   | `c owl:intersectionOf l`, the list chain of `l` (at least one member), `x rdf:type m` for every member `m` | `x rdf:type c` |
| cls-int2   | `c owl:intersectionOf l`, the list chain of `l`, `x rdf:type c`  | `x rdf:type m` for one member `m` |
| cls-uni    | `c owl:unionOf l`, the list chain of `l`, `x rdf:type m` for one member `m` | `x rdf:type c` |
| cls-oo     | `c owl:oneOf l`, the list chain of `l`                           | `m rdf:type c` for one member `m` |
| cls-maxqc3 | `r owl:maxQualifiedCardinality "1"^^xsd:nonNegativeInteger`, `r owl:onProperty p`, `r owl:onClass c`, `u rdf:type r`, `u p y1`, `y1 rdf:type c`, `u p y2`, `y2 rdf:type c` | `y1 owl:sameAs y2` |
| scm-svf1   | `c1 svf y1`, `c1 onProperty p`, `c2 svf y2`, `c2 onProperty p`, `y1 sc y2` | `c1 sc c2`  |
| scm-svf2   | `c1 svf y`, `c1 onProperty p1`, `c2 svf y`, `c2 onProperty p2`, `p1 sp p2` | `c1 sc c2`  |
| scm-avf1   | `c1 avf y1`, `c1 onProperty p`, `c2 avf y2`, `c2 onProperty p`, `y1 sc y2` | `c1 sc c2`  |
| scm-avf2   | `c1 avf y`, `c1 onProperty p1`, `c2 avf y`, `c2 onProperty p2`, `p1 sp p2` | **`c2 sc c1`** |
| scm-dom1   | `p rdfs:domain c1`, `c1 sc c2`                                   | `p rdfs:domain c2` |
| scm-dom2   | `p2 rdfs:domain c`, `p1 sp p2`                                   | `p1 rdfs:domain c` |
| scm-rng1   | `p rdfs:range c1`, `c1 sc c2`                                    | `p rdfs:range c2`  |
| scm-rng2   | `p2 rdfs:range c`, `p1 sp p2`                                    | `p1 rdfs:range c`  |

`scm-avf2` is bold because its conclusion is the reverse of the other three
restriction-ordering rules, and a checker that got it the natural way round
would accept an unsound step. The W3C table reads
`T(?c2, rdfs:subClassOf, ?c1)`; see the `avf_sp` condition in
`Semantics.lean` and the refutation in `Witness.lean`.

The list chain is the sequence `l rdf:first m₁`, `l rdf:rest l₂`,
`l₂ rdf:first m₂`, `l₂ rdf:rest l₃`, … down to a node whose `rdf:rest` is
`rdf:nil`. The chain and the constructor triple must be asserted, not derived,
because `Model` reads lists off the asserted graph.

`cls-int1` rejects a list with no members. Over `rdf:nil` it would cite no
typing premise, so nothing would constrain its subject, and the step would type
any term at all, including a literal that occurs nowhere in the graph. OWL 2 RL
states the rule for a list `c1 ... cn` and the engine never wrote the step: it
records an intersection class only when its list has a member.
`checkStep_rejects_clsInt1_over_nil` in `Soundness.lean` states the refusal.
With that, no arm accepts a step over an empty list.

`prp-spo2` is the one list rule whose instance premises are as many as the list
is long and are joined to each other: the object of each path triple is the
subject of the next. The path triples may be asserted or derived; the axiom
triple and the chain must be asserted, as for the other five. It rejects a list
with no members for the reason `cls-int1` does. Over `rdf:nil` it would cite no
path triple, so its two ends would be named by the conclusion alone, and the
step would relate any term to itself by `p`.
`checkStep_rejects_prpSpo2_over_nil` in `Soundness.lean` states the refusal.

`prp-key` is the other list rule whose instance premises are as many as the
list is long, and it has two blocks of them. After the chain come the typing
`x rdf:type c` and one value triple `x mₖ zₖ` per member, then the typing
`y rdf:type c` and one value triple `y mₖ zₖ` per member. The two blocks walk
the same members in the same order, and at each position the two value triples
must have the SAME object, compared as terms: a step whose two sides disagree
at any position is rejected. The typings and the value triples may be asserted
or derived; the `owl:hasKey` triple and the chain must be asserted. It rejects a
list with no members for the reason `cls-int1` and `prp-spo2` do. Over `rdf:nil` it
would cite no value triple, so nothing would tie `x` to `y`, and the step would
identify any two members of the class.
`checkStep_rejects_prpKey_over_nil` in `Soundness.lean` states the refusal.

`cls-int2` and `cls-oo` license one conclusion per list member, so a
certificate carries one step per member, each repeating the constructor triple
and the chain. `cls-oo` has no premise beyond those two: an enumeration types
its members on schema alone.

`prp-fp`, `cls-maxqc3` and `prp-key` conclude an `owl:sameAs` triple, which no
arm did before 21 December 2026. None asks that the two terms it identifies be
different: with `y1` and `y2` the same term the step concludes
`y owl:sameAs y`, and `prp-key` with `x` and `y` the same term concludes
`x owl:sameAs x`, which is what the W3C rule licenses from those premises and
is sound, so the checker accepts it. That is not `eq-ref`, which concludes the
same triple from no premise about `y` at all and is still not a rule here.

`cls-maxqc3` matches its literal by spelling. The first premise's object must be
the term `V.one`, `"1"^^xsd:nonNegativeInteger` in canonical lexical form with
the datatype IRI written out; `"1"^^xsd:integer` and
`"0"^^xsd:nonNegativeInteger` are other terms and the step is rejected.
`Witness.lean` states both refusals.

`scm-eqc1` and `scm-eqp1` each license TWO conclusions from one premise, so a
certificate carries two steps under one rule id and the checker accepts either
conclusion. They used to emit the second under the ids `scm-eqc2` and `scm-eqp2`,
which name different W3C rules concluding in the opposite direction. Those names
are now free for the rules that own them.
-/
namespace OOCert

inductive Rule
  | rdfs2 | rdfs3 | rdfs5 | rdfs7 | rdfs9 | rdfs11
  | prpTrp | prpSymp | prpInv1 | prpInv2 | prpSpo2 | prpFp | prpKey | eqSym
  | eqTrans | eqRepS | eqRepP | eqRepO
  | scmEqc1 | scmEqp1
  | clsSvf1 | clsAvf | clsHv1 | clsHv2 | clsInt1 | clsInt2 | clsUni | clsOo
  | clsMaxqc3
  | scmSvf1 | scmSvf2 | scmAvf1 | scmAvf2
  | scmDom1 | scmDom2 | scmRng1 | scmRng2
deriving DecidableEq, Repr

def Rule.name : Rule → String
  | .rdfs2 => "rdfs2" | .rdfs3 => "rdfs3" | .rdfs5 => "rdfs5" | .rdfs7 => "rdfs7"
  | .rdfs9 => "rdfs9" | .rdfs11 => "rdfs11"
  | .prpTrp => "prp-trp" | .prpSymp => "prp-symp" | .prpInv1 => "prp-inv1"
  | .prpInv2 => "prp-inv2" | .prpSpo2 => "prp-spo2" | .prpFp => "prp-fp"
  | .prpKey => "prp-key" | .eqSym => "eq-sym"
  | .eqTrans => "eq-trans" | .eqRepS => "eq-rep-s"
  | .eqRepP => "eq-rep-p" | .eqRepO => "eq-rep-o"
  | .scmEqc1 => "scm-eqc1" | .scmEqp1 => "scm-eqp1"
  | .clsSvf1 => "cls-svf1" | .clsAvf => "cls-avf"
  | .clsHv1 => "cls-hv1" | .clsHv2 => "cls-hv2"
  | .clsInt1 => "cls-int1" | .clsInt2 => "cls-int2"
  | .clsUni => "cls-uni" | .clsOo => "cls-oo"
  | .clsMaxqc3 => "cls-maxqc3"
  | .scmSvf1 => "scm-svf1" | .scmSvf2 => "scm-svf2"
  | .scmAvf1 => "scm-avf1" | .scmAvf2 => "scm-avf2"
  | .scmDom1 => "scm-dom1" | .scmDom2 => "scm-dom2"
  | .scmRng1 => "scm-rng1" | .scmRng2 => "scm-rng2"

def Rule.all : List Rule :=
  [.rdfs2, .rdfs3, .rdfs5, .rdfs7, .rdfs9, .rdfs11,
   .prpTrp, .prpSymp, .prpInv1, .prpInv2, .prpSpo2, .prpFp, .prpKey, .eqSym,
   .eqTrans, .eqRepS, .eqRepP, .eqRepO,
   .scmEqc1, .scmEqp1,
   .clsSvf1, .clsAvf, .clsHv1, .clsHv2, .clsInt1, .clsInt2, .clsUni, .clsOo,
   .clsMaxqc3,
   .scmSvf1, .scmSvf2, .scmAvf1, .scmAvf2,
   .scmDom1, .scmDom2, .scmRng1, .scmRng2]

def Rule.ofName? (s : String) : Option Rule :=
  Rule.all.find? (fun r => r.name == s)

structure Step where
  rule : Rule
  premises : List Triple
  conclusion : Triple
deriving Repr

/-- Consume the list chain for node `l` from the front of `ps`, checking each
chain triple with `inG`. Returns the members and the premises left over. -/
def takeChain (inG : Triple → Bool) : Term → List Triple → Option (List Term × List Triple)
  | l, ps =>
    if l = V.nil then some ([], ps)
    else
      match ps with
      | ⟨l1, f, m⟩ :: ⟨l2, r, l'⟩ :: ps' =>
        if l1 = l ∧ f = V.first ∧ l2 = l ∧ r = V.rest ∧ inG ⟨l1, f, m⟩ ∧ inG ⟨l2, r, l'⟩ then
          match takeChain inG l' ps' with
          | some (ms, q) => some (m :: ms, q)
          | none => none
        else none
      | _ => none

/-- `ps` is exactly `x rdf:type m` for each `m` in `ms`, in order, each known. -/
def allTyped (x : Term) (k : Triple → Bool) : List Term → List Triple → Bool
  | [], [] => true
  | m :: ms, ⟨x', t, m'⟩ :: ps =>
      x' = x ∧ t = V.type ∧ m' = m ∧ k ⟨x', t, m'⟩ ∧ allTyped x k ms ps
  | _, _ => false

/-- `ps` is exactly the path `x m₁ u₂`, `u₂ m₂ u₃`, …, `uₙ mₙ y` along the
members `ms`, in order and each known: the first subject is `x`, each predicate
is the member at that position, each object is the next subject, and the last
object is `y`. Along no member there is no triple and the two ends coincide. -/
def chainPath (k : Triple → Bool) : List Term → Term → Term → List Triple → Bool
  | [], x, y, [] => decide (x = y)
  | m :: ms, x, y, ⟨u, q, v⟩ :: ps =>
      u = x ∧ q = m ∧ k ⟨u, q, v⟩ ∧ chainPath k ms v y ps
  | _, _, _, _ => false

/-- `qx` and `qy` are the two blocks of value triples of a key step, read side
by side. At each member `m` of `ms`, in order, `qx` has `x m z` and `qy` has
`y m z'`, each known, and `z'` is the same term as `z`. Neither block has a
triple more than the list has members. -/
def keyValues (k : Triple → Bool) (x y : Term) : List Term → List Triple → List Triple → Bool
  | [], [], [] => true
  | m :: ms, ⟨x', p1, z1⟩ :: qx, ⟨y', p2, z2⟩ :: qy =>
      x' = x ∧ p1 = m ∧ y' = y ∧ p2 = m ∧ z2 = z1 ∧ k ⟨x', p1, z1⟩ ∧ k ⟨y', p2, z2⟩ ∧
      keyValues k x y ms qx qy
  | _, _, _ => false

/-- `ps` is exactly the two sides of a key step over the members `ms`: the
typing `x rdf:type c`, one value triple of `x` per member, the typing
`y rdf:type c`, and one value triple of `y` per member, each known. The first
block of value triples is as long as the list, so where the second typing sits
is fixed by the list and not by the certificate, and `keyValues` reads the two
blocks against each other. -/
def keySides (k : Triple → Bool) (c : Term) (ms : List Term) (x y : Term) : List Triple → Bool
  | ⟨x', t1, c1⟩ :: q =>
      match q.drop ms.length with
      | ⟨y', t2, c2⟩ :: qy =>
          x' = x ∧ t1 = V.type ∧ c1 = c ∧ y' = y ∧ t2 = V.type ∧ c2 = c ∧
          k ⟨x', t1, c1⟩ ∧ k ⟨y', t2, c2⟩ ∧ keyValues k x y ms (q.take ms.length) qy
      | [] => false
  | [] => false

/-- Check one step. `inG` answers "asserted"; `derived` answers "concluded by
an earlier step". A premise may be either, except the list constructor and its
chain, which must be asserted. -/
def checkStep (inG derived : Triple → Bool) (st : Step) : Bool :=
  let k : Triple → Bool := fun t => inG t || derived t
  match st.rule, st.premises with
  | .rdfs2, [⟨s, p, o⟩, ⟨p', d, c⟩] =>
      p' = p ∧ d = V.domain ∧ k ⟨s, p, o⟩ ∧ k ⟨p', d, c⟩ ∧
      st.conclusion = ⟨s, V.type, c⟩
  | .rdfs3, [⟨s, p, o⟩, ⟨p', r, c⟩] =>
      p' = p ∧ r = V.range ∧ k ⟨s, p, o⟩ ∧ k ⟨p', r, c⟩ ∧
      st.conclusion = ⟨o, V.type, c⟩
  | .rdfs5, [⟨a, sp1, b⟩, ⟨b', sp2, c⟩] =>
      sp1 = V.subPropertyOf ∧ sp2 = V.subPropertyOf ∧ b' = b ∧
      k ⟨a, sp1, b⟩ ∧ k ⟨b', sp2, c⟩ ∧ st.conclusion = ⟨a, V.subPropertyOf, c⟩
  | .rdfs7, [⟨s, p, o⟩, ⟨p', sp, q⟩] =>
      p' = p ∧ sp = V.subPropertyOf ∧ k ⟨s, p, o⟩ ∧ k ⟨p', sp, q⟩ ∧
      st.conclusion = ⟨s, q, o⟩
  | .rdfs9, [⟨x, t, a⟩, ⟨a', sc, b⟩] =>
      t = V.type ∧ a' = a ∧ sc = V.subClassOf ∧ k ⟨x, t, a⟩ ∧ k ⟨a', sc, b⟩ ∧
      st.conclusion = ⟨x, V.type, b⟩
  | .rdfs11, [⟨a, sc1, b⟩, ⟨b', sc2, c⟩] =>
      sc1 = V.subClassOf ∧ sc2 = V.subClassOf ∧ b' = b ∧
      k ⟨a, sc1, b⟩ ∧ k ⟨b', sc2, c⟩ ∧ st.conclusion = ⟨a, V.subClassOf, c⟩
  | .prpTrp, [⟨p, t, tp⟩, ⟨x, p1, y⟩, ⟨y', p2, z⟩] =>
      t = V.type ∧ tp = V.transitiveProperty ∧ p1 = p ∧ p2 = p ∧ y' = y ∧
      k ⟨p, t, tp⟩ ∧ k ⟨x, p1, y⟩ ∧ k ⟨y', p2, z⟩ ∧ st.conclusion = ⟨x, p, z⟩
  | .prpSymp, [⟨p, t, sy⟩, ⟨x, p1, y⟩] =>
      t = V.type ∧ sy = V.symmetricProperty ∧ p1 = p ∧
      k ⟨p, t, sy⟩ ∧ k ⟨x, p1, y⟩ ∧ st.conclusion = ⟨y, p, x⟩
  | .prpInv1, [⟨p, io, q⟩, ⟨x, p1, y⟩] =>
      io = V.inverseOf ∧ p1 = p ∧ k ⟨p, io, q⟩ ∧ k ⟨x, p1, y⟩ ∧
      st.conclusion = ⟨y, q, x⟩
  | .prpInv2, [⟨p, io, q⟩, ⟨x, q1, y⟩] =>
      io = V.inverseOf ∧ q1 = q ∧ k ⟨p, io, q⟩ ∧ k ⟨x, q1, y⟩ ∧
      st.conclusion = ⟨y, p, x⟩
  -- At least one member, as in `cls-int1`: over `rdf:nil` no path triple would
  -- name the two ends, and the step would relate any term to itself.
  | .prpSpo2, ⟨p, pc, l⟩ :: ps =>
      decide (pc = V.propertyChainAxiom) && inG ⟨p, pc, l⟩ &&
      (match takeChain inG l ps with
       | some (ms, q) =>
           !ms.isEmpty && chainPath k ms st.conclusion.s st.conclusion.o q &&
           decide (st.conclusion.p = p)
       | none => false)
  -- The two values of a functional property, in the order the premises list
  -- them. Nothing asks that they be different terms.
  | .prpFp, [⟨p, t, fp⟩, ⟨x, p1, y1⟩, ⟨x', p2, y2⟩] =>
      t = V.type ∧ fp = V.functionalProperty ∧ p1 = p ∧ p2 = p ∧ x' = x ∧
      k ⟨p, t, fp⟩ ∧ k ⟨x, p1, y1⟩ ∧ k ⟨x', p2, y2⟩ ∧
      st.conclusion = ⟨y1, V.sameAs, y2⟩
  -- At least one member, as in `cls-int1` and `prp-spo2`: over `rdf:nil` no
  -- value triple would tie the two subjects, and the step would identify any
  -- two members of the class. The two subjects are the conclusion's ends.
  | .prpKey, ⟨c, hk, l⟩ :: ps =>
      decide (hk = V.hasKey) && inG ⟨c, hk, l⟩ &&
      (match takeChain inG l ps with
       | some (ms, q) =>
           !ms.isEmpty && keySides k c ms st.conclusion.s st.conclusion.o q &&
           decide (st.conclusion.p = V.sameAs)
       | none => false)
  | .eqSym, [⟨a, sa, b⟩] =>
      sa = V.sameAs ∧ k ⟨a, sa, b⟩ ∧ st.conclusion = ⟨b, V.sameAs, a⟩
  | .eqTrans, [⟨x, sa1, y⟩, ⟨y', sa2, z⟩] =>
      sa1 = V.sameAs ∧ sa2 = V.sameAs ∧ y' = y ∧
      k ⟨x, sa1, y⟩ ∧ k ⟨y', sa2, z⟩ ∧ st.conclusion = ⟨x, V.sameAs, z⟩
  -- The three replacement rules: the sameAs premise comes first, the triple it
  -- rewrites second, and the join is on the position being replaced.
  | .eqRepS, [⟨s, sa, s2⟩, ⟨s', p, o⟩] =>
      sa = V.sameAs ∧ s' = s ∧ k ⟨s, sa, s2⟩ ∧ k ⟨s', p, o⟩ ∧
      st.conclusion = ⟨s2, p, o⟩
  | .eqRepP, [⟨p, sa, p2⟩, ⟨s, p', o⟩] =>
      sa = V.sameAs ∧ p' = p ∧ k ⟨p, sa, p2⟩ ∧ k ⟨s, p', o⟩ ∧
      st.conclusion = ⟨s, p2, o⟩
  | .eqRepO, [⟨o, sa, o2⟩, ⟨s, p, o'⟩] =>
      sa = V.sameAs ∧ o' = o ∧ k ⟨o, sa, o2⟩ ∧ k ⟨s, p, o'⟩ ∧
      st.conclusion = ⟨s, p, o2⟩
  | .scmEqc1, [⟨a, e, b⟩] =>
      e = V.equivalentClass ∧ k ⟨a, e, b⟩ ∧
      (st.conclusion = ⟨a, V.subClassOf, b⟩ ∨ st.conclusion = ⟨b, V.subClassOf, a⟩)
  | .scmEqp1, [⟨a, e, b⟩] =>
      e = V.equivalentProperty ∧ k ⟨a, e, b⟩ ∧
      (st.conclusion = ⟨a, V.subPropertyOf, b⟩ ∨ st.conclusion = ⟨b, V.subPropertyOf, a⟩)
  | .clsSvf1, [⟨r, op, p⟩, ⟨r', sv, c⟩, ⟨x, p1, y⟩, ⟨y', t, c'⟩] =>
      op = V.onProperty ∧ sv = V.someValuesFrom ∧ r' = r ∧ p1 = p ∧ y' = y ∧
      t = V.type ∧ c' = c ∧
      k ⟨r, op, p⟩ ∧ k ⟨r', sv, c⟩ ∧ k ⟨x, p1, y⟩ ∧ k ⟨y', t, c'⟩ ∧
      st.conclusion = ⟨x, V.type, r⟩
  | .clsAvf, [⟨r, op, p⟩, ⟨r', av, c⟩, ⟨x, t, r''⟩, ⟨x', p1, y⟩] =>
      op = V.onProperty ∧ av = V.allValuesFrom ∧ r' = r ∧ t = V.type ∧ r'' = r ∧
      x' = x ∧ p1 = p ∧
      k ⟨r, op, p⟩ ∧ k ⟨r', av, c⟩ ∧ k ⟨x, t, r''⟩ ∧ k ⟨x', p1, y⟩ ∧
      st.conclusion = ⟨y, V.type, c⟩
  | .clsHv1, [⟨r, op, p⟩, ⟨r', hv, v⟩, ⟨x, t, r''⟩] =>
      op = V.onProperty ∧ hv = V.hasValue ∧ r' = r ∧ t = V.type ∧ r'' = r ∧
      k ⟨r, op, p⟩ ∧ k ⟨r', hv, v⟩ ∧ k ⟨x, t, r''⟩ ∧
      st.conclusion = ⟨x, p, v⟩
  | .clsHv2, [⟨r, op, p⟩, ⟨r', hv, v⟩, ⟨x, p1, v'⟩] =>
      op = V.onProperty ∧ hv = V.hasValue ∧ r' = r ∧ p1 = p ∧ v' = v ∧
      k ⟨r, op, p⟩ ∧ k ⟨r', hv, v⟩ ∧ k ⟨x, p1, v'⟩ ∧
      st.conclusion = ⟨x, V.type, r⟩
  -- At least one member: over `rdf:nil` no premise would constrain the subject.
  | .clsInt1, ⟨c, io, l⟩ :: ps =>
      decide (io = V.intersectionOf) && inG ⟨c, io, l⟩ &&
      (match takeChain inG l ps with
       | some (ms, q) =>
           !ms.isEmpty && allTyped st.conclusion.s k ms q &&
           decide (st.conclusion.p = V.type ∧ st.conclusion.o = c)
       | none => false)
  | .clsInt2, ⟨c, io, l⟩ :: ps =>
      decide (io = V.intersectionOf) && inG ⟨c, io, l⟩ &&
      (match takeChain inG l ps with
       | some (ms, [⟨x, t, c'⟩]) =>
           decide (t = V.type ∧ c' = c ∧ k ⟨x, t, c'⟩ ∧
             st.conclusion.s = x ∧ st.conclusion.p = V.type ∧ st.conclusion.o ∈ ms)
       | _ => false)
  | .clsUni, ⟨c, uo, l⟩ :: ps =>
      decide (uo = V.unionOf) && inG ⟨c, uo, l⟩ &&
      (match takeChain inG l ps with
       | some (ms, [⟨x, t, m⟩]) =>
           decide (t = V.type ∧ m ∈ ms ∧ k ⟨x, t, m⟩ ∧ st.conclusion = ⟨x, V.type, c⟩)
       | _ => false)
  | .clsOo, ⟨c, oo, l⟩ :: ps =>
      decide (oo = V.oneOf) && inG ⟨c, oo, l⟩ &&
      (match takeChain inG l ps with
       | some (ms, []) =>
           decide (st.conclusion.s ∈ ms ∧ st.conclusion.p = V.type ∧ st.conclusion.o = c)
       | _ => false)
  -- The literal is one term, matched by spelling: only the canonical form of
  -- one as an xsd:nonNegativeInteger passes, and no other cardinality is read.
  | .clsMaxqc3, [⟨r, mq, n⟩, ⟨ra, op, p⟩, ⟨rb, oc, c⟩, ⟨u, t1, rc⟩, ⟨ua, p1, y1⟩,
      ⟨y1a, t2, ca⟩, ⟨ub, p2, y2⟩, ⟨y2a, t3, cb⟩] =>
      mq = V.maxQualifiedCardinality ∧ n = V.one ∧ op = V.onProperty ∧ ra = r ∧
      oc = V.onClass ∧ rb = r ∧ t1 = V.type ∧ rc = r ∧ ua = u ∧ p1 = p ∧
      y1a = y1 ∧ t2 = V.type ∧ ca = c ∧ ub = u ∧ p2 = p ∧
      y2a = y2 ∧ t3 = V.type ∧ cb = c ∧
      k ⟨r, mq, n⟩ ∧ k ⟨ra, op, p⟩ ∧ k ⟨rb, oc, c⟩ ∧ k ⟨u, t1, rc⟩ ∧ k ⟨ua, p1, y1⟩ ∧
      k ⟨y1a, t2, ca⟩ ∧ k ⟨ub, p2, y2⟩ ∧ k ⟨y2a, t3, cb⟩ ∧
      st.conclusion = ⟨y1, V.sameAs, y2⟩
  | .scmSvf1, [⟨c1, sv1, y1⟩, ⟨c1a, op1, p⟩, ⟨c2, sv2, y2⟩, ⟨c2a, op2, pa⟩, ⟨y1a, sc, y2a⟩] =>
      sv1 = V.someValuesFrom ∧ op1 = V.onProperty ∧ c1a = c1 ∧
      sv2 = V.someValuesFrom ∧ op2 = V.onProperty ∧ c2a = c2 ∧ pa = p ∧
      sc = V.subClassOf ∧ y1a = y1 ∧ y2a = y2 ∧
      k ⟨c1, sv1, y1⟩ ∧ k ⟨c1a, op1, p⟩ ∧ k ⟨c2, sv2, y2⟩ ∧ k ⟨c2a, op2, pa⟩ ∧
      k ⟨y1a, sc, y2a⟩ ∧
      st.conclusion = ⟨c1, V.subClassOf, c2⟩
  | .scmSvf2, [⟨c1, sv1, y⟩, ⟨c1a, op1, p1⟩, ⟨c2, sv2, ya⟩, ⟨c2a, op2, p2⟩, ⟨p1a, sp, p2a⟩] =>
      sv1 = V.someValuesFrom ∧ op1 = V.onProperty ∧ c1a = c1 ∧
      sv2 = V.someValuesFrom ∧ op2 = V.onProperty ∧ c2a = c2 ∧ ya = y ∧
      sp = V.subPropertyOf ∧ p1a = p1 ∧ p2a = p2 ∧
      k ⟨c1, sv1, y⟩ ∧ k ⟨c1a, op1, p1⟩ ∧ k ⟨c2, sv2, ya⟩ ∧ k ⟨c2a, op2, p2⟩ ∧
      k ⟨p1a, sp, p2a⟩ ∧
      st.conclusion = ⟨c1, V.subClassOf, c2⟩
  | .scmAvf1, [⟨c1, av1, y1⟩, ⟨c1a, op1, p⟩, ⟨c2, av2, y2⟩, ⟨c2a, op2, pa⟩, ⟨y1a, sc, y2a⟩] =>
      av1 = V.allValuesFrom ∧ op1 = V.onProperty ∧ c1a = c1 ∧
      av2 = V.allValuesFrom ∧ op2 = V.onProperty ∧ c2a = c2 ∧ pa = p ∧
      sc = V.subClassOf ∧ y1a = y1 ∧ y2a = y2 ∧
      k ⟨c1, av1, y1⟩ ∧ k ⟨c1a, op1, p⟩ ∧ k ⟨c2, av2, y2⟩ ∧ k ⟨c2a, op2, pa⟩ ∧
      k ⟨y1a, sc, y2a⟩ ∧
      st.conclusion = ⟨c1, V.subClassOf, c2⟩
  -- scm-avf2 concludes `c2 subClassOf c1`. The other three restriction-ordering
  -- arms conclude `c1 subClassOf c2`, and writing this one the same way would
  -- make the checker accept a step no model supports.
  | .scmAvf2, [⟨c1, av1, y⟩, ⟨c1a, op1, p1⟩, ⟨c2, av2, ya⟩, ⟨c2a, op2, p2⟩, ⟨p1a, sp, p2a⟩] =>
      av1 = V.allValuesFrom ∧ op1 = V.onProperty ∧ c1a = c1 ∧
      av2 = V.allValuesFrom ∧ op2 = V.onProperty ∧ c2a = c2 ∧ ya = y ∧
      sp = V.subPropertyOf ∧ p1a = p1 ∧ p2a = p2 ∧
      k ⟨c1, av1, y⟩ ∧ k ⟨c1a, op1, p1⟩ ∧ k ⟨c2, av2, ya⟩ ∧ k ⟨c2a, op2, p2⟩ ∧
      k ⟨p1a, sp, p2a⟩ ∧
      st.conclusion = ⟨c2, V.subClassOf, c1⟩
  | .scmDom1, [⟨p, d, c1⟩, ⟨c1a, sc, c2⟩] =>
      d = V.domain ∧ sc = V.subClassOf ∧ c1a = c1 ∧
      k ⟨p, d, c1⟩ ∧ k ⟨c1a, sc, c2⟩ ∧ st.conclusion = ⟨p, V.domain, c2⟩
  | .scmDom2, [⟨p2, d, c⟩, ⟨p1, sp, p2a⟩] =>
      d = V.domain ∧ sp = V.subPropertyOf ∧ p2a = p2 ∧
      k ⟨p2, d, c⟩ ∧ k ⟨p1, sp, p2a⟩ ∧ st.conclusion = ⟨p1, V.domain, c⟩
  | .scmRng1, [⟨p, r, c1⟩, ⟨c1a, sc, c2⟩] =>
      r = V.range ∧ sc = V.subClassOf ∧ c1a = c1 ∧
      k ⟨p, r, c1⟩ ∧ k ⟨c1a, sc, c2⟩ ∧ st.conclusion = ⟨p, V.range, c2⟩
  | .scmRng2, [⟨p2, r, c⟩, ⟨p1, sp, p2a⟩] =>
      r = V.range ∧ sp = V.subPropertyOf ∧ p2a = p2 ∧
      k ⟨p2, r, c⟩ ∧ k ⟨p1, sp, p2a⟩ ∧ st.conclusion = ⟨p1, V.range, c⟩
  | _, _ => false

/-- Check every step in order, each seeing the conclusions of the ones before. -/
def checkAll (inG : Triple → Bool) : List Step → Std.HashSet Triple → Bool
  | [], _ => true
  | st :: rest, derived =>
      checkStep inG (fun t => derived.contains t) st &&
      checkAll inG rest (derived.insert st.conclusion)

/-- The checker. `G` is the asserted graph, `steps` the certificate. -/
def checkCert (G : List Triple) (steps : List Step) : Bool :=
  let gset := Std.HashSet.ofList G
  checkAll (fun t => gset.contains t) steps ∅

end OOCert
