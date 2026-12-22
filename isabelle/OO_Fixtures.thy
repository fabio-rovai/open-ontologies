(* OO_Fixtures.thy -- the verified checker run on the REAL fixture bytes.

   NOTE THE DIFFERENT TRUST BASIS.  Everything in this file is proved "by eval", which
   runs the code generator and the ML runtime rather than the kernel's inference engine.
   These are TESTS, not part of the soundness argument.  No theorem in OO_Sound,
   OO_Builtin_Sound, OO_NonVacuity or OO_Pipeline depends on this file or on eval.
   They are here so that the fixture results are a BUILD GATE: if any of them changes,
   this session stops building.

   The data below was generated mechanically from tests/fixtures/horn/*.tsv and from
   isabelle/fixtures-added/*.tsv, field by field.  It is not retyped.
   21 December 2026: a definition whose data contains a double quote is written between
   cartouche brackets instead of double quotes, because row 32 of the built-in table and
   the fixtures for it carry the literal "1"^^<http://www.w3.org/2001/XMLSchema#nonNegativeInteger>
   and an Isabelle term in double quotes cannot hold one.  The fields are the same bytes
   either way; fx_the_literal_is_carried_verbatim below is the check.

   WHAT THIS DEMONSTRATES, AND WHAT IT DOES NOT.  Checking a Horn certificate is purely
   syntactic; the semantics is never consulted.  Two checkers built on wildly different
   and even contradictory model theories will agree on every row of this table.
   AGREEMENT HERE IS HYGIENE, NOT EVIDENCE THAT TWO FORMALISATIONS AGREE.  The evidence
   is in OO_Builtin_Sound (which arms, from which conditions) and OO_NonVacuity (whether
   the conditions describe anything). *)

theory OO_Fixtures
  imports OO_Pipeline
begin

section \<open>Fixture data, transcribed from the TSV files\<close>


definition f_asserted :: "string list list" where
  "f_asserted =
    [ [''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/A>''],
      [''<http://ex.org/A>'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''<http://ex.org/B>''] ]"

definition f_builtin_rules :: "string list list" where
  \<open>f_builtin_rules =
    [ [''rdfs2'', ''2'', ''?s'', ''?p'', ''?o'', ''?p'', ''<http://www.w3.org/2000/01/rdf-schema#domain>'', ''?c'', ''?s'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''?c''],
      [''rdfs3'', ''2'', ''?s'', ''?p'', ''?o'', ''?p'', ''<http://www.w3.org/2000/01/rdf-schema#range>'', ''?c'', ''?o'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''?c''],
      [''rdfs5'', ''2'', ''?a'', ''<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>'', ''?b'', ''?b'', ''<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>'', ''?c'', ''?a'', ''<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>'', ''?c''],
      [''rdfs7'', ''2'', ''?s'', ''?p'', ''?o'', ''?p'', ''<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>'', ''?q'', ''?s'', ''?q'', ''?o''],
      [''rdfs9'', ''2'', ''?x'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''?a'', ''?a'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''?b'', ''?x'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''?b''],
      [''rdfs11'', ''2'', ''?a'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''?b'', ''?b'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''?c'', ''?a'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''?c''],
      [''prp-trp'', ''3'', ''?p'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://www.w3.org/2002/07/owl#TransitiveProperty>'', ''?x'', ''?p'', ''?y'', ''?y'', ''?p'', ''?z'', ''?x'', ''?p'', ''?z''],
      [''prp-symp'', ''2'', ''?p'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://www.w3.org/2002/07/owl#SymmetricProperty>'', ''?x'', ''?p'', ''?y'', ''?y'', ''?p'', ''?x''],
      [''prp-inv1'', ''2'', ''?p'', ''<http://www.w3.org/2002/07/owl#inverseOf>'', ''?q'', ''?x'', ''?p'', ''?y'', ''?y'', ''?q'', ''?x''],
      [''prp-inv2'', ''2'', ''?p'', ''<http://www.w3.org/2002/07/owl#inverseOf>'', ''?q'', ''?x'', ''?q'', ''?y'', ''?y'', ''?p'', ''?x''],
      [''eq-sym'', ''1'', ''?a'', ''<http://www.w3.org/2002/07/owl#sameAs>'', ''?b'', ''?b'', ''<http://www.w3.org/2002/07/owl#sameAs>'', ''?a''],
      [''eq-trans'', ''2'', ''?x'', ''<http://www.w3.org/2002/07/owl#sameAs>'', ''?y'', ''?y'', ''<http://www.w3.org/2002/07/owl#sameAs>'', ''?z'', ''?x'', ''<http://www.w3.org/2002/07/owl#sameAs>'', ''?z''],
      [''eq-rep-s'', ''2'', ''?s'', ''<http://www.w3.org/2002/07/owl#sameAs>'', ''?s2'', ''?s'', ''?p'', ''?o'', ''?s2'', ''?p'', ''?o''],
      [''eq-rep-p'', ''2'', ''?p'', ''<http://www.w3.org/2002/07/owl#sameAs>'', ''?p2'', ''?s'', ''?p'', ''?o'', ''?s'', ''?p2'', ''?o''],
      [''eq-rep-o'', ''2'', ''?o'', ''<http://www.w3.org/2002/07/owl#sameAs>'', ''?o2'', ''?s'', ''?p'', ''?o'', ''?s'', ''?p'', ''?o2''],
      [''scm-eqc1'', ''1'', ''?a'', ''<http://www.w3.org/2002/07/owl#equivalentClass>'', ''?b'', ''?a'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''?b''],
      [''scm-eqc1'', ''1'', ''?a'', ''<http://www.w3.org/2002/07/owl#equivalentClass>'', ''?b'', ''?b'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''?a''],
      [''scm-eqp1'', ''1'', ''?a'', ''<http://www.w3.org/2002/07/owl#equivalentProperty>'', ''?b'', ''?a'', ''<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>'', ''?b''],
      [''scm-eqp1'', ''1'', ''?a'', ''<http://www.w3.org/2002/07/owl#equivalentProperty>'', ''?b'', ''?b'', ''<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>'', ''?a''],
      [''cls-svf1'', ''4'', ''?r'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''?p'', ''?r'', ''<http://www.w3.org/2002/07/owl#someValuesFrom>'', ''?c'', ''?x'', ''?p'', ''?y'', ''?y'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''?c'', ''?x'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''?r''],
      [''cls-avf'', ''4'', ''?r'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''?p'', ''?r'', ''<http://www.w3.org/2002/07/owl#allValuesFrom>'', ''?c'', ''?x'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''?r'', ''?x'', ''?p'', ''?y'', ''?y'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''?c''],
      [''cls-hv1'', ''3'', ''?r'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''?p'', ''?r'', ''<http://www.w3.org/2002/07/owl#hasValue>'', ''?v'', ''?x'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''?r'', ''?x'', ''?p'', ''?v''],
      [''cls-hv2'', ''3'', ''?r'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''?p'', ''?r'', ''<http://www.w3.org/2002/07/owl#hasValue>'', ''?v'', ''?x'', ''?p'', ''?v'', ''?x'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''?r''],
      [''scm-svf1'', ''5'', ''?c1'', ''<http://www.w3.org/2002/07/owl#someValuesFrom>'', ''?y1'', ''?c1'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''?p'', ''?c2'', ''<http://www.w3.org/2002/07/owl#someValuesFrom>'', ''?y2'', ''?c2'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''?p'', ''?y1'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''?y2'', ''?c1'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''?c2''],
      [''scm-svf2'', ''5'', ''?c1'', ''<http://www.w3.org/2002/07/owl#someValuesFrom>'', ''?y'', ''?c1'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''?p1'', ''?c2'', ''<http://www.w3.org/2002/07/owl#someValuesFrom>'', ''?y'', ''?c2'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''?p2'', ''?p1'', ''<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>'', ''?p2'', ''?c1'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''?c2''],
      [''scm-avf1'', ''5'', ''?c1'', ''<http://www.w3.org/2002/07/owl#allValuesFrom>'', ''?y1'', ''?c1'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''?p'', ''?c2'', ''<http://www.w3.org/2002/07/owl#allValuesFrom>'', ''?y2'', ''?c2'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''?p'', ''?y1'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''?y2'', ''?c1'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''?c2''],
      [''scm-avf2'', ''5'', ''?c1'', ''<http://www.w3.org/2002/07/owl#allValuesFrom>'', ''?y'', ''?c1'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''?p1'', ''?c2'', ''<http://www.w3.org/2002/07/owl#allValuesFrom>'', ''?y'', ''?c2'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''?p2'', ''?p1'', ''<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>'', ''?p2'', ''?c2'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''?c1''],
      [''scm-dom1'', ''2'', ''?p'', ''<http://www.w3.org/2000/01/rdf-schema#domain>'', ''?c1'', ''?c1'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''?c2'', ''?p'', ''<http://www.w3.org/2000/01/rdf-schema#domain>'', ''?c2''],
      [''scm-dom2'', ''2'', ''?p2'', ''<http://www.w3.org/2000/01/rdf-schema#domain>'', ''?c'', ''?p1'', ''<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>'', ''?p2'', ''?p1'', ''<http://www.w3.org/2000/01/rdf-schema#domain>'', ''?c''],
      [''scm-rng1'', ''2'', ''?p'', ''<http://www.w3.org/2000/01/rdf-schema#range>'', ''?c1'', ''?c1'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''?c2'', ''?p'', ''<http://www.w3.org/2000/01/rdf-schema#range>'', ''?c2''],
      [''scm-rng2'', ''2'', ''?p2'', ''<http://www.w3.org/2000/01/rdf-schema#range>'', ''?c'', ''?p1'', ''<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>'', ''?p2'', ''?p1'', ''<http://www.w3.org/2000/01/rdf-schema#range>'', ''?c''],
      [''prp-fp'', ''3'', ''?p'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://www.w3.org/2002/07/owl#FunctionalProperty>'', ''?x'', ''?p'', ''?y1'', ''?x'', ''?p'', ''?y2'', ''?y1'', ''<http://www.w3.org/2002/07/owl#sameAs>'', ''?y2''],
      [''cls-maxqc3'', ''8'', ''?x'', ''<http://www.w3.org/2002/07/owl#maxQualifiedCardinality>'', ''"1"^^<http://www.w3.org/2001/XMLSchema#nonNegativeInteger>'', ''?x'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''?p'', ''?x'', ''<http://www.w3.org/2002/07/owl#onClass>'', ''?c'', ''?u'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''?x'', ''?u'', ''?p'', ''?y1'', ''?y1'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''?c'', ''?u'', ''?p'', ''?y2'', ''?y2'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''?c'', ''?y1'', ''<http://www.w3.org/2002/07/owl#sameAs>'', ''?y2''] ]\<close>

definition f_user_rules :: "string list list" where
  "f_user_rules =
    [ [''rdfs2'', ''2'', ''?s'', ''?p'', ''?o'', ''?p'', ''<http://www.w3.org/2000/01/rdf-schema#domain>'', ''?c'', ''?s'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''?c''],
      [''rdfs3'', ''2'', ''?s'', ''?p'', ''?o'', ''?p'', ''<http://www.w3.org/2000/01/rdf-schema#range>'', ''?c'', ''?o'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''?c''],
      [''rdfs5'', ''2'', ''?a'', ''<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>'', ''?b'', ''?b'', ''<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>'', ''?c'', ''?a'', ''<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>'', ''?c''],
      [''rdfs7'', ''2'', ''?s'', ''?p'', ''?o'', ''?p'', ''<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>'', ''?q'', ''?s'', ''?q'', ''?o''],
      [''rdfs9'', ''2'', ''?x'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''?a'', ''?a'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''?b'', ''?x'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''?b''],
      [''rdfs11'', ''2'', ''?a'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''?b'', ''?b'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''?c'', ''?a'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''?c''],
      [''prp-trp'', ''3'', ''?p'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://www.w3.org/2002/07/owl#TransitiveProperty>'', ''?x'', ''?p'', ''?y'', ''?y'', ''?p'', ''?z'', ''?x'', ''?p'', ''?z''],
      [''prp-symp'', ''2'', ''?p'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://www.w3.org/2002/07/owl#SymmetricProperty>'', ''?x'', ''?p'', ''?y'', ''?y'', ''?p'', ''?x''],
      [''prp-inv1'', ''2'', ''?p'', ''<http://www.w3.org/2002/07/owl#inverseOf>'', ''?q'', ''?x'', ''?p'', ''?y'', ''?y'', ''?q'', ''?x''],
      [''prp-inv2'', ''2'', ''?p'', ''<http://www.w3.org/2002/07/owl#inverseOf>'', ''?q'', ''?x'', ''?q'', ''?y'', ''?y'', ''?p'', ''?x''],
      [''eq-sym'', ''1'', ''?a'', ''<http://www.w3.org/2002/07/owl#sameAs>'', ''?b'', ''?b'', ''<http://www.w3.org/2002/07/owl#sameAs>'', ''?a''],
      [''scm-eqc1'', ''1'', ''?a'', ''<http://www.w3.org/2002/07/owl#equivalentClass>'', ''?b'', ''?a'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''?b''],
      [''scm-eqc1'', ''1'', ''?a'', ''<http://www.w3.org/2002/07/owl#equivalentClass>'', ''?b'', ''?b'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''?a''],
      [''scm-eqp1'', ''1'', ''?a'', ''<http://www.w3.org/2002/07/owl#equivalentProperty>'', ''?b'', ''?a'', ''<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>'', ''?b''],
      [''scm-eqp1'', ''1'', ''?a'', ''<http://www.w3.org/2002/07/owl#equivalentProperty>'', ''?b'', ''?b'', ''<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>'', ''?a''],
      [''cls-svf1'', ''4'', ''?r'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''?p'', ''?r'', ''<http://www.w3.org/2002/07/owl#someValuesFrom>'', ''?c'', ''?x'', ''?p'', ''?y'', ''?y'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''?c'', ''?x'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''?r''],
      [''cls-avf'', ''4'', ''?r'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''?p'', ''?r'', ''<http://www.w3.org/2002/07/owl#allValuesFrom>'', ''?c'', ''?x'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''?r'', ''?x'', ''?p'', ''?y'', ''?y'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''?c''],
      [''cls-hv1'', ''3'', ''?r'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''?p'', ''?r'', ''<http://www.w3.org/2002/07/owl#hasValue>'', ''?v'', ''?x'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''?r'', ''?x'', ''?p'', ''?v''],
      [''cls-hv2'', ''3'', ''?r'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''?p'', ''?r'', ''<http://www.w3.org/2002/07/owl#hasValue>'', ''?v'', ''?x'', ''?p'', ''?v'', ''?x'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''?r''],
      [''scm-svf1'', ''5'', ''?c1'', ''<http://www.w3.org/2002/07/owl#someValuesFrom>'', ''?y1'', ''?c1'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''?p'', ''?c2'', ''<http://www.w3.org/2002/07/owl#someValuesFrom>'', ''?y2'', ''?c2'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''?p'', ''?y1'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''?y2'', ''?c1'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''?c2''],
      [''scm-svf2'', ''5'', ''?c1'', ''<http://www.w3.org/2002/07/owl#someValuesFrom>'', ''?y'', ''?c1'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''?p1'', ''?c2'', ''<http://www.w3.org/2002/07/owl#someValuesFrom>'', ''?y'', ''?c2'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''?p2'', ''?p1'', ''<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>'', ''?p2'', ''?c1'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''?c2''],
      [''scm-avf1'', ''5'', ''?c1'', ''<http://www.w3.org/2002/07/owl#allValuesFrom>'', ''?y1'', ''?c1'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''?p'', ''?c2'', ''<http://www.w3.org/2002/07/owl#allValuesFrom>'', ''?y2'', ''?c2'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''?p'', ''?y1'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''?y2'', ''?c1'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''?c2''],
      [''scm-avf2'', ''5'', ''?c1'', ''<http://www.w3.org/2002/07/owl#allValuesFrom>'', ''?y'', ''?c1'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''?p1'', ''?c2'', ''<http://www.w3.org/2002/07/owl#allValuesFrom>'', ''?y'', ''?c2'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''?p2'', ''?p1'', ''<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>'', ''?p2'', ''?c2'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''?c1''],
      [''scm-dom1'', ''2'', ''?p'', ''<http://www.w3.org/2000/01/rdf-schema#domain>'', ''?c1'', ''?c1'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''?c2'', ''?p'', ''<http://www.w3.org/2000/01/rdf-schema#domain>'', ''?c2''],
      [''scm-dom2'', ''2'', ''?p2'', ''<http://www.w3.org/2000/01/rdf-schema#domain>'', ''?c'', ''?p1'', ''<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>'', ''?p2'', ''?p1'', ''<http://www.w3.org/2000/01/rdf-schema#domain>'', ''?c''],
      [''scm-rng1'', ''2'', ''?p'', ''<http://www.w3.org/2000/01/rdf-schema#range>'', ''?c1'', ''?c1'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''?c2'', ''?p'', ''<http://www.w3.org/2000/01/rdf-schema#range>'', ''?c2''],
      [''scm-rng2'', ''2'', ''?p2'', ''<http://www.w3.org/2000/01/rdf-schema#range>'', ''?c'', ''?p1'', ''<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>'', ''?p2'', ''?p1'', ''<http://www.w3.org/2000/01/rdf-schema#range>'', ''?c''],
      [''every-supplier-is-compliant'', ''1'', ''?s'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/Supplier>'', ''?s'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/Compliant>''] ]"

definition f_short_rules :: "string list list" where
  "f_short_rules =
    [ [''rdfs2'', ''2'', ''?s'', ''?p'', ''?o'', ''?p'', ''<http://www.w3.org/2000/01/rdf-schema#domain>'', ''?c'', ''?s'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''?c''],
      [''rdfs3'', ''2'', ''?s'', ''?p'', ''?o'', ''?p'', ''<http://www.w3.org/2000/01/rdf-schema#range>'', ''?c'', ''?o'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''?c''],
      [''rdfs5'', ''2'', ''?a'', ''<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>'', ''?b'', ''?b'', ''<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>'', ''?c'', ''?a'', ''<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>'', ''?c''] ]"

definition f_good :: "string list list" where
  "f_good =
    [ [''4'', ''3'', ''x'', ''<http://ex.org/a>'', ''a'', ''<http://ex.org/A>'', ''b'', ''<http://ex.org/B>'', ''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/B>'', ''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/A>'', ''<http://ex.org/A>'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''<http://ex.org/B>''] ]"

definition f_bad_index :: "string list list" where
  "f_bad_index =
    [ [''99'', ''3'', ''x'', ''<http://ex.org/a>'', ''a'', ''<http://ex.org/A>'', ''b'', ''<http://ex.org/B>'', ''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/B>'', ''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/A>'', ''<http://ex.org/A>'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''<http://ex.org/B>''] ]"

definition f_bad_binding :: "string list list" where
  "f_bad_binding =
    [ [''4'', ''3'', ''x'', ''<http://ex.org/a>'', ''a'', ''<http://ex.org/WRONG>'', ''b'', ''<http://ex.org/B>'', ''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/B>'', ''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/A>'', ''<http://ex.org/A>'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''<http://ex.org/B>''] ]"

definition f_bad_conclusion :: "string list list" where
  "f_bad_conclusion =
    [ [''4'', ''3'', ''x'', ''<http://ex.org/a>'', ''a'', ''<http://ex.org/A>'', ''b'', ''<http://ex.org/Z>'', ''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/B>'', ''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/A>'', ''<http://ex.org/A>'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''<http://ex.org/B>''] ]"

definition f_bad_premise :: "string list list" where
  "f_bad_premise =
    [ [''4'', ''3'', ''x'', ''<http://ex.org/ghost>'', ''a'', ''<http://ex.org/A>'', ''b'', ''<http://ex.org/B>'', ''<http://ex.org/ghost>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/B>'', ''<http://ex.org/ghost>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/A>'', ''<http://ex.org/A>'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''<http://ex.org/B>''] ]"

definition f_bad_self :: "string list list" where
  "f_bad_self =
    [ [''4'', ''3'', ''x'', ''<http://ex.org/a>'', ''a'', ''<http://ex.org/A>'', ''b'', ''<http://ex.org/B>'', ''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/B>'', ''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/B>'', ''<http://ex.org/A>'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''<http://ex.org/B>''] ]"

definition f_asserted_chain :: "string list list" where
  "f_asserted_chain =
    [ [''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/A>''],
      [''<http://ex.org/A>'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''<http://ex.org/B>''],
      [''<http://ex.org/B>'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''<http://ex.org/C>''] ]"

definition f_bad_self_chain :: "string list list" where
  "f_bad_self_chain =
    [ [''4'', ''3'', ''x'', ''<http://ex.org/a>'', ''a'', ''<http://ex.org/B>'', ''b'', ''<http://ex.org/C>'', ''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/C>'', ''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/B>'', ''<http://ex.org/B>'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''<http://ex.org/C>''],
      [''4'', ''3'', ''x'', ''<http://ex.org/a>'', ''a'', ''<http://ex.org/A>'', ''b'', ''<http://ex.org/B>'', ''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/B>'', ''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/A>'', ''<http://ex.org/A>'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''<http://ex.org/B>''] ]"

definition f_good_chain :: "string list list" where
  "f_good_chain =
    [ [''4'', ''3'', ''x'', ''<http://ex.org/a>'', ''a'', ''<http://ex.org/A>'', ''b'', ''<http://ex.org/B>'', ''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/B>'', ''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/A>'', ''<http://ex.org/A>'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''<http://ex.org/B>''],
      [''4'', ''3'', ''x'', ''<http://ex.org/a>'', ''a'', ''<http://ex.org/B>'', ''b'', ''<http://ex.org/C>'', ''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/C>'', ''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/B>'', ''<http://ex.org/B>'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''<http://ex.org/C>''] ]"

definition f_bad_order :: "string list list" where
  "f_bad_order =
    [ [''4'', ''3'', ''x'', ''<http://ex.org/a>'', ''a'', ''<http://ex.org/A>'', ''b'', ''<http://ex.org/B>'', ''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/B>'', ''<http://ex.org/A>'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''<http://ex.org/B>'', ''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/A>''] ]"

definition f_bad_dup_key :: "string list list" where
  "f_bad_dup_key =
    [ [''4'', ''4'', ''x'', ''<http://ex.org/a>'', ''x'', ''<http://ex.org/zzz>'', ''a'', ''<http://ex.org/A>'', ''b'', ''<http://ex.org/B>'', ''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/B>'', ''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/A>'', ''<http://ex.org/A>'', ''<http://www.w3.org/2000/01/rdf-schema#subClassOf>'', ''<http://ex.org/B>''] ]"

definition f_asserted_gen :: "string list list" where
  "f_asserted_gen =
    [ [''<http://ex.org/x>'', ''<http://ex.org/p>'', ''<http://ex.org/y>''],
      [''<http://ex.org/p>'', ''<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>'', ''_:bq''] ]"

definition f_generalized :: "string list list" where
  "f_generalized =
    [ [''3'', ''4'', ''s'', ''<http://ex.org/x>'', ''p'', ''<http://ex.org/p>'', ''o'', ''<http://ex.org/y>'', ''q'', ''_:bq'', ''<http://ex.org/x>'', ''_:bq'', ''<http://ex.org/y>'', ''<http://ex.org/x>'', ''<http://ex.org/p>'', ''<http://ex.org/y>'', ''<http://ex.org/p>'', ''<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>'', ''_:bq''] ]"

definition f_asserted_same :: "string list list" where
  \<open>f_asserted_same =
    [ [''<http://ex.org/p1>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://www.w3.org/2002/07/owl#FunctionalProperty>''],
      [''<http://ex.org/alice>'', ''<http://ex.org/p1>'', ''<http://ex.org/a>''],
      [''<http://ex.org/alice>'', ''<http://ex.org/p1>'', ''<http://ex.org/carl>''],
      [''<http://ex.org/R>'', ''<http://www.w3.org/2002/07/owl#maxQualifiedCardinality>'', ''"1"^^<http://www.w3.org/2001/XMLSchema#nonNegativeInteger>''],
      [''<http://ex.org/R>'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''<http://ex.org/p2>''],
      [''<http://ex.org/R>'', ''<http://www.w3.org/2002/07/owl#onClass>'', ''<http://ex.org/A>''],
      [''<http://ex.org/alice>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/R>''],
      [''<http://ex.org/alice>'', ''<http://ex.org/p2>'', ''<http://ex.org/a>''],
      [''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/A>''],
      [''<http://ex.org/alice>'', ''<http://ex.org/p2>'', ''<http://ex.org/carl>''],
      [''<http://ex.org/carl>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/A>''] ]\<close>

definition f_asserted_fp_two_subjects :: "string list list" where
  "f_asserted_fp_two_subjects =
    [ [''<http://ex.org/p1>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://www.w3.org/2002/07/owl#FunctionalProperty>''],
      [''<http://ex.org/alice>'', ''<http://ex.org/p1>'', ''<http://ex.org/a>''],
      [''<http://ex.org/bob>'', ''<http://ex.org/p1>'', ''<http://ex.org/carl>''] ]"

definition f_asserted_maxqc3_integer :: "string list list" where
  \<open>f_asserted_maxqc3_integer =
    [ [''<http://ex.org/R>'', ''<http://www.w3.org/2002/07/owl#maxQualifiedCardinality>'', ''"1"^^<http://www.w3.org/2001/XMLSchema#integer>''],
      [''<http://ex.org/R>'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''<http://ex.org/p2>''],
      [''<http://ex.org/R>'', ''<http://www.w3.org/2002/07/owl#onClass>'', ''<http://ex.org/A>''],
      [''<http://ex.org/alice>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/R>''],
      [''<http://ex.org/alice>'', ''<http://ex.org/p2>'', ''<http://ex.org/a>''],
      [''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/A>''],
      [''<http://ex.org/alice>'', ''<http://ex.org/p2>'', ''<http://ex.org/carl>''],
      [''<http://ex.org/carl>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/A>''] ]\<close>

definition f_asserted_maxqc3_untyped :: "string list list" where
  \<open>f_asserted_maxqc3_untyped =
    [ [''<http://ex.org/R>'', ''<http://www.w3.org/2002/07/owl#maxQualifiedCardinality>'', ''"1"^^<http://www.w3.org/2001/XMLSchema#nonNegativeInteger>''],
      [''<http://ex.org/R>'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''<http://ex.org/p2>''],
      [''<http://ex.org/R>'', ''<http://www.w3.org/2002/07/owl#onClass>'', ''<http://ex.org/A>''],
      [''<http://ex.org/alice>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/R>''],
      [''<http://ex.org/alice>'', ''<http://ex.org/p2>'', ''<http://ex.org/a>''],
      [''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/A>''],
      [''<http://ex.org/alice>'', ''<http://ex.org/p2>'', ''<http://ex.org/carl>''] ]\<close>

definition f_good_fp :: "string list list" where
  "f_good_fp =
    [ [''31'', ''4'', ''p'', ''<http://ex.org/p1>'', ''x'', ''<http://ex.org/alice>'', ''y1'', ''<http://ex.org/a>'', ''y2'', ''<http://ex.org/carl>'', ''<http://ex.org/a>'', ''<http://www.w3.org/2002/07/owl#sameAs>'', ''<http://ex.org/carl>'', ''<http://ex.org/p1>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://www.w3.org/2002/07/owl#FunctionalProperty>'', ''<http://ex.org/alice>'', ''<http://ex.org/p1>'', ''<http://ex.org/a>'', ''<http://ex.org/alice>'', ''<http://ex.org/p1>'', ''<http://ex.org/carl>''] ]"

definition f_good_maxqc3 :: "string list list" where
  \<open>f_good_maxqc3 =
    [ [''32'', ''6'', ''x'', ''<http://ex.org/R>'', ''p'', ''<http://ex.org/p2>'', ''c'', ''<http://ex.org/A>'', ''u'', ''<http://ex.org/alice>'', ''y1'', ''<http://ex.org/a>'', ''y2'', ''<http://ex.org/carl>'', ''<http://ex.org/a>'', ''<http://www.w3.org/2002/07/owl#sameAs>'', ''<http://ex.org/carl>'', ''<http://ex.org/R>'', ''<http://www.w3.org/2002/07/owl#maxQualifiedCardinality>'', ''"1"^^<http://www.w3.org/2001/XMLSchema#nonNegativeInteger>'', ''<http://ex.org/R>'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''<http://ex.org/p2>'', ''<http://ex.org/R>'', ''<http://www.w3.org/2002/07/owl#onClass>'', ''<http://ex.org/A>'', ''<http://ex.org/alice>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/R>'', ''<http://ex.org/alice>'', ''<http://ex.org/p2>'', ''<http://ex.org/a>'', ''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/A>'', ''<http://ex.org/alice>'', ''<http://ex.org/p2>'', ''<http://ex.org/carl>'', ''<http://ex.org/carl>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/A>''] ]\<close>

definition f_good_fp_then_sym :: "string list list" where
  "f_good_fp_then_sym =
    [ [''31'', ''4'', ''p'', ''<http://ex.org/p1>'', ''x'', ''<http://ex.org/alice>'', ''y1'', ''<http://ex.org/a>'', ''y2'', ''<http://ex.org/carl>'', ''<http://ex.org/a>'', ''<http://www.w3.org/2002/07/owl#sameAs>'', ''<http://ex.org/carl>'', ''<http://ex.org/p1>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://www.w3.org/2002/07/owl#FunctionalProperty>'', ''<http://ex.org/alice>'', ''<http://ex.org/p1>'', ''<http://ex.org/a>'', ''<http://ex.org/alice>'', ''<http://ex.org/p1>'', ''<http://ex.org/carl>''],
      [''10'', ''2'', ''a'', ''<http://ex.org/a>'', ''b'', ''<http://ex.org/carl>'', ''<http://ex.org/carl>'', ''<http://www.w3.org/2002/07/owl#sameAs>'', ''<http://ex.org/a>'', ''<http://ex.org/a>'', ''<http://www.w3.org/2002/07/owl#sameAs>'', ''<http://ex.org/carl>''] ]"

definition f_good_fp_reflexive :: "string list list" where
  "f_good_fp_reflexive =
    [ [''31'', ''4'', ''p'', ''<http://ex.org/p1>'', ''x'', ''<http://ex.org/alice>'', ''y1'', ''<http://ex.org/a>'', ''y2'', ''<http://ex.org/a>'', ''<http://ex.org/a>'', ''<http://www.w3.org/2002/07/owl#sameAs>'', ''<http://ex.org/a>'', ''<http://ex.org/p1>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://www.w3.org/2002/07/owl#FunctionalProperty>'', ''<http://ex.org/alice>'', ''<http://ex.org/p1>'', ''<http://ex.org/a>'', ''<http://ex.org/alice>'', ''<http://ex.org/p1>'', ''<http://ex.org/a>''] ]"

definition f_bad_fp_subjects :: "string list list" where
  "f_bad_fp_subjects =
    [ [''31'', ''4'', ''p'', ''<http://ex.org/p1>'', ''x'', ''<http://ex.org/alice>'', ''y1'', ''<http://ex.org/a>'', ''y2'', ''<http://ex.org/carl>'', ''<http://ex.org/a>'', ''<http://www.w3.org/2002/07/owl#sameAs>'', ''<http://ex.org/carl>'', ''<http://ex.org/p1>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://www.w3.org/2002/07/owl#FunctionalProperty>'', ''<http://ex.org/alice>'', ''<http://ex.org/p1>'', ''<http://ex.org/a>'', ''<http://ex.org/bob>'', ''<http://ex.org/p1>'', ''<http://ex.org/carl>''] ]"

definition f_bad_maxqc3_integer :: "string list list" where
  \<open>f_bad_maxqc3_integer =
    [ [''32'', ''6'', ''x'', ''<http://ex.org/R>'', ''p'', ''<http://ex.org/p2>'', ''c'', ''<http://ex.org/A>'', ''u'', ''<http://ex.org/alice>'', ''y1'', ''<http://ex.org/a>'', ''y2'', ''<http://ex.org/carl>'', ''<http://ex.org/a>'', ''<http://www.w3.org/2002/07/owl#sameAs>'', ''<http://ex.org/carl>'', ''<http://ex.org/R>'', ''<http://www.w3.org/2002/07/owl#maxQualifiedCardinality>'', ''"1"^^<http://www.w3.org/2001/XMLSchema#integer>'', ''<http://ex.org/R>'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''<http://ex.org/p2>'', ''<http://ex.org/R>'', ''<http://www.w3.org/2002/07/owl#onClass>'', ''<http://ex.org/A>'', ''<http://ex.org/alice>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/R>'', ''<http://ex.org/alice>'', ''<http://ex.org/p2>'', ''<http://ex.org/a>'', ''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/A>'', ''<http://ex.org/alice>'', ''<http://ex.org/p2>'', ''<http://ex.org/carl>'', ''<http://ex.org/carl>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/A>''] ]\<close>

definition f_bad_maxqc3_short :: "string list list" where
  \<open>f_bad_maxqc3_short =
    [ [''32'', ''6'', ''x'', ''<http://ex.org/R>'', ''p'', ''<http://ex.org/p2>'', ''c'', ''<http://ex.org/A>'', ''u'', ''<http://ex.org/alice>'', ''y1'', ''<http://ex.org/a>'', ''y2'', ''<http://ex.org/carl>'', ''<http://ex.org/a>'', ''<http://www.w3.org/2002/07/owl#sameAs>'', ''<http://ex.org/carl>'', ''<http://ex.org/R>'', ''<http://www.w3.org/2002/07/owl#maxQualifiedCardinality>'', ''"1"^^<http://www.w3.org/2001/XMLSchema#nonNegativeInteger>'', ''<http://ex.org/R>'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''<http://ex.org/p2>'', ''<http://ex.org/R>'', ''<http://www.w3.org/2002/07/owl#onClass>'', ''<http://ex.org/A>'', ''<http://ex.org/alice>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/R>'', ''<http://ex.org/alice>'', ''<http://ex.org/p2>'', ''<http://ex.org/a>'', ''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/A>'', ''<http://ex.org/alice>'', ''<http://ex.org/p2>'', ''<http://ex.org/carl>''] ]\<close>

definition f_bad_maxqc3_ghost :: "string list list" where
  \<open>f_bad_maxqc3_ghost =
    [ [''32'', ''6'', ''x'', ''<http://ex.org/R>'', ''p'', ''<http://ex.org/p2>'', ''c'', ''<http://ex.org/A>'', ''u'', ''<http://ex.org/alice>'', ''y1'', ''<http://ex.org/a>'', ''y2'', ''<http://ex.org/carl>'', ''<http://ex.org/a>'', ''<http://www.w3.org/2002/07/owl#sameAs>'', ''<http://ex.org/carl>'', ''<http://ex.org/R>'', ''<http://www.w3.org/2002/07/owl#maxQualifiedCardinality>'', ''"1"^^<http://www.w3.org/2001/XMLSchema#nonNegativeInteger>'', ''<http://ex.org/R>'', ''<http://www.w3.org/2002/07/owl#onProperty>'', ''<http://ex.org/p2>'', ''<http://ex.org/R>'', ''<http://www.w3.org/2002/07/owl#onClass>'', ''<http://ex.org/A>'', ''<http://ex.org/alice>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/R>'', ''<http://ex.org/alice>'', ''<http://ex.org/p2>'', ''<http://ex.org/a>'', ''<http://ex.org/a>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/A>'', ''<http://ex.org/alice>'', ''<http://ex.org/p2>'', ''<http://ex.org/carl>'', ''<http://ex.org/carl>'', ''<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>'', ''<http://ex.org/A>''] ]\<close>


section \<open>The parser recovers the built-in table exactly (M33)\<close>

(* If this failed, every certificate would silently receive the WEAKER verdict, and
   nothing else in the suite would notice. *)
lemma parsed_builtin_is_the_builtin_table:
  "parse_rules f_builtin_rules = Some builtin_table"
  by eval

lemma parsed_user_table_is_not_the_builtin_table:
  "parse_rules f_user_rules \<noteq> Some builtin_table"
  by eval

section \<open>The shipped fixtures\<close>

lemma fx_good_builtin:
  "run_check f_builtin_rules f_asserted f_good = Ok Entailed"
  by eval

(* THE ASSUMPTION-INTO-FACT GUARD.  user_rules.tsv is a table that is not the built-in
   one: the twenty-seven rows builtin_rules.tsv had before #454, plus one row reading
   "every supplier is compliant".  Any table other than the built-in one earns the weaker
   verdict, so the guard does not depend on which rows it shares with builtin_rules.tsv.
   The certificate is the SAME one, and it still checks green -- but the verdict word
   changes, and with it which theorem applies. *)
lemma fx_good_user_rules_gets_the_weaker_verdict:
  "run_check f_user_rules f_asserted f_good = Ok EntailedUnderSuppliedRules"
  by eval

lemma fx_good_short_rules:
  "run_check f_short_rules f_asserted f_good = Rejected 0 R_index_out_of_range"
  by eval

lemma fx_bad_index:
  "run_check f_builtin_rules f_asserted f_bad_index = Rejected 0 R_index_out_of_range"
  by eval

lemma fx_bad_binding:
  "run_check f_builtin_rules f_asserted f_bad_binding = Rejected 0 (R_body_mismatch 0)"
  by eval

lemma fx_bad_conclusion:
  "run_check f_builtin_rules f_asserted f_bad_conclusion = Rejected 0 (R_body_mismatch 1)"
  by eval

lemma fx_bad_premise:
  "run_check f_builtin_rules f_asserted f_bad_premise = Rejected 0 (R_premise_unknown 0)"
  by eval

lemma fx_bad_self:
  "run_check f_builtin_rules f_asserted f_bad_self = Rejected 0 (R_body_mismatch 0)"
  by eval

section \<open>FINDING: bad_self.tsv does not test what its name says\<close>

(* bad_self.tsv is REJECTED by the strict discipline (above) and ACCEPTED by the lenient
   one (below), with the ABSOLUTE verdict.  That is not a bug in either: the instantiated
   body of rdfs9 under this binding is exactly the two triples of asserted.tsv, and the
   instantiated head is exactly the claimed conclusion, so the conclusion really is
   entailed and accepting it is SOUND (horn_certificate_sound_lenient says so).  The
   file's only defect is that its CITED premise list names its own conclusion instead of
   the asserted triple it actually used.

   Two consequences, both worth carrying into any differential test.
   1. This fixture does NOT exercise self-support.  It is caught by the positional
      premise check and by nothing else.  The property it is named for -- that a step
      cannot be discharged by a later step's conclusion -- CANNOT be tested by any
      single-line certificate, and every shipped certificate fixture is one line.
      isabelle/fixtures-added/bad_self_chain.tsv is the two-step test; see below.
   2. This is the sharpest predicted point of disagreement with any other
      implementation, and it lands on a SHIPPED fixture rather than on a hypothetical
      one.  An implementation that re-derives from the known set instead of comparing
      against the cited premises will ACCEPT bad_self.tsv.  Such an implementation is
      not unsound; it is less strict.  Do not "fix" the stricter one. *)

lemma fx_bad_self_is_accepted_leniently:
  "run_check_lenient f_builtin_rules f_asserted f_bad_self = Ok Entailed"
  by eval

section \<open>Added fixtures: the properties the shipped set cannot reach\<close>

(* THE ONLY REAL TEST OF THE STRICT-PREFIX DISCIPLINE (M27, trap T8).  Two steps, in
   which step 0 cites step 1's conclusion as a premise.  Under strict prefix visibility
   the known set for step 0 is the asserted graph alone, so the forward reference is
   unknown and the certificate is rejected.  Under a closure pass -- build the graph plus
   all conclusions once, then check every step against it -- it would be ACCEPTED, and a
   two-step cycle could certify itself.  No single-line fixture can distinguish these. *)
lemma fx_chain_forward_reference_is_rejected:
  "run_check f_builtin_rules f_asserted_chain f_bad_self_chain
     = Rejected 0 (R_premise_unknown 0)"
  by eval

(* The control: the SAME two steps in dependency order are accepted.  This is what makes
   the previous lemma a test of ORDER rather than of content. *)
lemma fx_chain_in_order_is_accepted:
  "run_check f_builtin_rules f_asserted_chain f_good_chain = Ok Entailed"
  by eval

(* Conflict C11 isolated: premises transposed, both asserted.  Strict rejects, lenient
   accepts, and both are sound. *)
lemma fx_order_strict_rejects:
  "run_check f_builtin_rules f_asserted f_bad_order = Rejected 0 (R_body_mismatch 0)"
  by eval
lemma fx_order_lenient_accepts:
  "run_check_lenient f_builtin_rules f_asserted f_bad_order = Ok Entailed"
  by eval

(* Uncertainty U10 isolated: a duplicate binding key, with two different values.  map_of
   is silently first-wins, so a checker that does not test for duplicates accepts this.
   Rejecting is this formalisation's choice (M25) and it is a strictness, not a
   soundness requirement -- the lenient run accepts it and is still sound. *)
lemma fx_dup_key_strict_rejects:
  "run_check f_builtin_rules f_asserted f_bad_dup_key = Rejected 0 R_binding_dup_key"
  by eval
lemma fx_dup_key_lenient_accepts:
  "run_check_lenient f_builtin_rules f_asserted f_bad_dup_key = Ok Entailed"
  by eval

(* M2 and M31: a GENERALIZED triple.  rdfs7 with ?q bound to a blank node yields a
   conclusion with a blank node in PREDICATE position, which cannot be written in
   concrete RDF.  It is accepted, because no RDF well-formedness condition exists
   anywhere in this development.  An implementation that rejects it has imported a
   well-formedness side condition the specification does not state. *)
lemma fx_generalized_triple_is_accepted:
  "run_check f_builtin_rules f_asserted_gen f_generalized = Ok Entailed"
  by eval

section \<open>Strict implies lenient, checked on the data as well as proved\<close>

(* strict_implies_lenient is a theorem (OO_Sound).  These rows are the instances where
   the implication is strict, i.e. where lenient accepts and strict does not. *)
lemma fx_strictness_gap_is_exactly_three_rows:
  "(run_check_lenient f_builtin_rules f_asserted f_bad_self = Ok Entailed
    \<and> run_check_lenient f_builtin_rules f_asserted f_bad_order = Ok Entailed
    \<and> run_check_lenient f_builtin_rules f_asserted f_bad_dup_key = Ok Entailed)
   \<and> (run_check f_builtin_rules f_asserted f_bad_self \<noteq> Ok Entailed
      \<and> run_check f_builtin_rules f_asserted f_bad_order \<noteq> Ok Entailed
      \<and> run_check f_builtin_rules f_asserted f_bad_dup_key \<noteq> Ok Entailed)"
  by eval

section \<open>Rows 31 and 32: prp-fp and cls-maxqc3 (21 December 2026, #505, #506)\<close>

(* THE LITERAL IS CARRIED VERBATIM, from the fixture bytes to the checker's table.
   Row 32 fixes the literal "1"^^<http://www.w3.org/2001/XMLSchema#nonNegativeInteger>.
   Terms are opaque and compared by spelling (M1), so one dropped quote, bracket or
   circumflex anywhere between the TSV and the table makes a different term and the row
   silently stops matching.  Four links, each pinned here:
     the field of the embedded copy is the constant lit_one_nni, 58 characters, whose
       code points are proved one by one in OO_Format (lit_one_nni_spelling, by simp
       and not by eval);
     the row it sits in has 29 fields, the 5 + 3n of a rule row with n = 8;
     the parser returns that field as a LITERAL TERM with nothing stripped (D-PARSE-2
       strips only the angle brackets of a field that both opens and closes with one,
       and this field opens with a double quote);
     and the two rows parse to exactly the two rules the soundness lemmas are about. *)
lemma fx_the_literal_is_carried_verbatim:
  \<open>f_builtin_rules ! 32 ! 4 = lit_one_nni
   \<and> length (f_builtin_rules ! 32 ! 4) = 58
   \<and> length (f_builtin_rules ! 32) = 29
   \<and> length (f_builtin_rules ! 31) = 14
   \<and> parse_term ''"1"^^<http://www.w3.org/2001/XMLSchema#nonNegativeInteger>'' = Lit lit_one_nni
   \<and> parse_pat ''"1"^^<http://www.w3.org/2001/XMLSchema#nonNegativeInteger>'' = Tm (Lit lit_one_nni)
   \<and> parse_rule_row (f_builtin_rules ! 31) = Some r_prp_fp
   \<and> parse_rule_row (f_builtin_rules ! 32) = Some r_cls_maxqc3
   \<and> length f_builtin_rules = 33\<close>
  by eval

(* WHAT A MANGLED SPELLING COSTS, so that the lemma above is seen to be a gate and not a
   remark.  Take the embedded table and respell the one literal field in each of the
   ways a careless transcription would: quotes dropped, circumflexes dropped, angle
   brackets dropped, another datatype, another lexical form, the whole field wrapped as
   an IRI.  Every one of them parses, and not one of them is the built-in table, so the
   verdict could at best be the weaker one (M33).  The last conjunct is the control:
   respelling the literal as itself changes nothing. *)
definition respell_literal :: "string \<Rightarrow> string list list \<Rightarrow> string list list" where
  "respell_literal s = map (map (\<lambda>f. if f = lit_one_nni then s else f))"

lemma fx_a_mangled_literal_is_not_the_builtin_table:
  \<open>parse_rules (respell_literal ''1^^<http://www.w3.org/2001/XMLSchema#nonNegativeInteger>'' f_builtin_rules) \<noteq> Some builtin_table
   \<and> parse_rules (respell_literal ''"1"<http://www.w3.org/2001/XMLSchema#nonNegativeInteger>'' f_builtin_rules) \<noteq> Some builtin_table
   \<and> parse_rules (respell_literal ''"1"^^http://www.w3.org/2001/XMLSchema#nonNegativeInteger'' f_builtin_rules) \<noteq> Some builtin_table
   \<and> parse_rules (respell_literal ''"1"^^<http://www.w3.org/2001/XMLSchema#integer>'' f_builtin_rules) \<noteq> Some builtin_table
   \<and> parse_rules (respell_literal ''"01"^^<http://www.w3.org/2001/XMLSchema#nonNegativeInteger>'' f_builtin_rules) \<noteq> Some builtin_table
   \<and> parse_rules (respell_literal ''<"1"^^<http://www.w3.org/2001/XMLSchema#nonNegativeInteger>>'' f_builtin_rules) \<noteq> Some builtin_table
   \<and> parse_rules (respell_literal ''1'' f_builtin_rules) \<noteq> Some builtin_table
   \<and> respell_literal lit_one_nni f_builtin_rules = f_builtin_rules\<close>
  by eval

(* And the same mangling seen from a certificate.  Under a table whose row 32 was
   written with xsd:integer, the certificate that is good under the real table no
   longer matches its first body atom, and a prp-fp step, which the mangling does not
   touch, is accepted with the WEAKER verdict only. *)
lemma fx_a_mangled_table_rejects_or_weakens:
  \<open>run_check (respell_literal ''"1"^^<http://www.w3.org/2001/XMLSchema#integer>'' f_builtin_rules)
       f_asserted_same f_good_maxqc3 = Rejected 0 (R_body_mismatch 0)
   \<and> run_check (respell_literal ''"1"^^<http://www.w3.org/2001/XMLSchema#integer>'' f_builtin_rules)
       f_asserted_same f_good_fp = Ok EntailedUnderSuppliedRules\<close>
  by eval

(* THE TWO GOOD STEPS.  asserted_same.tsv is the graph sameAs_graph of OO_NonVacuity:
   the three premises of one prp-fp step and the eight of one cls-maxqc3 step.  Both
   steps conclude <http://ex.org/a> owl:sameAs <http://ex.org/carl>, and both get the
   absolute verdict.  The cls-maxqc3 certificate line has 41 fields: 2, then 2 for each
   of six bindings, then 3 for the conclusion, then 3 for each of eight premises. *)
lemma fx_good_fp:
  "run_check f_builtin_rules f_asserted_same f_good_fp = Ok Entailed"
  by eval

lemma fx_good_maxqc3:
  "run_check f_builtin_rules f_asserted_same f_good_maxqc3 = Ok Entailed
   \<and> length (hd f_good_maxqc3) = 41"
  by eval

(* The conclusion is an ordinary owl:sameAs triple and the equality rows take it from
   there: step 1 is eq-sym (index 10) on step 0's conclusion. *)
lemma fx_good_fp_then_sym:
  "run_check f_builtin_rules f_asserted_same f_good_fp_then_sym = Ok Entailed"
  by eval

(* WHAT REFLEXIVITY THE TABLE NOW YIELDS, stated because the amendment to M12 says the
   universe-wide converse is not assumed and a reader should see where the line falls.
   prp-fp with ?y1 and ?y2 bound to the SAME term is an instance of the row like any
   other, so <http://ex.org/a> owl:sameAs <http://ex.org/a> is certified from the fact
   that ex:a is a value of a functional property.  That is sound (the pair is on the
   diagonal) and it is all there is: a term that is not such a value, ex:alice here, has
   no certificate for being owl:sameAs itself, and OO_NonVacuity proves that triple is
   not entailed (reflexivity_is_not_entailed_where_both_rows_fire). *)
lemma fx_good_fp_reflexive:
  "run_check f_builtin_rules f_asserted_same f_good_fp_reflexive = Ok Entailed"
  by eval

(* TWO PREMISES WITH DIFFERENT SUBJECTS.  The graph has <alice> <p1> <a> and
   <bob> <p1> <carl>: two values of a functional property, of two different subjects,
   from which nothing follows.  The forged step cites exactly those two triples and
   concludes <a> owl:sameAs <carl>.  ?x occurs in both value atoms of the row and a
   binding gives it one term, so the second atom instantiates to <alice> <p1> <carl>,
   which is not the cited premise (strict) and is not in the graph (lenient).  Citing
   the triple the row wants instead does not help either: it is not asserted. *)
lemma fx_fp_two_subjects_is_rejected:
  "run_check f_builtin_rules f_asserted_fp_two_subjects f_bad_fp_subjects
       = Rejected 0 (R_body_mismatch 2)
   \<and> run_check_lenient f_builtin_rules f_asserted_fp_two_subjects f_bad_fp_subjects
       = Rejected 0 (R_premise_unknown 2)
   \<and> run_check f_builtin_rules f_asserted_fp_two_subjects f_good_fp
       = Rejected 0 (R_premise_unknown 2)"
  by eval

(* THE WRONG DATATYPE.  The graph says owl:maxQualifiedCardinality "1"^^xsd:integer.
   That is the same number and a different term, and the row is not about the number
   (M1; DECISION M12-MAXQC3 in OO_Semantics).  The step that cites the graph's triple
   fails at body atom 0; the step that cites the triple the row wants fails because
   that triple is not asserted.  This is an INCOMPLETENESS of a checker that compares
   spellings, in the safe direction, and it is deliberate. *)
lemma fx_maxqc3_integer_literal_is_rejected:
  "run_check f_builtin_rules f_asserted_maxqc3_integer f_bad_maxqc3_integer
       = Rejected 0 (R_body_mismatch 0)
   \<and> run_check_lenient f_builtin_rules f_asserted_maxqc3_integer f_bad_maxqc3_integer
       = Rejected 0 (R_premise_unknown 0)
   \<and> run_check f_builtin_rules f_asserted_maxqc3_integer f_good_maxqc3
       = Rejected 0 (R_premise_unknown 0)"
  by eval

(* THE SECOND FILLER IS NOT TYPED.  The graph lacks <carl> rdf:type <A>, the eighth
   premise.  Without it <carl> need not be among the fillers the restriction counts,
   and nothing follows.  A step that simply leaves the premise out has seven premises
   for a body of eight atoms; a step that cites it anyway cites a triple that is not
   asserted.  Index 7 is the eighth atom: the checker walks all eight. *)
lemma fx_maxqc3_missing_second_typing_is_rejected:
  "run_check f_builtin_rules f_asserted_maxqc3_untyped f_bad_maxqc3_short
       = Rejected 0 R_arity_mismatch
   \<and> run_check_lenient f_builtin_rules f_asserted_maxqc3_untyped f_bad_maxqc3_short
       = Rejected 0 (R_premise_unknown 7)
   \<and> run_check f_builtin_rules f_asserted_maxqc3_untyped f_bad_maxqc3_ghost
       = Rejected 0 (R_premise_unknown 7)
   \<and> run_check_lenient f_builtin_rules f_asserted_maxqc3_untyped f_bad_maxqc3_ghost
       = Rejected 0 (R_premise_unknown 7)"
  by eval

(* THE TABLE ENDS AT ROW 32.  The good prp-fp step with its index rewritten to 33 is out
   of range, and with index 32 it cites cls-maxqc3, whose body it does not fit. *)
lemma fx_index_33_is_out_of_range:
  "run_check f_builtin_rules f_asserted_same [''33'' # tl (hd f_good_fp)]
       = Rejected 0 R_index_out_of_range
   \<and> run_check f_builtin_rules f_asserted_same [''32'' # tl (hd f_good_fp)]
       = Rejected 0 R_binding_incomplete"
  by eval

end
