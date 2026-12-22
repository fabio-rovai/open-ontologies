(** * Non-vacuity, and the gap between the two verdicts.

    A soundness theorem over an empty class of models proves nothing, and a
    soundness theorem over a class in which every triple is true proves nothing
    either. Both failures are invisible from inside the soundness proof, so both
    are ruled out here by exhibiting structures rather than by arguing.

    Three things are established.

    1. THE CONDITIONS OF [Interp.v] ARE SATISFIABLE. If they were contradictory,
       [entails_abs] would hold of everything and [entails_of_builtin_horn]
       would be a theorem about nothing.
    2. [entails_abs] IS NOT THE TOTAL RELATION. Some triple is not entailed by
       the empty graph, so the absolute verdict distinguishes cases.
    3. THE RELATIVE VERDICT IS STRICTLY WEAKER THAN THE ABSOLUTE ONE, and the
       gap is exhibited by a rule anybody could write. This is decision 0003's
       point made into a theorem: a certificate over a user table proves its
       conclusion only in models that satisfy the table, and a one-line table
       makes any triple at all come out relatively entailed. Printing one word
       for both would be a machine for turning an assumption into a fact with a
       proof attached.

    AMENDMENT, 21 December 2026. Three more, for the two conditions that date
    added to [Interp.v] (R-INT-7), because a condition whose hypotheses nothing
    satisfies is discharged by every interpretation and says nothing, and a
    condition that asks too much is discharged by too few.

    4. [C_fp] AND [C_maxqc3] DO NOT HOLD ONLY VACUOUSLY. There is a model of
       all the conditions in which the body of [prp-fp] is true at two
       DIFFERENT terms that denote ONE element, and likewise the body of
       [cls-maxqc3], so each arm fires and its conclusion is true.
    5. NEITHER ASKS FOR MORE THAN ITS ROW, in the three respects the reject
       fixtures of [Fixtures.v] test. In that same model a functional property
       has two subjects with two different values, a restriction with a bound
       other than the literal one has a member with two different qualified
       fillers, and a member of the max-one restriction has a second filler
       outside the class. So the condition with the shared subject dropped, the
       condition with the literal dropped and the condition with the second
       filler's typing dropped are each FALSE there, as [Determinacy.v] refutes
       each of its conjuncts with its own hypothesis dropped.
    6. NEITHER OF THEM MAKES [owl:sameAs] REFLEXIVE, AND [C_sameAs] DOES. The
       bundle [RL] is proved to be exactly "every condition, with [C_sameAs]
       cut to its left-to-right half" together with "every element is
       [owl:sameAs] itself". An interpretation is exhibited that meets the
       first of those, in which both rows fire, and in which some element is
       NOT [owl:sameAs] itself. So the two new conditions consume the
       right-to-left half of Table 5.9 at the pairs they produce and nowhere
       else, and the universe-wide half is [C_sameAs]'s and was there before
       them. *)

From Stdlib Require Import String List Bool NArith.
From OOCertRocq Require Import Syntax Semantics Checker Sound Interp Builtin.
Import ListNotations.
Open Scope string_scope.

(** ** A model of the conditions

    Everything is false except that [owl:sameAs] denotes the identity, which is
    the one condition of [Interp.v] stated as an equality and so the one that
    cannot be satisfied by making the extension empty. IC and IP are empty,
    which is what makes every backward condition vacuous: they demand a triple
    only of things already in IC or IP.

    The domain is the set of terms and the denotation is the identity, so two
    different terms denote two different things. That is what lets the
    [owl:sameAs] condition hold without forcing anything else to. *)

Definition Iempty : interp :=
  Interp term
         (fun t => t)
         (fun p x y => String.eqb p owl_sameAs = true /\ x = y)
         (fun _ => False)
         (fun _ => False).

(** Every condition is discharged the same way: the hypothesis says a pair is
    in the extension of some property other than [owl:sameAs], which this
    interpretation makes false, or it says something is in IC or IP, which this
    interpretation makes empty. *)

