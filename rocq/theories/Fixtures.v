(** * The checker run on the committed bytes, inside the kernel.

    Two things are gated here and they are different.

    THE TRANSCRIPTION GATE. [Builtin.v] writes the built-in table out as Rocq
    data, and everything the absolute theorem says is about THAT table. If the
    transcription differs from [tests/fixtures/horn/builtin_rules.tsv] in one
    field then the absolute theorem is about a table nothing uses, and no proof
    in this development would notice.
    [the_built_in_table_is_the_committed_fixture] closes that, by parsing the
    real bytes with this development's own parser and requiring the result to be
    equal to the transcription.

    THE BEHAVIOUR GATE. The verdicts below are computed by the kernel, not by
    the extracted binary, so they are what the PROVED checker does. The Rust
    differential runs the extracted binary over the same files, so a divergence
    between these lines and that run is an extraction bug and is visible rather
    than silent. That is the only handle this development has on the extraction
    step, which is trusted and not verified.

    Nothing in [Sound.v], [Determinacy.v] or [Builtin.v] depends on this file.
    It is a gate, and a gate is not a theorem. *)

From Stdlib Require Import String List Bool Ascii NArith.
From OOCertRocq Require Import Syntax Semantics Checker Sound Interp Builtin Parse Run FixtureData.
Import ListNotations.
Open Scope string_scope.

(** ** The transcription *)

Theorem the_built_in_table_is_the_committed_fixture :
  parse_rules f_builtin_rules = Some builtin.
Proof. vm_compute. reflexivity. Qed.

(** ** The one literal the table fixes

    AMENDMENT, 21 December 2026. Row 33, [cls-maxqc3], is the first row whose
    pattern fixes a literal, and that literal is the first field carrying a
    double quote in any fixture this directory reads. Three things handle that
    byte between the committed file and the theorem: [rocq/gen_fixture_data.sh]
    doubles it, the Rocq lexer undoubles it, and [Interp.v] writes it doubled
    by hand. The transcription gate above compares the first two against the
    third, so it would pass if all three were wrong the same way. The statement
    below does not go through a string literal for the quotes at all: it builds
    them from their code, 34, and pins the carets, the opening bracket and the
    closing one by code as well. So [lit_one] is the fifty-eight bytes

        "1"^^<http://www.w3.org/2001/XMLSchema#nonNegativeInteger>

    and a spelling that lost a quote, a caret or a bracket anywhere on the way
    fails here or fails the gate above. *)

Theorem the_literal_is_spelled_with_its_quotes_carets_and_brackets :
  lit_one
    = String (ascii_of_nat 34) (String (ascii_of_nat 49) (String (ascii_of_nat 34)
        "^^<http://www.w3.org/2001/XMLSchema#nonNegativeInteger>"))
  /\ String.length lit_one = 58
  /\ map nat_of_ascii (list_ascii_of_string (substring 0 6 lit_one)) = [34; 49; 34; 94; 94; 60]
  /\ String.get 57 lit_one = Some (ascii_of_nat 62).
Proof. vm_compute. repeat split; reflexivity. Qed.

(** The committed bytes carry it, as a CONSTANT of the pattern: a field whose
    first byte is a double quote is not a variable (R-PAT-1). This is implied by
    the transcription gate. It is stated on its own because it is the sentence
    a reader of the fixture wants, and because it is where the row's other two
    firsts are pinned: eight body atoms, which is twenty-nine fields on the
    line, and six variables. *)

Theorem the_committed_row_33_fixes_that_literal :
  match parse_rules f_builtin_rules with
  | Some R =>
      length R = 33
      /\ match nth_error R 32 with
         | Some r =>
             rname r = "cls-maxqc3"
             /\ length (rbody r) = 8
             /\ length (nodup string_dec (rule_vars r)) = 6
             /\ match rbody r with
                | a :: _ => pobj a = PTerm lit_one
                | [] => False
                end
         | None => False
         end
  | None => False
  end.
Proof. vm_compute. repeat split; reflexivity. Qed.

(** ** Accepted

    [good.tsv] cites [rdfs9] over [asserted.tsv]: 33 rules, 2 asserted triples,
    1 step, and the table is the built-in one, so this run earns the absolute
    verdict. *)

Theorem good_is_accepted_with_the_absolute_verdict :
  run f_builtin_rules f_asserted f_good = Accepted true 33 2 1.
Proof. vm_compute. reflexivity. Qed.

(** The certificate says something the graph does not. Without this the
    acceptance above would be compatible with a checker that only ever accepts
    certificates repeating their own input. *)

Theorem the_accepted_conclusion_is_not_asserted :
  match parse_triples f_asserted, parse_steps f_good with
  | Some G, Some (s :: _) => mem_triple (sconcl s) G = false
  | _, _ => False
  end.
