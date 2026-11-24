/-
# A whole-library audit of the axiom footprint

`#print axioms` pins are exact-text checks on the theorems a file names. They
cannot see a theorem nobody pinned, and a theorem added tomorrow is unpinned by
default. This module is the belt to the pins' braces: it walks every theorem
constant declared in a **library** module it imports — every library module
under `lean/` except this file — and checks the axiom set directly, so a `sorry` in a
library theorem, a `native_decide` in a library theorem, or a new `axiom` used
by one fails `lake build` whether or not a pin reaches it.

It runs at elaboration (`#eval` over `Lean.collectAxioms`). The `AxiomAudit`
library is listed in `lakefile.toml`'s `defaultTargets`, so a bare `lake build`
runs it; no new dependency is involved.

This module is itself a library module, and the one module the audit cannot
check: a `theorem` added here, before or after the `#eval`, is outside the walk
that `#eval` performs. `tests/lean_axiom_audit_coverage_test.rs` asserts that
this file declares no `theorem` or `lemma`, so there is no theorem in the
auditor to audit. The audited set is therefore every library module under
`lean/` except `AxiomAudit.lean`, and the coverage test keeps that exception
honest.

The imports are the whole point. `OOCert.lean` is what the executables import,
and it does NOT reach `OOCert.Refute` / `OOCert.RefuteWitness` (those reach the
build only through the `oo-refute` executable) or `OOCert.InstitutionWitness`,
`OOCert.Comorphism` and `OOCert.InstitutionRdf` (which reach it through the
`Institution` root). An audit that walked only the roots an executable imports
would silently under-count those theorems — the same trap that once left
theorems outside every pin. Every library module under `lean/` except
`AxiomAudit.lean` itself is imported here, explicitly. That now includes `Dl` and `Fol` (the aggregator modules the
library roots do not import) and `OOCert.HornParse`, which the first revision
of this audit missed entirely: a theorem there was outside the audit while
bare `lake build` stayed green.

The ten executable modules under `lean/` — `Main`, `HMain`, `DlMain`,
`DlRefuteMain`, `FoMain`, `FolMain`, `LratMain`, `MatCertMain`, `RefuteMain`,
`ShaclMain` — are deliberately NOT imported: Lean forbids two root-level `main`
declarations in one environment, and those files are executable entry points.
They are theorem-free, and `tests/lean_axiom_audit_coverage_test.rs` fails if
one ever gains a `theorem` or `lemma`, so the exclusion is enforced rather than
remembered. That test also fails if a library module is added and not imported
here.

What it proves and what it does not: every theorem constant declared in a
library module of this repository uses no axiom outside `[propext,
Classical.choice, Quot.sound]`. Selection is by the MODULE a constant is
declared in, not by its name, so private declarations (whose names begin
`_private.<module>`) are audited too; a prefix filter on the constant name
would silently skip them. It says nothing about whether those three axioms are
true, and it does not check the proofs themselves — `leanchecker` replays those
through the kernel (see `docs/independent-rechecking.md`). The three are
trusted, not verified, and that is the whole trust base this directory states.
-/
import Lean
import OOCert
import OOCert.Refute
import OOCert.RefuteWitness
import OOCert.Comorphism
import OOCert.InstitutionRdf
import OOCert.InstitutionWitness
import OOCert.InstitutionFol
import Shacl.All
import Dl.All
import Fol.All
import Institution
import Lrat
import Fo
import SelfId.All
import MatCert.All

-- Library modules no root reaches. `Dl` and `Fol` are the aggregator files for
-- the two libraries whose root modules are `Dl.All` / `Fol.All`; `HornParse` is
-- imported only by the `oo-horn` executable. None may be left out: a theorem
-- there would be outside the audit while `lake build` stayed green.
import Dl
import Fol
import OOCert.HornParse

open Lean

/-- The axioms a repository theorem is allowed to rest on. `propext`,
`Classical.choice` and `Quot.sound` are Lean's three standard axioms; the
checkers state nothing stronger, and a new `axiom` or `sorryAx` appearing here
is a change to the trust base, not a change of notation. -/
def r4AllowedAxioms : List Name := [`propext, `Classical.choice, `Quot.sound]

/-- The repository's top-level namespaces. A module is a repository module when
its FIRST component is one of these, so `OOCert.Refute` and `OOCert` are both
covered and a module from the standard library is not. `AxiomAudit` is listed
so the coverage test can require the same check for every library module,
including this one. The
executable modules' roots are not listed, because they are not audited: they
are entry points, theorem-free by the coverage test. -/
def r4RepoRoots : List Name :=
  [`OOCert, `Shacl, `Dl, `Fol, `Institution, `Lrat, `Fo, `SelfId, `MatCert,
   `AxiomAudit]

/-- The first component of a name: `OOCert.Refute.foo ↦ OOCert`. -/
def r4RootOf (n : Name) : Name :=
  match n with
  | .str p _ => if p.isAnonymous then n else r4RootOf p
  | .num p _ => if p.isAnonymous then n else r4RootOf p
  | .anonymous => n

/-- True when `n` is declared in a module whose root is a repository root.
`Environment.getModuleIdxFor?` is what makes this robust: a private theorem's
constant name is `_private.<module>.<n>.<name>`, whose first component is
`_private`, so filtering on the constant name would miss it. -/
def r4InRepoModule (env : Environment) (n : Name) : Bool :=
  match env.getModuleIdxFor? n with
  | some idx =>
    match env.header.moduleNames[idx]? with
    | some m => r4RepoRoots.contains (r4RootOf m)
    | none => false
  | none => false

/-- Add one use of `a` to a list of `(axiom, uses)` pairs, preserving order. -/
def r4Bump (counts : List (Name × Nat)) (a : Name) : List (Name × Nat) :=
  if counts.any (fun (b, _) => b == a) then
    counts.map fun (b, c) => if b == a then (b, c + 1) else (b, c)
  else
    counts ++ [(a, 1)]

#eval show CoreM Unit from do
  let env ← getEnv
  let mut audited : Nat := 0
  let mut outside : Nat := 0
  let mut counts : List (Name × Nat) := []
  for (n, ci) in env.constants.toList do
    if r4InRepoModule env n && ci matches .thmInfo _ then
      audited := audited + 1
      for a in (← Lean.collectAxioms n) do
        if r4AllowedAxioms.contains a then
          counts := r4Bump counts a
        else
          IO.println s!"axiom audit: theorem '{n}' uses axiom '{a}', which is outside the allowlist"
          outside := outside + 1
  if outside > 0 then
    throwError "axiom audit failed: {outside} axiom use(s) outside [propext, Classical.choice, Quot.sound]"
  IO.println s!"axiom audit: {audited} library theorem constants"
  for (a, c) in counts do
    IO.println s!"axiom audit: {a} used by {c}"
  IO.println "axiom audit: no axiom outside [propext, Classical.choice, Quot.sound]"