Ltac no_such_rel H := destruct H as [H _]; vm_compute in H; discriminate.

Theorem the_conditions_are_satisfiable : RL Iempty.
Proof.
  constructor.
  - intros x y H; no_such_rel H.
  - intros x y H; contradiction.
  - intros x y H; no_such_rel H.
  - intros x y H; contradiction.
  - intros x y H; no_such_rel H.
  - intros x y H; contradiction.
  - intros x y H; no_such_rel H.
  - intros x y H; contradiction.
  - intros p H; no_such_rel H.
  - intros p H; no_such_rel H.
  - intros p q H; no_such_rel H.
  - intros x y; split.
    + intros [_ Hxy]; exact Hxy.
    + intros <-; split; [vm_compute; reflexivity | reflexivity].
  - intros x y; split.
    + intros H; no_such_rel H.
    + intros [H _]; contradiction.
  - intros x y; split.
    + intros H; no_such_rel H.
    + intros [H _]; contradiction.
  - intros r p c H _; no_such_rel H.
  - intros r p c H _; no_such_rel H.
  - intros r p v H _; no_such_rel H.
  - intros p H; no_such_rel H.
  - intros r p c H; no_such_rel H.
Qed.

(** ** The absolute relation is not the total relation *)

Definition probe : triple :=
  Tri "<http://ex.org/a>" "<http://ex.org/p>" "<http://ex.org/b>".

Theorem not_everything_is_absolutely_entailed : ~ entails_abs [] probe.
Proof.
  intro H.
  specialize (H Iempty the_conditions_are_satisfiable).
  assert (Hg : forall u, In u (@nil triple) -> itrue Iempty u) by (intros u []).
  specialize (H Hg).
  destruct H as [Hp _]. vm_compute in Hp. discriminate.
Qed.

(** ** The relative relation is not the total relation either *)

Theorem not_everything_is_relatively_entailed : ~ entails_rel [] [] probe.
Proof.
  intro H. exact (H (fun _ => False) (fun t Ht => match Ht with end)
                    (fun r Hr => match Hr with end)).
Qed.

(** ** THE GAP BETWEEN THE VERDICTS

    One rule with an empty body and a ground head. Nothing about it is exotic
    and nothing in the checker refuses it: a rule is data, and this is data.
    Under it the probe triple is relatively entailed by the EMPTY graph, and it
    is not absolutely entailed by the empty graph, so the two verdicts are
    genuinely different claims and a checker that prints one word for both is
    reporting a fact it does not have. *)

Definition laundering_table : list rule :=
  [Rule "assume-it" [] (TP (PTerm "<http://ex.org/a>")
                           (PTerm "<http://ex.org/p>")
                           (PTerm "<http://ex.org/b>"))].

Theorem a_user_rule_makes_anything_relatively_entailed :
  entails_rel [] laundering_table probe.
Proof.
  intros I _ HR.
  exact (HR _ (or_introl eq_refl) (fun v => v) (fun a Ha => match Ha with end)).
Qed.

Theorem the_relative_verdict_is_strictly_weaker :
  entails_rel [] laundering_table probe /\ ~ entails_abs [] probe.
Proof.
  split.
  - exact a_user_rule_makes_anything_relatively_entailed.
  - exact not_everything_is_absolutely_entailed.
Qed.

(** ** The checker accepts a certificate over that table

    Otherwise the gap above would be a statement about a table no certificate
    can cite. A one-step certificate citing rule 0 with an empty binding checks,
    so the weaker verdict is reachable from real bytes. *)

Definition laundering_cert : list step :=
  [Step 0%N [] (Tri "<http://ex.org/a>" "<http://ex.org/p>" "<http://ex.org/b>") []].

Theorem the_laundering_certificate_is_accepted :
  check_cert [] laundering_table laundering_cert = true.
Proof. reflexivity. Qed.