Proof. vm_compute. reflexivity. Qed.

(** ** Rejected

    Five shipped forgeries, each wrong in one place, and the deep pair. *)

Theorem bad_binding_is_rejected :
  run f_builtin_rules f_asserted f_bad_binding = Rejected 33 2 1.
Proof. vm_compute. reflexivity. Qed.

Theorem bad_conclusion_is_rejected :
  run f_builtin_rules f_asserted f_bad_conclusion = Rejected 33 2 1.
Proof. vm_compute. reflexivity. Qed.

(** R-CHK-4 in action: rule index 99 into a table of 33 is a rejection and not
    a parse error. The file is readable; the claim it makes is unsupported. *)
Theorem bad_index_is_rejected :
  run f_builtin_rules f_asserted f_bad_index = Rejected 33 2 1.
Proof. vm_compute. reflexivity. Qed.

Theorem bad_premise_is_rejected :
  run f_builtin_rules f_asserted f_bad_premise = Rejected 33 2 1.
Proof. vm_compute. reflexivity. Qed.

(** R-CHK-5, the one-step version: a step whose premise is its own conclusion. *)
Theorem bad_self_is_rejected :
  run f_builtin_rules f_asserted f_bad_self = Rejected 33 2 1.
Proof. vm_compute. reflexivity. Qed.

Theorem deep_self_support_is_rejected :
  run f_builtin_rules f_deep_self_support_asserted f_deep_self_support_cert
    = Rejected 33 1 1.
Proof. vm_compute. reflexivity. Qed.

(** R-CHK-5, the two-step version: each step supported only by the other. *)
Theorem deep_mutual_support_is_rejected :
  run f_builtin_rules f_deep_mutual_asserted f_deep_mutual_cert = Rejected 33 2 2.
Proof. vm_compute. reflexivity. Qed.

(** The same two steps over a graph that seeds the cycle are ACCEPTED, which is
    what makes the rejection above about the cycle rather than about the steps.
    A gate that rejected both would prove nothing. *)
Theorem deep_mutual_seeded_is_accepted :
  run f_builtin_rules f_deep_mutual_seeded_asserted f_deep_mutual_cert
    = Accepted true 33 3 2.
Proof. vm_compute. reflexivity. Qed.

