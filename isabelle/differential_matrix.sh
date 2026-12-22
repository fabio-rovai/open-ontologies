#!/bin/sh
# Emit one JSON line per (rule table, asserted graph, certificate) triple, for the
# differential test against the other implementation.  Run the SAME matrix through the
# other checker and diff the accept/reject bit and the verdict word.
#
# READ THIS BEFORE INTERPRETING THE RESULT.  Checking a Horn certificate is purely
# syntactic: neither side consults its semantics.  Two checkers built on contradictory
# model theories will agree on every row here.  AGREEMENT IS HYGIENE, NOT EVIDENCE THAT
# THE DEFINITIONS AGREE.  The evidence lives in which arms each side can discharge and
# from which conditions (isabelle/OO_Builtin_Sound.thy) and in whether the conditions
# describe anything at all (isabelle/OO_NonVacuity.thy).
#
# EXIT STATUS. 0 when every row was checked, whatever the verdicts were. 3 when Poly/ML was
# not found, or when run_checker.sh could not check one or more rows: those rows are named on
# stderr, they have no line on stdout, and the output is then NOT the matrix. Check the
# status before diffing the output against anything.
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
FX=${OO_FIXTURES:-$HERE/../tests/fixtures/horn}
ADD=$HERE/fixtures-added

# Poly/ML is found ONCE, here, and handed to every row in POLY. Without it no row can be
# checked, and that is said once and not once per row. It also keeps the search out of the
# loop: with Isabelle on PATH the search runs `isabelle getenv`, which costs nearly as much
# as checking a row (0.18 s against 0.25 s when this was written).
. "$HERE/find_poly.sh"
POLY=$(oo_poly) || { echo "$0: no Poly/ML, so no row was checked" >&2; exit 3; }
export POLY

# run_checker.sh exits 0 (accepted), 1 (rejected) or 2 (parse error) for a verdict, and a
# verdict must not stop the matrix: most of its rows are forgeries. Any other code means
# the row was NOT checked. This was `run_checker.sh ... || true`, which let a rejection
# through and let everything else through with it: with no Poly/ML every row exited 3,
# nothing was printed, and the script exited 0 (#516). The row is named, the rows after it
# still run, and the status at the end says the matrix is incomplete.
N=0
UNCHECKED=0
row() {
  N=$((N + 1))
  code=0
  "$HERE/run_checker.sh" "$1" "$2" "$3" || code=$?
  case $code in
    0|1|2) ;;
    *) UNCHECKED=$((UNCHECKED + 1))
       echo "row $N NOT CHECKED (run_checker.sh exit $code): $1 $2 $3" >&2 ;;
  esac
}

row "$FX/builtin_rules.tsv" "$FX/asserted.tsv"       "$FX/good.tsv"
row "$FX/user_rules.tsv"    "$FX/asserted.tsv"       "$FX/good.tsv"
row "$FX/short_rules.tsv"   "$FX/asserted.tsv"       "$FX/good.tsv"
row "$FX/builtin_rules.tsv" "$FX/asserted.tsv"       "$FX/bad_index.tsv"
row "$FX/builtin_rules.tsv" "$FX/asserted.tsv"       "$FX/bad_binding.tsv"
row "$FX/builtin_rules.tsv" "$FX/asserted.tsv"       "$FX/bad_conclusion.tsv"
row "$FX/builtin_rules.tsv" "$FX/asserted.tsv"       "$FX/bad_premise.tsv"
row "$FX/builtin_rules.tsv" "$FX/asserted.tsv"       "$FX/bad_self.tsv"
row "$FX/builtin_rules.tsv" "$ADD/asserted_chain.tsv" "$ADD/bad_self_chain.tsv"
row "$FX/builtin_rules.tsv" "$ADD/asserted_chain.tsv" "$ADD/good_chain.tsv"
row "$FX/builtin_rules.tsv" "$FX/asserted.tsv"       "$ADD/bad_order.tsv"
row "$FX/builtin_rules.tsv" "$FX/asserted.tsv"       "$ADD/bad_dup_key.tsv"
row "$FX/builtin_rules.tsv" "$ADD/asserted_gen.tsv"  "$ADD/generalized.tsv"
# rows 31 and 32 of the built-in table, prp-fp and cls-maxqc3 (#505, #506)
row "$FX/builtin_rules.tsv" "$ADD/asserted_same.tsv" "$ADD/good_fp.tsv"
row "$FX/builtin_rules.tsv" "$ADD/asserted_same.tsv" "$ADD/good_maxqc3.tsv"
row "$FX/builtin_rules.tsv" "$ADD/asserted_same.tsv" "$ADD/good_fp_then_sym.tsv"
row "$FX/builtin_rules.tsv" "$ADD/asserted_same.tsv" "$ADD/good_fp_reflexive.tsv"
row "$FX/builtin_rules.tsv" "$ADD/asserted_fp_two_subjects.tsv" "$ADD/bad_fp_subjects.tsv"
row "$FX/builtin_rules.tsv" "$ADD/asserted_fp_two_subjects.tsv" "$ADD/good_fp.tsv"
row "$FX/builtin_rules.tsv" "$ADD/asserted_maxqc3_integer.tsv" "$ADD/bad_maxqc3_integer.tsv"
row "$FX/builtin_rules.tsv" "$ADD/asserted_maxqc3_integer.tsv" "$ADD/good_maxqc3.tsv"
row "$FX/builtin_rules.tsv" "$ADD/asserted_maxqc3_untyped.tsv" "$ADD/bad_maxqc3_short.tsv"
row "$FX/builtin_rules.tsv" "$ADD/asserted_maxqc3_untyped.tsv" "$ADD/bad_maxqc3_ghost.tsv"

if [ "$UNCHECKED" -ne 0 ]; then
  echo "$0: $UNCHECKED of $N rows could not be checked, so the output is not the matrix" >&2
  exit 3
fi
