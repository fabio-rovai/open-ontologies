import OOCert.Soundness

/-!
# Witnesses: the semantics has models, and it does not prove everything

`certificate_sound` says an accepted certificate contains only entailed triples. That claim is worth
nothing on its own, and this file closes the two ways it could be hollow by construction rather than
by argument.

1. **If no interpretation satisfied `Conditions`**, `Entails G t` would hold for every `t` and the
   soundness theorem would be vacuously true. `saturated_is_a_model` exhibits a model of an
   arbitrary graph, so the conditions are satisfiable and no graph is inconsistent here. That is the
   expected shape rather than a surprise: the fragment has no negation, so nothing can contradict
   anything.

2. **If `Entails` held of everything anyway**, soundness would still say nothing.
   `not_everything_is_entailed` exhibits a triple that is not entailed.

Six later sections do the same job for the conditions the restriction-ordering rules, the list
rules and the three identity rules added, and each is a PAIR: what the rule draws, proved for an
arbitrary model, next to something the same premises do not give, refuted by a model of them.

| pair | says |
|---|---|
| `the_avf2_direction_the_table_gives_is_entailed` | `scm-avf2` concludes `c2 subClassOf c1` |
| `the_natural_avf2_direction_is_not_entailed` | and `c1 subClassOf c2`, the direction the other three restriction rules run in, is refuted |
| `an_enumerated_member_is_entailed` | `cls-oo` types the members an `owl:oneOf` list names |
| `an_unlisted_individual_is_not_entailed` | and nothing else, because the condition is the "at least" half only |
| `a_member_of_the_intersection_is_entailed` | `cls-int2` takes an intersection apart |
| `membership_in_one_member_does_not_give_the_intersection` | and `cls-int1` still needs every member, so the new condition did not swallow the old one |
| `a_chained_pair_is_entailed` | `prp-spo2` follows a property chain from its first subject to its last object |
| `one_link_of_the_chain_is_not_the_chain` | and it needs every link: the first one alone does not give a pair of the chained property |
| `two_values_of_a_functional_property_are_identified` | `prp-fp` identifies two values of a functional property |
| `without_the_functional_typing_the_values_are_not_identified` | and the identity is owed to the typing: the same two value triples without it give nothing |
| `two_fillers_of_a_qualified_max_one_restriction_are_identified` | `cls-maxqc3` identifies two fillers of a qualified max-1 restriction that are both in its class |
| `an_unqualified_filler_is_not_identified` | and a filler outside the class is not counted |
| `two_members_sharing_every_key_value_are_identified` | `prp-key` identifies two members of a keyed class that share a value of every key property |
| `two_members_agreeing_on_one_key_property_are_not_identified` | and it needs every key property: agreeing on one of two and differing on the other gives nothing |

The property-chain section carries two things the other three do not. `the_chain_certificate_is_accepted`
runs `checkCert` itself on a certificate whose only step is the `prp-spo2` arm, so the arm is known to
fire and not only to be sound, and `without_the_chain_axiom_the_pair_is_not_entailed` removes the one
axiom triple and refutes the same conclusion, so what the arm concludes is owed to the axiom it cites.

The last three pairs are about the first rules here that conclude `owl:sameAs` (21 December 2026),
and their sections say why the positive half of each needs a model this file cannot build: the
premises identify two different terms, and no Herbrand interpretation does that. The models are
`W3CWitness.lean`'s `mergeI false` and `keyI false`. `a_model_need_not_make_sameAs_reflexive`
records what those three rules did NOT bring with them, which is the universe-wide converse of RBS
Table 5.9.

The `scm-avf2` pair is the one that earns its place. Three of the four restriction-ordering rules
conclude `c1 subClassOf c2` and that one concludes `c2 subClassOf c1`, so copying the pattern gives
a rule with no model behind it. Nothing downstream would notice: the certificate would check, the
Lean proof would be the only thing that failed, and here it is made to fail on purpose.

The third theorem of the original set is the one worth having.
`the_old_svf_derivation_is_not_entailed` proves that the
derivation the reasoner used to make, `x rdf:type C` from `C rdfs:subClassOf (some p D)` together
with `x p y` and `y rdf:type D`, is **not** a consequence: there is a model of the premises in which
`x` is not a `C`. So that behaviour was unsound in fact, not merely unjustified by the rule set this
checker implements, and `tests/reason_rl_ext_soundness_test.rs` pins a real defect.
`the_sound_half_survives` proves the fix did not overshoot: what the reasoner still derives on the
same input is entailed.

The witness is the Herbrand interpretation of a finite graph: the domain is the set of terms, every
term denotes itself, and a property's extension is the set of pairs the list carries. Every side
condition is `decide`-checked over concrete term strings, so these are executable facts.
-/
namespace OOCert

/-! ## The semantics is satisfiable -/

/-- The interpretation in which every property relates everything. -/
def saturated : Interp where
  D := Unit
  ι := fun _ => ()
  iext := fun _ _ _ => True

/-- Every graph has a model, so `Entails` is never the "anything follows" of an inconsistent
premise set.

`saturated` also satisfies `W3C.lean`'s specification conditions, with
`IP := fun _ => True`, because both sides of every equality there are all of
`Unit`. That is worth knowing and worth NOT reporting as a result: a model that
makes every relation total distinguishes no condition from any other and refutes
nothing, so bare satisfiability of the stronger structure says exactly as little
as bare satisfiability of this one. The non-degenerate witness is
`W3CWitness.lean`'s `live`, and `live_is_live` is what makes it non-degenerate. -/
theorem saturated_is_a_model (G : List Triple) : Model saturated G where
  conds :=
    { sc_sub := fun _ _ _ _ _ => trivial
      sc_trans := fun _ _ _ _ _ => trivial
      sp_sub := fun _ _ _ _ _ _ => trivial
      sp_trans := fun _ _ _ _ _ => trivial
      dom := fun _ _ _ _ _ _ => trivial
      rng := fun _ _ _ _ _ _ => trivial
      trp := fun _ _ _ _ _ _ _ => trivial
      symp := fun _ _ _ _ _ => trivial
      inv := fun _ _ _ _ _ => Iff.intro (fun _ => trivial) (fun _ => trivial)
      same := fun a b _ => by cases a; cases b; rfl
      eqc := fun _ _ _ => ⟨trivial, trivial⟩
      eqp := fun _ _ _ => ⟨trivial, trivial⟩
      svf := fun _ _ _ _ _ _ _ _ _ => trivial
      avf := fun _ _ _ _ _ _ _ _ _ => trivial
      hv := fun _ _ _ _ _ _ => Iff.intro (fun _ => trivial) (fun _ => trivial)
      svf_sc := by intros; trivial
      svf_sp := by intros; trivial
      avf_sc := by intros; trivial
      avf_sp := by intros; trivial
      dom_sc := by intros; trivial
      dom_sp := by intros; trivial
      rng_sc := by intros; trivial
      rng_sp := by intros; trivial
      fp := by intros; trivial
      maxqc3 := by intros; trivial }
  facts := fun _ _ => trivial
  int := fun _ _ _ _ _ _ _ => trivial
  int2 := by intros; trivial
  uni := fun _ _ _ _ _ _ _ _ _ => trivial
  oneOf := by intros; trivial
  spo2 := by intros; trivial
  key := by intros; trivial

/-! ## Herbrand interpretations -/

/-- Terms denote themselves; a property relates exactly the pairs the graph lists. -/
def herbrand (H : List Triple) : Interp where
  D := Term
  ι := id
  iext := fun p x y => (⟨x, p, y⟩ : Triple) ∈ H

@[simp] theorem herbrand_ι (H : List Triple) (t : Term) : (herbrand H).ι t = t := rfl

@[simp] theorem herbrand_iext (H : List Triple) (p x y : Term) :
    (herbrand H).iext p x y ↔ (⟨x, p, y⟩ : Triple) ∈ H := Iff.rfl

@[simp] theorem herbrand_sat (H : List Triple) (t : Triple) :
    (herbrand H).sat t ↔ t ∈ H := Iff.rfl

@[simp] theorem herbrand_cext (H : List Triple) (c x : Term) :
    (herbrand H).cext c x ↔ (⟨x, V.type, c⟩ : Triple) ∈ H := Iff.rfl

@[simp] theorem herbrand_sc (H : List Triple) (a b : Term) :
    (herbrand H).sc a b ↔ (⟨a, V.subClassOf, b⟩ : Triple) ∈ H := Iff.rfl

@[simp] theorem herbrand_sp (H : List Triple) (a b : Term) :
    (herbrand H).sp a b ↔ (⟨a, V.subPropertyOf, b⟩ : Triple) ∈ H := Iff.rfl

/-- No triple of `H` uses predicate `p`, so nothing is in `p`'s extension. `H` and `p` are explicit:
left implicit, unification instantiates `p` with the unreduced `(herbrand H).ι V.foo`, and the side
condition stops being a decidable proposition. -/
theorem not_mem_pred (H : List Triple) (p : Term) (h : ∀ t ∈ H, t.p ≠ p) (s o : Term) :
    (⟨s, p, o⟩ : Triple) ∉ H := fun hm => h _ hm rfl

/-- Nothing in `H` is typed `c`, so `c`'s class extension is empty. -/
theorem not_typed (H : List Triple) (c : Term) (h : ∀ t ∈ H, ¬(t.p = V.type ∧ t.o = c)) (x : Term) :
    (⟨x, V.type, c⟩ : Triple) ∉ H := fun hm => h _ hm ⟨rfl, rfl⟩

/-- The Herbrand interpretation of the empty graph: every condition holds vacuously and no triple
is satisfied. -/
theorem empty_herbrand_is_a_model : Model (herbrand []) [] where
  conds :=
    { sc_sub := fun a b hab => absurd hab (not_mem_pred [] V.subClassOf (by simp) a b)
      sc_trans := fun a b _ hab => absurd hab (not_mem_pred [] V.subClassOf (by simp) a b)
      sp_sub := fun a b hab => absurd hab (not_mem_pred [] V.subPropertyOf (by simp) a b)
      sp_trans := fun a b _ hab => absurd hab (not_mem_pred [] V.subPropertyOf (by simp) a b)
      dom := fun p c hpc => absurd hpc (not_mem_pred [] V.domain (by simp) p c)
      rng := fun p c hpc => absurd hpc (not_mem_pred [] V.range (by simp) p c)
      trp := fun p hp => absurd hp (not_typed [] V.transitiveProperty (by simp) p)
      symp := fun p hp => absurd hp (not_typed [] V.symmetricProperty (by simp) p)
      inv := fun p q hpq => absurd hpq (not_mem_pred [] V.inverseOf (by simp) p q)
      same := fun a b hab => absurd hab (not_mem_pred [] V.sameAs (by simp) a b)
      eqc := fun a b hab => absurd hab (not_mem_pred [] V.equivalentClass (by simp) a b)
      eqp := fun a b hab => absurd hab (not_mem_pred [] V.equivalentProperty (by simp) a b)
      svf := fun r p _ hop => absurd hop (not_mem_pred [] V.onProperty (by simp) r p)
      avf := fun r p _ hop => absurd hop (not_mem_pred [] V.onProperty (by simp) r p)
      hv := fun r p _ hop => absurd hop (not_mem_pred [] V.onProperty (by simp) r p)
      svf_sc := fun c1 _ _ y1 _ hsv =>
        absurd hsv (not_mem_pred [] V.someValuesFrom (by simp) c1 y1)
      svf_sp := fun c1 _ _ _ y hsv =>
        absurd hsv (not_mem_pred [] V.someValuesFrom (by simp) c1 y)
      avf_sc := fun c1 _ _ y1 _ hav =>
        absurd hav (not_mem_pred [] V.allValuesFrom (by simp) c1 y1)
      avf_sp := fun c1 _ _ _ y hav =>
        absurd hav (not_mem_pred [] V.allValuesFrom (by simp) c1 y)
      dom_sc := fun p c1 _ hd => absurd hd (not_mem_pred [] V.domain (by simp) p c1)
      dom_sp := fun _ p2 c hd => absurd hd (not_mem_pred [] V.domain (by simp) p2 c)
      rng_sc := fun p c1 _ hr => absurd hr (not_mem_pred [] V.range (by simp) p c1)
      rng_sp := fun _ p2 c hr => absurd hr (not_mem_pred [] V.range (by simp) p2 c)
      fp := fun p hp => absurd hp (not_typed [] V.functionalProperty (by simp) p)
      maxqc3 := fun r _ _ h =>
        absurd h (not_mem_pred [] V.maxQualifiedCardinality (by simp) r V.one) }
  facts := by intro t ht; simp at ht
  int := by intro c l _ hc; exact absurd hc (not_mem_pred [] V.intersectionOf (by simp) c l)
  int2 := by intro c l _ hc; exact absurd hc (not_mem_pred [] V.intersectionOf (by simp) c l)
  uni := by intro c l _ hc; exact absurd hc (not_mem_pred [] V.unionOf (by simp) c l)
  oneOf := by intro c l _ hc; exact absurd hc (not_mem_pred [] V.oneOf (by simp) c l)
  spo2 := by
    intro p l _ hp
    exact absurd hp (not_mem_pred [] V.propertyChainAxiom (by simp) p l)
  key := by
    intro p l _ hp
    exact absurd hp (not_mem_pred [] V.hasKey (by simp) p l)

/-- Entailment is not trivial.

This one transfers to the `W3CModel` class unchanged, and
`W3CWitness.lean`'s `not_everything_is_w3c_entailed` is the transfer: over the
empty graph every antecedent of `W3C` is false and `IP := fun _ => False` makes
the four backward conditions vacuous, so the same interpretation serves.

An earlier version of this docstring added that it was "the only non-entailment
in this file that transfers without a new hand-built structure". It is not. Two
of the three below transfer the same way, with their own witness graphs
unchanged, and the proofs are `an_unlisted_individual_is_not_w3c_entailed` and
`membership_in_one_member_is_not_w3c_enough`. -/
theorem not_everything_is_entailed :
    ¬ Entails [] ⟨"<http://ex.org/a>", "<http://ex.org/b>", "<http://ex.org/c>"⟩ := by
  intro h
  have hs := h (herbrand []) empty_herbrand_is_a_model
  simp at hs

/-! ## The derivation the old `cls-svf1` made, refuted

`svfPremises` is the ontology from `tests/reason_rl_ext_soundness_test.rs`:
`C rdfs:subClassOf R`, `R owl:onProperty p`, `R owl:someValuesFrom D`, `x p y`, `y rdf:type D`.
The reasoner used to conclude `x rdf:type C` from it.

`svfWitness` adds the one triple the semantics does force, `x rdf:type R`, and nothing else. Its
Herbrand interpretation models the premises and refutes the conclusion.
-/

def tC : Term := "<http://ex.org/C>"
def tR : Term := "<http://ex.org/R>"
def tD : Term := "<http://ex.org/D>"
def tp : Term := "<http://ex.org/p>"
def tx : Term := "<http://ex.org/x>"
def ty : Term := "<http://ex.org/y>"

def svfPremises : List Triple :=
  [ ⟨tC, V.subClassOf, tR⟩,
    ⟨tR, V.onProperty, tp⟩,
    ⟨tR, V.someValuesFrom, tD⟩,
    ⟨tx, tp, ty⟩,
    ⟨ty, V.type, tD⟩ ]

/-- The premises plus the one consequence the `svf` condition forces, `x ∈ (some p D)`. Nothing
puts `x` in `C`, which is the whole point. -/
def svfWitness : List Triple := ⟨tx, V.type, tR⟩ :: svfPremises

/-! The three side conditions the witness graph has to satisfy, each a closed statement over a
six-triple list and therefore settled by `decide` rather than by a tactic script. Stating them this
way keeps the model proof free of membership case analysis, which is where the string literals
would otherwise have to be compared by hand. -/

/-- Nothing is an instance of a class that has a superclass: the only `rdfs:subClassOf` triple has
subject `C`, and nothing is typed `C`. This is what makes `sc_sub` hold vacuously. -/
private theorem no_typed_subclass :
    ∀ t ∈ svfWitness, ∀ u ∈ svfWitness, ¬(t.p = V.subClassOf ∧ u.p = V.type ∧ u.o = t.s) := by
  decide

/-- No two `rdfs:subClassOf` triples compose, so `sc_trans` holds vacuously. -/
private theorem no_sc_chain :
    ∀ t ∈ svfWitness, ∀ u ∈ svfWitness, ¬(t.p = V.subClassOf ∧ u.p = V.subClassOf ∧ u.s = t.o) := by
  decide

/-- The one existential witness the graph does contain is already recorded: whenever the graph has
`r owl:onProperty p`, `r owl:someValuesFrom c`, `x p y` and `y rdf:type c`, it also has
`x rdf:type r`. This is the `svf` condition, and it is the only condition the witness graph
satisfies non-vacuously. -/
private theorem svf_closed :
    ∀ t ∈ svfWitness, ∀ u ∈ svfWitness, ∀ v ∈ svfWitness, ∀ w ∈ svfWitness,
      (t.p = V.onProperty ∧ u.p = V.someValuesFrom ∧ u.s = t.s ∧
       v.p = t.o ∧ w.p = V.type ∧ w.o = u.o ∧ w.s = v.o) →
      (⟨v.s, V.type, t.s⟩ : Triple) ∈ svfWitness := by
  decide

/-- The one `owl:someValuesFrom` filler in this graph is `D`, and the one class
with a superclass is `C`, so no filler is ever the subject of a
`rdfs:subClassOf` triple. That is what makes `svf_sc` hold vacuously here. -/
private theorem no_svf_filler_is_a_subclass :
    ∀ t ∈ svfWitness, ∀ u ∈ svfWitness,
      ¬(t.p = V.someValuesFrom ∧ u.p = V.subClassOf ∧ u.s = t.o) := by
  decide