(** ** Rows 32 and 33: [prp-fp] and [cls-maxqc3]

    AMENDMENT, 21 December 2026. The fixtures for these two rows are under
    [rocq/fixtures/], because they are this directory's own and the shared ones
    under [tests/fixtures/horn/] are not this directory's to add to. Each
    rejected file is wrong in ONE respect and is paired with an accepted file
    that differs from it in that respect, so that each rejection is about the
    thing it is named for. A gate that rejected both would prove nothing.

    *** [prp-fp]

    [hasMother] is functional, [ann] has two written mothers, and [zoe] has
    one. The good step concludes that ann's two are the same. *)

Theorem prp_fp_good_is_accepted_with_the_absolute_verdict :
  run f_builtin_rules f_prp_fp_asserted f_prp_fp_good = Accepted true 33 4 1.
Proof. vm_compute. reflexivity. Qed.

(** TWO VALUES OF TWO SUBJECTS. The forged step concludes that ann's mother and
    zoe's mother are the same. Every premise it writes is asserted, the
    property is the functional one, and the conclusion is the head under its
    binding. The one thing wrong is that its two value premises do not share a
    subject, and the shared [?x] of the row is what refuses it. *)
Theorem prp_fp_two_subjects_is_rejected :
  run f_builtin_rules f_prp_fp_asserted f_prp_fp_bad_subject = Rejected 33 4 1.
Proof. vm_compute. reflexivity. Qed.

(** THE REFLEXIVE STEP IS ACCEPTED. With [?y1] and [?y2] bound to one term the
    row concludes [y owl:sameAs y], and the W3C rule licenses exactly that.
    Whether an ENGINE writes such a triple is the engine's business. A checker
    that refused it would be refusing a sound step. *)
Theorem prp_fp_accepts_a_reflexive_conclusion :
  match parse_triples f_prp_fp_asserted with
  | Some G =>
      check_cert G builtin
        [Step 31%N
           [("p", "<http://ex.org/hasMother>"); ("x", "<http://ex.org/ann>");
            ("y1", "<http://ex.org/beth>"); ("y2", "<http://ex.org/beth>")]
           (Tri "<http://ex.org/beth>" owl_sameAs "<http://ex.org/beth>")
           [Tri "<http://ex.org/hasMother>" rdf_type owl_FunctionalProperty;
            Tri "<http://ex.org/ann>" "<http://ex.org/hasMother>" "<http://ex.org/beth>";
            Tri "<http://ex.org/ann>" "<http://ex.org/hasMother>" "<http://ex.org/beth>"]]
      = true
  | None => False
  end.
Proof. vm_compute. reflexivity. Qed.

(** *** [cls-maxqc3]

    [OneCaptain] is the restriction "at most one [captain] who is a [Pilot]",
    [flight1] is in it, and it has two written captains, both pilots. Eight
    asserted triples, a binding of six, and a step line of forty-one fields. *)

Theorem cls_maxqc3_good_is_accepted_with_the_absolute_verdict :
  run f_builtin_rules f_cls_maxqc3_asserted f_cls_maxqc3_good = Accepted true 33 8 1.
Proof. vm_compute. reflexivity. Qed.

(** THE LITERAL IS COMPARED BY SPELLING. The same graph and the same step with
    [xsd:nonNegativeInteger] replaced by [xsd:integer], in the graph AND in the
    step's first premise, so that the step cites a triple that is really
    there. It is rejected: ["1"^^<http://www.w3.org/2001/XMLSchema#integer>] is
    a different term (R-TERM-1, R-INT-6) and the row does not mention it. A
    rejection claims nothing ([Run.v]). It does not say the two literals denote
    different things, and in a conforming interpretation they do not; it says
    the row is written for one spelling and this step is not an instance of
    it. *)
Theorem cls_maxqc3_integer_literal_is_rejected :
  run f_builtin_rules f_cls_maxqc3_integer_asserted f_cls_maxqc3_bad_literal
    = Rejected 33 8 1.
Proof. vm_compute. reflexivity. Qed.

(** And the two mixed pairs, so the rejection above is not an accident of one
    side: the right step over the graph with the wrong literal, and the wrong
    step over the graph with the right one. *)
Theorem cls_maxqc3_the_literal_has_to_agree_on_both_sides :
  run f_builtin_rules f_cls_maxqc3_integer_asserted f_cls_maxqc3_good = Rejected 33 8 1
  /\ run f_builtin_rules f_cls_maxqc3_asserted f_cls_maxqc3_bad_literal = Rejected 33 8 1.
Proof. vm_compute. split; reflexivity. Qed.

(** THE SECOND FILLER HAS TO BE TYPED. The graph without [k_lee rdf:type Pilot]
    and a step that writes the seven premises there are. Rejected: the row has
    eight body atoms, and the eighth says the second filler is in the class the
    restriction counts. *)
Theorem cls_maxqc3_missing_second_typing_is_rejected :
  run f_builtin_rules f_cls_maxqc3_untyped_asserted f_cls_maxqc3_bad_untyped
    = Rejected 33 7 1.
Proof. vm_compute. reflexivity. Qed.

(** The two mixed pairs again. The full step over the graph that lacks the
    typing is rejected because its eighth premise is not known. The short step
    over the full graph is rejected because a written premise list is the
    instantiated body or it is not (R-CHK-3), and seven is not eight. *)
Theorem cls_maxqc3_the_eighth_premise_has_to_be_written_and_known :
  run f_builtin_rules f_cls_maxqc3_untyped_asserted f_cls_maxqc3_good = Rejected 33 7 1
  /\ run f_builtin_rules f_cls_maxqc3_asserted f_cls_maxqc3_bad_untyped = Rejected 33 8 1.
Proof. vm_compute. split; reflexivity. Qed.

(** Both accepted certificates conclude an [owl:sameAs] triple the graph does
    not assert, between two different terms. *)
Theorem the_two_new_accepted_conclusions_are_not_asserted :
  match parse_triples f_prp_fp_asserted, parse_steps f_prp_fp_good,
        parse_triples f_cls_maxqc3_asserted, parse_steps f_cls_maxqc3_good with
  | Some G1, Some (s1 :: _), Some G2, Some (s2 :: _) =>
      mem_triple (sconcl s1) G1 = false /\ mem_triple (sconcl s2) G2 = false
      /\ tpred (sconcl s1) = owl_sameAs /\ tpred (sconcl s2) = owl_sameAs
      /\ String.eqb (tsubj (sconcl s1)) (tobj (sconcl s1)) = false
      /\ String.eqb (tsubj (sconcl s2)) (tobj (sconcl s2)) = false
  | _, _, _, _ => False
  end.
Proof. vm_compute. repeat split; reflexivity. Qed.

(** ** The other two committed tables parse, and neither is the built-in one *)

Theorem short_rules_parse_and_are_not_the_built_ins :
  match parse_rules f_short_rules with
  | Some R => length R = 3 /\ rules_eqb R builtin = false
  | None => False
  end.
Proof. vm_compute. split; reflexivity. Qed.

Theorem user_rules_parse_and_are_not_the_built_ins :
  match parse_rules f_user_rules with
  | Some R => rules_eqb R builtin = false
  | None => False
  end.
Proof. vm_compute. reflexivity. Qed.