(** ** The two rows that conclude an [owl:sameAs] pair, firing

    AMENDMENT, 21 December 2026. [Iempty] meets [C_fp] and [C_maxqc3] because
    nothing in it is a functional property and nothing in it is a restriction.
    That is satisfaction by absence, and on its own it would leave open that
    the two conditions can ONLY be met that way. The interpretation below is a
    small world in which they are met with their hypotheses true.

    Two flights and three people. [captain] is a functional property: [kim]
    captains the first flight and [sam] the second. [crew] is not functional:
    the first flight carries [kim] and [ali], the second [kim] and [sam].
    [kim] and [sam] are pilots and [ali] is not. [OnePilot] is the restriction
    "at most ONE crew member who is a pilot" and the first flight is in it;
    [TwoPilots] is the same restriction with the bound two and the second
    flight is in it. The terms [kim] and [k_lee] are different bytes and denote
    the same element, which is the situation both rows exist for.

    The domain is a finite type so that every condition is settled by cases.
    Every term the table or this example does not name denotes [e_other], whose
    extension is empty and which is in no class, so each condition about the
    rest of the vocabulary is met by absence exactly as in [Iempty]. IC and IP
    are empty for the same reason they are there. *)

Inductive el : Set :=
  | e_type | e_sameAs | e_FP | e_maxq | e_onp | e_onc | e_one | e_two
  | e_captain | e_crew | e_OnePilot | e_TwoPilots | e_Pilot
  | e_flight1 | e_flight2 | e_kim | e_sam | e_ali | e_other.

