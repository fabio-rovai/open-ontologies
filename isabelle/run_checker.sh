#!/bin/sh
# Run the verified checker.
#   usage: run_checker.sh RULES.tsv ASSERTED.tsv CERT.tsv
# Exit 0 = accepted, 1 = rejected, 2 = parse error, 3 = usage, no Poly/ML, or no report.
# 0, 1 and 2 are verdicts and each comes with a report. 3 means the certificate was NOT
# checked, and a caller must not read it as a rejection.
#
# Poly/ML is found by find_poly.sh, the search build_native.sh uses: POLY if it is set (and
# then it has to be an executable file, or this exits 3 naming it), else POLYDIR, else
# `isabelle getenv`, the macOS app bundle, and `poly` on PATH.
#
# stdout is exactly one JSON object carrying BOTH the strict and the lenient verdict
# (see the comments on conflict C11 in OO_Check.thy).  A differential test should
# compare the accept/reject bit and the verdict word as primary, and the reason and the
# exit code as secondary with a declared tolerance.
#
# Poly/ML prints compiler warnings about the GENERATED code to stdout; they are filtered
# out here.  Set OO_VERBOSE=1 to see everything.
HERE=$(cd "$(dirname "$0")" && pwd)
. "$HERE/find_poly.sh"
POLY=$(oo_poly) || exit 3
[ $# -eq 3 ] || { echo "usage: $0 RULES.tsv ASSERTED.tsv CERT.tsv" >&2; exit 3; }

if [ -n "$OO_VERBOSE" ]; then
  OO_RULES="$1" OO_ASSERTED="$2" OO_CERT="$3" \
  exec "$POLY" -q --use "$HERE/driver/oo_horn_generated.ML" \
                  --use "$HERE/driver/oo_horn_driver.sml" --eval 'mainEnv ()'
fi

TMP=$(mktemp "${TMPDIR:-/tmp}/oo_horn.XXXXXX")
OO_RULES="$1" OO_ASSERTED="$2" OO_CERT="$3" \
"$POLY" -q --use "$HERE/driver/oo_horn_generated.ML" \
           --use "$HERE/driver/oo_horn_driver.sml" --eval 'mainEnv ()' >"$TMP" 2>/dev/null
code=$?
grep '^{"rules"' "$TMP" || { echo "no report produced; rerun with OO_VERBOSE=1" >&2; code=3; }
rm -f "$TMP"
exit $code
