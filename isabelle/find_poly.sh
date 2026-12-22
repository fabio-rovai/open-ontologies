# find_poly.sh -- where Poly/ML lives. SOURCED, never run:
#
#   . "$HERE/find_poly.sh"
#   POLYDIR=$(oo_polydir link)       # build_native.sh, which links against the directory
#   POLY=$(oo_poly) || exit 3        # run_checker.sh and differential_matrix.sh, which run poly
#
# ONE SEARCH, because there were two and they disagreed (#516). build_native.sh honoured
# POLYDIR, asked Isabelle, looked in the macOS app bundle and then on PATH. run_checker.sh
# globbed the app bundle and nothing else, so on Linux, or with Isabelle installed anywhere
# but /Applications, it exited 3 beside a script that had just found the same Poly/ML. It
# also took the FIRST platform directory in the bundle, whatever the machine: the bundle
# carries four, arm64-darwin sorts first, and on an Intel Mac that is a binary that cannot
# run. The search below is the one build_native.sh had, moved here so that the next change
# to it reaches both.
#
# POSIX sh. Sourcing this defines two functions and does nothing else. Neither of them
# exits, both are written to be called in a command substitution, and the only variables
# they set are named oo_*.

# oo_polydir [link]
#   Print the directory that holds `poly`, or an empty line when the search finds none.
#
#   POLYDIR wins and is printed as given, for the caller to check: it is the answer that is
#   right on a machine nobody anticipated, and it is how CI points at the Poly/ML component
#   it unpacks. Then Isabelle, because ISABELLE_HOME is the only answer that is right on a
#   machine that is not this one; then the macOS app bundle; then a Poly/ML on PATH.
#
#   With `link`, a `poly` on PATH counts only when libpolyml.a sits beside it, which is the
#   shape of a from-source build and is what build_native.sh links against. Ubuntu's
#   `polyml` package installs /usr/bin/poly without that archive: enough to RUN the checker,
#   so the plain call accepts it, and nothing to link, so this one does not.
oo_polydir() {
  if [ -n "$POLYDIR" ]; then
    printf '%s\n' "$POLYDIR"
    return 0
  fi
  oo_arch=$(uname -m)
  if [ "$oo_arch" = "aarch64" ]; then oo_arch=arm64; fi
  oo_os=$(uname -s | tr 'A-Z' 'a-z')
  oo_dir=
  if command -v isabelle >/dev/null 2>&1; then
    oo_home=$(isabelle getenv -b ISABELLE_HOME 2>/dev/null || true)
    if [ -n "$oo_home" ]; then
      oo_dir=$(ls -d "$oo_home"/contrib/polyml-*/"$oo_arch-$oo_os" 2>/dev/null | head -1)
    fi
  fi
  if [ -z "$oo_dir" ]; then
    oo_dir=$(ls -d /Applications/Isabelle*.app/contrib/polyml-*/"$oo_arch-$oo_os" 2>/dev/null | head -1)
  fi
  if [ -z "$oo_dir" ] && command -v poly >/dev/null 2>&1; then
    oo_cand=$(dirname "$(command -v poly)")
    if [ "${1:-}" != "link" ] || [ -f "$oo_cand/libpolyml.a" ]; then
      oo_dir=$oo_cand
    fi
  fi
  printf '%s\n' "$oo_dir"
  return 0
}

# oo_poly
#   Print the `poly` to run and return 0, or say on stderr why there is none and return 3.
#
#   An explicit POLY comes before the search and is never second-guessed. If it is set and
#   cannot be run, that is the error, with the path in it: falling back to a search would
#   run a different compiler from the one that was asked for and say nothing. A directory
#   passes `test -x`, hence the `-f`.
oo_poly() {
  if [ -n "$POLY" ]; then
    if [ -f "$POLY" ] && [ -x "$POLY" ]; then
      printf '%s\n' "$POLY"
      return 0
    fi
    echo "POLY=$POLY is not an executable file; unset it to search, or point it at poly" >&2
    return 3
  fi
  oo_found=$(oo_polydir)
  if [ -n "$oo_found" ] && [ -f "$oo_found/poly" ] && [ -x "$oo_found/poly" ]; then
    printf '%s\n' "$oo_found/poly"
    return 0
  fi
  if [ -n "$oo_found" ]; then
    echo "no executable poly in $oo_found; set POLY=/path/to/poly" >&2
  else
    echo "poly not found; set POLY=/path/to/poly" >&2
  fi
  return 3
}