Definition w_captain   : term := "<http://ex.org/captain>".
Definition w_crew      : term := "<http://ex.org/crew>".
Definition w_OnePilot  : term := "<http://ex.org/OnePilot>".
Definition w_TwoPilots : term := "<http://ex.org/TwoPilots>".
Definition w_Pilot     : term := "<http://ex.org/Pilot>".
Definition w_flight1   : term := "<http://ex.org/flight1>".
Definition w_flight2   : term := "<http://ex.org/flight2>".
Definition w_kim       : term := "<http://ex.org/kim>".
Definition w_k_lee     : term := "<http://ex.org/k_lee>".
Definition w_sam       : term := "<http://ex.org/sam>".
Definition w_ali       : term := "<http://ex.org/ali>".
Definition w_two       : term :=
  """2""^^<http://www.w3.org/2001/XMLSchema#nonNegativeInteger>".

Definition fire_den (t : term) : el :=
  if String.eqb t rdf_type then e_type
  else if String.eqb t owl_sameAs then e_sameAs
  else if String.eqb t owl_FunctionalProperty then e_FP
  else if String.eqb t owl_maxQualifiedCardinality then e_maxq
  else if String.eqb t owl_onProperty then e_onp
  else if String.eqb t owl_onClass then e_onc
  else if String.eqb t lit_one then e_one
  else if String.eqb t w_two then e_two
  else if String.eqb t w_captain then e_captain
  else if String.eqb t w_crew then e_crew
  else if String.eqb t w_OnePilot then e_OnePilot
  else if String.eqb t w_TwoPilots then e_TwoPilots
  else if String.eqb t w_Pilot then e_Pilot
  else if String.eqb t w_flight1 then e_flight1
  else if String.eqb t w_flight2 then e_flight2
  else if String.eqb t w_kim then e_kim
  else if String.eqb t w_k_lee then e_kim
  else if String.eqb t w_sam then e_sam
  else if String.eqb t w_ali then e_ali
  else e_other.

(** Seventeen pairs, and no others, outside [owl:sameAs]. *)
Definition fire_ext (p x y : el) : bool :=
  match p, x, y with
  | e_type, e_captain, e_FP => true
  | e_type, e_flight1, e_OnePilot => true
  | e_type, e_flight2, e_TwoPilots => true
  | e_type, e_kim, e_Pilot => true
  | e_type, e_sam, e_Pilot => true
  | e_captain, e_flight1, e_kim => true
  | e_captain, e_flight2, e_sam => true
  | e_crew, e_flight1, e_kim => true
  | e_crew, e_flight1, e_ali => true
  | e_crew, e_flight2, e_kim => true
  | e_crew, e_flight2, e_sam => true
  | e_maxq, e_OnePilot, e_one => true
  | e_maxq, e_TwoPilots, e_two => true
  | e_onp, e_OnePilot, e_crew => true
  | e_onp, e_TwoPilots, e_crew => true
  | e_onc, e_OnePilot, e_Pilot => true
  | e_onc, e_TwoPilots, e_Pilot => true
  | _, _, _ => false
  end.

(** The extension of [owl:sameAs] is a parameter, and it is the only thing that
    differs between the two interpretations this section uses. With [true] it
    is the identity on the whole domain, which [C_sameAs] demands. With [false]
    it is the identity on the two captains and on nothing else: [kim] and [sam]
    are the values of the functional property, and [kim] is the one qualified
    filler of the max-one restriction, so those are the pairs the two rows
    produce. No flight, no class and not [ali] is [owl:sameAs] anything. *)
Definition fire_iext (everywhere : bool) (p x y : el) : Prop :=
  match p with
  | e_sameAs => x = y /\ (if everywhere then True else x = e_kim \/ x = e_sam)
  | _ => fire_ext p x y = true
  end.

Definition Ifire (everywhere : bool) : interp :=
  Interp el fire_den (fire_iext everywhere) (fun _ => False) (fun _ => False).

(** *** What [C_sameAs] is made of

    Its left-to-right half, which is all that turning an [owl:sameAs] premise
    into an equality needs, and reflexivity, which is the whole content of its
    right-to-left half. The bundle below is [RL] with the first in place of
    [C_sameAs] and every other field unchanged. *)

Definition C_sameAs_ltr (I : interp) : Prop :=
  forall x y, rel I owl_sameAs x y -> x = y.

Definition sameAs_is_reflexive (I : interp) : Prop :=
  forall x, rel I owl_sameAs x x.

Record RL_ltr (I : interp) : Prop := MkRLltr {
  l_dom_fwd : C_dom_fwd I ;
  l_dom_bwd : C_dom_bwd I ;
  l_rng_fwd : C_rng_fwd I ;
  l_rng_bwd : C_rng_bwd I ;
  l_sp_fwd  : C_sp_fwd I ;
  l_sp_bwd  : C_sp_bwd I ;
  l_sc_fwd  : C_sc_fwd I ;
  l_sc_bwd  : C_sc_bwd I ;
  l_trp     : C_trp I ;
  l_symp    : C_symp I ;
  l_inv     : C_inv I ;
  l_sameAs  : C_sameAs_ltr I ;
  l_eqc     : C_eqc I ;
  l_eqp     : C_eqp I ;
  l_svf     : C_svf I ;
  l_avf     : C_avf I ;
  l_hv      : C_hv I ;
  l_fp      : C_fp I ;
  l_maxqc3  : C_maxqc3 I
}.

(** THE SIZE OF WHAT [C_sameAs] ADDS, as a theorem. In every model of the
    conditions of [Interp.v] every element is [owl:sameAs] itself, and that is
    exactly the difference between [RL] and the bundle above. *)

Theorem RL_is_the_one_way_bundle_and_reflexivity : forall I,
  RL I <-> (RL_ltr I /\ sameAs_is_reflexive I).
Proof.
  intro I. split.
  - intros [Hdf Hdb Hrf Hrb Hpf Hpb Hcf Hcb Htrp Hsymp Hinv Hsame Heqc Heqp Hsvf Havf Hhv
            Hfp Hmaxqc3].
    split.
    + constructor; try assumption.
      intros x y H. exact (proj1 (Hsame x y) H).
    + intros x. exact (proj2 (Hsame x x) eq_refl).
  - intros [[Hdf Hdb Hrf Hrb Hpf Hpb Hcf Hcb Htrp Hsymp Hinv Hltr Heqc Heqp Hsvf Havf Hhv
             Hfp Hmaxqc3] Hrefl].
    constructor; try assumption.
    intros x y. split; [exact (Hltr x y) | intros <-; exact (Hrefl x)].
Qed.

(** *** Both interpretations meet the one-way bundle *)

Lemma fire_meets_the_one_way_bundle : forall b, RL_ltr (Ifire b).
Proof.
  intro b. constructor.
  - intros x y H. vm_compute in H. discriminate H.
  - intros x y H. contradiction.
  - intros x y H. vm_compute in H. discriminate H.
  - intros x y H. contradiction.
  - intros x y H. vm_compute in H. discriminate H.
  - intros x y H. contradiction.
  - intros x y H. vm_compute in H. discriminate H.
  - intros x y H. contradiction.
  - intros p H. destruct p; vm_compute in H; discriminate H.
  - intros p H. destruct p; vm_compute in H; discriminate H.
  - intros p q H. vm_compute in H. discriminate H.
  - intros x y H. destruct b; vm_compute in H; exact (proj1 H).
  - intros x y. split.
    + intros H. vm_compute in H. discriminate H.
    + intros [H _]. contradiction.
  - intros x y. split.
    + intros H. vm_compute in H. discriminate H.
    + intros [H _]. contradiction.
  - intros r p c _ H. vm_compute in H. discriminate H.
  - intros r p c _ H. vm_compute in H. discriminate H.
  - intros r p v _ H. vm_compute in H. discriminate H.
  - (* C_fp: the only functional property is [captain], and each flight has
       one captain. *)
    intros p H. destruct p; vm_compute in H; try discriminate H.
    intros x y1 y2 H1 H2.
    destruct x, y1; vm_compute in H1; try discriminate H1;
      (destruct y2; vm_compute in H2; try discriminate H2);
      destruct b; vm_compute; auto.
  - (* C_maxqc3: the only restriction whose bound is the literal one is
       [OnePilot], its only member is the first flight, and the only pilot in
       that flight's crew is [kim]. *)
    intros r p c H1 H2 H3 u y1 y2 H4 H5 H6 H7 H8.
    destruct r; vm_compute in H1; try discriminate H1.
    destruct p; vm_compute in H2; try discriminate H2.
    destruct c; vm_compute in H3; try discriminate H3.
    destruct u; vm_compute in H4; try discriminate H4.
    destruct y1; vm_compute in H5; try discriminate H5;
      vm_compute in H6; try discriminate H6.
    destruct y2; vm_compute in H7; try discriminate H7;
      vm_compute in H8; try discriminate H8.
    destruct b; vm_compute; auto.
Qed.

Theorem the_firing_interpretation_is_a_model : RL (Ifire true).
Proof.
  apply RL_is_the_one_way_bundle_and_reflexivity. split.
  - exact (fire_meets_the_one_way_bundle true).
  - intros x. split; [reflexivity | exact I].
Qed.

(** *** The bodies, instantiated

    The two rows use the same variable names for different things ([?x] is the
    subject in one and the restriction in the other), so each gets its own
    substitution. Both send [?y1] to [kim] and [?y2] to [k_lee]. *)

Definition s_fp : subst := fun v =>
  if String.eqb v "p" then w_captain
  else if String.eqb v "x" then w_flight1
  else if String.eqb v "y1" then w_kim
  else w_k_lee.

Definition s_maxqc3 : subst := fun v =>
  if String.eqb v "x" then w_OnePilot
  else if String.eqb v "p" then w_crew
  else if String.eqb v "c" then w_Pilot
  else if String.eqb v "u" then w_flight1
  else if String.eqb v "y1" then w_kim
  else w_k_lee.

Lemma the_body_of_prp_fp_is_true : forall b a,
  In a (rbody r_prp_fp) -> itrue (Ifire b) (inst s_fp a).
Proof.
  intros b a Ha. simpl in Ha.
  destruct Ha as [<-|[<-|[<-|[]]]]; vm_compute; reflexivity.
Qed.

Lemma the_body_of_cls_maxqc3_is_true : forall b a,
  In a (rbody r_cls_maxqc3) -> itrue (Ifire b) (inst s_maxqc3 a).
Proof.
  intros b a Ha. simpl in Ha.
  destruct Ha as [<-|[<-|[<-|[<-|[<-|[<-|[<-|[<-|[]]]]]]]]]; vm_compute; reflexivity.
Qed.

(** 4. NOT VACUOUS. A model of every condition, the body of each row true in it
    at two different terms for one element, and the head true because the ARM
    says so: the last conjunct of each theorem is obtained by applying the arm
    to the model and the body, and not by looking the pair up. *)

Theorem prp_fp_fires_in_a_model :
  RL (Ifire true)
  /\ (forall a, In a (rbody r_prp_fp) -> itrue (Ifire true) (inst s_fp a))
  /\ s_fp "y1" <> s_fp "y2"
  /\ iden (Ifire true) (s_fp "y1") = iden (Ifire true) (s_fp "y2")
  /\ itrue (Ifire true) (inst s_fp (rhead r_prp_fp)).
Proof.
  refine (conj the_firing_interpretation_is_a_model (conj _ (conj _ (conj _ _)))).
  - exact (the_body_of_prp_fp_is_true true).
  - vm_compute. discriminate.
  - reflexivity.
  - exact (arm_prp_fp _ (rl_fp _ the_firing_interpretation_is_a_model) s_fp
             (the_body_of_prp_fp_is_true true)).
Qed.

Theorem cls_maxqc3_fires_in_a_model :
  RL (Ifire true)
  /\ (forall a, In a (rbody r_cls_maxqc3) -> itrue (Ifire true) (inst s_maxqc3 a))
  /\ s_maxqc3 "y1" <> s_maxqc3 "y2"
  /\ iden (Ifire true) (s_maxqc3 "y1") = iden (Ifire true) (s_maxqc3 "y2")
  /\ itrue (Ifire true) (inst s_maxqc3 (rhead r_cls_maxqc3)).
Proof.
  refine (conj the_firing_interpretation_is_a_model (conj _ (conj _ (conj _ _)))).
  - exact (the_body_of_cls_maxqc3_is_true true).
  - vm_compute. discriminate.
  - reflexivity.
  - exact (arm_cls_maxqc3 _ (rl_maxqc3 _ the_firing_interpretation_is_a_model) s_maxqc3
             (the_body_of_cls_maxqc3_is_true true)).
Qed.

(** 5. NO STRONGER THAN THE ROW, in the three respects the reject fixtures
    test. Each conjunct after the first is one of the two conditions with ONE
    hypothesis dropped, and each is false in the model above. If [C_fp] or
    [C_maxqc3] were ever restated in one of these forms, the arm would still be
    provable, the fixtures would still pass, and [the_firing_interpretation_is_a_model]
    is the proof that would stop compiling.

    - Without the shared subject: [kim] captains one flight and [sam] the
      other, and they are two people.
    - Without the literal: the second flight is in [TwoPilots], whose bound is
      another term, and has two pilots in its crew.
    - Without the second filler's typing: the first flight is in [OnePilot] and
      carries [ali], who is not a pilot, beside [kim], who is. *)

Theorem neither_condition_holds_with_a_tested_hypothesis_dropped :
  RL (Ifire true)
  /\ ~ (forall p, icext (Ifire true) (iden (Ifire true) owl_FunctionalProperty) p ->
          forall x x' y1 y2 : idom (Ifire true),
            iext p x y1 -> iext p x' y2 -> rel (Ifire true) owl_sameAs y1 y2)
  /\ ~ (forall r n p c,
          rel (Ifire true) owl_maxQualifiedCardinality r n ->
          rel (Ifire true) owl_onProperty r p ->
          rel (Ifire true) owl_onClass r c ->
          forall u y1 y2 : idom (Ifire true),
            icext (Ifire true) r u ->
            iext p u y1 -> icext (Ifire true) c y1 ->
            iext p u y2 -> icext (Ifire true) c y2 ->
            rel (Ifire true) owl_sameAs y1 y2)
  /\ ~ (forall r p c,
          rel (Ifire true) owl_maxQualifiedCardinality r (iden (Ifire true) lit_one) ->
          rel (Ifire true) owl_onProperty r p ->
          rel (Ifire true) owl_onClass r c ->
          forall u y1 y2 : idom (Ifire true),
            icext (Ifire true) r u ->
            iext p u y1 -> icext (Ifire true) c y1 ->
            iext p u y2 ->
            rel (Ifire true) owl_sameAs y1 y2).
Proof.
  refine (conj the_firing_interpretation_is_a_model (conj _ (conj _ _))).
  - intro H.
    specialize (H e_captain eq_refl e_flight1 e_flight2 e_kim e_sam eq_refl eq_refl).
    destruct H as [H _]. discriminate H.
  - intro H.
    specialize (H e_TwoPilots e_two e_crew e_Pilot eq_refl eq_refl eq_refl
                  e_flight2 e_kim e_sam eq_refl eq_refl eq_refl eq_refl eq_refl).
    destruct H as [H _]. discriminate H.
  - intro H.
    specialize (H e_OnePilot e_crew e_Pilot eq_refl eq_refl eq_refl
                  e_flight1 e_kim e_ali eq_refl eq_refl eq_refl eq_refl).
    destruct H as [H _]. discriminate H.
Qed.

(** 6. NOT REFLEXIVE BY THEIR DOING. The same world with [owl:sameAs] cut down
    to the pairs the rows produce. It meets every condition of [Interp.v] with
    [C_sameAs] read left to right only, both bodies are true in it, both heads
    are true in it, again because the arms say so and from [C_fp] and
    [C_maxqc3] alone, and the first flight is not [owl:sameAs] itself.

    Read with [RL_is_the_one_way_bundle_and_reflexivity], this is the precise
    statement of what is and is not assumed. The two conditions added on
    21 December 2026 do not put the diagonal into IEXT(I(owl:sameAs)). The
    right-to-left half of [C_sameAs] does, it is in [RL], and so this
    interpretation is NOT a model in the sense of [entails_abs]: the last
    conjunct says that too, so that nobody reads this theorem as a claim that
    [RL] admits a world where something is not [owl:sameAs] itself. It does
    not. *)

Theorem the_two_new_conditions_do_not_make_sameAs_reflexive :
  RL_ltr (Ifire false)
  /\ (forall a, In a (rbody r_prp_fp) -> itrue (Ifire false) (inst s_fp a))
  /\ (forall a, In a (rbody r_cls_maxqc3) -> itrue (Ifire false) (inst s_maxqc3 a))
  /\ itrue (Ifire false) (inst s_fp (rhead r_prp_fp))
  /\ itrue (Ifire false) (inst s_maxqc3 (rhead r_cls_maxqc3))
  /\ ~ rel (Ifire false) owl_sameAs (iden (Ifire false) w_flight1) (iden (Ifire false) w_flight1)
  /\ ~ RL (Ifire false).
Proof.
  assert (Hm : RL_ltr (Ifire false)) by exact (fire_meets_the_one_way_bundle false).
  assert (Hn : ~ rel (Ifire false) owl_sameAs
                   (iden (Ifire false) w_flight1) (iden (Ifire false) w_flight1)).
  { intro H. vm_compute in H. destruct H as [_ [H|H]]; discriminate H. }
  refine (conj Hm (conj _ (conj _ (conj _ (conj _ (conj Hn _)))))).
  - exact (the_body_of_prp_fp_is_true false).
  - exact (the_body_of_cls_maxqc3_is_true false).
  - exact (arm_prp_fp _ (l_fp _ Hm) s_fp (the_body_of_prp_fp_is_true false)).
  - exact (arm_cls_maxqc3 _ (l_maxqc3 _ Hm) s_maxqc3 (the_body_of_cls_maxqc3_is_true false)).
  - intro HRL. apply RL_is_the_one_way_bundle_and_reflexivity in HRL.
    exact (Hn (proj2 HRL _)).
Qed.