theorem svf_witness_is_a_model : Model (herbrand svfWitness) svfPremises where
  conds :=
    { sc_sub := fun a b hab x hx =>
        absurd ⟨rfl, rfl, rfl⟩ (no_typed_subclass ⟨a, V.subClassOf, b⟩ hab ⟨x, V.type, a⟩ hx)
      sc_trans := fun a b c hab hbc =>
        absurd ⟨rfl, rfl, rfl⟩
          (no_sc_chain ⟨a, V.subClassOf, b⟩ hab ⟨b, V.subClassOf, c⟩ hbc)
      sp_sub := fun a b hab => absurd hab (not_mem_pred svfWitness V.subPropertyOf (by decide) a b)
      sp_trans := fun a b _ hab =>
        absurd hab (not_mem_pred svfWitness V.subPropertyOf (by decide) a b)
      dom := fun p c hpc => absurd hpc (not_mem_pred svfWitness V.domain (by decide) p c)
      rng := fun p c hpc => absurd hpc (not_mem_pred svfWitness V.range (by decide) p c)
      trp := fun p hp => absurd hp (not_typed svfWitness V.transitiveProperty (by decide) p)
      symp := fun p hp => absurd hp (not_typed svfWitness V.symmetricProperty (by decide) p)
      inv := fun p q hpq => absurd hpq (not_mem_pred svfWitness V.inverseOf (by decide) p q)
      same := fun a b hab => absurd hab (not_mem_pred svfWitness V.sameAs (by decide) a b)
      eqc := fun a b hab => absurd hab (not_mem_pred svfWitness V.equivalentClass (by decide) a b)
      eqp := fun a b hab =>
        absurd hab (not_mem_pred svfWitness V.equivalentProperty (by decide) a b)
      svf := fun r p c hop hsv x y hxy hy =>
        svf_closed ⟨r, V.onProperty, p⟩ hop ⟨r, V.someValuesFrom, c⟩ hsv
          ⟨x, p, y⟩ hxy ⟨y, V.type, c⟩ hy ⟨rfl, rfl, rfl, rfl, rfl, rfl, rfl⟩
      avf := fun r _ c _ hav =>
        absurd hav (not_mem_pred svfWitness V.allValuesFrom (by decide) r c)
      hv := fun r _ v _ hhv => absurd hhv (not_mem_pred svfWitness V.hasValue (by decide) r v)
      svf_sc := fun c1 _ _ y1 y2 hsv _ _ _ hsc =>
        absurd ⟨rfl, rfl, rfl⟩
          (no_svf_filler_is_a_subclass ⟨c1, V.someValuesFrom, y1⟩ hsv ⟨y1, V.subClassOf, y2⟩ hsc)
      svf_sp := fun _ _ p1 p2 _ _ _ _ _ hsp =>
        absurd hsp (not_mem_pred svfWitness V.subPropertyOf (by decide) p1 p2)
      avf_sc := fun c1 _ _ y1 _ hav =>
        absurd hav (not_mem_pred svfWitness V.allValuesFrom (by decide) c1 y1)
      avf_sp := fun c1 _ _ _ y hav =>
        absurd hav (not_mem_pred svfWitness V.allValuesFrom (by decide) c1 y)
      dom_sc := fun p c1 _ hd => absurd hd (not_mem_pred svfWitness V.domain (by decide) p c1)
      dom_sp := fun _ p2 c hd => absurd hd (not_mem_pred svfWitness V.domain (by decide) p2 c)
      rng_sc := fun p c1 _ hr => absurd hr (not_mem_pred svfWitness V.range (by decide) p c1)
      rng_sp := fun _ p2 c hr => absurd hr (not_mem_pred svfWitness V.range (by decide) p2 c)
      fp := fun p hp => absurd hp (not_typed svfWitness V.functionalProperty (by decide) p)
      maxqc3 := fun r _ _ h =>
        absurd h (not_mem_pred svfWitness V.maxQualifiedCardinality (by decide) r V.one) }
  facts := fun t ht => List.mem_cons_of_mem _ ht
  int := by intro c l _ hc; exact absurd hc (not_mem_pred svfPremises V.intersectionOf (by decide) c l)
  int2 := by intro c l _ hc; exact absurd hc (not_mem_pred svfPremises V.intersectionOf (by decide) c l)
  uni := by intro c l _ hc; exact absurd hc (not_mem_pred svfPremises V.unionOf (by decide) c l)
  oneOf := by intro c l _ hc; exact absurd hc (not_mem_pred svfPremises V.oneOf (by decide) c l)
  spo2 := by
    intro p l _ hp
    exact absurd hp (not_mem_pred svfPremises V.propertyChainAxiom (by decide) p l)
  key := by
    intro p l _ hp
    exact absurd hp (not_mem_pred svfPremises V.hasKey (by decide) p l)

/-- **The old rule was unsound.** `C ⊑ ∃p.D` together with `x p y` and `y ∈ D` does not entail
`x ∈ C`. The reasoner derived exactly this until 13 September 2026.

**This is the one non-entailment in this file whose own witness is not a
`W3CModel`**, and the field that stops it is checked rather than argued.

`onp_typ` is RBS Table 5.3's `owl:onProperty` row, whose first conjunct is
`z ∈ ICEXT(owl:Restriction)`. `svfWitness` carries `R owl:onProperty p` and types
`R` as nothing at all, so the antecedent holds and the consequent fails.
`svf_typ` fails the same way on `R owl:someValuesFrom D`, and `sc_fwd`, Table 5.8
row 1 forward, fails on `C rdfs:subClassOf R` because `IC` is empty here, no
triple having `rdfs:Class` as its object. None of those three fields mentions
`IP`, so the escape that works for the other three witnesses in this repository,
choosing `IP := fun _ => False` to make the backward conditions vacuous, does not
apply.

That is a fact about THIS witness and it was once written up as though it were a
fact about the statement. It is not: a witness that is not a `W3CModel` is a
reason to build one. `W3CWitness.lean`'s `svfI` is that structure and
`the_old_svf_derivation_is_not_w3c_entailed` is the resulting theorem, which is
strictly stronger than this one.

An earlier version of this paragraph gave a different and wrong reason for the
witness failing: that bridge coherence forces every predicate the witness uses
into `IP` and `sp_bwd` then demands reflexive `rdfs:subPropertyOf` triples.
Bridge coherence is a property `W3CWitness.lean`'s models have, not a field of
`W3CModel`, and `IP` is free.

**The claim itself is not in doubt and must not be withdrawn on the strength of
this note.** `tests/reason_rl_ext_soundness_test.rs` pins a real defect, and the
question that used to be open here, whether a structure meeting the quoted table
cells also refutes it, is answered yes by `svfI`. -/
theorem the_old_svf_derivation_is_not_entailed :
    ¬ Entails svfPremises ⟨tx, V.type, tC⟩ := fun h =>
  absurd (h (herbrand svfWitness) svf_witness_is_a_model)
    (not_typed svfWitness tC (by decide) tx)

/-- The fix did not overshoot into deriving nothing: what the reasoner still concludes on the same
input, `x ∈ (some p D)`, is entailed. Proved for an arbitrary model, not just the witness. -/
theorem the_sound_half_survives : Entails svfPremises ⟨tx, V.type, tR⟩ := by
  intro I M
  have hop := M.facts ⟨tR, V.onProperty, tp⟩ (by simp [svfPremises])
  have hsv := M.facts ⟨tR, V.someValuesFrom, tD⟩ (by simp [svfPremises])
  have hxy := M.facts ⟨tx, tp, ty⟩ (by simp [svfPremises])
  have hy := M.facts ⟨ty, V.type, tD⟩ (by simp [svfPremises])
  exact M.conds.svf _ _ _ hop hsv _ _ hxy hy

/-! ## `scm-avf2` runs one way and not the other

`scm-avf1`, `scm-svf1` and `scm-svf2` conclude `?c1 rdfs:subClassOf ?c2`.
`scm-avf2` concludes `?c2 rdfs:subClassOf ?c1`. Copying the shape of the other
three is the mistake this section is here to make expensive: the wrong
direction has no model behind it, every certificate citing it would check, and
nothing else in the pipeline would notice.

The reason is that a universal restriction is antitone in its property. If
`p1` is a subproperty of `p2` then everything an individual reaches by `p1` it
also reaches by `p2`, so being in `all p2 Y` is the harder condition and
`all p2 Y` is the smaller class.

`avfPremises` is that configuration. `avfWitness` adds the one subsumption the
semantics forces and nothing else. -/

def tY : Term := "<e:Y>"
def tC1 : Term := "<e:C1>"
def tC2 : Term := "<e:C2>"
def tp1 : Term := "<e:p1>"
def tp2 : Term := "<e:p2>"

/-- `C1 = all p1 Y`, `C2 = all p2 Y`, and `p1 rdfs:subPropertyOf p2`. -/
def avfPremises : List Triple :=
  [ ⟨tC1, V.allValuesFrom, tY⟩,
    ⟨tC1, V.onProperty, tp1⟩,
    ⟨tC2, V.allValuesFrom, tY⟩,
    ⟨tC2, V.onProperty, tp2⟩,
    ⟨tp1, V.subPropertyOf, tp2⟩ ]

/-- The premises plus `C2 rdfs:subClassOf C1`, which is what `scm-avf2` draws.
`C1 rdfs:subClassOf C2` is absent, and that absence is the theorem. -/
def avfWitness : List Triple := ⟨tC2, V.subClassOf, tC1⟩ :: avfPremises

/-! The decidable facts the model proof reads off the six-triple list. -/

private theorem avf_only_sp :
    ∀ t ∈ avfWitness, t.p = V.subPropertyOf → t.s = tp1 ∧ t.o = tp2 := by decide
private theorem avf_op_p1 :
    ∀ t ∈ avfWitness, t.p = V.onProperty → t.o = tp1 → t.s = tC1 := by decide
private theorem avf_op_p2 :
    ∀ t ∈ avfWitness, t.p = V.onProperty → t.o = tp2 → t.s = tC2 := by decide
private theorem avf_no_sc_chain :
    ∀ t ∈ avfWitness, ∀ u ∈ avfWitness,
      ¬(t.p = V.subClassOf ∧ u.p = V.subClassOf ∧ u.s = t.o) := by decide
private theorem avf_no_sp_chain :
    ∀ t ∈ avfWitness, ∀ u ∈ avfWitness,
      ¬(t.p = V.subPropertyOf ∧ u.p = V.subPropertyOf ∧ u.s = t.o) := by decide
/-- Nothing in the graph uses `p1` as a predicate, so `sp_sub` is vacuous. -/
private theorem avf_subproperty_unused :
    ∀ t ∈ avfWitness, ∀ u ∈ avfWitness, ¬(t.p = V.subPropertyOf ∧ u.p = t.s) := by decide
/-- The one `owl:allValuesFrom` filler is `Y`, and the one class with a
superclass is `C2`, so no filler is the subject of a `rdfs:subClassOf` triple
and `avf_sc` is vacuous here. -/
private theorem avf_no_filler_is_a_subclass :
    ∀ t ∈ avfWitness, ∀ u ∈ avfWitness,
      ¬(t.p = V.allValuesFrom ∧ u.p = V.subClassOf ∧ u.s = t.o) := by decide

theorem avf_witness_is_a_model : Model (herbrand avfWitness) avfPremises where
  conds :=
    { sc_sub := fun a _ _ x hx => absurd hx (not_mem_pred avfWitness V.type (by decide) x a)
      sc_trans := fun a b c hab hbc =>
        absurd ⟨rfl, rfl, rfl⟩
          (avf_no_sc_chain ⟨a, V.subClassOf, b⟩ hab ⟨b, V.subClassOf, c⟩ hbc)
      sp_sub := fun a b hab x y hxy =>
        absurd ⟨rfl, rfl⟩
          (avf_subproperty_unused ⟨a, V.subPropertyOf, b⟩ hab ⟨x, a, y⟩ hxy)
      sp_trans := fun a b c hab hbc =>
        absurd ⟨rfl, rfl, rfl⟩
          (avf_no_sp_chain ⟨a, V.subPropertyOf, b⟩ hab ⟨b, V.subPropertyOf, c⟩ hbc)
      dom := fun p c hpc => absurd hpc (not_mem_pred avfWitness V.domain (by decide) p c)
      rng := fun p c hpc => absurd hpc (not_mem_pred avfWitness V.range (by decide) p c)
      trp := fun p hp => absurd hp (not_typed avfWitness V.transitiveProperty (by decide) p)
      symp := fun p hp => absurd hp (not_typed avfWitness V.symmetricProperty (by decide) p)
      inv := fun p q hpq => absurd hpq (not_mem_pred avfWitness V.inverseOf (by decide) p q)
      same := fun a b hab => absurd hab (not_mem_pred avfWitness V.sameAs (by decide) a b)
      eqc := fun a b hab => absurd hab (not_mem_pred avfWitness V.equivalentClass (by decide) a b)
      eqp := fun a b hab =>
        absurd hab (not_mem_pred avfWitness V.equivalentProperty (by decide) a b)
      svf := fun r _ c _ hsv =>
        absurd hsv (not_mem_pred avfWitness V.someValuesFrom (by decide) r c)
      avf := fun r _ _ _ _ x _ hx => absurd hx (not_mem_pred avfWitness V.type (by decide) x r)
      hv := fun r _ v _ hhv => absurd hhv (not_mem_pred avfWitness V.hasValue (by decide) r v)
      svf_sc := fun c1 _ _ y1 _ hsv =>
        absurd hsv (not_mem_pred avfWitness V.someValuesFrom (by decide) c1 y1)
      svf_sp := fun c1 _ _ _ y hsv =>
        absurd hsv (not_mem_pred avfWitness V.someValuesFrom (by decide) c1 y)
      avf_sc := fun c1 _ _ y1 y2 hav _ _ _ hsc =>
        absurd ⟨rfl, rfl, rfl⟩
          (avf_no_filler_is_a_subclass ⟨c1, V.allValuesFrom, y1⟩ hav ⟨y1, V.subClassOf, y2⟩ hsc)
      avf_sp := by
        intro c1 c2 q1 q2 _ _ hop1 _ hop2 hsp
        obtain ⟨hs, ho⟩ := avf_only_sp ⟨q1, V.subPropertyOf, q2⟩ hsp rfl
        subst hs
        subst ho
        have h1 : c1 = tC1 := avf_op_p1 ⟨c1, V.onProperty, tp1⟩ hop1 rfl rfl
        have h2 : c2 = tC2 := avf_op_p2 ⟨c2, V.onProperty, tp2⟩ hop2 rfl rfl
        subst h1
        subst h2
        show (⟨tC2, V.subClassOf, tC1⟩ : Triple) ∈ avfWitness
        decide
      dom_sc := fun p c1 _ hd => absurd hd (not_mem_pred avfWitness V.domain (by decide) p c1)
      dom_sp := fun _ p2 c hd => absurd hd (not_mem_pred avfWitness V.domain (by decide) p2 c)
      rng_sc := fun p c1 _ hr => absurd hr (not_mem_pred avfWitness V.range (by decide) p c1)
      rng_sp := fun _ p2 c hr => absurd hr (not_mem_pred avfWitness V.range (by decide) p2 c)
      fp := fun p hp => absurd hp (not_typed avfWitness V.functionalProperty (by decide) p)
      maxqc3 := fun r _ _ h =>
        absurd h (not_mem_pred avfWitness V.maxQualifiedCardinality (by decide) r V.one) }
  facts := fun t ht => List.mem_cons_of_mem _ ht
  int := by
    intro c l _ hc
    exact absurd hc (not_mem_pred avfPremises V.intersectionOf (by decide) c l)
  int2 := by
    intro c l _ hc
    exact absurd hc (not_mem_pred avfPremises V.intersectionOf (by decide) c l)
  uni := by intro c l _ hc; exact absurd hc (not_mem_pred avfPremises V.unionOf (by decide) c l)
  oneOf := by intro c l _ hc; exact absurd hc (not_mem_pred avfPremises V.oneOf (by decide) c l)
  spo2 := by
    intro p l _ hp
    exact absurd hp (not_mem_pred avfPremises V.propertyChainAxiom (by decide) p l)
  key := by
    intro p l _ hp
    exact absurd hp (not_mem_pred avfPremises V.hasKey (by decide) p l)

/-- **The direction the W3C table gives.** Proved for an arbitrary model, not
just the witness, so it is the rule and not an accident of this graph. -/
theorem the_avf2_direction_the_table_gives_is_entailed :
    Entails avfPremises ⟨tC2, V.subClassOf, tC1⟩ := by
  intro I M
  exact M.conds.avf_sp _ _ _ _ _
    (M.facts ⟨tC1, V.allValuesFrom, tY⟩ (by simp [avfPremises]))
    (M.facts ⟨tC1, V.onProperty, tp1⟩ (by simp [avfPremises]))
    (M.facts ⟨tC2, V.allValuesFrom, tY⟩ (by simp [avfPremises]))
    (M.facts ⟨tC2, V.onProperty, tp2⟩ (by simp [avfPremises]))
    (M.facts ⟨tp1, V.subPropertyOf, tp2⟩ (by simp [avfPremises]))

/-- **And the other direction is unsound.** A rule that concluded
`C1 rdfs:subClassOf C2` here, which is what copying `scm-avf1` gives, would be
making a claim this model refutes.

**This one has a conforming replacement built for it**, and it was the first of
the four that needed a new structure rather than a re-reading of the one it
already had: `W3CWitness.lean`'s
`the_natural_avf2_direction_is_not_w3c_entailed` refutes the same triple from the
same premises with a thirty-five-element bridge-coherent structure that meets the
quoted cells of Tables 5.2, 5.3, 5.6, 5.8, 5.9, 5.12 and 5.13.

`herbrand avfWitness` is not such a structure. `avfWitness` contains no `rdf:type`
triple at all, so every class extension is empty, and `avf_typ` and `onp_typ`
then fail for want of an `owl:Restriction` typing; `onp_typ` fails for a second
reason, its `IP p` conjunct, which `IP := fun _ => False` cannot supply. The
replacement gives `p1` and `p2` real pairs, which is what makes `sp_fwd` and
`sp_bwd` decide the premise `p1 rdfs:subPropertyOf p2` for a reason and what
makes `dom_bwd` and `rng_bwd` fire non-vacuously. -/
theorem the_natural_avf2_direction_is_not_entailed :
    ¬ Entails avfPremises ⟨tC1, V.subClassOf, tC2⟩ := fun h =>
  absurd (h (herbrand avfWitness) avf_witness_is_a_model)
    (by decide : (⟨tC1, V.subClassOf, tC2⟩ : Triple) ∉ avfWitness)

/-! ## The two list conditions, and what they stop short of

`Chain` has no inversion principle in `Semantics.lean`, because nothing needed
one until a witness graph carried a list. This is it, and it belongs beside the
inductive. -/

theorem chain_inv {G : List Triple} {l : Term} {ms : List Term} (h : Chain G l ms) :
    (l = V.nil ∧ ms = []) ∨
    ∃ m l' ms', ms = m :: ms' ∧ (⟨l, V.first, m⟩ : Triple) ∈ G ∧
      (⟨l, V.rest, l'⟩ : Triple) ∈ G ∧ Chain G l' ms' := by
  cases h with
  | nil => exact Or.inl ⟨rfl, rfl⟩
  | cons h1 h2 hr => exact Or.inr ⟨_, _, _, rfl, h1, h2, hr⟩

/-! ### `cls-oo` types the members it lists, and no one else -/

def tE : Term := "<e:E>"
def tA : Term := "<e:a>"
def tB : Term := "<e:b>"
def tZ : Term := "<e:z>"
def oL0 : Term := "_:o0"
def oL1 : Term := "_:o1"

/-- `E = {a, b}` as an RDF list. `z` is mentioned nowhere. -/
def ooPremises : List Triple :=
  [ ⟨tE, V.oneOf, oL0⟩,
    ⟨oL0, V.first, tA⟩, ⟨oL0, V.rest, oL1⟩,
    ⟨oL1, V.first, tB⟩, ⟨oL1, V.rest, V.nil⟩ ]

/-- The premises plus the two typings `cls-oo` draws, and nothing else. -/
def ooWitness : List Triple := ⟨tA, V.type, tE⟩ :: ⟨tB, V.type, tE⟩ :: ooPremises

private theorem oo_l0_first : ∀ t ∈ ooPremises, t.s = oL0 → t.p = V.first → t.o = tA := by decide
private theorem oo_l0_rest : ∀ t ∈ ooPremises, t.s = oL0 → t.p = V.rest → t.o = oL1 := by decide
private theorem oo_l1_first : ∀ t ∈ ooPremises, t.s = oL1 → t.p = V.first → t.o = tB := by decide
private theorem oo_l1_rest : ∀ t ∈ ooPremises, t.s = oL1 → t.p = V.rest → t.o = V.nil := by decide
private theorem oo_no_nil_subject : ∀ t ∈ ooPremises, t.s ≠ V.nil := by decide
/-- Not `private`: `W3CWitness.lean` reads it to transfer
`an_unlisted_individual_is_not_entailed` to the `W3CModel` class. -/
theorem oo_only_oneOf :
    ∀ t ∈ ooPremises, t.p = V.oneOf → t.s = tE ∧ t.o = oL0 := by decide

private theorem oo_chain_nil : ∀ ms, Chain ooPremises V.nil ms → ms = [] := by
  intro ms h
  rcases chain_inv h with ⟨_, rfl⟩ | ⟨_, _, _, _, h1, _, _⟩
  · rfl
  · exact absurd rfl (oo_no_nil_subject _ h1)

private theorem oo_chain_l1 : ∀ ms, Chain ooPremises oL1 ms → ms = [tB] := by
  intro ms h
  rcases chain_inv h with ⟨hn, _⟩ | ⟨m, l', ms', rfl, h1, h2, hr⟩
  · exact absurd hn (by decide)
  · have hm : m = tB := oo_l1_first _ h1 rfl rfl
    have hl : l' = V.nil := oo_l1_rest _ h2 rfl rfl
    subst hm; subst hl
    rw [oo_chain_nil _ hr]

/-- Not `private`, for the same reason as `oo_only_oneOf`. -/
theorem oo_chain_l0 : ∀ ms, Chain ooPremises oL0 ms → ms = [tA, tB] := by
  intro ms h
  rcases chain_inv h with ⟨hn, _⟩ | ⟨m, l', ms', rfl, h1, h2, hr⟩
  · exact absurd hn (by decide)
  · have hm : m = tA := oo_l0_first _ h1 rfl rfl
    have hl : l' = oL1 := oo_l0_rest _ h2 rfl rfl
    subst hm; subst hl
    rw [oo_chain_l1 _ hr]

theorem oo_witness_is_a_model : Model (herbrand ooWitness) ooPremises where
  conds :=
    { sc_sub := fun a b hab => absurd hab (not_mem_pred ooWitness V.subClassOf (by decide) a b)
      sc_trans := fun a b _ hab =>
        absurd hab (not_mem_pred ooWitness V.subClassOf (by decide) a b)
      sp_sub := fun a b hab => absurd hab (not_mem_pred ooWitness V.subPropertyOf (by decide) a b)
      sp_trans := fun a b _ hab =>
        absurd hab (not_mem_pred ooWitness V.subPropertyOf (by decide) a b)
      dom := fun p c hpc => absurd hpc (not_mem_pred ooWitness V.domain (by decide) p c)
      rng := fun p c hpc => absurd hpc (not_mem_pred ooWitness V.range (by decide) p c)
      trp := fun p hp => absurd hp (not_typed ooWitness V.transitiveProperty (by decide) p)
      symp := fun p hp => absurd hp (not_typed ooWitness V.symmetricProperty (by decide) p)
      inv := fun p q hpq => absurd hpq (not_mem_pred ooWitness V.inverseOf (by decide) p q)
      same := fun a b hab => absurd hab (not_mem_pred ooWitness V.sameAs (by decide) a b)
      eqc := fun a b hab => absurd hab (not_mem_pred ooWitness V.equivalentClass (by decide) a b)
      eqp := fun a b hab =>
        absurd hab (not_mem_pred ooWitness V.equivalentProperty (by decide) a b)
      svf := fun r p _ hop => absurd hop (not_mem_pred ooWitness V.onProperty (by decide) r p)
      avf := fun r p _ hop => absurd hop (not_mem_pred ooWitness V.onProperty (by decide) r p)
      hv := fun r p _ hop => absurd hop (not_mem_pred ooWitness V.onProperty (by decide) r p)
      svf_sc := fun c1 _ _ y1 _ hsv =>
        absurd hsv (not_mem_pred ooWitness V.someValuesFrom (by decide) c1 y1)
      svf_sp := fun c1 _ _ _ y hsv =>
        absurd hsv (not_mem_pred ooWitness V.someValuesFrom (by decide) c1 y)
      avf_sc := fun c1 _ _ y1 _ hav =>
        absurd hav (not_mem_pred ooWitness V.allValuesFrom (by decide) c1 y1)
      avf_sp := fun c1 _ _ _ y hav =>
        absurd hav (not_mem_pred ooWitness V.allValuesFrom (by decide) c1 y)
      dom_sc := fun p c1 _ hd => absurd hd (not_mem_pred ooWitness V.domain (by decide) p c1)
      dom_sp := fun _ p2 c hd => absurd hd (not_mem_pred ooWitness V.domain (by decide) p2 c)
      rng_sc := fun p c1 _ hr => absurd hr (not_mem_pred ooWitness V.range (by decide) p c1)
      rng_sp := fun _ p2 c hr => absurd hr (not_mem_pred ooWitness V.range (by decide) p2 c)
      fp := fun p hp => absurd hp (not_typed ooWitness V.functionalProperty (by decide) p)
      maxqc3 := fun r _ _ h =>
        absurd h (not_mem_pred ooWitness V.maxQualifiedCardinality (by decide) r V.one) }
  facts := fun t ht => List.mem_cons_of_mem _ (List.mem_cons_of_mem _ ht)
  int := by
    intro c l _ hc
    exact absurd hc (not_mem_pred ooPremises V.intersectionOf (by decide) c l)
  int2 := by
    intro c l _ hc
    exact absurd hc (not_mem_pred ooPremises V.intersectionOf (by decide) c l)
  uni := by intro c l _ hc; exact absurd hc (not_mem_pred ooPremises V.unionOf (by decide) c l)
  oneOf := by
    intro c l ms hc hchain m hm
    obtain ⟨rfl, rfl⟩ := oo_only_oneOf _ hc rfl
    rw [oo_chain_l0 ms hchain] at hm
    show (⟨m, V.type, tE⟩ : Triple) ∈ ooWitness
    rcases List.mem_cons.mp hm with rfl | hm
    · decide
    · rw [List.mem_singleton] at hm
      subst hm
      decide
  spo2 := by
    intro p l _ hp
    exact absurd hp (not_mem_pred ooPremises V.propertyChainAxiom (by decide) p l)
  key := by
    intro p l _ hp
    exact absurd hp (not_mem_pred ooPremises V.hasKey (by decide) p l)

/-- **`cls-oo` earns its conclusion.** Proved for an arbitrary model. -/
theorem an_enumerated_member_is_entailed : Entails ooPremises ⟨tA, V.type, tE⟩ := by
  intro I M
  have hchain : Chain ooPremises oL0 [tA, tB] := by
    refine Chain.cons (l' := oL1) (by simp [ooPremises]) (by simp [ooPremises]) ?_
    exact Chain.cons (l' := V.nil) (by simp [ooPremises]) (by simp [ooPremises]) Chain.nil
  exact M.oneOf tE oL0 [tA, tB] (by simp [ooPremises]) hchain tA (by simp)

/-- **And it stops at the members.** The condition says the class holds at
least the listed members; it does not say it holds no others, so an individual
the list never mentions is not entailed to be one.

Two separate things are wrong with the old reading of this theorem, and both are
recorded rather than repaired.

FIRST, it is not the detector `Semantics.lean` used to nominate it as. `ooWitness`
is `[a rdf:type E, b rdf:type E] ++ ooPremises`, so `ICEXT(E)` is exactly the two
listed members and already satisfies Table 5.5's full equality. The witness
passes unchanged whether or not the missing `⊆` half is present, so it cannot
detect that half's absence. That omission is currently undetected by anything in
this repository.

SECOND, an earlier version of this docstring said the result was about the
`Conditions` model class and could not escape it, on the ground that bridge
coherence puts every predicate `ooWitness` uses into `IP` and `sp_bwd` then forces
reflexive `rdfs:subPropertyOf` triples the graph lacks. That is wrong twice over:
bridge coherence is a property one model in `W3CWitness.lean` happens to have and
not a field of `W3CModel`, and `IP` is a free parameter that the refuter chooses.
Choose `IP := fun _ => False` and this very interpretation is a `W3CModel`.
`an_unlisted_individual_is_not_w3c_entailed` is the transfer, and it needs
`ooWitness` exactly as it stands. Table 5.5's equality is the only field it has to
earn, and it satisfies it in both directions, which is the first point read the
other way round. -/
theorem an_unlisted_individual_is_not_entailed : ¬ Entails ooPremises ⟨tZ, V.type, tE⟩ :=
  fun h =>
    absurd (h (herbrand ooWitness) oo_witness_is_a_model)
      (by decide : (⟨tZ, V.type, tE⟩ : Triple) ∉ ooWitness)

/-! ### `cls-int2` takes the intersection apart, and `cls-int1` still needs every member -/

def tK : Term := "<e:K>"
def tM1 : Term := "<e:M1>"
def tM2 : Term := "<e:M2>"
def tw : Term := "<e:w>"
def tv : Term := "<e:v>"
def iL0 : Term := "_:i0"
def iL1 : Term := "_:i1"

/-- `K = M1 ⊓ M2`, `w` is a `K`, and `v` is an `M1` and nothing else. -/
def intPremises : List Triple :=
  [ ⟨tK, V.intersectionOf, iL0⟩,
    ⟨iL0, V.first, tM1⟩, ⟨iL0, V.rest, iL1⟩,
    ⟨iL1, V.first, tM2⟩, ⟨iL1, V.rest, V.nil⟩,
    ⟨tw, V.type, tK⟩,
    ⟨tv, V.type, tM1⟩ ]

/-- The premises plus the two typings `cls-int2` draws for `w`. Nothing puts
`v` in `K`, which is the second theorem. -/
def intWitness : List Triple := ⟨tw, V.type, tM1⟩ :: ⟨tw, V.type, tM2⟩ :: intPremises

private theorem i_l0_first : ∀ t ∈ intPremises, t.s = iL0 → t.p = V.first → t.o = tM1 := by decide
private theorem i_l0_rest : ∀ t ∈ intPremises, t.s = iL0 → t.p = V.rest → t.o = iL1 := by decide
private theorem i_l1_first : ∀ t ∈ intPremises, t.s = iL1 → t.p = V.first → t.o = tM2 := by decide
private theorem i_l1_rest : ∀ t ∈ intPremises, t.s = iL1 → t.p = V.rest → t.o = V.nil := by decide
private theorem i_no_nil_subject : ∀ t ∈ intPremises, t.s ≠ V.nil := by decide
/-- Not `private`: `W3CWitness.lean` reads it to transfer
`membership_in_one_member_does_not_give_the_intersection` to the conforming
model class. -/
theorem i_only_int :
    ∀ t ∈ intPremises, t.p = V.intersectionOf → t.s = tK ∧ t.o = iL0 := by decide

/-- Anything that is both an `M1` and an `M2` in this graph is already a `K`,
so `int` holds. `v` is an `M1` and not an `M2`, so it does not trigger it. -/
private theorem i_int_closed : ∀ t ∈ intWitness, ∀ u ∈ intWitness,
    (t.p = V.type ∧ t.o = tM1 ∧ u.p = V.type ∧ u.o = tM2 ∧ u.s = t.s) →
      (⟨t.s, V.type, tK⟩ : Triple) ∈ intWitness := by decide

/-- Anything that is a `K` is already both, so `int2` holds. -/
private theorem i_int2_closed : ∀ t ∈ intWitness, t.p = V.type → t.o = tK →
    (⟨t.s, V.type, tM1⟩ : Triple) ∈ intWitness ∧
      (⟨t.s, V.type, tM2⟩ : Triple) ∈ intWitness := by decide

private theorem i_chain_nil : ∀ ms, Chain intPremises V.nil ms → ms = [] := by
  intro ms h
  rcases chain_inv h with ⟨_, rfl⟩ | ⟨_, _, _, _, h1, _, _⟩
  · rfl
  · exact absurd rfl (i_no_nil_subject _ h1)

private theorem i_chain_l1 : ∀ ms, Chain intPremises iL1 ms → ms = [tM2] := by
  intro ms h
  rcases chain_inv h with ⟨hn, _⟩ | ⟨m, l', ms', rfl, h1, h2, hr⟩
  · exact absurd hn (by decide)
  · have hm : m = tM2 := i_l1_first _ h1 rfl rfl
    have hl : l' = V.nil := i_l1_rest _ h2 rfl rfl
    subst hm; subst hl
    rw [i_chain_nil _ hr]

/-- Not `private`, for the same reason as `i_only_int`. -/
theorem i_chain_l0 : ∀ ms, Chain intPremises iL0 ms → ms = [tM1, tM2] := by
  intro ms h
  rcases chain_inv h with ⟨hn, _⟩ | ⟨m, l', ms', rfl, h1, h2, hr⟩
  · exact absurd hn (by decide)
  · have hm : m = tM1 := i_l0_first _ h1 rfl rfl
    have hl : l' = iL1 := i_l0_rest _ h2 rfl rfl
    subst hm; subst hl
    rw [i_chain_l1 _ hr]

theorem int_witness_is_a_model : Model (herbrand intWitness) intPremises where
  conds :=
    { sc_sub := fun a b hab => absurd hab (not_mem_pred intWitness V.subClassOf (by decide) a b)
      sc_trans := fun a b _ hab =>
        absurd hab (not_mem_pred intWitness V.subClassOf (by decide) a b)
      sp_sub := fun a b hab => absurd hab (not_mem_pred intWitness V.subPropertyOf (by decide) a b)
      sp_trans := fun a b _ hab =>
        absurd hab (not_mem_pred intWitness V.subPropertyOf (by decide) a b)
      dom := fun p c hpc => absurd hpc (not_mem_pred intWitness V.domain (by decide) p c)
      rng := fun p c hpc => absurd hpc (not_mem_pred intWitness V.range (by decide) p c)
      trp := fun p hp => absurd hp (not_typed intWitness V.transitiveProperty (by decide) p)
      symp := fun p hp => absurd hp (not_typed intWitness V.symmetricProperty (by decide) p)
      inv := fun p q hpq => absurd hpq (not_mem_pred intWitness V.inverseOf (by decide) p q)
      same := fun a b hab => absurd hab (not_mem_pred intWitness V.sameAs (by decide) a b)
      eqc := fun a b hab => absurd hab (not_mem_pred intWitness V.equivalentClass (by decide) a b)
      eqp := fun a b hab =>
        absurd hab (not_mem_pred intWitness V.equivalentProperty (by decide) a b)
      svf := fun r p _ hop => absurd hop (not_mem_pred intWitness V.onProperty (by decide) r p)
      avf := fun r p _ hop => absurd hop (not_mem_pred intWitness V.onProperty (by decide) r p)
      hv := fun r p _ hop => absurd hop (not_mem_pred intWitness V.onProperty (by decide) r p)
      svf_sc := fun c1 _ _ y1 _ hsv =>
        absurd hsv (not_mem_pred intWitness V.someValuesFrom (by decide) c1 y1)
      svf_sp := fun c1 _ _ _ y hsv =>
        absurd hsv (not_mem_pred intWitness V.someValuesFrom (by decide) c1 y)
      avf_sc := fun c1 _ _ y1 _ hav =>
        absurd hav (not_mem_pred intWitness V.allValuesFrom (by decide) c1 y1)
      avf_sp := fun c1 _ _ _ y hav =>
        absurd hav (not_mem_pred intWitness V.allValuesFrom (by decide) c1 y)
      dom_sc := fun p c1 _ hd => absurd hd (not_mem_pred intWitness V.domain (by decide) p c1)
      dom_sp := fun _ p2 c hd => absurd hd (not_mem_pred intWitness V.domain (by decide) p2 c)
      rng_sc := fun p c1 _ hr => absurd hr (not_mem_pred intWitness V.range (by decide) p c1)
      rng_sp := fun _ p2 c hr => absurd hr (not_mem_pred intWitness V.range (by decide) p2 c)
      fp := fun p hp => absurd hp (not_typed intWitness V.functionalProperty (by decide) p)
      maxqc3 := fun r _ _ h =>
        absurd h (not_mem_pred intWitness V.maxQualifiedCardinality (by decide) r V.one) }
  facts := fun t ht => List.mem_cons_of_mem _ (List.mem_cons_of_mem _ ht)
  int := by
    intro c l ms hc hchain x hx
    obtain ⟨rfl, rfl⟩ := i_only_int _ hc rfl
    have hms := i_chain_l0 ms hchain
    subst hms
    exact i_int_closed _ (hx tM1 (by simp)) _ (hx tM2 (by simp)) ⟨rfl, rfl, rfl, rfl, rfl⟩
  int2 := by
    intro c l ms hc hchain x hx m hm
    obtain ⟨rfl, rfl⟩ := i_only_int _ hc rfl
    have hms := i_chain_l0 ms hchain
    subst hms
    obtain ⟨h1, h2⟩ := i_int2_closed ⟨x, V.type, tK⟩ hx rfl rfl
    rcases List.mem_cons.mp hm with rfl | hm
    · exact h1
    · rw [List.mem_singleton] at hm
      subst hm
      exact h2
  uni := by intro c l _ hc; exact absurd hc (not_mem_pred intPremises V.unionOf (by decide) c l)
  oneOf := by intro c l _ hc; exact absurd hc (not_mem_pred intPremises V.oneOf (by decide) c l)
  spo2 := by
    intro p l _ hp
    exact absurd hp (not_mem_pred intPremises V.propertyChainAxiom (by decide) p l)
  key := by
    intro p l _ hp
    exact absurd hp (not_mem_pred intPremises V.hasKey (by decide) p l)

/-- **`cls-int2` earns its conclusion.** Being a `K` makes `w` an `M1`. -/
theorem a_member_of_the_intersection_is_entailed : Entails intPremises ⟨tw, V.type, tM1⟩ := by
  intro I M
  have hchain : Chain intPremises iL0 [tM1, tM2] := by
    refine Chain.cons (l' := iL1) (by simp [intPremises]) (by simp [intPremises]) ?_
    exact Chain.cons (l' := V.nil) (by simp [intPremises]) (by simp [intPremises]) Chain.nil
  exact M.int2 tK iL0 [tM1, tM2] (by simp [intPremises]) hchain (I.ι tw)
    (M.facts ⟨tw, V.type, tK⟩ (by simp [intPremises])) tM1 (by simp)

/-- **And the converse still needs every member.** `v` is an `M1` and no model
has to make it a `K`, so `cls-int1` has lost nothing to `cls-int2`.

This transfers to the `W3CModel` class with `intWitness` unchanged, as
`membership_in_one_member_is_not_w3c_enough`, by the same `IP := fun _ => False`
reading as the `owl:oneOf` pair above. Table 5.4's equality holds here in both
directions, because `w` is the only `K` and also the only thing that is both an
`M1` and an `M2`; `v` is an `M1` and not an `M2`, which is what keeps the equality
true and the conclusion false at once.

An earlier version of this docstring said the opposite, on the ground that bridge
coherence forces `rdf:type`, `owl:intersectionOf`, `rdf:first` and `rdf:rest` into
`IP` and `sp_bwd` then demands four `rdfs:subPropertyOf` triples. `W3CModel` does
not require bridge coherence and `IP` is free. -/
theorem membership_in_one_member_does_not_give_the_intersection :
    ¬ Entails intPremises ⟨tv, V.type, tK⟩ := fun h =>
  absurd (h (herbrand intWitness) int_witness_is_a_model)
    (by decide : (⟨tv, V.type, tK⟩ : Triple) ∉ intWitness)

/-! ### `prp-spo2` follows a chain to its end, with the axiom and with every link

`spoPremises` is the ontology of issue #504: `t` has the property chain `r`, `s` as an RDF list, and
`a r b`, `b s c` are asserted. The engine inferred nothing from it.

Four statements, where the other list sections have two. The certificate the engine now writes for
this graph is accepted by `checkCert`, so the arm fires. Its conclusion `a t c` is entailed, proved
for an arbitrary model. Take the one `owl:propertyChainAxiom` triple away and the same conclusion is
refuted, so the arm is not concluding something the two assertions give anyway. And with the axiom
in place the first link alone does not give `a t b`, so the condition asks for the whole path. -/

def pcT : Term := "<e:t>"
def pcR : Term := "<e:r>"
def pcS : Term := "<e:s>"
def pcA : Term := "<e:a>"
def pcB : Term := "<e:b>"
def pcC : Term := "<e:c>"
def pcL0 : Term := "_:p0"
def pcL1 : Term := "_:p1"

/-- The list `(r s)`, `a r b` and `b s c`, and no chain axiom. -/
def spoWithoutAxiom : List Triple :=
  [ ⟨pcL0, V.first, pcR⟩, ⟨pcL0, V.rest, pcL1⟩,
    ⟨pcL1, V.first, pcS⟩, ⟨pcL1, V.rest, V.nil⟩,
    ⟨pcA, pcR, pcB⟩, ⟨pcB, pcS, pcC⟩ ]

/-- The same six triples under the one that makes the list a chain axiom of `t`. -/
def spoPremises : List Triple := ⟨pcT, V.propertyChainAxiom, pcL0⟩ :: spoWithoutAxiom

/-- The step the engine writes, in the premise order `Rules.lean` documents: the axiom triple, the
list chain, then the path. -/
def spoStep : Step :=
  { rule := .prpSpo2
    premises :=
      [ ⟨pcT, V.propertyChainAxiom, pcL0⟩,
        ⟨pcL0, V.first, pcR⟩, ⟨pcL0, V.rest, pcL1⟩,
        ⟨pcL1, V.first, pcS⟩, ⟨pcL1, V.rest, V.nil⟩,
        ⟨pcA, pcR, pcB⟩, ⟨pcB, pcS, pcC⟩ ]
    conclusion := ⟨pcA, pcT, pcC⟩ }

/-- `checkCert` on a one-step certificate is `checkStep` with list membership for "asserted" and
nothing derived. `checkCert` keeps both sets in a `Std.HashSet`, whose hash the kernel cannot
evaluate, so `decide` cannot run it; this rewrites the two lookups into forms it can. -/
theorem checkCert_single (G : List Triple) (st : Step) :
    checkCert G [st] = checkStep (fun t => decide (t ∈ G)) (fun _ => false) st := by
  have hin : (fun t => (Std.HashSet.ofList G).contains t) = fun t => decide (t ∈ G) := by
    funext t
    simp
  have hd : (fun t => (∅ : Std.HashSet Triple).contains t) = fun _ => false := by
    funext t
    simp
  simp only [checkCert, checkAll, hin, hd, Bool.and_true]

/-- **The arm fires.** `checkCert`, the function `oo-cert` runs, accepts the certificate. -/
theorem the_chain_certificate_is_accepted : checkCert spoPremises [spoStep] = true := by
  rw [checkCert_single]
  decide

/-- What the accepted certificate is worth: `certificate_sound` applied to it. The next theorem
reaches the same conclusion from the condition directly. -/
theorem the_chain_certificate_entails_its_conclusion : Entails spoPremises ⟨pcA, pcT, pcC⟩ :=
  certificate_sound spoPremises [spoStep] the_chain_certificate_is_accepted spoStep (by simp)

/-! Four ways to get the step wrong, each refused. "Asserted" is membership in `spoPremises`, and
`derived` answers true to every triple there is, so nothing is refused for want of a premise. -/

/-- The two path triples the other way round. -/
theorem rejects_a_chain_path_in_the_wrong_order :
    checkStep (fun t => decide (t ∈ spoPremises)) (fun _ => true)
      { spoStep with premises :=
          [ ⟨pcT, V.propertyChainAxiom, pcL0⟩,
            ⟨pcL0, V.first, pcR⟩, ⟨pcL0, V.rest, pcL1⟩,
            ⟨pcL1, V.first, pcS⟩, ⟨pcL1, V.rest, V.nil⟩,
            ⟨pcB, pcS, pcC⟩, ⟨pcA, pcR, pcB⟩ ] } = false := by decide

/-- One link short: the path stops after `a r b`. -/
theorem rejects_a_chain_path_with_a_missing_link :
    checkStep (fun t => decide (t ∈ spoPremises)) (fun _ => true)
      { spoStep with premises :=
          [ ⟨pcT, V.propertyChainAxiom, pcL0⟩,
            ⟨pcL0, V.first, pcR⟩, ⟨pcL0, V.rest, pcL1⟩,
            ⟨pcL1, V.first, pcS⟩, ⟨pcL1, V.rest, V.nil⟩,
            ⟨pcA, pcR, pcB⟩ ] } = false := by decide

/-- The path is the right one and the conclusion names a different end. -/
theorem rejects_a_chain_path_that_does_not_end_at_the_conclusion :
    checkStep (fun t => decide (t ∈ spoPremises)) (fun _ => true)
      { spoStep with conclusion := ⟨pcA, pcT, pcB⟩ } = false := by decide

/-- A one-member list `(s)` that nobody asserted, under which `b s c` alone would be a `t` pair. -/
theorem rejects_a_chain_that_was_not_asserted :
    checkStep (fun t => decide (t ∈ spoPremises)) (fun _ => true)
      { rule := .prpSpo2
        premises :=
          [ ⟨pcT, V.propertyChainAxiom, pcL0⟩,
            ⟨pcL0, V.first, pcS⟩, ⟨pcL0, V.rest, V.nil⟩,
            ⟨pcB, pcS, pcC⟩ ]
        conclusion := ⟨pcB, pcT, pcC⟩ } = false := by decide

/-- **`prp-spo2` earns its conclusion.** Proved for an arbitrary model, from the condition and not
through the checker. -/
theorem a_chained_pair_is_entailed : Entails spoPremises ⟨pcA, pcT, pcC⟩ := by
  intro I M
  have hchain : Chain spoPremises pcL0 [pcR, pcS] := by
    refine Chain.cons (l' := pcL1) (by simp [spoPremises, spoWithoutAxiom])
      (by simp [spoPremises, spoWithoutAxiom]) ?_
    exact Chain.cons (l' := V.nil) (by simp [spoPremises, spoWithoutAxiom])
      (by simp [spoPremises, spoWithoutAxiom]) Chain.nil
  have h1 := M.facts ⟨pcA, pcR, pcB⟩ (by simp [spoPremises, spoWithoutAxiom])
  have h2 := M.facts ⟨pcB, pcS, pcC⟩ (by simp [spoPremises, spoWithoutAxiom])
  exact M.spo2 pcT pcL0 [pcR, pcS] (by simp [spoPremises]) hchain (by simp) _ _
    ⟨I.ι pcB, h1, I.ι pcC, h2, rfl⟩

/-- The Herbrand interpretation of the six triples. They use no reserved predicate at all, so every
condition holds for want of an instance, the chain condition included. -/
theorem spo_without_axiom_is_a_model : Model (herbrand spoWithoutAxiom) spoWithoutAxiom where
  conds :=
    { sc_sub := fun a b hab =>
        absurd hab (not_mem_pred spoWithoutAxiom V.subClassOf (by decide) a b)
      sc_trans := fun a b _ hab =>
        absurd hab (not_mem_pred spoWithoutAxiom V.subClassOf (by decide) a b)
      sp_sub := fun a b hab =>
        absurd hab (not_mem_pred spoWithoutAxiom V.subPropertyOf (by decide) a b)
      sp_trans := fun a b _ hab =>
        absurd hab (not_mem_pred spoWithoutAxiom V.subPropertyOf (by decide) a b)
      dom := fun p c hpc => absurd hpc (not_mem_pred spoWithoutAxiom V.domain (by decide) p c)
      rng := fun p c hpc => absurd hpc (not_mem_pred spoWithoutAxiom V.range (by decide) p c)
      trp := fun p hp => absurd hp (not_typed spoWithoutAxiom V.transitiveProperty (by decide) p)
      symp := fun p hp => absurd hp (not_typed spoWithoutAxiom V.symmetricProperty (by decide) p)
      inv := fun p q hpq => absurd hpq (not_mem_pred spoWithoutAxiom V.inverseOf (by decide) p q)
      same := fun a b hab => absurd hab (not_mem_pred spoWithoutAxiom V.sameAs (by decide) a b)
      eqc := fun a b hab =>
        absurd hab (not_mem_pred spoWithoutAxiom V.equivalentClass (by decide) a b)
      eqp := fun a b hab =>
        absurd hab (not_mem_pred spoWithoutAxiom V.equivalentProperty (by decide) a b)
      svf := fun r p _ hop =>
        absurd hop (not_mem_pred spoWithoutAxiom V.onProperty (by decide) r p)
      avf := fun r p _ hop =>
        absurd hop (not_mem_pred spoWithoutAxiom V.onProperty (by decide) r p)
      hv := fun r p _ hop =>
        absurd hop (not_mem_pred spoWithoutAxiom V.onProperty (by decide) r p)
      svf_sc := fun c1 _ _ y1 _ hsv =>
        absurd hsv (not_mem_pred spoWithoutAxiom V.someValuesFrom (by decide) c1 y1)
      svf_sp := fun c1 _ _ _ y hsv =>
        absurd hsv (not_mem_pred spoWithoutAxiom V.someValuesFrom (by decide) c1 y)
      avf_sc := fun c1 _ _ y1 _ hav =>
        absurd hav (not_mem_pred spoWithoutAxiom V.allValuesFrom (by decide) c1 y1)
      avf_sp := fun c1 _ _ _ y hav =>
        absurd hav (not_mem_pred spoWithoutAxiom V.allValuesFrom (by decide) c1 y)
      dom_sc := fun p c1 _ hd =>
        absurd hd (not_mem_pred spoWithoutAxiom V.domain (by decide) p c1)
      dom_sp := fun _ p2 c hd =>
        absurd hd (not_mem_pred spoWithoutAxiom V.domain (by decide) p2 c)
      rng_sc := fun p c1 _ hr =>
        absurd hr (not_mem_pred spoWithoutAxiom V.range (by decide) p c1)
      rng_sp := fun _ p2 c hr =>
        absurd hr (not_mem_pred spoWithoutAxiom V.range (by decide) p2 c)
      fp := fun p hp => absurd hp (not_typed spoWithoutAxiom V.functionalProperty (by decide) p)
      maxqc3 := fun r _ _ h =>
        absurd h (not_mem_pred spoWithoutAxiom V.maxQualifiedCardinality (by decide) r V.one) }
  facts := fun _ ht => ht
  int := by
    intro c l _ hc
    exact absurd hc (not_mem_pred spoWithoutAxiom V.intersectionOf (by decide) c l)
  int2 := by
    intro c l _ hc
    exact absurd hc (not_mem_pred spoWithoutAxiom V.intersectionOf (by decide) c l)
  uni := by
    intro c l _ hc
    exact absurd hc (not_mem_pred spoWithoutAxiom V.unionOf (by decide) c l)
  oneOf := by
    intro c l _ hc
    exact absurd hc (not_mem_pred spoWithoutAxiom V.oneOf (by decide) c l)
  spo2 := by
    intro p l _ hp
    exact absurd hp (not_mem_pred spoWithoutAxiom V.propertyChainAxiom (by decide) p l)
  key := by
    intro p l _ hp
    exact absurd hp (not_mem_pred spoWithoutAxiom V.hasKey (by decide) p l)

/-- **And the conclusion is owed to the axiom.** The list, `a r b` and `b s c` are all still there;
only `t owl:propertyChainAxiom l` is gone, and `a t c` no longer follows. So the step
`the_chain_certificate_is_accepted` accepts is not one the two assertions would license alone.

This transfers to the `W3CModel` class with the same interpretation, as
`W3CWitness.lean`'s `without_the_chain_axiom_the_pair_is_not_w3c_entailed`. -/
theorem without_the_chain_axiom_the_pair_is_not_entailed :
    ¬ Entails spoWithoutAxiom ⟨pcA, pcT, pcC⟩ := fun h =>
  absurd (h (herbrand spoWithoutAxiom) spo_without_axiom_is_a_model)
    (by decide : (⟨pcA, pcT, pcC⟩ : Triple) ∉ spoWithoutAxiom)

/-- The premises plus the one pair `prp-spo2` draws, and nothing else. In particular no `a t b`. -/
def spoWitness : List Triple := ⟨pcA, pcT, pcC⟩ :: spoPremises

private theorem spo_l0_first : ∀ t ∈ spoPremises, t.s = pcL0 → t.p = V.first → t.o = pcR := by
  decide
private theorem spo_l0_rest : ∀ t ∈ spoPremises, t.s = pcL0 → t.p = V.rest → t.o = pcL1 := by
  decide
private theorem spo_l1_first : ∀ t ∈ spoPremises, t.s = pcL1 → t.p = V.first → t.o = pcS := by
  decide
private theorem spo_l1_rest : ∀ t ∈ spoPremises, t.s = pcL1 → t.p = V.rest → t.o = V.nil := by
  decide
private theorem spo_no_nil_subject : ∀ t ∈ spoPremises, t.s ≠ V.nil := by decide
/-- Not `private`: `W3CWitness.lean` reads it to transfer `one_link_of_the_chain_is_not_the_chain`
to the `W3CModel` class. -/
theorem spo_only_axiom :
    ∀ t ∈ spoPremises, t.p = V.propertyChainAxiom → t.s = pcT ∧ t.o = pcL0 := by decide

private theorem spo_chain_nil : ∀ ms, Chain spoPremises V.nil ms → ms = [] := by
  intro ms h
  rcases chain_inv h with ⟨_, rfl⟩ | ⟨_, _, _, _, h1, _, _⟩
  · rfl
  · exact absurd rfl (spo_no_nil_subject _ h1)

private theorem spo_chain_l1 : ∀ ms, Chain spoPremises pcL1 ms → ms = [pcS] := by
  intro ms h
  rcases chain_inv h with ⟨hn, _⟩ | ⟨m, l', ms', rfl, h1, h2, hr⟩
  · exact absurd hn (by decide)
  · have hm : m = pcS := spo_l1_first _ h1 rfl rfl
    have hl : l' = V.nil := spo_l1_rest _ h2 rfl rfl
    subst hm; subst hl
    rw [spo_chain_nil _ hr]

/-- Not `private`, for the same reason as `spo_only_axiom`. -/
theorem spo_chain_l0 : ∀ ms, Chain spoPremises pcL0 ms → ms = [pcR, pcS] := by
  intro ms h
  rcases chain_inv h with ⟨hn, _⟩ | ⟨m, l', ms', rfl, h1, h2, hr⟩
  · exact absurd hn (by decide)
  · have hm : m = pcR := spo_l0_first _ h1 rfl rfl
    have hl : l' = pcL1 := spo_l0_rest _ h2 rfl rfl
    subst hm; subst hl
    rw [spo_chain_l1 _ hr]

/-- Every `r` step followed by an `s` step in this graph already has its `t` pair, so the chain
condition holds, and it holds at a real instance. Not `private`, for the same reason as
`spo_only_axiom`. -/
theorem spo_path_closed : ∀ t ∈ spoWitness, ∀ u ∈ spoWitness,
    (t.p = pcR ∧ u.p = pcS ∧ u.s = t.o) → (⟨t.s, pcT, u.o⟩ : Triple) ∈ spoWitness := by decide

/-- The chain condition for `herbrand spoWitness`, stated once because the `Model` here and the
`W3CModel` in `W3CWitness.lean` both read it. -/
theorem spo_witness_chain : ∀ p l ps, (⟨p, V.propertyChainAxiom, l⟩ : Triple) ∈ spoPremises →
    Chain spoPremises l ps → ps ≠ [] →
    ∀ x y, (herbrand spoWitness).path ps x y →
      (herbrand spoWitness).iext ((herbrand spoWitness).ι p) x y := by
  intro p l ps hp hchain _ x y hpath
  obtain ⟨rfl, rfl⟩ := spo_only_axiom _ hp rfl
  have hps := spo_chain_l0 ps hchain
  subst hps
  obtain ⟨z, h1, z', h2, rfl⟩ := hpath
  exact spo_path_closed ⟨x, pcR, z⟩ h1 ⟨z, pcS, z'⟩ h2 ⟨rfl, rfl, rfl⟩

theorem spo_witness_is_a_model : Model (herbrand spoWitness) spoPremises where
  conds :=
    { sc_sub := fun a b hab => absurd hab (not_mem_pred spoWitness V.subClassOf (by decide) a b)
      sc_trans := fun a b _ hab =>
        absurd hab (not_mem_pred spoWitness V.subClassOf (by decide) a b)
      sp_sub := fun a b hab => absurd hab (not_mem_pred spoWitness V.subPropertyOf (by decide) a b)
      sp_trans := fun a b _ hab =>
        absurd hab (not_mem_pred spoWitness V.subPropertyOf (by decide) a b)
      dom := fun p c hpc => absurd hpc (not_mem_pred spoWitness V.domain (by decide) p c)
      rng := fun p c hpc => absurd hpc (not_mem_pred spoWitness V.range (by decide) p c)
      trp := fun p hp => absurd hp (not_typed spoWitness V.transitiveProperty (by decide) p)
      symp := fun p hp => absurd hp (not_typed spoWitness V.symmetricProperty (by decide) p)
      inv := fun p q hpq => absurd hpq (not_mem_pred spoWitness V.inverseOf (by decide) p q)
      same := fun a b hab => absurd hab (not_mem_pred spoWitness V.sameAs (by decide) a b)
      eqc := fun a b hab => absurd hab (not_mem_pred spoWitness V.equivalentClass (by decide) a b)
      eqp := fun a b hab =>
        absurd hab (not_mem_pred spoWitness V.equivalentProperty (by decide) a b)
      svf := fun r p _ hop => absurd hop (not_mem_pred spoWitness V.onProperty (by decide) r p)
      avf := fun r p _ hop => absurd hop (not_mem_pred spoWitness V.onProperty (by decide) r p)
      hv := fun r p _ hop => absurd hop (not_mem_pred spoWitness V.onProperty (by decide) r p)
      svf_sc := fun c1 _ _ y1 _ hsv =>
        absurd hsv (not_mem_pred spoWitness V.someValuesFrom (by decide) c1 y1)
      svf_sp := fun c1 _ _ _ y hsv =>
        absurd hsv (not_mem_pred spoWitness V.someValuesFrom (by decide) c1 y)
      avf_sc := fun c1 _ _ y1 _ hav =>
        absurd hav (not_mem_pred spoWitness V.allValuesFrom (by decide) c1 y1)
      avf_sp := fun c1 _ _ _ y hav =>
        absurd hav (not_mem_pred spoWitness V.allValuesFrom (by decide) c1 y)
      dom_sc := fun p c1 _ hd => absurd hd (not_mem_pred spoWitness V.domain (by decide) p c1)
      dom_sp := fun _ p2 c hd => absurd hd (not_mem_pred spoWitness V.domain (by decide) p2 c)
      rng_sc := fun p c1 _ hr => absurd hr (not_mem_pred spoWitness V.range (by decide) p c1)
      rng_sp := fun _ p2 c hr => absurd hr (not_mem_pred spoWitness V.range (by decide) p2 c)
      fp := fun p hp => absurd hp (not_typed spoWitness V.functionalProperty (by decide) p)
      maxqc3 := fun r _ _ h =>
        absurd h (not_mem_pred spoWitness V.maxQualifiedCardinality (by decide) r V.one) }
  facts := fun t ht => List.mem_cons_of_mem _ ht
  int := by
    intro c l _ hc
    exact absurd hc (not_mem_pred spoPremises V.intersectionOf (by decide) c l)
  int2 := by
    intro c l _ hc
    exact absurd hc (not_mem_pred spoPremises V.intersectionOf (by decide) c l)
  uni := by intro c l _ hc; exact absurd hc (not_mem_pred spoPremises V.unionOf (by decide) c l)
  oneOf := by intro c l _ hc; exact absurd hc (not_mem_pred spoPremises V.oneOf (by decide) c l)
  spo2 := spo_witness_chain
  key := fun c l _ hc => absurd hc (not_mem_pred spoPremises V.hasKey (by decide) c l)

/-- **And it needs every link.** `a r b` is the first step of the chain and no model has to make it
a `t` pair, so the condition asks for the whole path and not for a prefix of it.

This transfers to the `W3CModel` class with `spoWitness` unchanged, as
`one_link_of_the_chain_is_not_the_w3c_chain`. -/
theorem one_link_of_the_chain_is_not_the_chain :
    ¬ Entails spoPremises ⟨pcA, pcT, pcB⟩ := fun h =>
  absurd (h (herbrand spoWitness) spo_witness_is_a_model)
    (by decide : (⟨pcA, pcT, pcB⟩ : Triple) ∉ spoWitness)

/-! ### `prp-fp` and `cls-maxqc3`, and why their premises have no Herbrand model

`prp-fp` and `cls-maxqc3` are the first rules here whose conclusion is an identity, and that changes
what a witness has to be. Every section above settles its results on the Herbrand interpretation of
a finite graph, where a term denotes itself. That cannot serve the POSITIVE half here. The premises
of either rule, written with two different terms for the two values, entail `y1 owl:sameAs y2`,
`Conditions.same` then makes the two denotations equal, and in a Herbrand interpretation two
different spellings are never equal. `no_herbrand_interpretation_models_the_fp_premises` and
`no_herbrand_interpretation_models_the_maxqc3_premises` are that remark as theorems.

So the question a reader should ask is whether those premises have a model at all, because if they
had none both rules would be sound for want of anything to check. They have one: `W3CWitness.lean`'s
`mergeI false`, a finite interpretation in which `y1` and `y2` denote one element (and `w1`, `w2`
another), is a `W3CModel` of both premise graphs and so a `Model` of them
(`the_fp_premises_have_a_model` and `the_maxqc3_premises_have_a_model` in that file). It lives there
and not here because it is a hand-built structure of the same kind as `live`, and because proving it
against the specification-strength conditions gives the `Model` for nothing.

What is here, per rule, is the rest. `checkCert` accepts the certificate, so the arm fires. The
conclusion is entailed, proved for an arbitrary model from the condition and not through the
checker. Take one premise away (the functional typing for `prp-fp`, the typing of the second filler
for `cls-maxqc3`) and the same conclusion is refuted, on a Herbrand interpretation of what is left.
And the forged steps are refused, among them the two wrong literals a `cls-maxqc3` step could carry.

The `cls-maxqc3` countermodel shows something the docstring of `Conditions.maxqc3` says in words.
The weakened premises still type `u` into the restriction with one filler `w1` in the class, so the
condition applies at `y1 = y2 = w1` and concludes `w1 owl:sameAs w1`. The witness has to carry that
one reflexive pair, and `the_weakened_maxqc3_premises_force_a_reflexive_pair` proves the bare
Herbrand interpretation without it is not a model. That is exactly how much of Table 5.9's
right-to-left half the condition assumes: the pairs the cell has already proved equal, and no
others. `w2 owl:sameAs w2` is not in the witness and nothing asks for it. -/

def fpF : Term := "<e:f>"
def fpX : Term := "<e:x>"
def fpY1 : Term := "<e:y1>"
def fpY2 : Term := "<e:y2>"

/-- `x f y1` and `x f y2`, and nothing saying `f` is functional. -/
def fpWithoutTyping : List Triple := [⟨fpX, fpF, fpY1⟩, ⟨fpX, fpF, fpY2⟩]

/-- The same two triples under the one that types `f` as an `owl:FunctionalProperty`. -/
def fpPremises : List Triple := ⟨fpF, V.type, V.functionalProperty⟩ :: fpWithoutTyping

/-- The step the engine writes, in the premise order `Rules.lean` documents: the typing, then the
two value triples. -/
def fpStep : Step :=
  { rule := .prpFp
    premises := [⟨fpF, V.type, V.functionalProperty⟩, ⟨fpX, fpF, fpY1⟩, ⟨fpX, fpF, fpY2⟩]
    conclusion := ⟨fpY1, V.sameAs, fpY2⟩ }

/-- **The `prp-fp` arm fires.** `checkCert`, the function `oo-cert` runs, accepts the certificate. -/
theorem the_fp_certificate_is_accepted : checkCert fpPremises [fpStep] = true := by
  rw [checkCert_single]
  decide

/-- What the accepted certificate is worth: `certificate_sound` applied to it. -/
theorem the_fp_certificate_entails_its_conclusion : Entails fpPremises ⟨fpY1, V.sameAs, fpY2⟩ :=
  certificate_sound fpPremises [fpStep] the_fp_certificate_is_accepted fpStep (by simp)

/-- The engine does not write the reflexive conclusion `y1 owl:sameAs y1`, and the checker accepts
a step that draws it: one value triple cited twice is an instance of the rule like any other. -/
theorem a_reflexive_fp_conclusion_is_accepted :
    checkCert fpPremises
      [{ rule := .prpFp
         premises := [⟨fpF, V.type, V.functionalProperty⟩, ⟨fpX, fpF, fpY1⟩, ⟨fpX, fpF, fpY1⟩]
         conclusion := ⟨fpY1, V.sameAs, fpY1⟩ }] = true := by
  rw [checkCert_single]
  decide

/-! Three ways to get the `prp-fp` step wrong. In the first two `derived` answers true to every
triple, so nothing is refused for want of a premise; the third is refused for exactly that. -/

/-- A value triple before the typing. -/
theorem rejects_fp_premises_in_the_wrong_order :
    checkStep (fun t => decide (t ∈ fpPremises)) (fun _ => true)
      { fpStep with premises :=
          [⟨fpX, fpF, fpY1⟩, ⟨fpF, V.type, V.functionalProperty⟩, ⟨fpX, fpF, fpY2⟩] } = false := by
  decide

/-- The two values hang off different subjects, which is no evidence that they coincide. -/
theorem rejects_fp_values_of_two_different_subjects :
    checkStep (fun t => decide (t ∈ fpPremises)) (fun _ => true)
      { fpStep with premises :=
          [⟨fpF, V.type, V.functionalProperty⟩, ⟨fpX, fpF, fpY1⟩, ⟨fpY1, fpF, fpY2⟩] } = false := by
  decide

/-- The same step over the graph that does not type `f`: the typing is neither asserted nor
derived, and the certificate is refused. -/
theorem rejects_fp_without_the_functional_typing :
    checkCert fpWithoutTyping [fpStep] = false := by
  rw [checkCert_single]
  decide

/-- **`prp-fp` earns its conclusion.** Proved for an arbitrary model, from `Conditions.fp` and not
through the checker. -/
theorem two_values_of_a_functional_property_are_identified :
    Entails fpPremises ⟨fpY1, V.sameAs, fpY2⟩ := by
  intro I M
  have h1 := M.facts ⟨fpF, V.type, V.functionalProperty⟩ (by simp [fpPremises])
  have h2 := M.facts ⟨fpX, fpF, fpY1⟩ (by simp [fpPremises, fpWithoutTyping])
  have h3 := M.facts ⟨fpX, fpF, fpY2⟩ (by simp [fpPremises, fpWithoutTyping])
  exact M.conds.fp _ h1 _ _ _ h2 h3

/-- **No Herbrand interpretation is a model of these premises**, whatever graph it is read off.
A model satisfies `y1 owl:sameAs y2` by the theorem above, `Conditions.same` turns that into an
equation between two denotations, and a Herbrand denotation is the term itself.

This is why the model of `fpPremises` is not in this file. It is `mergeI false` in
`W3CWitness.lean`, on a domain where the two terms denote one element. -/
theorem no_herbrand_interpretation_models_the_fp_premises (H : List Triple) :
    ¬ Model (herbrand H) fpPremises := fun M =>
  absurd (M.conds.same fpY1 fpY2 (two_values_of_a_functional_property_are_identified _ M))
    (by decide : fpY1 ≠ fpY2)

/-- The Herbrand interpretation of the two value triples. They use no reserved predicate and type
nothing, so every condition holds for want of an instance, `Conditions.fp` included. -/
theorem fp_without_typing_is_a_model : Model (herbrand fpWithoutTyping) fpWithoutTyping where
  conds :=
    { sc_sub := fun a b hab =>
        absurd hab (not_mem_pred fpWithoutTyping V.subClassOf (by decide) a b)
      sc_trans := fun a b _ hab =>
        absurd hab (not_mem_pred fpWithoutTyping V.subClassOf (by decide) a b)
      sp_sub := fun a b hab =>
        absurd hab (not_mem_pred fpWithoutTyping V.subPropertyOf (by decide) a b)
      sp_trans := fun a b _ hab =>
        absurd hab (not_mem_pred fpWithoutTyping V.subPropertyOf (by decide) a b)
      dom := fun p c hpc => absurd hpc (not_mem_pred fpWithoutTyping V.domain (by decide) p c)
      rng := fun p c hpc => absurd hpc (not_mem_pred fpWithoutTyping V.range (by decide) p c)
      trp := fun p hp => absurd hp (not_typed fpWithoutTyping V.transitiveProperty (by decide) p)
      symp := fun p hp => absurd hp (not_typed fpWithoutTyping V.symmetricProperty (by decide) p)
      inv := fun p q hpq => absurd hpq (not_mem_pred fpWithoutTyping V.inverseOf (by decide) p q)
      same := fun a b hab => absurd hab (not_mem_pred fpWithoutTyping V.sameAs (by decide) a b)
      eqc := fun a b hab =>
        absurd hab (not_mem_pred fpWithoutTyping V.equivalentClass (by decide) a b)
      eqp := fun a b hab =>
        absurd hab (not_mem_pred fpWithoutTyping V.equivalentProperty (by decide) a b)
      svf := fun r p _ hop => absurd hop (not_mem_pred fpWithoutTyping V.onProperty (by decide) r p)
      avf := fun r p _ hop => absurd hop (not_mem_pred fpWithoutTyping V.onProperty (by decide) r p)
      hv := fun r p _ hop => absurd hop (not_mem_pred fpWithoutTyping V.onProperty (by decide) r p)
      svf_sc := fun c1 _ _ y1 _ hsv =>
        absurd hsv (not_mem_pred fpWithoutTyping V.someValuesFrom (by decide) c1 y1)
      svf_sp := fun c1 _ _ _ y hsv =>
        absurd hsv (not_mem_pred fpWithoutTyping V.someValuesFrom (by decide) c1 y)
      avf_sc := fun c1 _ _ y1 _ hav =>
        absurd hav (not_mem_pred fpWithoutTyping V.allValuesFrom (by decide) c1 y1)
      avf_sp := fun c1 _ _ _ y hav =>
        absurd hav (not_mem_pred fpWithoutTyping V.allValuesFrom (by decide) c1 y)
      dom_sc := fun p c1 _ hd => absurd hd (not_mem_pred fpWithoutTyping V.domain (by decide) p c1)
      dom_sp := fun _ p2 c hd => absurd hd (not_mem_pred fpWithoutTyping V.domain (by decide) p2 c)
      rng_sc := fun p c1 _ hr => absurd hr (not_mem_pred fpWithoutTyping V.range (by decide) p c1)
      rng_sp := fun _ p2 c hr => absurd hr (not_mem_pred fpWithoutTyping V.range (by decide) p2 c)
      fp := fun p hp => absurd hp (not_typed fpWithoutTyping V.functionalProperty (by decide) p)
      maxqc3 := fun r _ _ h =>
        absurd h (not_mem_pred fpWithoutTyping V.maxQualifiedCardinality (by decide) r V.one) }
  facts := fun _ ht => ht
  int := fun c l _ hc => absurd hc (not_mem_pred fpWithoutTyping V.intersectionOf (by decide) c l)
  int2 := fun c l _ hc => absurd hc (not_mem_pred fpWithoutTyping V.intersectionOf (by decide) c l)
  uni := fun c l _ hc => absurd hc (not_mem_pred fpWithoutTyping V.unionOf (by decide) c l)
  oneOf := fun c l _ hc => absurd hc (not_mem_pred fpWithoutTyping V.oneOf (by decide) c l)
  spo2 := fun c l _ hc =>
    absurd hc (not_mem_pred fpWithoutTyping V.propertyChainAxiom (by decide) c l)
  key := fun c l _ hc =>
    absurd hc (not_mem_pred fpWithoutTyping V.hasKey (by decide) c l)

/-- **And the identity is owed to the typing.** Both value triples are still there; only
`f rdf:type owl:FunctionalProperty` is gone, and `y1 owl:sameAs y2` no longer follows. Two values of
a property that nobody called functional are two values.

This transfers to the `W3CModel` class on a structure whose `owl:sameAs` extension is the whole
diagonal, as `W3CWitness.lean`'s `without_the_functional_typing_the_values_are_not_w3c_identified`. -/
theorem without_the_functional_typing_the_values_are_not_identified :
    ¬ Entails fpWithoutTyping ⟨fpY1, V.sameAs, fpY2⟩ := fun h =>
  absurd (h (herbrand fpWithoutTyping) fp_without_typing_is_a_model)
    (by decide : (⟨fpY1, V.sameAs, fpY2⟩ : Triple) ∉ fpWithoutTyping)

def mqR : Term := "<e:R>"
def mqP : Term := "<e:g>"
def mqC : Term := "<e:C>"
def mqU : Term := "<e:u>"
def mqW1 : Term := "<e:w1>"
def mqW2 : Term := "<e:w2>"

/-- `R` is the restriction "at most one `g`-successor in `C`", `u` is in it, `u` has the two
`g`-successors `w1` and `w2`, and ONLY `w1` is typed `C`. -/
def mqWithoutSecondTyping : List Triple :=
  [ ⟨mqR, V.maxQualifiedCardinality, V.one⟩, ⟨mqR, V.onProperty, mqP⟩, ⟨mqR, V.onClass, mqC⟩,
    ⟨mqU, V.type, mqR⟩, ⟨mqU, mqP, mqW1⟩, ⟨mqW1, V.type, mqC⟩, ⟨mqU, mqP, mqW2⟩ ]

/-- The same seven triples under the one that puts the second filler in the class as well. -/
def mqPremises : List Triple := ⟨mqW2, V.type, mqC⟩ :: mqWithoutSecondTyping

/-- The step the engine writes, in the premise order `Rules.lean` documents: the three triples of
the restriction, the membership of `u`, then each filler with its typing. -/
def mqStep : Step :=
  { rule := .clsMaxqc3
    premises :=
      [ ⟨mqR, V.maxQualifiedCardinality, V.one⟩, ⟨mqR, V.onProperty, mqP⟩, ⟨mqR, V.onClass, mqC⟩,
        ⟨mqU, V.type, mqR⟩, ⟨mqU, mqP, mqW1⟩, ⟨mqW1, V.type, mqC⟩,
        ⟨mqU, mqP, mqW2⟩, ⟨mqW2, V.type, mqC⟩ ]
    conclusion := ⟨mqW1, V.sameAs, mqW2⟩ }

/-- **The `cls-maxqc3` arm fires.** -/
theorem the_maxqc3_certificate_is_accepted : checkCert mqPremises [mqStep] = true := by
  rw [checkCert_single]
  decide

/-- What the accepted certificate is worth: `certificate_sound` applied to it. -/
theorem the_maxqc3_certificate_entails_its_conclusion :
    Entails mqPremises ⟨mqW1, V.sameAs, mqW2⟩ :=
  certificate_sound mqPremises [mqStep] the_maxqc3_certificate_is_accepted mqStep (by simp)

/-! Four ways to get the `cls-maxqc3` step wrong. `derived` answers true to every triple there is,
so the two literal forgeries are refused by the comparison with `V.one` and by nothing else: the
forged first premise counts as known, and the step is still not an instance of the rule. -/

/-- `owl:onClass` before `owl:onProperty`. -/
theorem rejects_maxqc3_premises_in_the_wrong_order :
    checkStep (fun t => decide (t ∈ mqPremises)) (fun _ => true)
      { mqStep with premises :=
          [ ⟨mqR, V.maxQualifiedCardinality, V.one⟩, ⟨mqR, V.onClass, mqC⟩, ⟨mqR, V.onProperty, mqP⟩,
            ⟨mqU, V.type, mqR⟩, ⟨mqU, mqP, mqW1⟩, ⟨mqW1, V.type, mqC⟩,
            ⟨mqU, mqP, mqW2⟩, ⟨mqW2, V.type, mqC⟩ ] } = false := by decide

/-- The literal `"1"^^xsd:integer`, which is what Turtle makes of a bare `1`. Another spelling and
so another term: the checker compares strings and has no datatype value space to consult. -/
theorem rejects_maxqc3_over_an_xsd_integer_one :
    checkStep (fun t => decide (t ∈ mqPremises)) (fun _ => true)
      { mqStep with premises :=
          [ ⟨mqR, V.maxQualifiedCardinality, "\"1\"^^<http://www.w3.org/2001/XMLSchema#integer>"⟩,
            ⟨mqR, V.onProperty, mqP⟩, ⟨mqR, V.onClass, mqC⟩,
            ⟨mqU, V.type, mqR⟩, ⟨mqU, mqP, mqW1⟩, ⟨mqW1, V.type, mqC⟩,
            ⟨mqU, mqP, mqW2⟩, ⟨mqW2, V.type, mqC⟩ ] } = false := by decide

/-- The literal `"0"^^xsd:nonNegativeInteger`. That restriction says no filler at all, which is the
clash rule `cls-maxqc1` and not an identity between two of them. -/
theorem rejects_maxqc3_over_a_zero :
    checkStep (fun t => decide (t ∈ mqPremises)) (fun _ => true)
      { mqStep with premises :=
          [ ⟨mqR, V.maxQualifiedCardinality,
              "\"0\"^^<http://www.w3.org/2001/XMLSchema#nonNegativeInteger>"⟩,
            ⟨mqR, V.onProperty, mqP⟩, ⟨mqR, V.onClass, mqC⟩,
            ⟨mqU, V.type, mqR⟩, ⟨mqU, mqP, mqW1⟩, ⟨mqW1, V.type, mqC⟩,
            ⟨mqU, mqP, mqW2⟩, ⟨mqW2, V.type, mqC⟩ ] } = false := by decide

/-- The second filler typed with the restriction instead of with the class the restriction names. -/
theorem rejects_maxqc3_when_a_filler_is_typed_with_another_class :
    checkStep (fun t => decide (t ∈ mqPremises)) (fun _ => true)
      { mqStep with premises :=
          [ ⟨mqR, V.maxQualifiedCardinality, V.one⟩, ⟨mqR, V.onProperty, mqP⟩, ⟨mqR, V.onClass, mqC⟩,
            ⟨mqU, V.type, mqR⟩, ⟨mqU, mqP, mqW1⟩, ⟨mqW1, V.type, mqC⟩,
            ⟨mqU, mqP, mqW2⟩, ⟨mqW2, V.type, mqR⟩ ] } = false := by decide

/-- **`cls-maxqc3` earns its conclusion.** Proved for an arbitrary model, from `Conditions.maxqc3`
and not through the checker. -/
theorem two_fillers_of_a_qualified_max_one_restriction_are_identified :
    Entails mqPremises ⟨mqW1, V.sameAs, mqW2⟩ := by
  intro I M
  have h1 := M.facts ⟨mqR, V.maxQualifiedCardinality, V.one⟩
    (by simp [mqPremises, mqWithoutSecondTyping])
  have h2 := M.facts ⟨mqR, V.onProperty, mqP⟩ (by simp [mqPremises, mqWithoutSecondTyping])
  have h3 := M.facts ⟨mqR, V.onClass, mqC⟩ (by simp [mqPremises, mqWithoutSecondTyping])
  have h4 := M.facts ⟨mqU, V.type, mqR⟩ (by simp [mqPremises, mqWithoutSecondTyping])
  have h5 := M.facts ⟨mqU, mqP, mqW1⟩ (by simp [mqPremises, mqWithoutSecondTyping])
  have h6 := M.facts ⟨mqW1, V.type, mqC⟩ (by simp [mqPremises, mqWithoutSecondTyping])
  have h7 := M.facts ⟨mqU, mqP, mqW2⟩ (by simp [mqPremises, mqWithoutSecondTyping])
  have h8 := M.facts ⟨mqW2, V.type, mqC⟩ (by simp [mqPremises])
  exact M.conds.maxqc3 _ _ _ h1 h2 h3 _ _ _ h4 h5 h6 h7 h8

/-- **No Herbrand interpretation is a model of these premises either**, for the reason given at
`no_herbrand_interpretation_models_the_fp_premises`. -/
theorem no_herbrand_interpretation_models_the_maxqc3_premises (H : List Triple) :
    ¬ Model (herbrand H) mqPremises := fun M =>
  absurd
    (M.conds.same mqW1 mqW2
      (two_fillers_of_a_qualified_max_one_restriction_are_identified _ M))
    (by decide : mqW1 ≠ mqW2)

/-- The weakened premises and the one reflexive pair they force. -/
def mqWitness : List Triple := ⟨mqW1, V.sameAs, mqW1⟩ :: mqWithoutSecondTyping

/-! The three facts the model proof reads off the eight-triple list. -/

private theorem mq_sameAs_is_reflexive :
    ∀ t ∈ mqWitness, t.p = V.sameAs → t.s = t.o := by decide

private theorem mq_onClass_names_C :
    ∀ t ∈ mqWitness, t.p = V.onClass → t.o = mqC := by decide

private theorem mq_only_w1_is_a_C :
    ∀ t ∈ mqWitness, t.p = V.type → t.o = mqC → t.s = mqW1 := by decide

/-- The Herbrand interpretation of `mqWitness`. `Conditions.maxqc3` is the one field with an
instance: the restriction is there, `u` is in it, and the only `g`-successor of `u` typed `C` is
`w1`, so both fillers the condition quantifies over are `w1` and the pair it concludes is the one
the witness carries. `w2` is a `g`-successor outside the class and the condition never reaches
it. -/
theorem mq_witness_is_a_model : Model (herbrand mqWitness) mqWithoutSecondTyping where
  conds :=
    { sc_sub := fun a b hab => absurd hab (not_mem_pred mqWitness V.subClassOf (by decide) a b)
      sc_trans := fun a b _ hab => absurd hab (not_mem_pred mqWitness V.subClassOf (by decide) a b)
      sp_sub := fun a b hab => absurd hab (not_mem_pred mqWitness V.subPropertyOf (by decide) a b)
      sp_trans := fun a b _ hab =>
        absurd hab (not_mem_pred mqWitness V.subPropertyOf (by decide) a b)
      dom := fun p c hpc => absurd hpc (not_mem_pred mqWitness V.domain (by decide) p c)
      rng := fun p c hpc => absurd hpc (not_mem_pred mqWitness V.range (by decide) p c)
      trp := fun p hp => absurd hp (not_typed mqWitness V.transitiveProperty (by decide) p)
      symp := fun p hp => absurd hp (not_typed mqWitness V.symmetricProperty (by decide) p)
      inv := fun p q hpq => absurd hpq (not_mem_pred mqWitness V.inverseOf (by decide) p q)
      same := fun a b hab => mq_sameAs_is_reflexive ⟨a, V.sameAs, b⟩ hab rfl
      eqc := fun a b hab => absurd hab (not_mem_pred mqWitness V.equivalentClass (by decide) a b)
      eqp := fun a b hab => absurd hab (not_mem_pred mqWitness V.equivalentProperty (by decide) a b)
      svf := fun r _ c _ hsv => absurd hsv (not_mem_pred mqWitness V.someValuesFrom (by decide) r c)
      avf := fun r _ c _ hav => absurd hav (not_mem_pred mqWitness V.allValuesFrom (by decide) r c)
      hv := fun r _ v _ hhv => absurd hhv (not_mem_pred mqWitness V.hasValue (by decide) r v)
      svf_sc := fun c1 _ _ y1 _ hsv =>
        absurd hsv (not_mem_pred mqWitness V.someValuesFrom (by decide) c1 y1)
      svf_sp := fun c1 _ _ _ y hsv =>
        absurd hsv (not_mem_pred mqWitness V.someValuesFrom (by decide) c1 y)
      avf_sc := fun c1 _ _ y1 _ hav =>
        absurd hav (not_mem_pred mqWitness V.allValuesFrom (by decide) c1 y1)
      avf_sp := fun c1 _ _ _ y hav =>
        absurd hav (not_mem_pred mqWitness V.allValuesFrom (by decide) c1 y)
      dom_sc := fun p c1 _ hd => absurd hd (not_mem_pred mqWitness V.domain (by decide) p c1)
      dom_sp := fun _ p2 c hd => absurd hd (not_mem_pred mqWitness V.domain (by decide) p2 c)
      rng_sc := fun p c1 _ hr => absurd hr (not_mem_pred mqWitness V.range (by decide) p c1)
      rng_sp := fun _ p2 c hr => absurd hr (not_mem_pred mqWitness V.range (by decide) p2 c)
      fp := fun p hp => absurd hp (not_typed mqWitness V.functionalProperty (by decide) p)
      maxqc3 := by
        intro r p c _ _ hoc u y1 y2 _ _ hc1 _ hc2
        have hc : c = mqC := mq_onClass_names_C ⟨r, V.onClass, c⟩ hoc rfl
        subst hc
        have e1 : y1 = mqW1 := mq_only_w1_is_a_C ⟨y1, V.type, mqC⟩ hc1 rfl rfl
        have e2 : y2 = mqW1 := mq_only_w1_is_a_C ⟨y2, V.type, mqC⟩ hc2 rfl rfl
        subst e1
        subst e2
        exact List.Mem.head _ }
  facts := fun _ ht => List.mem_cons_of_mem _ ht
  int := fun c l _ hc =>
    absurd hc (not_mem_pred mqWithoutSecondTyping V.intersectionOf (by decide) c l)
  int2 := fun c l _ hc =>
    absurd hc (not_mem_pred mqWithoutSecondTyping V.intersectionOf (by decide) c l)
  uni := fun c l _ hc => absurd hc (not_mem_pred mqWithoutSecondTyping V.unionOf (by decide) c l)
  oneOf := fun c l _ hc => absurd hc (not_mem_pred mqWithoutSecondTyping V.oneOf (by decide) c l)
  spo2 := fun c l _ hc =>
    absurd hc (not_mem_pred mqWithoutSecondTyping V.propertyChainAxiom (by decide) c l)
  key := fun c l _ hc =>
    absurd hc (not_mem_pred mqWithoutSecondTyping V.hasKey (by decide) c l)

/-- **And the identity is owed to the typing of the SECOND filler.** The restriction, the
membership of `u`, both `g`-successors and the typing of `w1` are all still there; only
`w2 rdf:type C` is gone, and `w1 owl:sameAs w2` no longer follows. A qualified restriction counts
the fillers in the class, and a successor outside it is not counted.

This transfers to the `W3CModel` class on a structure whose `owl:sameAs` extension is the whole
diagonal, as `W3CWitness.lean`'s `an_unqualified_filler_is_not_w3c_identified`. -/
theorem an_unqualified_filler_is_not_identified :
    ¬ Entails mqWithoutSecondTyping ⟨mqW1, V.sameAs, mqW2⟩ := fun h =>
  absurd (h (herbrand mqWitness) mq_witness_is_a_model)
    (by decide : (⟨mqW1, V.sameAs, mqW2⟩ : Triple) ∉ mqWitness)

/-- **The reflexive pair in `mqWitness` is forced, not chosen.** The Herbrand interpretation of the
weakened premises alone is not a model: `Conditions.maxqc3` applies with both fillers equal to `w1`
and concludes `w1 owl:sameAs w1`, which that graph does not carry.

So the composite condition does assume something of Table 5.9's right-to-left half, and this is all
of it: reflexivity at a filler the cell already speaks about. The empty graph's Herbrand
interpretation, whose `owl:sameAs` extension is empty, is still a model
(`empty_herbrand_is_a_model`), which is what the universe-wide converse would rule out. -/
theorem the_weakened_maxqc3_premises_force_a_reflexive_pair :
    ¬ Model (herbrand mqWithoutSecondTyping) mqWithoutSecondTyping := fun M =>
  absurd
    (M.conds.maxqc3 mqR mqP mqC
      (by decide : (⟨mqR, V.maxQualifiedCardinality, V.one⟩ : Triple) ∈ mqWithoutSecondTyping)
      (by decide : (⟨mqR, V.onProperty, mqP⟩ : Triple) ∈ mqWithoutSecondTyping)
      (by decide : (⟨mqR, V.onClass, mqC⟩ : Triple) ∈ mqWithoutSecondTyping)
      mqU mqW1 mqW1
      (by decide : (⟨mqU, V.type, mqR⟩ : Triple) ∈ mqWithoutSecondTyping)
      (by decide : (⟨mqU, mqP, mqW1⟩ : Triple) ∈ mqWithoutSecondTyping)
      (by decide : (⟨mqW1, V.type, mqC⟩ : Triple) ∈ mqWithoutSecondTyping)
      (by decide : (⟨mqU, mqP, mqW1⟩ : Triple) ∈ mqWithoutSecondTyping)
      (by decide : (⟨mqW1, V.type, mqC⟩ : Triple) ∈ mqWithoutSecondTyping))
    (by decide : (⟨mqW1, V.sameAs, mqW1⟩ : Triple) ∉ mqWithoutSecondTyping)

/-- **`Model` does not make `owl:sameAs` reflexive.** There is a model in which the extension of
`owl:sameAs` is empty, so no pair `(a, a)` is in it. The three composite conditions added on
21 December 2026 (`Conditions.fp`, `Conditions.maxqc3` and `Model.key`) did not bring the
universe-wide converse of Table 5.9 in by the back door, and this is the theorem that would fail if
a later edit did. -/
theorem a_model_need_not_make_sameAs_reflexive :
    ∃ (I : Interp) (G : List Triple), Model I G ∧ ∀ a b : I.D, ¬ I.iext (I.ι V.sameAs) a b :=
  ⟨herbrand [], [], empty_herbrand_is_a_model,
    fun a b h => absurd h (not_mem_pred [] V.sameAs (by simp) a b)⟩

/-! ### `prp-key`, the list rule that concludes `owl:sameAs`

`keyPremises` is a class `Keyed` with the key `(k1 k2)` as an RDF list and two members, `m` and `n`,
that share the `k1` value `z1` and the `k2` value `z2`. `n` has a second `k2` value, `z3`, which `m`
does not have: a key property need not be functional, and one shared value per property is all the
rule asks for.

The statements are the ones the section above makes, for the same reasons. `checkCert` accepts the
certificate, so the arm fires. The conclusion `m owl:sameAs n` is entailed, proved for an arbitrary
model from `Model.key`. No Herbrand interpretation models the premises, because `m` and `n` are two
terms; the model is `W3CWitness.lean`'s `keyI false`. Take away the one triple `n k2 z2` and the two
members agree on `k1` and DISAGREE on `k2`, each having a value the other lacks, and the identity is
refuted on a Herbrand interpretation of what is left.

The forged step that matters most is stated against that weakened graph. It cites `m k2 z2` against
`n k2 z3`, every premise of it is asserted there, and its conclusion is the one just refuted. The
only thing that stops it is the comparison of the two objects at each position, and
`rejects_key_when_a_value_differs_between_the_sides` is that refusal by `checkCert` itself.

The countermodel carries two reflexive pairs, `m owl:sameAs m` and `n owl:sameAs n`, and both are
forced, as the one in `mqWitness` is: each member shares every key value with itself, so `Model.key`
applies at `x = y`. `the_weakened_key_premises_force_a_reflexive_pair` proves the bare Herbrand
interpretation is not a model. That is how much of Table 5.9's right-to-left half the condition
assumes, and `W3C.lean`'s `key_iff_cell_and_members_reflexive` states it in general. -/

def kC : Term := "<e:Keyed>"
def kP1 : Term := "<e:k1>"
def kP2 : Term := "<e:k2>"
def kM : Term := "<e:m>"
def kN : Term := "<e:n>"
def kZ1 : Term := "<e:z1>"
def kZ2 : Term := "<e:z2>"
def kZ3 : Term := "<e:z3>"
def kL0 : Term := "_:k0"
def kL1 : Term := "_:k1"

/-- The key `(k1 k2)` of `Keyed`, and two members that agree on `k1` and differ on `k2`: `m` has
`z2`, `n` has `z3`, and neither has the other's. -/
def keyWithoutSharedValue : List Triple :=
  [ ⟨kC, V.hasKey, kL0⟩,
    ⟨kL0, V.first, kP1⟩, ⟨kL0, V.rest, kL1⟩,
    ⟨kL1, V.first, kP2⟩, ⟨kL1, V.rest, V.nil⟩,
    ⟨kM, V.type, kC⟩, ⟨kM, kP1, kZ1⟩, ⟨kM, kP2, kZ2⟩,
    ⟨kN, V.type, kC⟩, ⟨kN, kP1, kZ1⟩, ⟨kN, kP2, kZ3⟩ ]

/-- The same eleven triples under the one that gives `n` the `k2` value `m` has. -/
def keyPremises : List Triple := ⟨kN, kP2, kZ2⟩ :: keyWithoutSharedValue

/-- The step the engine writes, in the premise order `Rules.lean` documents: the key triple, the
list chain, the typing of `m` and its two key values, then the typing of `n` and its two key values,
the same object at each position. -/
def keyStep : Step :=
  { rule := .prpKey
    premises :=
      [ ⟨kC, V.hasKey, kL0⟩,
        ⟨kL0, V.first, kP1⟩, ⟨kL0, V.rest, kL1⟩,
        ⟨kL1, V.first, kP2⟩, ⟨kL1, V.rest, V.nil⟩,
        ⟨kM, V.type, kC⟩, ⟨kM, kP1, kZ1⟩, ⟨kM, kP2, kZ2⟩,
        ⟨kN, V.type, kC⟩, ⟨kN, kP1, kZ1⟩, ⟨kN, kP2, kZ2⟩ ]
    conclusion := ⟨kM, V.sameAs, kN⟩ }

/-- **The `prp-key` arm fires.** `checkCert`, the function `oo-cert` runs, accepts the
certificate. -/
theorem the_key_certificate_is_accepted : checkCert keyPremises [keyStep] = true := by
  rw [checkCert_single]
  decide

/-- What the accepted certificate is worth: `certificate_sound` applied to it. -/
theorem the_key_certificate_entails_its_conclusion : Entails keyPremises ⟨kM, V.sameAs, kN⟩ :=
  certificate_sound keyPremises [keyStep] the_key_certificate_is_accepted keyStep (by simp)

/-- The engine does not write the reflexive conclusion `m owl:sameAs m`, and the checker accepts a
step that draws it: one member cited on both sides is an instance of the rule like any other. -/
theorem a_reflexive_key_conclusion_is_accepted :
    checkCert keyPremises
      [{ rule := .prpKey
         premises :=
           [ ⟨kC, V.hasKey, kL0⟩,
             ⟨kL0, V.first, kP1⟩, ⟨kL0, V.rest, kL1⟩,
             ⟨kL1, V.first, kP2⟩, ⟨kL1, V.rest, V.nil⟩,
             ⟨kM, V.type, kC⟩, ⟨kM, kP1, kZ1⟩, ⟨kM, kP2, kZ2⟩,
             ⟨kM, V.type, kC⟩, ⟨kM, kP1, kZ1⟩, ⟨kM, kP2, kZ2⟩ ]
         conclusion := ⟨kM, V.sameAs, kM⟩ }] = true := by
  rw [checkCert_single]
  decide

/-! Seven ways to get the `prp-key` step wrong. In the first five "asserted" is membership in
`keyPremises` and `derived` answers true to every triple there is, so nothing is refused for want of
a premise. The sixth lets every triple count as asserted too. The seventh is the one described
above, and it is stated on `checkCert` over the weakened graph. -/

/-- The side of `n` before the side of `m`, under the same conclusion. -/
theorem rejects_key_sides_in_the_wrong_order :
    checkStep (fun t => decide (t ∈ keyPremises)) (fun _ => true)
      { keyStep with premises :=
          [ ⟨kC, V.hasKey, kL0⟩,
            ⟨kL0, V.first, kP1⟩, ⟨kL0, V.rest, kL1⟩,
            ⟨kL1, V.first, kP2⟩, ⟨kL1, V.rest, V.nil⟩,
            ⟨kN, V.type, kC⟩, ⟨kN, kP1, kZ1⟩, ⟨kN, kP2, kZ2⟩,
            ⟨kM, V.type, kC⟩, ⟨kM, kP1, kZ1⟩, ⟨kM, kP2, kZ2⟩ ] } = false := by decide

/-- The value triples of each side in the order `k2`, `k1`, against a list that reads `k1`, `k2`. -/
theorem rejects_key_values_in_the_wrong_member_order :
    checkStep (fun t => decide (t ∈ keyPremises)) (fun _ => true)
      { keyStep with premises :=
          [ ⟨kC, V.hasKey, kL0⟩,
            ⟨kL0, V.first, kP1⟩, ⟨kL0, V.rest, kL1⟩,
            ⟨kL1, V.first, kP2⟩, ⟨kL1, V.rest, V.nil⟩,
            ⟨kM, V.type, kC⟩, ⟨kM, kP2, kZ2⟩, ⟨kM, kP1, kZ1⟩,
            ⟨kN, V.type, kC⟩, ⟨kN, kP2, kZ2⟩, ⟨kN, kP1, kZ1⟩ ] } = false := by decide

/-- One value short: the side of `n` stops after `k1`. -/
theorem rejects_key_with_a_value_triple_missing :
    checkStep (fun t => decide (t ∈ keyPremises)) (fun _ => true)
      { keyStep with premises :=
          [ ⟨kC, V.hasKey, kL0⟩,
            ⟨kL0, V.first, kP1⟩, ⟨kL0, V.rest, kL1⟩,
            ⟨kL1, V.first, kP2⟩, ⟨kL1, V.rest, V.nil⟩,
            ⟨kM, V.type, kC⟩, ⟨kM, kP1, kZ1⟩, ⟨kM, kP2, kZ2⟩,
            ⟨kN, V.type, kC⟩, ⟨kN, kP1, kZ1⟩ ] } = false := by decide

/-- The typing of `n` left out, so that nothing says the second subject is in the class. -/
theorem rejects_key_without_the_second_typing :
    checkStep (fun t => decide (t ∈ keyPremises)) (fun _ => true)
      { keyStep with premises :=
          [ ⟨kC, V.hasKey, kL0⟩,
            ⟨kL0, V.first, kP1⟩, ⟨kL0, V.rest, kL1⟩,
            ⟨kL1, V.first, kP2⟩, ⟨kL1, V.rest, V.nil⟩,
            ⟨kM, V.type, kC⟩, ⟨kM, kP1, kZ1⟩, ⟨kM, kP2, kZ2⟩,
            ⟨kN, kP1, kZ1⟩, ⟨kN, kP2, kZ2⟩ ] } = false := by decide

/-- A one-member key `(k1)` that nobody asserted, under which the shared `z1` alone would identify
`m` and `n`. The typings and both value triples are asserted; the list cell `_:k0 rdf:rest rdf:nil`
is not, and a derived list cell does not count. -/
theorem rejects_a_key_that_was_not_asserted :
    checkStep (fun t => decide (t ∈ keyPremises)) (fun _ => true)
      { rule := .prpKey
        premises :=
          [ ⟨kC, V.hasKey, kL0⟩,
            ⟨kL0, V.first, kP1⟩, ⟨kL0, V.rest, V.nil⟩,
            ⟨kM, V.type, kC⟩, ⟨kM, kP1, kZ1⟩,
            ⟨kN, V.type, kC⟩, ⟨kN, kP1, kZ1⟩ ]
        conclusion := ⟨kM, V.sameAs, kN⟩ } = false := by decide

/-- A key step over `rdf:nil`, with every triple there is counted as asserted and as derived. It
cites the two typings and no value, and would identify any two members of the class.
`Soundness.lean`'s `checkStep_rejects_prpKey_over_nil` is the same refusal for every class, every
padding and every conclusion. -/
theorem rejects_a_key_step_over_nil :
    checkStep (fun _ => true) (fun _ => true)
      { rule := .prpKey
        premises := [⟨kC, V.hasKey, V.nil⟩, ⟨kM, V.type, kC⟩, ⟨kN, V.type, kC⟩]
        conclusion := ⟨kM, V.sameAs, kN⟩ } = false := by decide

/-- **A value that differs between the two sides.** Over the weakened graph, the step cites
`m k2 z2` against `n k2 z3`. Every premise is asserted in that graph and the conclusion is not
entailed by it (`two_members_agreeing_on_one_key_property_are_not_identified` below), so accepting
the step would be unsound; the arm compares the two objects and `checkCert` refuses. -/
theorem rejects_key_when_a_value_differs_between_the_sides :
    checkCert keyWithoutSharedValue
      [{ keyStep with premises :=
           [ ⟨kC, V.hasKey, kL0⟩,
             ⟨kL0, V.first, kP1⟩, ⟨kL0, V.rest, kL1⟩,
             ⟨kL1, V.first, kP2⟩, ⟨kL1, V.rest, V.nil⟩,
             ⟨kM, V.type, kC⟩, ⟨kM, kP1, kZ1⟩, ⟨kM, kP2, kZ2⟩,
             ⟨kN, V.type, kC⟩, ⟨kN, kP1, kZ1⟩, ⟨kN, kP2, kZ3⟩ ] }] = false := by
  rw [checkCert_single]
  decide

/-- A two-cell list has exactly its two members, in any graph whose `rdf:first` and `rdf:rest`
triples at the two cells are the ones given and in which `rdf:nil` is the subject of nothing. The
three list sections above each prove their own instance; this is the general statement, because the
key graphs need it twice here and twice more in `W3CWitness.lean`. -/
theorem chain_two {G : List Triple} {l0 l1 m0 m1 : Term}
    (hf0 : ∀ t ∈ G, t.s = l0 → t.p = V.first → t.o = m0)
    (hr0 : ∀ t ∈ G, t.s = l0 → t.p = V.rest → t.o = l1)
    (hf1 : ∀ t ∈ G, t.s = l1 → t.p = V.first → t.o = m1)
    (hr1 : ∀ t ∈ G, t.s = l1 → t.p = V.rest → t.o = V.nil)
    (hnil : ∀ t ∈ G, t.s ≠ V.nil) (h0 : l0 ≠ V.nil) (h1 : l1 ≠ V.nil) :
    ∀ ms, Chain G l0 ms → ms = [m0, m1] := by
  intro ms h
  rcases chain_inv h with ⟨hn, _⟩ | ⟨a, l', ms', rfl, a1, a2, hr⟩
  · exact absurd hn h0
  · have ha : a = m0 := hf0 _ a1 rfl rfl
    have hl : l' = l1 := hr0 _ a2 rfl rfl
    subst ha; subst hl
    rcases chain_inv hr with ⟨hn, _⟩ | ⟨b, l'', ms'', rfl, b1, b2, hr'⟩
    · exact absurd hn h1
    · have hb : b = m1 := hf1 _ b1 rfl rfl
      have hl' : l'' = V.nil := hr1 _ b2 rfl rfl
      subst hb; subst hl'
      rcases chain_inv hr' with ⟨_, rfl⟩ | ⟨_, _, _, _, c1, _, _⟩
      · rfl
      · exact absurd rfl (hnil _ c1)

/-- The list of `keyPremises` is `(k1 k2)`. Not `private`: `W3CWitness.lean` reads it for the
`W3CModel` of the same graph. -/
theorem key_chain : ∀ ms, Chain keyPremises kL0 ms → ms = [kP1, kP2] :=
  chain_two (l1 := kL1) (by decide) (by decide) (by decide) (by decide) (by decide) (by decide)
    (by decide)

/-- And so is the list of the weakened graph, which removes no list cell. Not `private`, for the
same reason. -/
theorem key_weak_chain : ∀ ms, Chain keyWithoutSharedValue kL0 ms → ms = [kP1, kP2] :=
  chain_two (l1 := kL1) (by decide) (by decide) (by decide) (by decide) (by decide) (by decide)
    (by decide)

/-- The one `owl:hasKey` triple of each graph. Not `private`, for the same reason. -/
theorem key_only_hasKey :
    ∀ t ∈ keyPremises, t.p = V.hasKey → t.s = kC ∧ t.o = kL0 := by decide

theorem key_weak_only_hasKey :
    ∀ t ∈ keyWithoutSharedValue, t.p = V.hasKey → t.s = kC ∧ t.o = kL0 := by decide

/-- **`prp-key` earns its conclusion.** Proved for an arbitrary model, from `Model.key` and not
through the checker. -/
theorem two_members_sharing_every_key_value_are_identified :
    Entails keyPremises ⟨kM, V.sameAs, kN⟩ := by
  intro I M
  have hchain : Chain keyPremises kL0 [kP1, kP2] := by
    refine Chain.cons (l' := kL1) (by decide) (by decide) ?_
    exact Chain.cons (l' := V.nil) (by decide) (by decide) Chain.nil
  have hm := M.facts ⟨kM, V.type, kC⟩ (by decide)
  have hn := M.facts ⟨kN, V.type, kC⟩ (by decide)
  have m1 := M.facts ⟨kM, kP1, kZ1⟩ (by decide)
  have n1 := M.facts ⟨kN, kP1, kZ1⟩ (by decide)
  have m2 := M.facts ⟨kM, kP2, kZ2⟩ (by decide)
  have n2 := M.facts ⟨kN, kP2, kZ2⟩ (by decide)
  refine M.key kC kL0 [kP1, kP2] (by decide) hchain (by simp) _ _ hm hn ?_
  intro p hp
  rcases List.mem_cons.mp hp with rfl | hp
  · exact ⟨_, m1, n1⟩
  · rcases List.mem_cons.mp hp with rfl | hp
    · exact ⟨_, m2, n2⟩
    · simp at hp

/-- **No Herbrand interpretation is a model of these premises either**, for the reason given at
`no_herbrand_interpretation_models_the_fp_premises`. The model is `keyI false` in
`W3CWitness.lean`. -/
theorem no_herbrand_interpretation_models_the_key_premises (H : List Triple) :
    ¬ Model (herbrand H) keyPremises := fun M =>
  absurd (M.conds.same kM kN (two_members_sharing_every_key_value_are_identified _ M))
    (by decide : kM ≠ kN)

/-- The weakened premises and the two reflexive pairs they force. -/
def keyWitness : List Triple :=
  ⟨kM, V.sameAs, kM⟩ :: ⟨kN, V.sameAs, kN⟩ :: keyWithoutSharedValue

/-! The two facts the model proof reads off the thirteen-triple list. -/

private theorem key_sameAs_is_reflexive :
    ∀ t ∈ keyWitness, t.p = V.sameAs → t.s = t.o := by decide

/-- Two subjects with one `k2` value between them are already an `owl:sameAs` pair of the witness.
In this graph that is `m` with itself and `n` with itself, and no mixed pair, because `m` and `n`
share no `k2` value. -/
private theorem key_closed : ∀ t ∈ keyWitness, ∀ u ∈ keyWitness,
    t.p = kP2 → u.p = kP2 → t.o = u.o → (⟨t.s, V.sameAs, u.s⟩ : Triple) ∈ keyWitness := by decide

/-- The key condition for `herbrand keyWitness`. It holds at real instances and not for want of
one: the key is asserted, the list has two members, both `m` and `n` are in the class and each
shares every key value with itself. -/
theorem key_witness_key : ∀ c l ps, (⟨c, V.hasKey, l⟩ : Triple) ∈ keyWithoutSharedValue →
    Chain keyWithoutSharedValue l ps → ps ≠ [] →
    ∀ x y, (herbrand keyWitness).cext ((herbrand keyWitness).ι c) x →
      (herbrand keyWitness).cext ((herbrand keyWitness).ι c) y →
      (∀ p ∈ ps, ∃ z, (herbrand keyWitness).iext ((herbrand keyWitness).ι p) x z ∧
        (herbrand keyWitness).iext ((herbrand keyWitness).ι p) y z) →
      (herbrand keyWitness).iext ((herbrand keyWitness).ι V.sameAs) x y := by
  intro c l ps hc hchain _ x y _ _ hv
  obtain ⟨rfl, rfl⟩ := key_weak_only_hasKey _ hc rfl
  have hps := key_weak_chain ps hchain
  subst hps
  obtain ⟨z, h1, h2⟩ := hv kP2 (by simp)
  exact key_closed ⟨x, kP2, z⟩ h1 ⟨y, kP2, z⟩ h2 rfl rfl rfl

/-- The Herbrand interpretation of `keyWitness`. `Model.key` is the one field with an instance, and
`Conditions.same` holds because the only `owl:sameAs` pairs are the two reflexive ones. -/
theorem key_witness_is_a_model : Model (herbrand keyWitness) keyWithoutSharedValue where
  conds :=
    { sc_sub := fun a b hab => absurd hab (not_mem_pred keyWitness V.subClassOf (by decide) a b)
      sc_trans := fun a b _ hab => absurd hab (not_mem_pred keyWitness V.subClassOf (by decide) a b)
      sp_sub := fun a b hab => absurd hab (not_mem_pred keyWitness V.subPropertyOf (by decide) a b)
      sp_trans := fun a b _ hab =>
        absurd hab (not_mem_pred keyWitness V.subPropertyOf (by decide) a b)
      dom := fun p c hpc => absurd hpc (not_mem_pred keyWitness V.domain (by decide) p c)
      rng := fun p c hpc => absurd hpc (not_mem_pred keyWitness V.range (by decide) p c)
      trp := fun p hp => absurd hp (not_typed keyWitness V.transitiveProperty (by decide) p)
      symp := fun p hp => absurd hp (not_typed keyWitness V.symmetricProperty (by decide) p)
      inv := fun p q hpq => absurd hpq (not_mem_pred keyWitness V.inverseOf (by decide) p q)
      same := fun a b hab => key_sameAs_is_reflexive ⟨a, V.sameAs, b⟩ hab rfl
      eqc := fun a b hab => absurd hab (not_mem_pred keyWitness V.equivalentClass (by decide) a b)
      eqp := fun a b hab =>
        absurd hab (not_mem_pred keyWitness V.equivalentProperty (by decide) a b)
      svf := fun r p _ hop => absurd hop (not_mem_pred keyWitness V.onProperty (by decide) r p)
      avf := fun r p _ hop => absurd hop (not_mem_pred keyWitness V.onProperty (by decide) r p)
      hv := fun r p _ hop => absurd hop (not_mem_pred keyWitness V.onProperty (by decide) r p)
      svf_sc := fun c1 _ _ y1 _ hsv =>
        absurd hsv (not_mem_pred keyWitness V.someValuesFrom (by decide) c1 y1)
      svf_sp := fun c1 _ _ _ y hsv =>
        absurd hsv (not_mem_pred keyWitness V.someValuesFrom (by decide) c1 y)
      avf_sc := fun c1 _ _ y1 _ hav =>
        absurd hav (not_mem_pred keyWitness V.allValuesFrom (by decide) c1 y1)
      avf_sp := fun c1 _ _ _ y hav =>
        absurd hav (not_mem_pred keyWitness V.allValuesFrom (by decide) c1 y)
      dom_sc := fun p c1 _ hd => absurd hd (not_mem_pred keyWitness V.domain (by decide) p c1)
      dom_sp := fun _ p2 c hd => absurd hd (not_mem_pred keyWitness V.domain (by decide) p2 c)
      rng_sc := fun p c1 _ hr => absurd hr (not_mem_pred keyWitness V.range (by decide) p c1)
      rng_sp := fun _ p2 c hr => absurd hr (not_mem_pred keyWitness V.range (by decide) p2 c)
      fp := fun p hp => absurd hp (not_typed keyWitness V.functionalProperty (by decide) p)
      maxqc3 := fun r _ _ h =>
        absurd h (not_mem_pred keyWitness V.maxQualifiedCardinality (by decide) r V.one) }
  facts := fun _ ht => List.mem_cons_of_mem _ (List.mem_cons_of_mem _ ht)
  int := fun c l _ hc =>
    absurd hc (not_mem_pred keyWithoutSharedValue V.intersectionOf (by decide) c l)
  int2 := fun c l _ hc =>
    absurd hc (not_mem_pred keyWithoutSharedValue V.intersectionOf (by decide) c l)
  uni := fun c l _ hc => absurd hc (not_mem_pred keyWithoutSharedValue V.unionOf (by decide) c l)
  oneOf := fun c l _ hc => absurd hc (not_mem_pred keyWithoutSharedValue V.oneOf (by decide) c l)
  spo2 := fun c l _ hc =>
    absurd hc (not_mem_pred keyWithoutSharedValue V.propertyChainAxiom (by decide) c l)
  key := key_witness_key

/-- **And the identity is owed to the LAST shared value.** The key, both typings, the shared `k1`
value and a `k2` value on each side are all still there; only `n k2 z2` is gone, and
`m owl:sameAs n` no longer follows. Agreeing on one key property of two is not agreeing on the key.

This transfers to the `W3CModel` class on a structure whose `owl:sameAs` extension is the whole
diagonal, as `W3CWitness.lean`'s `two_members_agreeing_on_one_key_property_are_not_w3c_identified`. -/
theorem two_members_agreeing_on_one_key_property_are_not_identified :
    ¬ Entails keyWithoutSharedValue ⟨kM, V.sameAs, kN⟩ := fun h =>
  absurd (h (herbrand keyWitness) key_witness_is_a_model)
    (by decide : (⟨kM, V.sameAs, kN⟩ : Triple) ∉ keyWitness)

/-- **The reflexive pairs in `keyWitness` are forced, not chosen.** The Herbrand interpretation of
the weakened premises alone is not a model: `Model.key` applies with both subjects equal to `m`,
which shares each of its key values with itself, and concludes `m owl:sameAs m`, which that graph
does not carry.

So the composite condition does assume something of Table 5.9's right-to-left half, and this is all
of it: reflexivity at a member of a keyed class that has a value for every key property. -/
theorem the_weakened_key_premises_force_a_reflexive_pair :
    ¬ Model (herbrand keyWithoutSharedValue) keyWithoutSharedValue := fun M =>
  absurd
    (M.key kC kL0 [kP1, kP2]
      (by decide : (⟨kC, V.hasKey, kL0⟩ : Triple) ∈ keyWithoutSharedValue)
      (Chain.cons (l' := kL1)
        (by decide : (⟨kL0, V.first, kP1⟩ : Triple) ∈ keyWithoutSharedValue)
        (by decide : (⟨kL0, V.rest, kL1⟩ : Triple) ∈ keyWithoutSharedValue)
        (Chain.cons (l' := V.nil)
          (by decide : (⟨kL1, V.first, kP2⟩ : Triple) ∈ keyWithoutSharedValue)
          (by decide : (⟨kL1, V.rest, V.nil⟩ : Triple) ∈ keyWithoutSharedValue) Chain.nil))
      (by simp) kM kM
      (by decide : (⟨kM, V.type, kC⟩ : Triple) ∈ keyWithoutSharedValue)
      (by decide : (⟨kM, V.type, kC⟩ : Triple) ∈ keyWithoutSharedValue)
      (fun p hp => by
        rcases List.mem_cons.mp hp with rfl | hp
        · exact ⟨kZ1, (by decide : (⟨kM, kP1, kZ1⟩ : Triple) ∈ keyWithoutSharedValue),
            (by decide : (⟨kM, kP1, kZ1⟩ : Triple) ∈ keyWithoutSharedValue)⟩
        · rcases List.mem_cons.mp hp with rfl | hp
          · exact ⟨kZ2, (by decide : (⟨kM, kP2, kZ2⟩ : Triple) ∈ keyWithoutSharedValue),
              (by decide : (⟨kM, kP2, kZ2⟩ : Triple) ∈ keyWithoutSharedValue)⟩
          · simp at hp))
    (by decide : (⟨kM, V.sameAs, kM⟩ : Triple) ∉ keyWithoutSharedValue)

/-! Axioms, pinned. A `sorry` here would quietly restore the vacuity objection this file exists to
close, which is exactly the kind of silent hole the project refuses elsewhere. These lists are
shorter than the one `certificate_sound` carries: the witnesses need no choice, and the two
statements about the removed rule are proved from `propext` alone. -/
/-- info: 'OOCert.saturated_is_a_model' does not depend on any axioms -/
#guard_msgs in
#print axioms saturated_is_a_model

/-- info: 'OOCert.not_everything_is_entailed' depends on axioms: [propext, Quot.sound] -/
#guard_msgs in
#print axioms not_everything_is_entailed

/-- info: 'OOCert.the_old_svf_derivation_is_not_entailed' depends on axioms: [propext] -/
#guard_msgs in
#print axioms the_old_svf_derivation_is_not_entailed

/-- info: 'OOCert.the_sound_half_survives' depends on axioms: [propext] -/
#guard_msgs in
#print axioms the_sound_half_survives

/-- info: 'OOCert.the_avf2_direction_the_table_gives_is_entailed' depends on axioms: [propext] -/
#guard_msgs in
#print axioms the_avf2_direction_the_table_gives_is_entailed

/-- info: 'OOCert.the_natural_avf2_direction_is_not_entailed' depends on axioms: [propext] -/
#guard_msgs in
#print axioms the_natural_avf2_direction_is_not_entailed

/-- info: 'OOCert.an_enumerated_member_is_entailed' depends on axioms: [propext] -/
#guard_msgs in
#print axioms an_enumerated_member_is_entailed

/-- info: 'OOCert.an_unlisted_individual_is_not_entailed' depends on axioms: [propext] -/
#guard_msgs in
#print axioms an_unlisted_individual_is_not_entailed

/-- info: 'OOCert.a_member_of_the_intersection_is_entailed' depends on axioms: [propext] -/
#guard_msgs in
#print axioms a_member_of_the_intersection_is_entailed

/--
info: 'OOCert.membership_in_one_member_does_not_give_the_intersection' depends on axioms: [propext]
-/
#guard_msgs in
#print axioms membership_in_one_member_does_not_give_the_intersection

/-! The property-chain section. The acceptance runs the checker over a `HashSet`, whose lemmas
carry the full list; the four refusals and the three statements about entailment do not. -/
/--
info: 'OOCert.the_chain_certificate_is_accepted' depends on axioms: [propext, Classical.choice, Quot.sound]
-/
#guard_msgs in
#print axioms the_chain_certificate_is_accepted

/--
info: 'OOCert.the_chain_certificate_entails_its_conclusion' depends on axioms: [propext, Classical.choice, Quot.sound]
-/
#guard_msgs in
#print axioms the_chain_certificate_entails_its_conclusion

/-- info: 'OOCert.rejects_a_chain_path_in_the_wrong_order' depends on axioms: [propext] -/
#guard_msgs in
#print axioms rejects_a_chain_path_in_the_wrong_order

/-- info: 'OOCert.rejects_a_chain_path_with_a_missing_link' depends on axioms: [propext] -/
#guard_msgs in
#print axioms rejects_a_chain_path_with_a_missing_link

/--
info: 'OOCert.rejects_a_chain_path_that_does_not_end_at_the_conclusion' depends on axioms: [propext]
-/
#guard_msgs in
#print axioms rejects_a_chain_path_that_does_not_end_at_the_conclusion

/-- info: 'OOCert.rejects_a_chain_that_was_not_asserted' depends on axioms: [propext] -/
#guard_msgs in
#print axioms rejects_a_chain_that_was_not_asserted

/-- info: 'OOCert.a_chained_pair_is_entailed' depends on axioms: [propext] -/
#guard_msgs in
#print axioms a_chained_pair_is_entailed

/-- info: 'OOCert.without_the_chain_axiom_the_pair_is_not_entailed' depends on axioms: [propext] -/
#guard_msgs in
#print axioms without_the_chain_axiom_the_pair_is_not_entailed

/-- info: 'OOCert.one_link_of_the_chain_is_not_the_chain' depends on axioms: [propext] -/
#guard_msgs in
#print axioms one_link_of_the_chain_is_not_the_chain

/-! `prp-fp` and `cls-maxqc3`, pinned. As in the property-chain section, the acceptances run
the checker over a `HashSet` and carry the full list, and the refusals stated on `checkStep` do
not. `rejects_fp_without_the_functional_typing` is stated on `checkCert` and carries it too. -/
/--
info: 'OOCert.the_fp_certificate_is_accepted' depends on axioms: [propext, Classical.choice, Quot.sound]
-/
#guard_msgs in
#print axioms the_fp_certificate_is_accepted

/--
info: 'OOCert.the_fp_certificate_entails_its_conclusion' depends on axioms: [propext, Classical.choice, Quot.sound]
-/
#guard_msgs in
#print axioms the_fp_certificate_entails_its_conclusion

/--
info: 'OOCert.a_reflexive_fp_conclusion_is_accepted' depends on axioms: [propext, Classical.choice, Quot.sound]
-/
#guard_msgs in
#print axioms a_reflexive_fp_conclusion_is_accepted

/-- info: 'OOCert.rejects_fp_premises_in_the_wrong_order' depends on axioms: [propext] -/
#guard_msgs in
#print axioms rejects_fp_premises_in_the_wrong_order

/-- info: 'OOCert.rejects_fp_values_of_two_different_subjects' depends on axioms: [propext] -/
#guard_msgs in
#print axioms rejects_fp_values_of_two_different_subjects

/--
info: 'OOCert.rejects_fp_without_the_functional_typing' depends on axioms: [propext, Classical.choice, Quot.sound]
-/
#guard_msgs in
#print axioms rejects_fp_without_the_functional_typing

/--
info: 'OOCert.two_values_of_a_functional_property_are_identified' depends on axioms: [propext]
-/
#guard_msgs in
#print axioms two_values_of_a_functional_property_are_identified

/--
info: 'OOCert.no_herbrand_interpretation_models_the_fp_premises' depends on axioms: [propext]
-/
#guard_msgs in
#print axioms no_herbrand_interpretation_models_the_fp_premises

/--
info: 'OOCert.without_the_functional_typing_the_values_are_not_identified' depends on axioms: [propext]
-/
#guard_msgs in
#print axioms without_the_functional_typing_the_values_are_not_identified

/--
info: 'OOCert.the_maxqc3_certificate_is_accepted' depends on axioms: [propext, Classical.choice, Quot.sound]
-/
#guard_msgs in
#print axioms the_maxqc3_certificate_is_accepted

/--
info: 'OOCert.the_maxqc3_certificate_entails_its_conclusion' depends on axioms: [propext, Classical.choice, Quot.sound]
-/
#guard_msgs in
#print axioms the_maxqc3_certificate_entails_its_conclusion

/-- info: 'OOCert.rejects_maxqc3_premises_in_the_wrong_order' depends on axioms: [propext] -/
#guard_msgs in
#print axioms rejects_maxqc3_premises_in_the_wrong_order

/-- info: 'OOCert.rejects_maxqc3_over_an_xsd_integer_one' depends on axioms: [propext] -/
#guard_msgs in
#print axioms rejects_maxqc3_over_an_xsd_integer_one

/-- info: 'OOCert.rejects_maxqc3_over_a_zero' depends on axioms: [propext] -/
#guard_msgs in
#print axioms rejects_maxqc3_over_a_zero

/--
info: 'OOCert.rejects_maxqc3_when_a_filler_is_typed_with_another_class' depends on axioms: [propext]
-/
#guard_msgs in
#print axioms rejects_maxqc3_when_a_filler_is_typed_with_another_class

/--
info: 'OOCert.two_fillers_of_a_qualified_max_one_restriction_are_identified' depends on axioms: [propext]
-/
#guard_msgs in
#print axioms two_fillers_of_a_qualified_max_one_restriction_are_identified

/--
info: 'OOCert.no_herbrand_interpretation_models_the_maxqc3_premises' depends on axioms: [propext]
-/
#guard_msgs in
#print axioms no_herbrand_interpretation_models_the_maxqc3_premises

/-- info: 'OOCert.an_unqualified_filler_is_not_identified' depends on axioms: [propext] -/
#guard_msgs in
#print axioms an_unqualified_filler_is_not_identified

/--
info: 'OOCert.the_weakened_maxqc3_premises_force_a_reflexive_pair' depends on axioms: [propext]
-/
#guard_msgs in
#print axioms the_weakened_maxqc3_premises_force_a_reflexive_pair

/--
info: 'OOCert.a_model_need_not_make_sameAs_reflexive' depends on axioms: [propext, Quot.sound]
-/
#guard_msgs in
#print axioms a_model_need_not_make_sameAs_reflexive

/-! The key section, pinned the same way: the two acceptances and the refusal stated on `checkCert`
carry the full list, the rest do not. -/
/--
info: 'OOCert.the_key_certificate_is_accepted' depends on axioms: [propext, Classical.choice, Quot.sound]
-/
#guard_msgs in
#print axioms the_key_certificate_is_accepted

/--
info: 'OOCert.the_key_certificate_entails_its_conclusion' depends on axioms: [propext, Classical.choice, Quot.sound]
-/
#guard_msgs in
#print axioms the_key_certificate_entails_its_conclusion

/--
info: 'OOCert.a_reflexive_key_conclusion_is_accepted' depends on axioms: [propext, Classical.choice, Quot.sound]
-/
#guard_msgs in
#print axioms a_reflexive_key_conclusion_is_accepted

/-- info: 'OOCert.rejects_key_sides_in_the_wrong_order' depends on axioms: [propext] -/
#guard_msgs in
#print axioms rejects_key_sides_in_the_wrong_order

/-- info: 'OOCert.rejects_key_values_in_the_wrong_member_order' depends on axioms: [propext] -/
#guard_msgs in
#print axioms rejects_key_values_in_the_wrong_member_order

/-- info: 'OOCert.rejects_key_with_a_value_triple_missing' depends on axioms: [propext] -/
#guard_msgs in
#print axioms rejects_key_with_a_value_triple_missing

/-- info: 'OOCert.rejects_key_without_the_second_typing' depends on axioms: [propext] -/
#guard_msgs in
#print axioms rejects_key_without_the_second_typing

/-- info: 'OOCert.rejects_a_key_that_was_not_asserted' depends on axioms: [propext] -/
#guard_msgs in
#print axioms rejects_a_key_that_was_not_asserted

/-- info: 'OOCert.rejects_a_key_step_over_nil' depends on axioms: [propext] -/
#guard_msgs in
#print axioms rejects_a_key_step_over_nil

/--
info: 'OOCert.rejects_key_when_a_value_differs_between_the_sides' depends on axioms: [propext, Classical.choice, Quot.sound]
-/
#guard_msgs in
#print axioms rejects_key_when_a_value_differs_between_the_sides

/-- info: 'OOCert.chain_two' does not depend on any axioms -/
#guard_msgs in
#print axioms chain_two

/--
info: 'OOCert.two_members_sharing_every_key_value_are_identified' depends on axioms: [propext]
-/
#guard_msgs in
#print axioms two_members_sharing_every_key_value_are_identified

/--
info: 'OOCert.no_herbrand_interpretation_models_the_key_premises' depends on axioms: [propext]
-/
#guard_msgs in
#print axioms no_herbrand_interpretation_models_the_key_premises

/-- info: 'OOCert.key_witness_is_a_model' depends on axioms: [propext] -/
#guard_msgs in
#print axioms key_witness_is_a_model

/--
info: 'OOCert.two_members_agreeing_on_one_key_property_are_not_identified' depends on axioms: [propext]
-/
#guard_msgs in
#print axioms two_members_agreeing_on_one_key_property_are_not_identified

/-- info: 'OOCert.the_weakened_key_premises_force_a_reflexive_pair' depends on axioms: [propext] -/
#guard_msgs in
#print axioms the_weakened_key_premises_force_a_reflexive_pair

/-! ### Axiom pins for the hand-written theorems above

`#guard_msgs` compares the exact footprint `#print axioms` emits, so a `sorry`, a
`native_decide`, or a new `axiom` under any of these theorems is a build error. -/
/-- info: 'OOCert.herbrand_iext' does not depend on any axioms -/
#guard_msgs in
#print axioms herbrand_iext

/-- info: 'OOCert.herbrand_cext' does not depend on any axioms -/
#guard_msgs in
#print axioms herbrand_cext

/-- info: 'OOCert.herbrand_sc' does not depend on any axioms -/
#guard_msgs in
#print axioms herbrand_sc

/-- info: 'OOCert.herbrand_sp' does not depend on any axioms -/
#guard_msgs in
#print axioms herbrand_sp

/-! One more theorem of this file, pinned the same way. -/

/-- info: 'OOCert.herbrand_ι' does not depend on any axioms -/
#guard_msgs in
#print axioms herbrand_ι

end OOCert
