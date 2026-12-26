#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Fabio Rovai
# SPDX-License-Identifier: MIT
"""Differential oracle: the engine's OWL 2 DL tableau against HermiT.

THE ORACLE THE REASONER IS MEASURED AGAINST. `src/tableaux.rs` is reached by
`reason --profile owl-dl`. This tool asks it and HermiT the same questions about
the same bytes and reports every difference, minimised to the smallest ontology
that still shows it. It does not adjudicate in the reasoner's favour and it edits
nothing: a difference is a defect in one of the two, and HermiT is right far more
often than not, so a difference is read as ours until shown otherwise.

QUESTIONS, per ontology:

  consistency   is the ontology consistent?
  sat C         is the named class C satisfiable?            (every named class)
  sub A B       is A subsumed by B?                           (every pair either
                                                               side claims; the
                                                               full hierarchy is
                                                               compared, no sample)
  entail G      does the premise entail the conclusion axiom G? (W3C entailment
                                                               tests only)

The engine has no entailment call, so an entailment question is REDUCED to a
consistency question by `benchmark/reasoner/DlOracle.java`: the premise entails G
exactly when the premise plus every reduction of G is inconsistent (SubClassOf(C,
D) becomes "some fresh individual is in C and not D", and so on; axioms with
anonymous individuals are rolled up into one class expression per tree). Both
reasoners are asked the reduced question over the same files, and HermiT is also
asked G directly with `isEntailed`. If HermiT's two answers differ, the reduction
is wrong, and the run is NOT MEASURED, because then the tool is broken.

VERDICTS, per difference, in order of severity:

  WRONG_POSITIVE  we said SATISFIABLE, CONSISTENT, NOT-SUBSUMED or NOT-ENTAILED and
                  HermiT says the opposite, and our output did not flag the answer:
                  `complete: true` for a class or pair answer, or a committed
                  `consistent: true` (the field is three-valued and says `null`
                  when it cannot prove consistency). The most serious kind: a
                  caller acts on a model that does not exist.
  WRONG_NEGATIVE  we said UNSATISFIABLE, INCONSISTENT, SUBSUMED or ENTAILED and
                  HermiT disagrees. Blocking whatever `complete` says: `complete:
                  false` means "may have missed an entailment", and the engine's
                  approximations are documented as sound, so it never licenses a
                  claimed entailment that does not hold.
  UNSUPPORTED     our answer is missing or wrong, and our output said
                  `complete: false` and named a construct under
                  `constructs_not_modelled`. Flagged, so not blocking.
  OUTSIDE_DL      our answer is missing or differs, nothing ran out and no
                  construct was flagged, and our report says the graph is
                  outside OWL 2 DL (`owl2_dl.in_owl2_dl: false`), which is why
                  `consistent: true` was withheld. Not blocking. It used to be
                  filed under TIMEOUT, which read as a search that ran out.
  TIMEOUT         either side ran out: our `budget_exhausted_in` or an
                  undetermined class, or HermiT's timeout. Not blocking.
  HERMIT_UNSUPPORTED  HermiT refused a datatype outside the OWL 2 datatype map
                  (xsd:date, say) and was asked again with
                  ignoreUnsupportedDatatypes, so it reasoned over a weaker
                  ontology. Its negative answers still hold of the real one, so a
                  contrary positive answer of ours stays WRONG_POSITIVE; its
                  positive answers do not, so a contrary negative answer of ours
                  is this, not blocking, and listed.
  PARSE_DIFFERS   one side could not read a file the other read, or the engine
                  reports a named class HermiT does not have. Not blocking, and
                  listed, because no other comparison on that ontology means
                  anything.

A case's verdict is its most severe difference, AGREE if it has none, and
NOT_COMPARED (with the reason) when HermiT refused the ontology (an unsupported
datatype, a non-simple role in a number restriction) or the `owl-dl` profile did
not accept it. Nothing is skipped silently: every case is in the report.

CORPORA.

  --w3c ALL_RDF   the W3C OWL 2 test cases, from the archive of the OWL Working
                  Group's test repository at https://www.w3.org/2009/11/owl-test/
                  (`all.rdf`, 2009-11-18, 3,093,215 bytes, sha256 5383f1dd...f8bb;
                  https://www.w3.org/2009/owl-test-cases points there, the live
                  repository at owl.semanticweb.org is gone). Every test case whose
                  semantics include DIRECT and whose species include DL, of type
                  ConsistencyTest, InconsistencyTest, PositiveEntailmentTest or
                  NegativeEntailmentTest, at every status in the export (Approved,
                  Proposed, Extracredit, none; Rejected is not exported). The
                  embedded premise is used as RDF/XML when the test carries one
                  and otherwise converted once from Functional Syntax by the OWL
                  API and given to both. Imported ontologies are written out and
                  loaded on both sides.
  --repo          every `*.ttl`, `*.owl` and `*.rdf` the repository tracks that the
                  `owl-dl` profile accepts (loads with triples and reasons without
                  an error); the rest are listed as NOT_COMPARED with the error.
                  Files over --max-bytes are listed as skipped, with their size.
  --gen-shiq N    N random ontologies over SHIQ: subclass, equivalence,
                  disjointness, conjunction, disjunction, negation, exists,
                  forall, qualified and unqualified >=n, <=n and =n, inverse roles,
                  transitive, sub-property, functional, inverse-functional,
                  symmetric, inverse properties, domain, range, and individuals.
  --gen-owl2 N    N random ontologies that add, round-robin, one of the OWL 2 DL
                  constructs the reasoner does not model (nominals, hasValue,
                  property chains, hasSelf, reflexive, irreflexive, asymmetric and
                  disjoint properties, keys, datatype restrictions, sameAs,
                  differentFrom, negative assertions) or that it has no flag for
                  (owl:topObjectProperty), so the report shows which it flags and
                  which it answers wrongly without a flag.
                  Generation is seeded (--seed) and each ontology is reproducible
                  from its name. Only simple roles appear in number restrictions,
                  hasSelf, functional, inverse-functional, irreflexive, asymmetric
                  and disjoint-property axioms, and property chains are regular
                  (chain roles sit strictly below the role they imply), so every
                  generated file is in OWL 2 DL and HermiT accepts it.
  --features NAMES  a comma-separated subset of the --gen-owl2 features, or
                  of the opt-in ones the default never draws: chains, and the
                  datatype features dt-num, dt-float, dt-str, dt-bool, dt-bin,
                  dt-time, dt-pattern, dt-ptype and dt-lang (a part of the
                  datatype map each), dt-card,
                  dt-assert, dt-pdisj, dt-npa, dt-def and dt-ops (a shape of
                  data axiom each), and dt-divergent (the cases where HermiT
                  departs from the specification, which the engine reports).

MINIMISATION. Every WRONG_POSITIVE and WRONG_NEGATIVE is minimised, one
representative per (case, verdict, question kind), to a smallest ontology that
still gives the same verdict on the same question: delta debugging over the
axioms, then, for generated ontologies, shrinking each class expression (a
conjunct or disjunct for the whole, a filler for top, a number down by one).
Both reasoners are rerun on every candidate. The whole set is checked first: when
the OWL API's re-serialisation of a document's axioms no longer shows the
difference, the difference lies in how the engine reads the original bytes, and
the original document is kept as the repro, unminimised, with a note saying so.
Minimised ontologies are deduplicated
up to renaming and written out in Turtle (what the engine reads) and Functional
Syntax (what a person reads). `--minimise all` also minimises flagged wrong
answers; `--minimise none` skips it.

PLANTED CONTROLS run on every invocation before any corpus: a control ontology
must come out AGREE through both real reasoners, and mutated copies of HermiT's
answer must come out as the verdict each mutation plants. A run whose controls
fail compared nothing that can be trusted and exits NOT MEASURED. `--selftest`
runs the comparator checks alone, without Java or the engine.

EXIT CODES, after tools/shacl_differential.py:

  0  GREEN          no WRONG_POSITIVE, no WRONG_NEGATIVE, controls as planted
  1  RED            a wrong answer our output did not flag as incomplete
  2  NOT MEASURED   no engine, no Java or jars, a control failed, a corpus in
                    which no question was compared, or HermiT's two
                    entailment answers disagreed

Usage:
    python3 tools/dl_differential.py --selftest
    python3 tools/dl_differential.py --w3c /path/to/all.rdf
    python3 tools/dl_differential.py --repo --gen-shiq 2000 --gen-owl2 2000 --seed 1
    python3 tools/dl_differential.py --gen-shiq 2000 --seed 1 --only shiq-1-334
    python3 tools/dl_differential.py --w3c all.rdf --repo --gen-shiq 500 \\
        --engine target/release/open-ontologies --java-lib benchmark/reasoner/lib \\
        --work-dir /tmp/dldiff --out /tmp/dldiff/report

Needs `benchmark/reasoner/lib` holding OWL API 4.5.29, HermiT 1.4.3.456 and the
OWL API's runtime dependencies (the list is under Setup in
`benchmark/reasoner/README.md`; `setup_jars.sh` alone does not fetch all of them)
and a Java on PATH; the driver compiles `DlOracle.java` itself. Python standard
library only.
"""
import argparse
import collections
import concurrent.futures
import hashlib
import json
import os
import pathlib
import platform
import random
import re
import select
import shutil
import signal
import statistics
import subprocess
import sys
import threading
import time
import xml.etree.ElementTree as ET

ROOT = pathlib.Path(__file__).resolve().parent.parent
BENCH = ROOT / "benchmark" / "reasoner"
DEFAULT_BIN = os.environ.get("OPEN_ONTOLOGIES_BIN", str(ROOT / "target" / "release" / "open-ontologies"))
DEFAULT_LIB = os.environ.get("DL_DIFF_JAVA_LIB", str(BENCH / "lib"))
GREEN, RED, NOT_MEASURED = 0, 1, 2

OWL = "http://www.w3.org/2002/07/owl#"
THING, NOTHING = OWL + "Thing", OWL + "Nothing"
GEN = "http://oo-dl-differential.invalid/gen#"
W3C_URL = "https://www.w3.org/2009/11/owl-test/all.rdf"
W3C_SHA256 = "5383f1ddf4cf2f03703a2f886f41d4e5bc375633a1cfa94a03254fd89330f8bb"
# The digest of the default --gen-owl2 and --gen-shiq draw at seed 7 before the
# datatype features, which the self-test holds every later draw to.
DEFAULT_DRAW_SHA256 = "cd7ed8fb9088e4d8ab7d9579f962b5e4b475a69fdfde3bdd3e53ed0943f32dad"

SEVERITY = ["WRONG_POSITIVE", "WRONG_NEGATIVE", "PARSE_DIFFERS", "HERMIT_UNSUPPORTED", "UNSUPPORTED",
             "OUTSIDE_DL", "TIMEOUT", "NOT_COMPARED", "AGREE"]
BLOCKING = ("WRONG_POSITIVE", "WRONG_NEGATIVE")

# The engine's own words for what it does not model, as `constructs_not_modelled`
# prints them, and the OWL API construct names that each one covers. A construct
# in the right-hand column with no label is one the engine has NO flag for.
FLAG_OF = {
    "ObjectOneOf": "owl:oneOf",
    "ObjectHasValue": "owl:hasValue",
    "ObjectHasSelf": "owl:hasSelf",
    "SubPropertyChainOf": "owl:propertyChainAxiom",
    "HasKey": "owl:hasKey",
    "ReflexiveObjectProperty": "owl:ReflexiveProperty",
    "IrreflexiveObjectProperty": "owl:IrreflexiveProperty",
    "AsymmetricObjectProperty": "owl:AsymmetricProperty",
    "DisjointObjectProperties": "owl:propertyDisjointWith",
    "DisjointObjectProperties(n>2)": "owl:AllDisjointProperties",
    "SameIndividual": "owl:sameAs",
    "DifferentIndividuals": "owl:differentFrom",
    "DifferentIndividuals(n>2)": "owl:AllDifferent",
    "NegativeObjectPropertyAssertion": "owl:NegativePropertyAssertion",
}
# Constructs worth a row in the construct table even though the engine has no
# flag for them: if one of these carries a wrong answer, nothing warned. The
# data constructs are here since the tableau reads them and flags none.
WATCHED = ["owl:topObjectProperty", "owl:bottomObjectProperty", "owl:topDataProperty",
           "owl:bottomDataProperty", "ObjectInverseOf", "DisjointUnion", "DatatypeDefinition",
           "DataPropertyAssertion", "DataPropertyRange", "DataPropertyDomain",
           "FunctionalDataProperty", "SubDataPropertyOf", "EquivalentDataProperties",
           "AnonymousIndividual", "DataComplementOf", "DataUnionOf", "DataIntersectionOf",
           "DataOneOf", "DataHasValue", "DisjointDataProperties", "NegativeDataPropertyAssertion",
           "DataSomeValuesFrom", "DataAllValuesFrom", "DataMinCardinality", "DataMaxCardinality",
           "DataExactCardinality", "DatatypeRestriction"]


# ---------------------------------------------------------------------------
# Small helpers
# ---------------------------------------------------------------------------

def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def norm_iri(term):
    """Engine terms come as <iri> or _:b. A bare IRI, or None for a blank node."""
    if not isinstance(term, str):
        return None
    t = term.strip()
    if t.startswith("<") and t.endswith(">"):
        t = t[1:-1]
    if not t or t.startswith("_:"):
        return None
    return t


def short(iri):
    for pre, rep in ((GEN, "g:"), (OWL, "owl:"), ("http://example.org/", "ex:"),
                     ("http://www.w3.org/2001/XMLSchema#", "xsd:")):
        if iri.startswith(pre):
            return rep + iri[len(pre):]
    return "<" + iri + ">"


def pctl(xs, p):
    xs = sorted(x for x in xs if x is not None)
    if not xs:
        return None
    k = min(len(xs) - 1, max(0, int(round(p * (len(xs) - 1)))))
    return xs[k]


def clean_fss(text):
    """Functional Syntax from the OWL API without its banners and stock prefixes."""
    keep = []
    for line in text.splitlines():
        s = line.strip()
        if not s or s.startswith("#"):
            continue
        if s.startswith("Prefix(") and any(k in s for k in ("rdf:=", "xml:=", "rdfs:=", "xsd:=", "owl:=")):
            continue
        keep.append(line)
    return "\n".join(keep)


# ---------------------------------------------------------------------------
# The engine
# ---------------------------------------------------------------------------

def run_engine(binary, files, data_dir, cap_s, phase_ms=None, ceiling_ms=None):
    """One `batch -` process: load every file into one store, then reason once."""
    for f in files:
        if any(c.isspace() for c in str(f)):
            raise SystemExit("ERROR: batch input paths may not contain whitespace: " + str(f))
    reason = "reason --profile owl-dl"
    if phase_ms is not None:
        reason += " --phase-timeout-ms {}".format(phase_ms)
    if ceiling_ms is not None:
        reason += " --classify-timeout-ms {}".format(ceiling_ms)
    script = "".join("load {}\n".format(f) for f in files) + reason + "\n"
    start = time.monotonic()
    proc = subprocess.Popen([binary, "batch", "--no-connect", "--data-dir", str(data_dir), "-"],
                            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                            text=True, start_new_session=True)
    timed_out = False
    try:
        out, err = proc.communicate(script, timeout=cap_s)
    except subprocess.TimeoutExpired:
        timed_out = True
        try:
            os.killpg(proc.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        out, err = proc.communicate()
    wall_ms = int((time.monotonic() - start) * 1000)
    loads, result = [], None
    for line in (out or "").splitlines():
        try:
            obj = json.loads(line)
        except ValueError:
            continue
        if obj.get("command") == "load":
            loads.append(obj.get("result") or {})
        elif obj.get("command") == "reason":
            result = obj.get("result") or {}
    run = {"wall_ms": wall_ms, "loads": [{"triples_loaded": l.get("triples_loaded"),
                                          "error": l.get("error")} for l in loads]}
    if timed_out:
        return {**run, "status": "engine_timeout", "detail": "killed at the driver's {} s cap".format(cap_s)}
    if len(loads) != len(files):
        return {**run, "status": "load_failed",
                "detail": "{} load lines for {} files (exit {}): {}".format(
                    len(loads), len(files), proc.returncode, (err or "").strip()[-300:])}
    for f, l in zip(files, loads):
        if l.get("error"):
            return {**run, "status": "load_failed", "detail": "{}: {}".format(pathlib.Path(f).name, l["error"])[:400]}
        if not isinstance(l.get("triples_loaded"), int) or l["triples_loaded"] <= 0:
            return {**run, "status": "load_failed",
                    "detail": "{}: triples_loaded is {!r}".format(pathlib.Path(f).name, l.get("triples_loaded"))}
    if result is None:
        return {**run, "status": "reason_error",
                "detail": "no reason line (exit {}): {}".format(proc.returncode, (err or "").strip()[-300:])}
    if result.get("error"):
        return {**run, "status": "reason_error", "detail": str(result["error"])[:400]}
    return {**run, "status": "ok", "view": engine_view(result)}


def engine_view(r):
    pairs = set()
    foreign = set()
    for entry in r.get("classification") or []:
        a = norm_iri(entry.get("class"))
        for sup in entry.get("superclasses") or []:
            b = norm_iri(sup)
            if a and b and a != b and THING not in (a, b) and NOTHING not in (a, b):
                pairs.add((a, b))
    for eq in r.get("equivalences") or []:
        a, b = norm_iri(eq.get("class_a")), norm_iri(eq.get("class_b"))
        if a and b and a != b and THING not in (a, b) and NOTHING not in (a, b):
            pairs.add((a, b))
            pairs.add((b, a))
    unsat = {norm_iri(c) for c in r.get("unsatisfiable_classes") or []} - {None, NOTHING}
    undet = {norm_iri(c) for c in r.get("undetermined_classes") or []} - {None}
    agents = r.get("agents") or {}
    return {
        "consistent": r.get("consistent"),
        "tbox_consistent": r.get("tbox_consistent"),
        "complete": r.get("complete"),
        "search_finished": r.get("search_finished"),
        "flags": sorted({c.get("construct") for c in r.get("constructs_not_modelled") or []}),
        "budget": list(r.get("budget_exhausted_in") or []),
        "outside_dl": (r.get("owl2_dl") or {}).get("in_owl2_dl") is False,
        "unsat": unsat,
        "undet": undet,
        "pairs": pairs,
        "named_classes": r.get("named_classes"),
        "reason_ms": agents.get("total_time_ms"),
        "binding_bound": (r.get("budget") or {}).get("binding_bound"),
        "foreign": foreign,
        "inferred_declarations": inferred_declaration_lines(r),
    }


def ctx_of(view):
    return {"complete": view["complete"], "flags": view["flags"], "budget": view["budget"],
            "outside_dl": view.get("outside_dl", False)}


def inferred_declaration_lines(r):
    """The declarations the engine says its answer assumed, as N-Triples lines.

    A graph that uses an entity it never types is outside OWL 2 DL. The engine
    then infers a declaration from the use and says its answer holds for the
    ontology with those declarations (`owl2_dl.answer_holds_for`). The OWL API
    infers none, or a different one: an untyped property between two IRIs is
    read as an annotation property, so its assertions and its axioms leave the
    logic. Asked about the bare file, HermiT answers for another ontology."""
    o2 = r.get("owl2_dl") or {}
    if o2.get("answer_holds_for") != "this_ontology_with_inferred_declarations":
        return []
    return sorted({(d.get("triple") or "").strip() for d in o2.get("inferred_declarations") or []} - {""})


def declared_document(env, path, lines):
    """One document holding `path` and the declarations the engine inferred.

    It is the engine's N-Triples of `path` (a change of syntax, no reasoning)
    with `lines` appended. The OWL API types an entity from the document it
    parses, not from a file merged in afterwards, so the declarations have to
    be in the same document. Returns (path, None), or (None, error)."""
    out = env.tmpfile(".nt")
    proc = subprocess.run([env.args.engine, "convert", str(path), "--to", "ntriples", "--output", str(out),
                           "--no-connect", "--data-dir", str(env.me().dir / "engine")],
                          capture_output=True, text=True, timeout=600)
    if proc.returncode != 0 or not out.exists():
        return None, ((proc.stderr or "") + (proc.stdout or "")).strip()[-300:]
    with out.open("a", encoding="utf-8") as f:
        f.write("\n" + "\n".join(lines) + "\n")
    return out, None


def hermit_input(env, files, ours):
    """The files HermiT is asked about, and a note when they are not `files`.

    With no inferred declarations HermiT reads what the engine read. With some,
    it reads the first document as the engine read it, declarations included,
    and the rest as they are, so both reasoners answer for one ontology."""
    lines = ((ours.get("view") or {}).get("inferred_declarations") or []) if ours.get("status") == "ok" else []
    if not lines:
        return list(files), None
    doc, err = declared_document(env, files[0], lines)
    if doc is None:
        return list(files), {"inferred_declarations": len(lines), "conversion_failed": err}
    return [doc] + list(files[1:]), {"inferred_declarations": len(lines), "hermit_read": str(doc)}


# ---------------------------------------------------------------------------
# HermiT, through one long-lived JVM per worker
# ---------------------------------------------------------------------------

class Oracle:
    def __init__(self, java, cp, log_path):
        self.java, self.cp, self.log_path = java, cp, log_path
        self.proc = None
        self.buf = b""
        self.n = 0

    def start(self):
        self.stop()
        self.log = open(self.log_path, "ab")
        self.proc = subprocess.Popen([self.java, "-Xss64m", "-cp", self.cp, "DlOracle"],
                                     stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.log,
                                     start_new_session=True)
        self.buf = b""

    def stop(self):
        if self.proc is not None:
            try:
                os.killpg(self.proc.pid, signal.SIGKILL)
            except (ProcessLookupError, PermissionError):
                pass
            try:
                self.proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                pass
            self.proc = None

    def request(self, fields, cap_s):
        obj = self._request(fields, cap_s)
        if obj.get("status") == "resource_error":
            # The heap may have been held by an earlier request's abandoned
            # HermiT thread, so the same question is asked once more on a
            # fresh JVM before the answer stands.
            first = obj.get("error")
            obj = self._request(fields, cap_s)
            obj["retried_after"] = first
        return obj

    def _request(self, fields, cap_s):
        if self.proc is None or self.proc.poll() is not None:
            self.start()
        self.n += 1
        rid = "r{}".format(self.n)
        line = "\t".join([fields[0], rid] + [str(f) for f in fields[1:]]) + "\n"
        try:
            self.proc.stdin.write(line.encode("utf-8"))
            self.proc.stdin.flush()
        except (BrokenPipeError, OSError):
            self.start()
            return {"status": "driver_error", "error": "the oracle JVM had exited"}
        deadline = time.monotonic() + cap_s
        fd = self.proc.stdout.fileno()
        while b"\n" not in self.buf:
            left = deadline - time.monotonic()
            if left <= 0:
                self.stop()
                return {"status": "timeout", "error": "no answer within the driver's {} s cap".format(cap_s)}
            ready, _, _ = select.select([fd], [], [], left)
            if not ready:
                continue
            chunk = os.read(fd, 1 << 20)
            if not chunk:
                self.stop()
                return {"status": "driver_error", "error": "the oracle JVM exited mid-request"}
            self.buf += chunk
        raw, _, self.buf = self.buf.partition(b"\n")
        try:
            obj = json.loads(raw.decode("utf-8"))
        except ValueError:
            return {"status": "driver_error", "error": "unreadable answer: " + raw[:200].decode("utf-8", "replace")}
        if obj.get("id") != rid:
            self.stop()
            return {"status": "driver_error", "error": "answer for {} arrived for {}".format(obj.get("id"), rid)}
        if obj.get("restart"):
            self.stop()
        return obj


def hermit_view(q):
    """A HermiT `query` answer reduced to comparable sets, or None if it has none."""
    if q.get("status") != "ok":
        return None
    pairs = set()
    for s in q.get("subsumptions") or []:
        a, _, b = s.partition(" -> ")
        pairs.add((a, b))
    return {"consistent": q.get("consistent"), "classes": set(q.get("classes") or []),
            "unsat": set(q.get("unsatisfiable") or []), "pairs": pairs,
            "weakened": bool(q.get("hermit_ignored_unsupported_datatypes"))}


def against(v, herm):
    """A WRONG_NEGATIVE against a HermiT that reasoned over a weaker ontology is not shown."""
    if v == "WRONG_NEGATIVE" and herm.get("weakened"):
        return "HERMIT_UNSUPPORTED"
    return v


def hermit_ms(q):
    parts = [q.get(k) for k in ("create_ms", "consistency_ms", "classify_ms")]
    if q.get("status") != "ok" or any(p is None for p in parts[:2]):
        return None
    return sum(p or 0 for p in parts)


# ---------------------------------------------------------------------------
# The comparator. Pure functions; `--selftest` drives them.
# ---------------------------------------------------------------------------

def judge(o_pos, h_pos, ctx, committed):
    """Verdict for one question, or None when the answers agree.

    o_pos / h_pos: True for the POSITIVE answer (consistent, satisfiable, not
    subsumed, not entailed), False for the negative one, None for no answer.
    committed: the engine chose this answer over an available `null` (its
    three-valued `consistent`), so `complete` does not excuse it.
    """
    if h_pos is None:
        return "TIMEOUT"
    if o_pos is None:
        if ctx["budget"]:
            return "TIMEOUT"
        if ctx["flags"]:
            return "UNSUPPORTED"
        return "OUTSIDE_DL" if ctx.get("outside_dl") else "TIMEOUT"
    if o_pos == h_pos:
        return None
    if not o_pos:
        return "WRONG_NEGATIVE"
    if committed or ctx["complete"] is True:
        return "WRONG_POSITIVE"
    if ctx["flags"]:
        return "UNSUPPORTED"
    if ctx.get("outside_dl") and not ctx["budget"]:
        return "OUTSIDE_DL"
    return "TIMEOUT"


WORD = {
    "consistency": ("CONSISTENT", "INCONSISTENT"),
    "sat": ("SATISFIABLE", "UNSATISFIABLE"),
    "sub": ("NOT_SUBSUMED", "SUBSUMED"),
    "entail": ("NOT_ENTAILED", "ENTAILED"),
}


def word(kind, pos):
    if pos is None:
        return "UNKNOWN"
    return WORD[kind][0] if pos else WORD[kind][1]


def answer(q, ours, herm):
    """(o_pos, h_pos, committed) for one query question, or None if it does not apply."""
    kind = q[0]
    if kind == "consistency":
        return ours["consistent"], herm["consistent"], True
    if herm["consistent"] is False or ours["consistent"] is False:
        return None
    if kind == "sat":
        c = q[1]
        if c not in herm["classes"]:
            return None
        o = None if c in ours["undet"] else (c not in ours["unsat"])
        return o, c not in herm["unsat"], False
    if kind == "sub":
        a, b = q[1], q[2]
        if a not in herm["classes"] or b not in herm["classes"]:
            return None
        if a in herm["unsat"] or a in ours["unsat"]:
            return None
        if (a, b) in ours["pairs"]:
            o = False
        elif a in ours["undet"] or b in ours["undet"] or "subsumption" in ours["budget"]:
            o = None
        else:
            o = True
        return o, (a, b) not in herm["pairs"], False
    raise ValueError(q)


def qname(q):
    return " ".join([q[0]] + [short(x) for x in q[1:]])


def compare_query(ours, herm, count=None):
    """Every difference between the engine's and HermiT's answers on one ontology.

    `count`, a dict, receives the number of questions both sides answered or
    could have answered, so a report can say how many comparisons agreed.
    """
    diffs = []
    asked = 0
    ctx = ctx_of(ours)
    qs = [("consistency",)]
    qs += [("sat", c) for c in sorted(herm["classes"])]
    pairs = sorted((herm["pairs"] | ours["pairs"]))
    qs += [("sub", a, b) for a, b in pairs]
    for q in qs:
        a = answer(q, ours, herm)
        if a is None:
            continue
        asked += 1
        o, h, committed = a
        v = against(judge(o, h, ctx, committed), herm)
        if v:
            diffs.append({"q": list(q), "question": qname(q), "kind": q[0], "verdict": v,
                          "ours": word(q[0], o), "hermit": word(q[0], h), **ctx})
    if herm["consistent"] is not False and ours["consistent"] is not False:
        known = herm["classes"]
        stray = sorted({c for c in ours["unsat"] | ours["undet"] | {p for pr in ours["pairs"] for p in pr}}
                       - known - {THING, NOTHING})
        if stray:
            diffs.append({"q": ["parse"], "question": "named classes", "kind": "parse",
                          "verdict": "PARSE_DIFFERS",
                          "ours": "{} class(es) HermiT does not have: {}".format(
                              len(stray), ", ".join(short(s) for s in stray[:5])),
                          "hermit": "{} named classes".format(len(known)), **ctx})
    if count is not None:
        count["questions"] = asked
    return diffs


def case_verdict(diffs):
    found = {d["verdict"] for d in diffs}
    for v in SEVERITY:
        if v in found:
            return v
    return "AGREE"


# ---------------------------------------------------------------------------
# Generated ontologies: an AST, its Turtle, and its Functional Syntax
# ---------------------------------------------------------------------------

XSD = "http://www.w3.org/2001/XMLSchema#"


def r_ttl(R):
    if R[0] == "r":
        return "g:" + R[1]
    if R[0] == "inv":
        return "[ owl:inverseOf g:{} ]".format(R[1])
    if R[0] == "top":
        return "owl:topObjectProperty"
    raise ValueError(R)


def r_fss(R):
    if R[0] == "r":
        return "g:" + R[1]
    if R[0] == "inv":
        return "ObjectInverseOf(g:{})".format(R[1])
    if R[0] == "top":
        return "owl:topObjectProperty"
    raise ValueError(R)


def nni(n):
    return '"{}"^^xsd:nonNegativeInteger'.format(n)


def dr_ttl(D):
    if D[0] == "draw":
        return D[1]
    if D[0] == "dt":
        return "xsd:" + D[1]
    if D[0] == "dtr":
        return ('[ a rdfs:Datatype ; owl:onDatatype xsd:{} ; owl:withRestrictions ( [ xsd:{} "{}"^^xsd:{} ] ) ]'
                .format(D[1], D[2], D[3], D[1]))
    raise ValueError(D)


def dr_fss(D):
    if D[0] == "draw":
        return D[2]
    if D[0] == "dt":
        return "xsd:" + D[1]
    return 'DatatypeRestriction(xsd:{} xsd:{} "{}"^^xsd:{})'.format(D[1], D[2], D[3], D[1])


def c_ttl(C):
    t = C[0]
    if t == "C":
        return "g:" + C[1]
    if t == "T":
        return "owl:Thing"
    if t == "B":
        return "owl:Nothing"
    if t == "not":
        return "[ a owl:Class ; owl:complementOf {} ]".format(c_ttl(C[1]))
    if t in ("and", "or"):
        p = "owl:intersectionOf" if t == "and" else "owl:unionOf"
        return "[ a owl:Class ; {} ( {} ) ]".format(p, " ".join(c_ttl(x) for x in C[1]))
    if t in ("some", "all"):
        p = "owl:someValuesFrom" if t == "some" else "owl:allValuesFrom"
        return "[ a owl:Restriction ; owl:onProperty {} ; {} {} ]".format(r_ttl(C[1]), p, c_ttl(C[2]))
    if t in ("min", "max", "exact"):
        n, R, F = C[1], C[2], C[3]
        if F is None:
            p = {"min": "owl:minCardinality", "max": "owl:maxCardinality", "exact": "owl:cardinality"}[t]
            return "[ a owl:Restriction ; owl:onProperty {} ; {} {} ]".format(r_ttl(R), p, nni(n))
        p = {"min": "owl:minQualifiedCardinality", "max": "owl:maxQualifiedCardinality",
             "exact": "owl:qualifiedCardinality"}[t]
        return "[ a owl:Restriction ; owl:onProperty {} ; {} {} ; owl:onClass {} ]".format(
            r_ttl(R), p, nni(n), c_ttl(F))
    if t == "one":
        return "[ a owl:Class ; owl:oneOf ( {} ) ]".format(" ".join("g:" + a for a in C[1]))
    if t == "value":
        return "[ a owl:Restriction ; owl:onProperty {} ; owl:hasValue g:{} ]".format(r_ttl(C[1]), C[2])
    if t == "self":
        return "[ a owl:Restriction ; owl:onProperty {} ; owl:hasSelf true ]".format(r_ttl(C[1]))
    if t in ("dsome", "dall"):
        p = "owl:someValuesFrom" if t == "dsome" else "owl:allValuesFrom"
        return "[ a owl:Restriction ; owl:onProperty g:{} ; {} {} ]".format(C[1], p, dr_ttl(C[2]))
    if t == "dvalue":
        return '[ a owl:Restriction ; owl:onProperty g:{} ; owl:hasValue "{}"^^xsd:integer ]'.format(C[1], C[2])
    if t == "dlit":
        return "[ a owl:Restriction ; owl:onProperty g:{} ; owl:hasValue {} ]".format(C[1], C[2][1])
    if t == "dcard":
        p = {"min": "owl:minQualifiedCardinality", "max": "owl:maxQualifiedCardinality",
             "exact": "owl:qualifiedCardinality"}[C[1]]
        return "[ a owl:Restriction ; owl:onProperty g:{} ; {} {} ; owl:onDataRange {} ]".format(
            C[3], p, nni(C[2]), dr_ttl(C[4]))
    raise ValueError(C)


def c_fss(C):
    t = C[0]
    if t == "C":
        return "g:" + C[1]
    if t == "T":
        return "owl:Thing"
    if t == "B":
        return "owl:Nothing"
    if t == "not":
        return "ObjectComplementOf({})".format(c_fss(C[1]))
    if t in ("and", "or"):
        return "{}({})".format("ObjectIntersectionOf" if t == "and" else "ObjectUnionOf",
                               " ".join(c_fss(x) for x in C[1]))
    if t in ("some", "all"):
        return "{}({} {})".format("ObjectSomeValuesFrom" if t == "some" else "ObjectAllValuesFrom",
                                  r_fss(C[1]), c_fss(C[2]))
    if t in ("min", "max", "exact"):
        name = {"min": "ObjectMinCardinality", "max": "ObjectMaxCardinality", "exact": "ObjectExactCardinality"}[t]
        tail = "" if C[3] is None else " " + c_fss(C[3])
        return "{}({} {}{})".format(name, C[1], r_fss(C[2]), tail)
    if t == "one":
        return "ObjectOneOf({})".format(" ".join("g:" + a for a in C[1]))
    if t == "value":
        return "ObjectHasValue({} g:{})".format(r_fss(C[1]), C[2])
    if t == "self":
        return "ObjectHasSelf({})".format(r_fss(C[1]))
    if t in ("dsome", "dall"):
        return "{}(g:{} {})".format("DataSomeValuesFrom" if t == "dsome" else "DataAllValuesFrom",
                                    C[1], dr_fss(C[2]))
    if t == "dvalue":
        return 'DataHasValue(g:{} "{}"^^xsd:integer)'.format(C[1], C[2])
    if t == "dlit":
        return "DataHasValue(g:{} {})".format(C[1], C[2][2])
    if t == "dcard":
        name = {"min": "DataMinCardinality", "max": "DataMaxCardinality", "exact": "DataExactCardinality"}[C[1]]
        return "{}({} g:{} {})".format(name, C[2], C[3], dr_fss(C[4]))
    raise ValueError(C)


def ax_ttl(A):
    t = A[0]
    if t == "sub":
        return "{} rdfs:subClassOf {} .".format(c_ttl(A[1]), c_ttl(A[2]))
    if t == "eq":
        return "{} owl:equivalentClass {} .".format(c_ttl(A[1]), c_ttl(A[2]))
    if t == "disj":
        return "{} owl:disjointWith {} .".format(c_ttl(A[1]), c_ttl(A[2]))
    if t == "subp":
        return "{} rdfs:subPropertyOf {} .".format(r_ttl(A[1]), r_ttl(A[2]))
    char = {"trans": "owl:TransitiveProperty", "func": "owl:FunctionalProperty",
            "ifunc": "owl:InverseFunctionalProperty", "sym": "owl:SymmetricProperty",
            "refl": "owl:ReflexiveProperty", "irrefl": "owl:IrreflexiveProperty",
            "asym": "owl:AsymmetricProperty"}
    if t in char:
        return "g:{} a {} .".format(A[1], char[t])
    if t == "dfunc":
        return "g:{} a owl:FunctionalProperty .".format(A[1])
    if t == "inv":
        return "g:{} owl:inverseOf g:{} .".format(A[1], A[2])
    if t == "dom":
        return "g:{} rdfs:domain {} .".format(A[1], c_ttl(A[2]))
    if t == "rng":
        return "g:{} rdfs:range {} .".format(A[1], c_ttl(A[2]))
    if t == "chain":
        return "g:{} owl:propertyChainAxiom ( {} ) .".format(A[2], " ".join(r_ttl(R) for R in A[1]))
    if t == "pdisj":
        return "g:{} owl:propertyDisjointWith g:{} .".format(A[1], A[2])
    if t == "key":
        props = list(A[2]) + (list(A[3]) if len(A) > 3 else [])
        return "{} owl:hasKey ( {} ) .".format(c_ttl(A[1]), " ".join("g:" + r for r in props))
    if t == "type":
        return "g:{} a {} .".format(A[1], c_ttl(A[2]))
    if t == "rel":
        return "g:{} g:{} g:{} .".format(A[1], A[2], A[3])
    if t == "same":
        return "g:{} owl:sameAs g:{} .".format(A[1], A[2])
    if t == "diff":
        return "g:{} owl:differentFrom g:{} .".format(A[1], A[2])
    if t == "npa":
        return ("[ a owl:NegativePropertyAssertion ; owl:sourceIndividual g:{} ; owl:assertionProperty g:{} ; "
                "owl:targetIndividual g:{} ] .".format(A[1], A[2], A[3]))
    if t == "drel":
        return 'g:{} g:{} "{}"^^xsd:integer .'.format(A[1], A[2], A[3])
    if t == "drelx":
        return "g:{} g:{} {} .".format(A[1], A[2], A[3][1])
    if t == "dnpa":
        return ("[ a owl:NegativePropertyAssertion ; owl:sourceIndividual g:{} ; owl:assertionProperty g:{} ; "
                "owl:targetValue {} ] .".format(A[1], A[2], A[3][1]))
    if t == "ddisj":
        return "g:{} owl:propertyDisjointWith g:{} .".format(A[1], A[2])
    if t == "ddef":
        return "g:{} a rdfs:Datatype ; owl:equivalentClass {} .".format(A[1], dr_ttl(A[2]))
    if t == "drng":
        return "g:{} rdfs:range {} .".format(A[1], dr_ttl(A[2]))
    raise ValueError(A)


def ax_fss(A):
    t = A[0]
    if t == "sub":
        return "SubClassOf({} {})".format(c_fss(A[1]), c_fss(A[2]))
    if t == "eq":
        return "EquivalentClasses({} {})".format(c_fss(A[1]), c_fss(A[2]))
    if t == "disj":
        return "DisjointClasses({} {})".format(c_fss(A[1]), c_fss(A[2]))
    if t == "subp":
        return "SubObjectPropertyOf({} {})".format(r_fss(A[1]), r_fss(A[2]))
    char = {"trans": "TransitiveObjectProperty", "func": "FunctionalObjectProperty",
            "ifunc": "InverseFunctionalObjectProperty", "sym": "SymmetricObjectProperty",
            "refl": "ReflexiveObjectProperty", "irrefl": "IrreflexiveObjectProperty",
            "asym": "AsymmetricObjectProperty", "dfunc": "FunctionalDataProperty"}
    if t in char:
        return "{}(g:{})".format(char[t], A[1])
    if t == "inv":
        return "InverseObjectProperties(g:{} g:{})".format(A[1], A[2])
    if t == "dom":
        return "ObjectPropertyDomain(g:{} {})".format(A[1], c_fss(A[2]))
    if t == "rng":
        return "ObjectPropertyRange(g:{} {})".format(A[1], c_fss(A[2]))
    if t == "chain":
        return "SubObjectPropertyOf(ObjectPropertyChain({}) g:{})".format(" ".join(r_fss(R) for R in A[1]), A[2])
    if t == "pdisj":
        return "DisjointObjectProperties(g:{} g:{})".format(A[1], A[2])
    if t == "key":
        data = A[3] if len(A) > 3 else ()
        return "HasKey({} ({}) ({}))".format(c_fss(A[1]), " ".join("g:" + r for r in A[2]),
                                            " ".join("g:" + d for d in data))
    if t == "type":
        return "ClassAssertion({} g:{})".format(c_fss(A[2]), A[1])
    if t == "rel":
        return "ObjectPropertyAssertion(g:{} g:{} g:{})".format(A[2], A[1], A[3])
    if t == "same":
        return "SameIndividual(g:{} g:{})".format(A[1], A[2])
    if t == "diff":
        return "DifferentIndividuals(g:{} g:{})".format(A[1], A[2])
    if t == "npa":
        return "NegativeObjectPropertyAssertion(g:{} g:{} g:{})".format(A[2], A[1], A[3])
    if t == "drel":
        return 'DataPropertyAssertion(g:{} g:{} "{}"^^xsd:integer)'.format(A[2], A[1], A[3])
    if t == "drelx":
        return "DataPropertyAssertion(g:{} g:{} {})".format(A[2], A[1], A[3][2])
    if t == "dnpa":
        return "NegativeDataPropertyAssertion(g:{} g:{} {})".format(A[2], A[1], A[3][2])
    if t == "ddisj":
        return "DisjointDataProperties(g:{} g:{})".format(A[1], A[2])
    if t == "ddef":
        return "Declaration(Datatype(g:{})) DatatypeDefinition(g:{} {})".format(A[1], A[1], dr_fss(A[2]))
    if t == "drng":
        return "DataPropertyRange(g:{} {})".format(A[1], dr_fss(A[2]))
    raise ValueError(A)


def signature(axioms):
    """(classes, object properties, data properties, individuals) used by the axioms."""
    cls, rol, dat, ind = set(), set(), set(), set()

    def role(R):
        if R[0] in ("r", "inv"):
            rol.add(R[1])

    def walk(C):
        t = C[0]
        if t == "C":
            cls.add(C[1])
        elif t == "not":
            walk(C[1])
        elif t in ("and", "or"):
            for x in C[1]:
                walk(x)
        elif t in ("some", "all"):
            role(C[1])
            walk(C[2])
        elif t in ("min", "max", "exact"):
            role(C[2])
            if C[3] is not None:
                walk(C[3])
        elif t == "one":
            ind.update(C[1])
        elif t == "value":
            role(C[1])
            ind.add(C[2])
        elif t == "self":
            role(C[1])
        elif t in ("dsome", "dall", "dvalue", "dlit"):
            dat.add(C[1])
        elif t == "dcard":
            dat.add(C[3])

    for A in axioms:
        t = A[0]
        if t in ("sub", "eq", "disj"):
            walk(A[1])
            walk(A[2])
        elif t == "subp":
            role(A[1])
            role(A[2])
        elif t in ("trans", "func", "ifunc", "sym", "refl", "irrefl", "asym"):
            rol.add(A[1])
        elif t == "dfunc":
            dat.add(A[1])
        elif t in ("inv", "pdisj"):
            rol.update((A[1], A[2]))
        elif t in ("dom", "rng"):
            rol.add(A[1])
            walk(A[2])
        elif t == "chain":
            for R in A[1]:
                role(R)
            rol.add(A[2])
        elif t == "key":
            walk(A[1])
            rol.update(A[2])
            if len(A) > 3:
                dat.update(A[3])
        elif t == "type":
            ind.add(A[1])
            walk(A[2])
        elif t in ("rel", "npa"):
            ind.update((A[1], A[3]))
            rol.add(A[2])
        elif t in ("same", "diff"):
            ind.update((A[1], A[2]))
        elif t == "drel":
            ind.add(A[1])
            dat.add(A[2])
        elif t in ("drelx", "dnpa"):
            ind.add(A[1])
            dat.add(A[2])
        elif t == "ddisj":
            dat.update((A[1], A[2]))
        elif t == "drng":
            dat.add(A[1])
    return cls, rol, dat, ind


def to_turtle(axioms, extra_classes=()):
    cls, rol, dat, ind = signature(axioms)
    cls |= set(extra_classes)
    out = ["@prefix g: <{}> .".format(GEN),
           "@prefix owl: <http://www.w3.org/2002/07/owl#> .",
           "@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .",
           "@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .",
           "@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .",
           "<http://oo-dl-differential.invalid/gen/ontology> a owl:Ontology ."]
    out += ["g:{} a owl:Class .".format(c) for c in sorted(cls)]
    out += ["g:{} a owl:ObjectProperty .".format(r) for r in sorted(rol)]
    out += ["g:{} a owl:DatatypeProperty .".format(d) for d in sorted(dat)]
    out += ["g:{} a owl:NamedIndividual .".format(i) for i in sorted(ind)]
    out += [ax_ttl(A) for A in axioms]
    return "\n".join(out) + "\n"


def to_fss(axioms, extra_classes=()):
    cls, rol, dat, ind = signature(axioms)
    cls |= set(extra_classes)
    out = ["Prefix(g:=<{}>)".format(GEN), "Ontology(<http://oo-dl-differential.invalid/gen/ontology>"]
    out += ["Declaration(Class(g:{}))".format(c) for c in sorted(cls)]
    out += ["Declaration(ObjectProperty(g:{}))".format(r) for r in sorted(rol)]
    out += ["Declaration(DataProperty(g:{}))".format(d) for d in sorted(dat)]
    out += ["Declaration(NamedIndividual(g:{}))".format(i) for i in sorted(ind)]
    out += [ax_fss(A) for A in axioms]
    out.append(")")
    return "\n".join(out)


def canonical(axioms):
    """The axioms with every name renumbered in order of first use, for deduplication."""
    shape = lambda t: re.sub(r"g:([A-Za-z]+)\d+", r"g:\1", t)
    raw = "\n".join(sorted((ax_fss(A) for A in axioms), key=lambda t: (shape(t), t)))
    order, seen = {}, collections.Counter()
    for m in re.finditer(r"g:([A-Za-z]+)(\d+)", raw):
        if m.group(0) not in order:
            order[m.group(0)] = "g:{}{}".format(m.group(1), seen[m.group(1)])
            seen[m.group(1)] += 1
    renamed = re.sub(r"g:[A-Za-z]+\d+", lambda m: order[m.group(0)], raw)
    return "\n".join(sorted(renamed.splitlines()))


FEATURES = ["oneOf", "hasValue", "chain", "hasSelf", "refl", "irrefl", "asym", "pdisj", "key",
            "datatype", "sameAs", "differentFrom", "npa", "topRole"]
# What the engine would print under `constructs_not_modelled` for each feature;
# None where it has no label to print.
FEATURE_FLAG = {"oneOf": "owl:oneOf", "hasValue": "owl:hasValue", "chain": "owl:propertyChainAxiom",
                "hasSelf": "owl:hasSelf", "refl": "owl:ReflexiveProperty",
                "irrefl": "owl:IrreflexiveProperty", "asym": "owl:AsymmetricProperty",
                "pdisj": "owl:propertyDisjointWith", "key": "owl:hasKey",
                "datatype": "datatype restriction", "sameAs": "owl:sameAs",
                "differentFrom": "owl:differentFrom", "npa": "owl:NegativePropertyAssertion",
                "topRole": None}
IND_FEATURES = {"oneOf", "hasValue", "key", "sameAs", "differentFrom", "npa"}
# Opt-in features: `--features` accepts them, and the default round-robin
# never draws one, so the cases a default run generates keep their names and
# their axioms. "chains" draws one or two property chains of five shapes:
# two members, the head first, the head last, three members, and the head
# twice (transitivity written as a chain). The members come from the roles
# below the head, a fifth of them inverse, so chains nest and every
# hierarchy is regular.
OPT_IN = ["chains"]
FEATURE_FLAG["chains"] = "owl:propertyChainAxiom"
CHAIN_SHAPES = ("plain", "first", "last", "three", "self")

# Stage D: the parts of the datatype map, and the shapes data axioms take.
# They are opt-in, like "chains", so a default run draws the cases it drew
# before them.
# A value-space feature draws its data ranges and constants from a small
# catalogue, spelled for Turtle and for the functional syntax, chosen so that
# values meet, part and coincide often. A shape feature draws from a value
# space at random. Neither draws a case where HermiT departs from the
# specification (a NaN bound, a character outside the Basic Multilingual Plane
# under a length, hour 24, a hex and a base64 constant with the same octets,
# both double zeros, a negative assertion spelled another way); dt-divergent
# draws exactly those, and the engine must report each, so a case of it is
# AGREE or UNSUPPORTED and never wrong. The one exception is dt-bin's
# base64Binary constant: HermiT types every base64Binary constant as the
# hexBinary value with its octets, so the engine reports it in every shape
# and a case with it is AGREE or UNSUPPORTED too. Nothing draws "a" beside
# "a"^^xsd:string in a negative assertion: the store holds them as one term,
# as RDF 1.1 says, and HermiT compares them by spelling.
DT_SPACES = ["dt-num", "dt-float", "dt-str", "dt-bool", "dt-bin", "dt-time", "dt-pattern", "dt-ptype", "dt-lang"]
DT_SHAPES = ["dt-card", "dt-assert", "dt-pdisj", "dt-npa", "dt-def", "dt-ops"]
DT_FEATURES = DT_SPACES + DT_SHAPES + ["dt-divergent"]
OPT_IN += DT_FEATURES
FEATURE_FLAG.update({f: None for f in DT_FEATURES})
FEATURE_FLAG["datatype"] = None
IND_FEATURES |= {"dt-assert", "dt-npa", "dt-divergent"}

# Stage K: keys inside the fragment HermiT decides, opt-in so the default draw
# keeps its cases. "key-wide" draws a key on a named or complemented named
# class over one or two object properties, mostly simple, which two
# individuals share or nearly share; a non-simple property, about one time in
# five, checks that the engine lists the key instead. "key-data" draws a key
# with data properties, alone or beside an object property, over constants of
# one value space, so values meet by identity across spellings, and sometimes
# over a value only a data range gives, which the engine branches on.
KEY_FEATURES = ["key-wide", "key-data"]
OPT_IN += KEY_FEATURES
FEATURE_FLAG.update({"key-wide": "owl:hasKey on a non-simple property", "key-data": None})
IND_FEATURES |= set(KEY_FEATURES)
KEY_DATA_SPACES = ["dt-num", "dt-float", "dt-str", "dt-bool", "dt-time", "dt-lang", "dt-pattern"]


def _lit(lex, dt, prefix="xsd"):
    s = '"{}"^^{}:{}'.format(lex, prefix, dt)
    return ("lit", s, s)


def _plain(lex, tag=None):
    s = '"{}"@{}'.format(lex, tag) if tag else '"{}"'.format(lex)
    return ("lit", s, s)


def _facet(f):
    """A facet's name, in `xsd:` unless it names its own prefix."""
    return f if ":" in f else "xsd:" + f


def _rng(dt, *facets, prefix="xsd"):
    if not facets:
        return ("draw", "{}:{}".format(prefix, dt), "{}:{}".format(prefix, dt))
    ttl = "[ a rdfs:Datatype ; owl:onDatatype {}:{} ; owl:withRestrictions ( {} ) ]".format(
        prefix, dt, " ".join("[ {} {} ]".format(_facet(f), v[1]) for f, v in facets))
    fss = "DatatypeRestriction({}:{} {})".format(prefix, dt, " ".join("{} {}".format(_facet(f), v[2]) for f, v in facets))
    return ("draw", ttl, fss)


def _not(D):
    return ("draw", "[ a rdfs:Datatype ; owl:datatypeComplementOf {} ]".format(D[1]),
            "DataComplementOf({})".format(D[2]))


def _nary(kind, Ds):
    ttl = {"and": "owl:intersectionOf", "or": "owl:unionOf"}[kind]
    fss = {"and": "DataIntersectionOf", "or": "DataUnionOf"}[kind]
    return ("draw", "[ a rdfs:Datatype ; {} ( {} ) ]".format(ttl, " ".join(D[1] for D in Ds)),
            "{}({})".format(fss, " ".join(D[2] for D in Ds)))


def _one(Ls):
    return ("draw", "[ a rdfs:Datatype ; owl:oneOf ( {} ) ]".format(" ".join(L[1] for L in Ls)),
            "DataOneOf({})".format(" ".join(L[2] for L in Ls)))


_dt = lambda s: _lit(s, "dateTime")
DT_CATALOGUE = {
    "dt-num": lambda r: (
        [_rng("integer", ("minInclusive", _lit(r.randint(-2, 3), "integer")),
              ("maxExclusive", _lit(r.randint(0, 4), "integer"))),
         _rng("decimal", ("minExclusive", _lit("0.5", "decimal"))), _rng("byte"), _rng("unsignedByte"),
         _rng("nonPositiveInteger"), _rng("real", prefix="owl"), _rng("integer")],
        [_lit(r.randint(-1, 3), "integer"), _lit("01", "integer"), _lit("1.0", "decimal"),
         _lit("2.50", "decimal"), _lit("127", "byte"), _lit("1/3", "rational", prefix="owl")]),
    "dt-float": lambda r: (
        [_rng("float", ("minInclusive", _lit("0.0", "float")), ("maxInclusive", _lit("0.0", "float"))),
         _rng("double", ("minExclusive", _lit("0.0", "double"))), _rng("float"), _rng("double")],
        [_lit("0.0", "float"), _lit("-0.0", "float"), _lit("NaN", "double"), _lit("INF", "double"),
         _lit("1", "double"), _lit("1.0000001", "float")]),
    "dt-str": lambda r: (
        [_rng("string", ("length", _lit(0, "nonNegativeInteger"))),
         _rng("string", ("maxLength", _lit(1, "nonNegativeInteger"))),
         _rng("string", ("minLength", _lit(2, "nonNegativeInteger"))), _rng("PlainLiteral", prefix="rdf"),
         _rng("string")],
        [_plain(""), _plain("a"), _plain("ab"), _plain("a", "en"), _plain("a", "EN")]),
    "dt-bool": lambda r: ([_rng("boolean"), _one([_lit("true", "boolean")])],
                          [_lit("true", "boolean"), _lit("false", "boolean"), _lit("1", "boolean"),
                           _lit("0", "boolean")]),
    "dt-bin": lambda r: (
        [_rng("hexBinary", ("length", _lit(1, "nonNegativeInteger"))),
         _rng("base64Binary", ("maxLength", _lit(1, "nonNegativeInteger"))), _rng("hexBinary")],
        [_lit("0A", "hexBinary"), _lit("0a", "hexBinary"), _lit("AA==", "base64Binary")]),
    "dt-time": lambda r: (
        [_rng("dateTime", ("minInclusive", _dt("2020-01-01T00:00:00Z"))), _rng("dateTimeStamp"),
         _rng("dateTime", ("maxExclusive", _dt("2020-01-01T12:00:00")))],
        [_dt("2020-01-01T00:00:00Z"), _dt("2020-01-01T01:00:00+01:00"), _dt("2020-01-01T00:00:00"),
         _dt("2020-01-01T00:00:00.000Z")]),
}
# Stage D2. dt-pattern draws patterns HermiT reads as the specification does
# (no `.`, no escape, no range across the surrogates), dt-ptype the six string
# types defined by a pattern, which the engine always reports, and dt-lang
# language ranges of one sub-tag; dt-divergent draws the D2 departures too.
DT_CATALOGUE.update({
    "dt-pattern": lambda r: (
        [_rng("string", ("pattern", _plain(p))) for p in ("a|b", "a*", "[ab]{2}", "[0-9]+", "(ab)?c")]
        + [_rng("string", ("pattern", _plain("[ab]+")), ("maxLength", _lit(2, "nonNegativeInteger")))],
        [_plain(""), _plain("a"), _plain("ab"), _plain("aa"), _plain("c"), _plain("abc"), _plain("12")]),
    "dt-ptype": lambda r: (
        [_rng(t) for t in ("NCName", "Name", "NMTOKEN", "token", "language", "normalizedString")]
        + [_rng("NCName", ("maxLength", _lit(3, "nonNegativeInteger")))],
        [_plain("a"), _plain("a:b"), _plain("1a"), _plain("en-GB"), _plain("a b"), _plain("abcd"),
         _lit("abc", "NCName"), _lit("en", "language"), _lit("a1", "NMTOKEN")]),
    "dt-lang": lambda r: (
        [_rng("PlainLiteral", ("rdf:langRange", _plain(x)), prefix="rdf") for x in ("en", "EN", "fr", "*")],
        [_plain("a", "en"), _plain("a", "en-GB"), _plain("a", "fr"), _plain("a"), _plain("b", "en-US"),
         _plain("a", "eng")]),
})
DT_PROBE = {"dt-num": ("xsd:integer", "xsd:decimal", "owl:real", "xsd:byte", "xsd:unsignedByte",
                       "xsd:nonPositiveInteger"),
            "dt-float": ("xsd:float", "xsd:double"),
            "dt-str": ("xsd:string", "rdf:PlainLiteral", '"a"', '""'),
            "dt-bool": ("xsd:boolean",), "dt-bin": ("xsd:hexBinary", "xsd:base64Binary"),
            "dt-time": ("xsd:dateTime",),
            "dt-card": ("DataMinCardinality", "DataMaxCardinality", "DataExactCardinality"),
            "dt-assert": ("DataPropertyAssertion",), "dt-pdisj": ("DisjointDataProperties",),
            "dt-npa": ("NegativeDataPropertyAssertion",), "dt-def": ("DatatypeDefinition",),
            "dt-ops": ("DataComplementOf", "DataIntersectionOf", "DataUnionOf", "DataOneOf"),
            "dt-pattern": ("xsd:pattern",),
            "dt-ptype": ("xsd:NCName", "xsd:Name", "xsd:NMTOKEN", "xsd:token", "xsd:language",
                         "xsd:normalizedString"),
            "dt-lang": ("rdf:langRange",),
            "dt-divergent": ('"NaN"', "\U0001F600", "T24", '"Cg=="', '"-0.0"', '"01"', "xsd:pattern",
                             '" a"', "rdf:langRange")}


def gen_tag(family, features):
    """The family part of a generated case's name. With a subset of FEATURES
    the subset is part of it, so the name says which ontology it is. The name
    is also the file's name, and so part of its base IRI, so it keeps to
    letters, digits, dots and hyphens."""
    if family != "owl2" or not features or list(features) == FEATURES:
        return family
    return "{}.{}".format(family, ".".join(features))


class Generator:
    """Random small ontologies. Deterministic in (seed, family, index) and the
    feature subset, which `gen_tag` puts into the name."""

    def __init__(self, seed, family, index, features=None):
        self.features = list(features) if features else FEATURES
        self.rng = random.Random("{}/{}/{}".format(seed, gen_tag(family, self.features), index))
        self.family = family
        self.index = index

    def build(self):
        rng = self.rng
        feats = []
        if self.family == "owl2":
            pool = self.features
            feats.append(pool[self.index % len(pool)])
            if rng.random() < 0.3:
                extra = rng.choice(pool)
                if extra not in feats:
                    feats.append(extra)
        nC = rng.randint(3, 5)
        nR = rng.randint(1, 3)
        if any(f in ("chain", "pdisj") for f in feats):
            nR = max(nR, 2)
        if "chains" in feats:
            nR = max(nR, 3)
        nI = 0
        if any(f in IND_FEATURES for f in feats) or rng.random() < 0.3:
            nI = rng.randint(2, 3)
        self.classes = ["C{}".format(i) for i in range(nC)]
        self.roles = ["r{}".format(i) for i in range(nR)]
        self.inds = ["a{}".format(i) for i in range(nI)]
        ax = []
        # Role box first, so simplicity is known before any number restriction.
        trans = [r for r in self.roles if rng.random() < 0.25]
        ax += [("trans", r) for r in trans]
        edges = collections.defaultdict(set)
        for i in range(nR):
            for j in range(i + 1, nR):
                if rng.random() < 0.3:
                    ax.append(("subp", ("r", self.roles[i]), ("r", self.roles[j])))
                    edges[self.roles[i]].add(self.roles[j])
        chain_roles, nonsimple = set(), set(trans)
        if "chain" in feats:
            k = rng.randint(1, nR - 1)
            parts = []
            for _ in range(2):
                r = rng.choice(self.roles[:k])
                parts.append(("inv", r) if rng.random() < 0.2 else ("r", r))
            ax.append(("chain", tuple(parts), self.roles[k]))
            chain_roles = {p[1] for p in parts} | {self.roles[k]}
            nonsimple.add(self.roles[k])
        if "chains" in feats:
            for _ in range(rng.randint(1, 2)):
                k = rng.randint(1, nR - 1)
                head = self.roles[k]

                def member():
                    r = rng.choice(self.roles[:k])
                    return ("inv", r) if rng.random() < 0.2 else ("r", r)

                shape = rng.choice(CHAIN_SHAPES)
                if shape == "plain":
                    parts = [member(), member()]
                elif shape == "first":
                    parts = [("r", head), member()]
                elif shape == "last":
                    parts = [member(), ("r", head)]
                elif shape == "three":
                    parts = [member(), member(), member()]
                else:
                    parts = [("r", head), ("r", head)]
                ax.append(("chain", tuple(parts), head))
                chain_roles |= {p[1] for p in parts} | {head}
                nonsimple.add(head)
        free = [r for r in self.roles if r not in chain_roles]
        if len(free) >= 2 and rng.random() < 0.2:
            a, b = rng.sample(free, 2)
            ax.append(("inv", a, b))
            edges[a].add(b)
            edges[b].add(a)
        if free and rng.random() < 0.1:
            ax.append(("sym", rng.choice(free)))
        changed = True
        while changed:
            changed = False
            for a in list(nonsimple):
                for b in edges[a]:
                    if b not in nonsimple:
                        nonsimple.add(b)
                        changed = True
        self.simple = [r for r in self.roles if r not in nonsimple]
        for r in self.simple:
            if rng.random() < 0.2:
                ax.append(("func", r))
            if rng.random() < 0.1:
                ax.append(("ifunc", r))
        for r in self.roles:
            if rng.random() < 0.12:
                ax.append(("dom", r, self.ce(1)))
            if rng.random() < 0.12:
                ax.append(("rng", r, self.ce(1)))
        for _ in range(rng.randint(2, 5)):
            t = rng.random()
            left = self.atom() if rng.random() < 0.7 else self.ce(2)
            right = self.ce(rng.randint(1, 3))
            if t < 0.6:
                ax.append(("sub", left, right))
            elif t < 0.85:
                a = self.atom()
                if a != right:
                    ax.append(("eq", a, right))
            else:
                # Never `C owl:disjointWith C`: OWL 2 DL has no one-operand
                # DisjointClasses, so the two readers need not agree on it.
                a, b = self.atom(), self.ce(1)
                if a != b:
                    ax.append(("disj", a, b))
        for a in self.inds:
            if rng.random() < 0.8:
                ax.append(("type", a, self.atom() if rng.random() < 0.6 else self.ce(1)))
        if self.inds:
            for _ in range(rng.randint(0, nI)):
                ax.append(("rel", rng.choice(self.inds), rng.choice(self.roles), rng.choice(self.inds)))
        for f in feats:
            ax += self.feature(f)
        return ax, feats

    def atom(self):
        return ("C", self.rng.choice(self.classes))

    def role(self, simple=False):
        pool = self.simple if simple else self.roles
        if not pool:
            return None
        r = self.rng.choice(pool)
        return ("inv", r) if self.rng.random() < 0.25 else ("r", r)

    def ce(self, depth):
        rng = self.rng
        if depth <= 0 or rng.random() < 0.3:
            x = rng.random()
            if x < 0.05:
                return ("T",)
            return self.atom()
        kinds = ["not", "and", "or", "some", "all", "min", "max", "exact"]
        weights = [1, 2, 2, 3, 2, 1.2, 1.2, 0.6]
        k = rng.choices(kinds, weights)[0]
        if k == "not":
            return ("not", self.ce(depth - 1))
        if k in ("and", "or"):
            # Two distinct operands: ObjectIntersectionOf(C C) is not OWL 2 DL
            # syntax (the OWL API reports InsufficientOperands), and a reader
            # may keep or drop the degenerate form.
            x = self.ce(depth - 1)
            for _ in range(6):
                y = self.ce(depth - 1)
                if y != x:
                    return (k, (x, y))
            return x
        if k in ("some", "all"):
            return (k, self.role(), self.ce(depth - 1))
        R = self.role(simple=True)
        if R is None:
            return ("some", self.role(), self.ce(depth - 1))
        n = {"min": rng.randint(1, 3), "max": rng.randint(0, 2), "exact": rng.randint(1, 2)}[k]
        filler = self.ce(depth - 1) if rng.random() < 0.6 else None
        return (k, n, R, filler)

    def simple_role(self):
        """A simple named role, making a fresh one if the role box left none."""
        if not self.simple:
            r = "r{}".format(len(self.roles))
            self.roles.append(r)
            self.simple.append(r)
        return self.rng.choice(self.simple)

    def two_inds(self):
        while len(self.inds) < 2:
            self.inds.append("a{}".format(len(self.inds)))
        return self.rng.sample(self.inds, 2)

    def feature(self, f):
        if f in DT_FEATURES:
            return self.data_feature(f)
        rng = self.rng
        C = self.atom
        if f == "oneOf":
            a, b = self.two_inds()
            one = ("one", (a,) if rng.random() < 0.4 else (a, b))
            return [rng.choice([("sub", C(), ("some", self.role(), one)), ("eq", C(), one),
                                ("sub", one, self.ce(1)), ("sub", C(), ("all", self.role(), one))])]
        if f == "hasValue":
            a, _ = self.two_inds()
            v = ("value", self.role(), a)
            return [rng.choice([("sub", C(), v), ("eq", C(), v), ("sub", v, self.ce(1))])]
        if f == "chain":
            return []
        if f == "chains":
            return []
        if f == "hasSelf":
            s = ("self", ("r", self.simple_role()))
            return [rng.choice([("sub", C(), s), ("eq", C(), s), ("sub", s, self.ce(1)),
                                ("sub", C(), ("not", s))])]
        if f == "refl":
            return [("refl", rng.choice(self.roles))]
        if f == "irrefl":
            return [("irrefl", self.simple_role())]
        if f == "asym":
            return [("asym", self.simple_role())]
        if f == "pdisj":
            a = self.simple_role()
            b = self.simple_role()
            if a == b:
                b = "r{}".format(len(self.roles))
                self.roles.append(b)
                self.simple.append(b)
            return [("pdisj", a, b)]
        if f == "key":
            a, b = self.two_inds()
            r = rng.choice(self.roles)
            k = C()
            o = rng.choice(self.inds)
            return [("key", k, (r,)), ("type", a, k), ("type", b, k), ("rel", a, r, o), ("rel", b, r, o)]
        if f == "key-wide":
            # Inside the fragment HermiT decides: mostly simple roles, a
            # named or complemented named class. A non-simple role, one time
            # in five, checks that the engine lists the key instead.
            a, b = self.two_inds()
            roles = tuple(dict.fromkeys(self.simple_role() if rng.random() < 0.8 else rng.choice(self.roles)
                                        for _ in range(rng.choice([1, 1, 2]))))
            k = C() if rng.random() < 0.75 else ("not", C())
            out = [("key", k, roles), ("type", a, k), ("type", b, k)]
            for r in roles:
                o = rng.choice(self.inds)
                out += [("rel", a, r, o), ("rel", b, r, o if rng.random() < 0.8 else rng.choice(self.inds))]
            if rng.random() < 0.5:
                out.append(("diff", a, b))
            return out
        if f == "key-data":
            a, b = self.two_inds()
            ranges, consts = DT_CATALOGUE[rng.choice(KEY_DATA_SPACES)](rng)
            data = tuple(sorted({rng.choice(["d0", "d1"]) for _ in range(rng.choice([1, 1, 2]))}))
            roles = () if rng.random() < 0.6 else (self.simple_role(),)
            k = C() if rng.random() < 0.75 else ("not", C())
            out = [("key", k, roles, data), ("type", a, k), ("type", b, k)]
            for r in roles:
                o = rng.choice(self.inds)
                out += [("rel", a, r, o), ("rel", b, r, o if rng.random() < 0.8 else rng.choice(self.inds))]
            for d in data:
                for x in (a, b):
                    if rng.random() < 0.25:
                        out.append(("type", x, ("dsome", d, rng.choice(ranges))))
                    else:
                        out.append(("drelx", x, d, rng.choice(consts)))
                if rng.random() < 0.3:
                    out.append(("dfunc", d))
            if rng.random() < 0.5:
                out.append(("diff", a, b))
            return out
        if f == "datatype":
            d = "d0"
            lo, hi = rng.randint(0, 6), rng.randint(0, 6)
            out = [("sub", C(), ("dsome", d, ("dtr", "integer", "minInclusive", lo))),
                   ("sub", C(), ("dall", d, ("dtr", "integer", "maxInclusive", hi)))]
            if rng.random() < 0.4:
                out.append(("dfunc", d))
            if self.inds and rng.random() < 0.4:
                out.append(("drel", rng.choice(self.inds), d, rng.randint(0, 6)))
            return out
        if f == "sameAs":
            a, b = self.two_inds()
            return [("same", a, b)]
        if f == "differentFrom":
            a, b = self.two_inds()
            return [("diff", a, b)]
        if f == "npa":
            a, b = self.two_inds()
            return [("npa", a, rng.choice(self.roles), b)]
        if f == "topRole":
            top = ("top",)
            return [rng.choice([("sub", C(), ("some", top, self.ce(1))),
                                ("sub", ("some", top, C()), C()),
                                ("sub", C(), ("all", top, self.ce(1)))])]
        raise ValueError(f)

    def divergent_case(self):
        """One case where HermiT and the specification disagree, from the
        design's table. The engine answers what both readings support and
        reports the construct."""
        rng, C, d = self.rng, self.atom, "d0"
        c = C()
        kind = rng.choice(["nan", "astral", "t24", "octets", "zeros", "spelling", "dot", "escape", "padded",
                           "range"])
        if kind == "dot":
            astral = ("lit", '"\\U0001F600"', '"\U0001F600"')
            dots = _rng("string", ("pattern", _plain(rng.choice([".", "..", "[^a]"]))))
            return [("sub", c, ("dlit", d, astral)), ("sub", c, ("dall", d, dots))]
        if kind == "escape":
            esc = ("lit", '"\\\\d"', '"\\\\d"')
            return [("sub", c, ("dlit", d, _plain(rng.choice(["5", "d"])))),
                    ("sub", c, ("dall", d, _rng("string", ("pattern", esc))))]
        if kind == "padded":
            return [("sub", c, ("dlit", d, _plain(" a"))),
                    ("sub", c, ("dall", d, _rng(rng.choice(["Name", "NMTOKEN", "language"]))))]
        if kind == "range":
            tag = rng.choice(["de-Latn-DE", "de-DE-1996"])
            de = _rng("PlainLiteral", ("rdf:langRange", _plain("de-DE")), prefix="rdf")
            return [("sub", c, ("dlit", d, _plain("x", tag))), ("sub", c, ("dall", d, de))]
        if kind == "nan":
            bound = rng.choice(["minInclusive", "maxInclusive", "minExclusive"])
            return [("sub", c, ("dsome", d, _rng("double", (bound, _lit("NaN", "double")))))]
        if kind == "astral":
            astral = ("lit", '"\\U0001F600"', '"\U0001F600"')
            n = _lit(rng.choice([1, 2]), "nonNegativeInteger")
            return [("sub", c, ("dlit", d, astral)), ("sub", c, ("dall", d, _rng("string", ("length", n))))]
        if kind == "t24":
            bound = rng.choice(["minInclusive", "maxExclusive"])
            return [("sub", c, ("dlit", d, _dt("2020-01-01T24:00:00Z"))),
                    ("sub", c, ("dall", d, _rng("dateTime", (bound, _dt("2020-01-02T00:00:00Z")))))]
        if kind in ("octets", "zeros"):
            x, y = ((_lit("0A", "hexBinary"), _lit("Cg==", "base64Binary")) if kind == "octets"
                    else (_lit("0.0", "double"), _lit("-0.0", "double")))
            if rng.random() < 0.5:
                return [("sub", c, ("dlit", d, x)), ("sub", c, ("dlit", d, y)), ("dfunc", d)]
            a = rng.choice(self.inds)
            return [("drelx", a, d, x), ("dnpa", a, d, y)]
        a = rng.choice(self.inds)
        return [("drelx", a, d, _lit("1", "integer")), ("dnpa", a, d, _lit("01", "integer"))]

    def data_feature(self, f):
        if f == "dt-divergent":
            return self.divergent_case()
        rng = self.rng
        space = f if f in DT_SPACES else rng.choice(DT_SPACES)
        ranges, consts = DT_CATALOGUE[space](rng)
        ops = []
        if f == "dt-ops":
            ops = [_not(rng.choice(ranges)), _nary("and", rng.sample(ranges, 2)),
                   _nary("or", rng.sample(ranges, 2)), _one(rng.sample(consts, 2))]
            ranges = ranges + ops
        C = self.atom
        D = lambda: rng.choice(ranges)
        L = lambda: rng.choice(consts)
        d = rng.choice(["d0", "d1"])
        out = [("sub", C(), ("dsome", d, D())), ("sub", C(), ("dall", d, D()))]
        if rng.random() < 0.4:
            out.append(("sub", C(), ("dlit", d, L())))
        if ops:
            out.append(("sub", C(), (rng.choice(["dsome", "dall"]), d, rng.choice(ops))))
        if f == "dt-card":
            out.append(("sub", C(), ("dcard", rng.choice(["min", "max", "exact"]), rng.randint(0, 3), d, D())))
        if f == "dt-pdisj":
            out += [("ddisj", "d0", "d1"), ("sub", C(), ("dsome", "d1" if d == "d0" else "d0", D()))]
        if f == "dt-def":
            out += [("ddef", "T0", D()), ("sub", C(), ("dsome", d, ("draw", "g:T0", "g:T0")))]
        if self.inds and (f in ("dt-assert", "dt-npa") or rng.random() < 0.4):
            a = rng.choice(self.inds)
            out.append(("drelx", a, d, L()))
            if rng.random() < 0.5:
                out.append(("drelx", rng.choice(self.inds), d, L()))
            if f == "dt-npa":
                out.append(("dnpa", a, d, L()))
        if f == "dt-assert" or rng.random() < 0.3:
            out.append(("dfunc", d))
        if rng.random() < 0.3:
            out.append(("drng", d, D()))
        return out


def shrink_candidates(C):
    """Smaller class expressions to try in place of C, smallest first."""
    t = C[0]
    out = []
    if t in ("C", "T", "B"):
        return out
    out.append(("T",))
    if t == "not":
        out.append(C[1])
        out += [("not", x) for x in shrink_candidates(C[1])]
    elif t in ("and", "or"):
        out += list(C[1])
        for i, x in enumerate(C[1]):
            for y in shrink_candidates(x):
                parts = list(C[1])
                parts[i] = y
                out.append((t, tuple(parts)))
    elif t in ("some", "all"):
        out.append(C[2])
        if C[1][0] == "inv":
            out.append((t, ("r", C[1][1]), C[2]))
        out += [(t, C[1], y) for y in shrink_candidates(C[2])]
    elif t in ("min", "max", "exact"):
        n, R, F = C[1], C[2], C[3]
        if F is not None:
            out.append((t, n, R, None))
            out.append(F)
            out += [(t, n, R, y) for y in shrink_candidates(F)]
        if t == "min" and n > 1:
            out.append((t, n - 1, R, F))
        if t == "max" and n > 0:
            out.append((t, n - 1, R, F))
        if t == "exact" and n > 1:
            out.append((t, n - 1, R, F))
        if R[0] == "inv":
            out.append((t, n, ("r", R[1]), F))
    elif t == "one" and len(C[1]) > 1:
        out += [("one", (a,)) for a in C[1]]
    return out


def degenerate(A):
    """True when an axiom is outside OWL 2 DL syntax by a repeated operand."""
    def bad(C):
        t = C[0]
        if t in ("and", "or"):
            return len(set(C[1])) < len(C[1]) or any(bad(x) for x in C[1])
        if t == "not":
            return bad(C[1])
        if t in ("some", "all"):
            return bad(C[2])
        if t in ("min", "max", "exact"):
            return C[3] is not None and bad(C[3])
        return False
    if A[0] in ("sub", "eq", "disj", "dom", "rng", "type", "key"):
        parts = [A[1], A[2]] if A[0] in ("sub", "eq", "disj") else [A[2] if A[0] != "key" else A[1]]
        if A[0] in ("eq", "disj") and A[1] == A[2]:
            return True
        return any(bad(x) for x in parts)
    return False


def shrink_axiom(A):
    t = A[0]
    out = []
    if t in ("sub", "eq", "disj"):
        for y in shrink_candidates(A[1]):
            out.append((t, y, A[2]))
        for y in shrink_candidates(A[2]):
            out.append((t, A[1], y))
        if t == "eq":
            out.append(("sub", A[1], A[2]))
            out.append(("sub", A[2], A[1]))
    elif t in ("dom", "rng"):
        out += [(t, A[1], y) for y in shrink_candidates(A[2])]
    elif t == "type":
        out += [(t, A[1], y) for y in shrink_candidates(A[2])]
    elif t == "chain":
        parts = A[1]
        out += [("chain", tuple(("r", p[1]) if j == i else p for j, p in enumerate(parts)), A[2])
                for i, p in enumerate(parts) if p[0] == "inv"]
    return out


# ---------------------------------------------------------------------------
# Minimisation
# ---------------------------------------------------------------------------

def ddmin(items, keeps, budget):
    """Delta debugging. `keeps(subset)` is True when the subset still shows the defect."""
    n = 2
    while len(items) >= 2 and budget["left"] > 0:
        chunk = max(1, (len(items) + n - 1) // n)
        reduced = False
        for i in range(0, len(items), chunk):
            if budget["left"] <= 0:
                break
            cand = items[:i] + items[i + chunk:]
            if cand and keeps(cand):
                items = cand
                n = max(n - 1, 2)
                reduced = True
                break
        if not reduced:
            if n >= len(items):
                break
            n = min(len(items), 2 * n)
    if len(items) == 1 and budget["left"] > 0 and keeps([]):
        items = []
    return items


# ---------------------------------------------------------------------------
# Workers: one oracle JVM and one engine data directory per thread
# ---------------------------------------------------------------------------

class Env:
    def __init__(self, args, cp):
        self.args = args
        self.cp = cp
        self.local = threading.local()
        self.oracles = []
        self.lock = threading.Lock()
        self.counter = 0

    def me(self):
        loc = self.local
        if not hasattr(loc, "dir"):
            with self.lock:
                self.counter += 1
                n = self.counter
            loc.dir = pathlib.Path(self.args.work_dir) / "workers" / "w{}".format(n)
            loc.dir.mkdir(parents=True, exist_ok=True)
            (loc.dir / "engine").mkdir(exist_ok=True)
            loc.oracle = Oracle(self.args.java, self.cp, str(loc.dir / "oracle.log"))
            loc.tmp = 0
            with self.lock:
                self.oracles.append(loc.oracle)
        return loc

    def tmpfile(self, suffix):
        loc = self.me()
        loc.tmp += 1
        return loc.dir / "t{}{}".format(loc.tmp, suffix)

    def engine(self, files, cap=None, quick=False):
        """`quick`: a minimisation candidate, run under --minimise-phase-timeout-ms.

        A candidate that runs out of that shorter budget answers UNKNOWN and is
        rejected, so the shorter budget can only keep an axiom, never drop one.
        Every minimised ontology is re-run at the full budget before it is reported.
        """
        a = self.args
        phase = a.minimise_phase_timeout_ms if quick else a.phase_timeout_ms
        return run_engine(a.engine, [str(f) for f in files], self.me().dir / "engine", cap or a.engine_cap,
                          phase, a.classify_timeout_ms)

    def hermit(self, files, imports="-"):
        a = self.args
        q = self.me().oracle.request(["query", a.hermit_timeout_ms, imports] + [str(f) for f in files],
                                     a.hermit_timeout_ms / 1000.0 * 4 + 60)
        return q

    def call(self, fields, cap=600):
        return self.me().oracle.request(fields, cap)

    def close(self):
        for o in self.oracles:
            o.stop()


def summarise_ours(run):
    if run["status"] != "ok":
        return {"status": run["status"], "detail": run.get("detail")}
    v = run["view"]
    return {"status": "ok", "consistent": v["consistent"], "complete": v["complete"],
            "constructs_not_modelled": v["flags"], "budget_exhausted_in": v["budget"],
            "unsatisfiable": sorted(short(c) for c in v["unsat"]),
            "undetermined": sorted(short(c) for c in v["undet"]),
            "subsumptions": len(v["pairs"]), "named_classes": v["named_classes"],
            "wall_ms": run["wall_ms"], "reason_ms": v["reason_ms"],
            # Which bound stopped a run that ran out: a wall clock ("phase" or
            # "global"), or "none" when only the depth, node or step cap did.
            "binding_bound": v.get("binding_bound")}


def summarise_hermit(q):
    if q.get("status") != "ok":
        return {"status": q.get("status"), "error": q.get("error"), "phase": q.get("phase")}
    return {"status": "ok", "consistent": q.get("consistent"),
            "unsatisfiable": [short(c) for c in q.get("unsatisfiable") or []],
            "subsumptions": len(q.get("subsumptions") or []), "classes": len(q.get("classes") or []),
            "hermit_ms": hermit_ms(q), "total_ms": q.get("total_ms")}


def question_verdict(q, ours_run, hq):
    """Verdict on one question for a fresh pair of runs; 'n/a' when it does not apply."""
    if ours_run["status"] != "ok" or hq.get("status") != "ok":
        return "n/a", None, None
    ours, herm = ours_run["view"], hermit_view(hq)
    a = answer(tuple(q), ours, herm)
    if a is None:
        return "n/a", None, None
    o, h, committed = a
    return against(judge(o, h, ctx_of(ours), committed), herm), o, h


def needs_minimising(d, mode):
    if mode == "none":
        return False
    if d["verdict"] in BLOCKING:
        return True
    return mode == "all" and d["verdict"] == "UNSUPPORTED" and d["ours"] != "UNKNOWN"


def representatives(diffs, mode):
    seen, reps = set(), []
    for d in diffs:
        if not needs_minimising(d, mode):
            continue
        key = (d["verdict"], d["kind"])
        if key in seen:
            continue
        seen.add(key)
        reps.append(d)
    return reps


def original_text(path, limit=20000):
    """A document's own text for the report, or a pointer to it when it is large."""
    p = pathlib.Path(path)
    try:
        data = p.read_bytes()
    except OSError as exc:
        return "(unreadable: {})".format(exc)
    if len(data) > limit:
        return "({} bytes; see {})".format(len(data), p)
    return data.decode("utf-8", "replace").rstrip()


def final_record(env, files, q, kind_target):
    ours = env.engine(files)
    hq = env.hermit(files)
    v, o, h = question_verdict(q, ours, hq)
    return {"verdict": v, "ours_answer": word(q[0], o) if v != "n/a" else None,
            "hermit_answer": word(q[0], h) if v != "n/a" else None,
            "ours": summarise_ours(ours), "hermit": summarise_hermit(hq)}


def minimise_generated(env, axioms, q, target, max_evals):
    """Axiom-level ddmin, then expression shrinking, on a generated ontology."""
    budget = {"left": max_evals}
    extra = [x[len(GEN):] for x in q[1:]] if q[0] in ("sat", "sub") else []

    def keeps(cand):
        budget["left"] -= 1
        path = env.tmpfile(".ttl")
        path.write_text(to_turtle(cand, extra))
        v, _, _ = question_verdict(q, env.engine([path], quick=True), env.hermit([path]))
        return v == target

    # Candidates run under the shorter minimisation budget. If the whole
    # ontology no longer shows the difference there, nothing smaller can be
    # trusted to, so the ontology is kept whole and the record says why.
    if not keeps(list(axioms)):
        return list(axioms), max_evals - budget["left"], (
            "the whole ontology does not show the difference under the minimisation budget "
            "(--minimise-phase-timeout-ms); kept unminimised")
    items = ddmin(list(axioms), keeps, budget)
    # Shrinking can leave an axiom that no longer matters (a filler shrunk to
    # owl:Thing, say), so axiom-level ddmin runs again after each round of
    # shrinking until neither removes or shrinks anything.
    while budget["left"] > 0:
        shrunk = False
        changed = True
        while changed and budget["left"] > 0:
            changed = False
            for i, A in enumerate(items):
                for B in shrink_axiom(A):
                    if budget["left"] <= 0:
                        break
                    if degenerate(B):
                        continue
                    cand = items[:i] + [B] + items[i + 1:]
                    if keeps(cand):
                        items = cand
                        changed = shrunk = True
                        break
                if changed:
                    break
        if not shrunk or budget["left"] <= 0:
            break
        fewer = ddmin(items, keeps, budget)
        if len(fewer) == len(items):
            break
        items = fewer
    return items, max_evals - budget["left"], None


def minimise_subset(env, source, q, target, max_evals, imports="-", fixed=()):
    """Axiom-level ddmin on a parsed document, through the oracle's `subset`.

    Returns (path, fss, evaluations, error, note); a note means the whole set
    did not reproduce and nothing was minimised."""
    listing = env.call(["axioms", imports, str(source)])
    if listing.get("status") != "ok":
        return None, None, 0, "could not list axioms: {}".format(listing.get("error")), None
    n = len(listing["axioms"])
    budget = {"left": max_evals}

    def materialise(idx):
        path = env.tmpfile(".owl")
        r = env.call(["subset", imports, str(source), str(path), ",".join(str(i) for i in idx)])
        return path, r

    def keeps(idx):
        budget["left"] -= 1
        path, r = materialise(idx)
        if r.get("status") != "ok":
            return False
        files = [path] + list(fixed)
        if q[0] == "reduction":
            ours = env.engine(files, quick=True)
            hq = env.hermit(files)
            if ours["status"] != "ok" or hq.get("status") != "ok":
                return False
            v = against(judge(ours["view"]["consistent"], hq.get("consistent"), ctx_of(ours["view"]), True),
                        hermit_view(hq))
            return v == target
        v, _, _ = question_verdict(q, env.engine(files, quick=True), env.hermit(files))
        return v == target

    # ddmin assumes the whole set shows the difference. Through the oracle it
    # is the OWL API's re-serialisation of the parsed axioms, not the original
    # bytes, so check that first: when it does not reproduce, the difference
    # lies in how the engine reads the original document.
    if not keeps(list(range(n))):
        return None, None, max_evals - budget["left"], None, (
            "the OWL API's re-serialisation of all {} axioms does not show the difference, so it lies in "
            "how the engine reads the original document; the repro is the original file, unminimised".format(n))
    idx = ddmin(list(range(n)), keeps, budget)
    path, r = materialise(idx)
    return path, clean_fss(r.get("fss") or ""), max_evals - budget["left"], None, None


# ---------------------------------------------------------------------------
# Case runners
# ---------------------------------------------------------------------------

def query_case(env, name, files, imports="-", expected=None, hermit_files=None):
    """Ask both reasoners every query question about one ontology."""
    ours = env.engine(files)
    hfiles, note = hermit_input(env, hermit_files or files, ours)
    hq = env.hermit(hfiles, imports)
    row = compare_case(name, files, ours, hq, expected)
    if note:
        row["declared_for_hermit"] = note
    return row


def minimise_source(row, original):
    """The document a row is minimised over: the one HermiT read."""
    return (row.get("declared_for_hermit") or {}).get("hermit_read") or str(original)


def compare_case(name, files, ours, hq, expected=None):
    """One case row from an engine run and a HermiT `query` answer. Pure."""
    row = {"name": name, "files": [str(f) for f in files]}
    row["ours"] = summarise_ours(ours)
    row["hermit"] = summarise_hermit(hq)
    row["constructs"] = hq.get("constructs") or {}
    row["dl_violations"] = hq.get("dl_violation_kinds") or {}
    row["imports_ignored"] = hq.get("imports_ignored") or []
    if hq.get("hermit_ignored_unsupported_datatypes"):
        row["hermit_weakened"] = hq.get("hermit_refusal")
    row["timing"] = {"ours_wall_ms": ours.get("wall_ms"),
                     "ours_reason_ms": (ours.get("view") or {}).get("reason_ms"),
                     "hermit_ms": hermit_ms(hq), "hermit_total_ms": hq.get("total_ms")}
    row["questions"] = 0
    if expected is not None:
        row["w3c_expected_consistent"] = expected
        if hq.get("status") == "ok":
            row["hermit_matches_w3c"] = hq.get("consistent") == expected
    if ours["status"] != "ok" and hq.get("status") == "parse_error":
        row.update(verdict="NOT_COMPARED", detail="neither side read it: ours {}: {}; OWL API: {}".format(
            ours["status"], ours.get("detail"), hq.get("error")), diffs=[])
        return row
    if ours["status"] == "engine_timeout":
        row.update(verdict="TIMEOUT", detail="ours: " + ours["detail"], diffs=[])
        return row
    if ours["status"] != "ok":
        row.update(verdict="PARSE_DIFFERS" if hq.get("status") == "ok" else "NOT_COMPARED",
                   detail="ours {}: {}".format(ours["status"], ours.get("detail")), diffs=[])
        return row
    if hq.get("status") == "parse_error":
        row.update(verdict="PARSE_DIFFERS", detail="the OWL API could not read it: " + str(hq.get("error")), diffs=[])
        return row
    if hq.get("status") == "timeout":
        row.update(verdict="TIMEOUT", detail="HermiT timed out ({}): {}".format(hq.get("phase"), hq.get("error")),
                   diffs=[])
        return row
    if hq.get("status") == "resource_error":
        row.update(verdict="TIMEOUT", detail="HermiT ran out of memory twice: " + str(hq.get("error")), diffs=[])
        return row
    if hq.get("status") != "ok":
        row.update(verdict="NOT_COMPARED", detail="HermiT refused it ({}): {}".format(
            hq.get("phase"), hq.get("error")), diffs=[])
        return row
    count = {}
    diffs = compare_query(ours["view"], hermit_view(hq), count)
    row["questions"] = count["questions"]
    row["diffs"] = diffs
    row["verdict"] = case_verdict(diffs)
    row["detail"] = "{} difference(s) in {} question(s)".format(len(diffs), count["questions"]) if diffs \
        else "all {} answers agree".format(count["questions"])
    return row


def entail_case(env, name, premise_files, conclusion, imports, expected_entailed, outdir, hermit_premise=None):
    """Does the premise entail the conclusion? Per axiom, through the reductions.

    `hermit_premise`: the premise as HermiT reads it, when the engine inferred
    declarations for it (see `hermit_input`); the premise itself otherwise."""
    a = env.args
    row = {"name": name, "conclusion": str(conclusion), "w3c_expected_entailed": expected_entailed}
    if hermit_premise:
        row["hermit_premise"] = str(hermit_premise)
    e = env.call(["entail", a.hermit_timeout_ms, imports, str(hermit_premise or premise_files[0]), str(conclusion),
                  str(outdir)], cap=a.hermit_timeout_ms / 1000.0 * 14 + 120)
    if e.get("status") != "ok":
        row.update(verdict="TIMEOUT" if e.get("status") in ("timeout", "resource_error") else "NOT_COMPARED",
                   detail="oracle: {} {}".format(e.get("status"), e.get("error")), diffs=[], goals=[])
        return row
    goals, diffs, oracle_split = [], [], []
    ours_ms, hermit_total = [], e.get("total_ms")
    for g in e["goals"]:
        rec = {"axiom": g["axiom"], "type": g["type"], "hermit_entailed": g.get("hermit_entailed")}
        if g.get("no_reduction"):
            rec.update(ours="NOT_ASKED", reason=g["no_reduction"])
            goals.append(rec)
            continue
        red_rows = []
        for red in g["reductions"]:
            run = env.engine(list(premise_files) + [red["file"]])
            ours_ms.append(run.get("wall_ms"))
            cons = run["view"]["consistent"] if run["status"] == "ok" else None
            red_rows.append({"file": red["file"], "extra": red["extra"], "ours_status": run["status"],
                             "ours_detail": run.get("detail"), "ours_consistent": cons,
                             "hermit_inconsistent": red.get("hermit_inconsistent"),
                             "ctx": ctx_of(run["view"]) if run["status"] == "ok" else
                             {"complete": None, "flags": [], "budget": [run["status"]]}})
        rec["reductions"] = red_rows
        if any(r["ours_consistent"] is True for r in red_rows):
            o_pos = True
        elif all(r["ours_consistent"] is False for r in red_rows):
            o_pos = False
        else:
            o_pos = None
        h_red = [r["hermit_inconsistent"] for r in red_rows]
        h_red_pos = True if any(x is False for x in h_red) else (False if all(x is True for x in h_red) else None)
        h_dir = g.get("hermit_entailed")
        h_dir_pos = None if h_dir is None else (not h_dir)
        if h_dir_pos is not None and h_red_pos is not None and h_dir_pos != h_red_pos:
            oracle_split.append(g["axiom"])
        h_pos = h_dir_pos if h_dir_pos is not None else h_red_pos
        ctx = {"complete": all(r["ctx"]["complete"] for r in red_rows),
               "flags": sorted({f for r in red_rows for f in r["ctx"]["flags"]}),
               "budget": sorted({b for r in red_rows for b in r["ctx"]["budget"]})}
        rec.update(ours=word("entail", o_pos), hermit=word("entail", h_pos))
        goals.append(rec)
        if any(r["ours_status"] not in ("ok", "engine_timeout") for r in red_rows):
            bad = next(r for r in red_rows if r["ours_status"] not in ("ok", "engine_timeout"))
            diffs.append({"q": ["entail", g["axiom"]], "question": "entail " + g["axiom"], "kind": "entail",
                          "verdict": "PARSE_DIFFERS", "ours": bad["ours_status"],
                          "hermit": word("entail", h_pos), **ctx})
            continue
        v = judge(o_pos, h_pos, ctx, True)
        if v:
            diffs.append({"q": ["entail", g["axiom"]], "question": "entail " + g["axiom"], "kind": "entail",
                          "verdict": v, "ours": word("entail", o_pos), "hermit": word("entail", h_pos), **ctx})
    row["goals"] = goals
    row["diffs"] = diffs
    row["oracle_split"] = oracle_split
    asked = [g for g in goals if g.get("ours") != "NOT_ASKED"]
    row["conclusion_axioms_retyped_from_premise"] = e.get("conclusion_axioms_retyped_from_premise")
    if not goals:
        row["verdict"] = "NOT_COMPARED"
        row["detail"] = ("the conclusion has no logical axiom ({} annotation assertion(s) whose property the "
                         "premise does not declare)".format(e.get("conclusion_annotation_assertions")))
    elif not asked:
        row["verdict"] = "NOT_COMPARED"
        row["detail"] = "no conclusion axiom has a reduction: " + "; ".join(
            sorted({g.get("reason", "") for g in goals})[:3])
    else:
        row["verdict"] = case_verdict(diffs)
        row["detail"] = "{} of {} axiom(s) asked, {} difference(s)".format(len(asked), len(goals), len(diffs))
    if expected_entailed is not None:
        hs = [g.get("hermit_entailed") for g in goals]
        if all(h is not None for h in hs):
            row["hermit_matches_w3c"] = all(hs) == expected_entailed
    row["timing"] = {"ours_wall_ms": sum(x for x in ours_ms if x) if ours_ms else None,
                     "hermit_total_ms": hermit_total}
    return row


# ---------------------------------------------------------------------------
# Corpus 1: W3C OWL 2 test cases
# ---------------------------------------------------------------------------

TNS = "{http://www.w3.org/2007/OWL/testOntology#}"
RNS = "{http://www.w3.org/1999/02/22-rdf-syntax-ns#}"
ONS = "{http://www.w3.org/2002/07/owl#}"
SEMANTIC_TYPES = ("ConsistencyTest", "InconsistencyTest", "PositiveEntailmentTest", "NegativeEntailmentTest")


def w3c_select(path):
    root = ET.parse(path).getroot()
    neg = collections.defaultdict(set)
    for n in root.findall(ONS + "NegativePropertyAssertion"):
        s = n.find(ONS + "sourceIndividual").get(RNS + "resource")
        p = n.find(ONS + "assertionProperty").get(RNS + "resource").split("#")[-1]
        t = n.find(ONS + "targetIndividual").get(RNS + "resource").split("#")[-1]
        neg[s].add((p, t))
    by_about = {e.get(RNS + "about"): e for e in root if e.get(RNS + "about")}
    tests, excluded = [], collections.Counter()

    def vals(t, tag):
        return {e.get(RNS + "resource").split("#")[-1] for e in t.findall(TNS + tag)}

    for t in root.findall(TNS + "TestCase"):
        iri = t.get(RNS + "about")
        types = {e.get(RNS + "resource").split("#")[-1] for e in t.findall(RNS + "type")}
        sem, species = vals(t, "semantics"), vals(t, "species")
        if not types & set(SEMANTIC_TYPES):
            excluded["not a semantic test (syntax or profile only)"] += 1
            continue
        if "DIRECT" not in sem or ("semantics", "DIRECT") in neg[iri]:
            excluded["semantics not DIRECT"] += 1
            continue
        if "DL" not in species or ("species", "DL") in neg[iri]:
            excluded["species not DL"] += 1
            continue

        def text(tag):
            e = t.find(TNS + tag)
            return e.text if e is not None else None

        imports = []
        for imp in t.findall(TNS + "importedOntology"):
            e = by_about.get(imp.get(RNS + "resource"))
            if e is None:
                continue
            iri_e = e.find(TNS + "importedOntologyIRI")
            body = None
            for tag in ("rdfXmlInputOntology", "rdfXmlPremiseOntology"):
                x = e.find(TNS + tag)
                if x is not None:
                    body = x.text
                    break
            if body is None:
                continue
            ont_iri = iri_e.get(RNS + "resource") if iri_e is not None else None
            if ont_iri is None:
                m = re.search(r'xml:base=["\']([^"\']+)["\']', body)
                ont_iri = m.group(1) if m else None
            imports.append((ont_iri, body))
        tests.append({
            "id": t.find(TNS + "identifier").text.strip(),
            "iri": iri,
            "types": sorted(types & set(SEMANTIC_TYPES)),
            "status": sorted(vals(t, "status")) or ["(none)"],
            "premise_rdfxml": text("rdfXmlPremiseOntology"),
            "premise_fs": text("fsPremiseOntology"),
            "conclusion_rdfxml": text("rdfXmlConclusionOntology"),
            "conclusion_fs": text("fsConclusionOntology"),
            "nonconclusion_rdfxml": text("rdfXmlNonConclusionOntology"),
            "nonconclusion_fs": text("fsNonConclusionOntology"),
            "imports": imports,
        })
    return tests, excluded


def safe_name(s):
    return re.sub(r"[^A-Za-z0-9._-]+", "_", s)


def w3c_case(env, test):
    a = env.args
    d = pathlib.Path(a.work_dir) / "w3c" / safe_name(test["id"])
    d.mkdir(parents=True, exist_ok=True)
    rows = []
    base = {"corpus": "w3c", "test": test["id"], "status": test["status"], "types": test["types"]}
    # Premise: the embedded RDF/XML, or the Functional Syntax converted once.
    if test["premise_rdfxml"]:
        premise = d / "premise.rdf"
        premise.write_text(test["premise_rdfxml"], encoding="utf-8")
        source = "rdfxml"
    elif test["premise_fs"]:
        ofn = d / "premise.ofn"
        ofn.write_text(test["premise_fs"], encoding="utf-8")
        premise = d / "premise.rdf"
        r = env.call(["convert", str(ofn), str(premise)])
        source = "functional syntax, converted by the OWL API"
        if r.get("status") != "ok":
            rows.append({**base, "name": test["id"], "verdict": "NOT_COMPARED", "diffs": [],
                         "detail": "conversion failed: " + str(r.get("error"))})
            return rows
    else:
        rows.append({**base, "name": test["id"], "verdict": "NOT_COMPARED", "diffs": [],
                     "detail": "no premise ontology in RDF/XML or Functional Syntax"})
        return rows
    files = [premise]
    imports = "-"
    if test["imports"]:
        lines = []
        for i, (iri, body) in enumerate(test["imports"]):
            f = d / "import{}.rdf".format(i)
            f.write_text(body, encoding="utf-8")
            files.append(f)
            if iri:
                lines.append("{}\t{}".format(iri, f))
        imports = str(d / "imports.tsv")
        pathlib.Path(imports).write_text("\n".join(lines) + "\n")
    expected = None
    if "ConsistencyTest" in test["types"]:
        expected = True
    if "InconsistencyTest" in test["types"]:
        expected = False
    # The engine reads the premise and every imported document; HermiT reads the
    # premise and resolves its owl:imports to the same documents.
    row = query_case(env, test["id"] + " [consistency]", files, imports, expected, hermit_files=[premise])
    row.update(base, premise_source=source, question_set="query")
    row["minimise"] = {"source": minimise_source(row, premise), "imports": imports,
                       "files": [str(f) for f in files]}
    rows.append(row)
    for kind, key_rdf, key_fs, exp in (("PositiveEntailmentTest", "conclusion_rdfxml", "conclusion_fs", True),
                                       ("NegativeEntailmentTest", "nonconclusion_rdfxml", "nonconclusion_fs", False)):
        if kind not in test["types"]:
            continue
        if test[key_rdf]:
            concl = d / (key_rdf.split("_")[0] + ".rdf")
            concl.write_text(test[key_rdf], encoding="utf-8")
        elif test[key_fs]:
            concl = d / (key_fs.split("_")[0] + ".ofn")
            concl.write_text(test[key_fs], encoding="utf-8")
        else:
            rows.append({**base, "name": test["id"] + " [entailment]", "verdict": "NOT_COMPARED", "diffs": [],
                         "detail": "no conclusion ontology"})
            continue
        er = entail_case(env, test["id"] + " [entailment]", files, concl, imports, exp, d / "reductions",
                         hermit_premise=(row.get("declared_for_hermit") or {}).get("hermit_read"))
        er.update(base, premise_source=source, question_set="entail")
        er["minimise"] = {"source": minimise_source(row, premise), "imports": imports,
                          "files": [str(f) for f in files]}
        rows.append(er)
    return rows


# ---------------------------------------------------------------------------
# Corpus 2: the repository's own RDF
# ---------------------------------------------------------------------------

def repo_files():
    out = subprocess.run(["git", "-C", str(ROOT), "ls-files", "*.ttl", "*.owl", "*.rdf"],
                         capture_output=True, text=True, check=True).stdout
    return [ROOT / l for l in out.splitlines() if l.strip()]


def repo_case(env, path):
    rel = str(path.relative_to(ROOT))
    size = path.stat().st_size
    if size > env.args.max_bytes:
        return [{"corpus": "repo", "name": rel, "verdict": "NOT_COMPARED", "diffs": [], "bytes": size,
                 "skipped": "too big", "detail": "{} bytes is over --max-bytes {}".format(size, env.args.max_bytes)}]
    ours = env.engine([path])
    if ours["status"] in ("load_failed", "reason_error"):
        return [{"corpus": "repo", "name": rel, "verdict": "NOT_COMPARED", "diffs": [], "bytes": size,
                 "not_accepted": True,
                 "detail": "the owl-dl profile does not accept it: {}: {}".format(ours["status"], ours.get("detail")),
                 "ours": summarise_ours(ours)}]
    hfiles, note = hermit_input(env, [path], ours)
    hq = env.hermit(hfiles)
    row = compare_case(rel, [path], ours, hq)
    row.update(corpus="repo", bytes=size)
    if note:
        row["declared_for_hermit"] = note
    row["minimise"] = {"source": minimise_source(row, path), "imports": "-", "files": [str(path)]}
    return [row]


# ---------------------------------------------------------------------------
# Corpus 3: generated ontologies
# ---------------------------------------------------------------------------

def gen_case(env, family, index):
    a = env.args
    axioms, feats = Generator(a.seed, family, index, a.feature_list).build()
    name = "{}-{}-{}".format(gen_tag(family, a.feature_list), a.seed, index)
    d = pathlib.Path(a.work_dir) / "gen" / family
    d.mkdir(parents=True, exist_ok=True)
    path = d / (name + ".ttl")
    path.write_text(to_turtle(axioms))
    row = query_case(env, name, [path])
    row.update(corpus="gen-" + family, features=feats, axioms=len(axioms))
    row["ast"] = axioms
    return [row]


# ---------------------------------------------------------------------------
# Minimising a case's wrong answers
# ---------------------------------------------------------------------------

def minimise_case(env, row):
    a = env.args
    reps = representatives(row.get("diffs") or [], a.minimise)
    out = []
    for d in reps:
        q = d["q"]
        rec = {"case": row["name"], "corpus": row["corpus"], "question": d["question"], "verdict": d["verdict"],
               "ours": d["ours"], "hermit": d["hermit"], "complete": d["complete"], "flags": d["flags"]}
        try:
            if "ast" in row and q[0] != "entail":
                items, evals, note = minimise_generated(env, row["ast"], q, d["verdict"], a.max_evals)
                if note:
                    rec["note"] = note
                extra = [x[len(GEN):] for x in q[1:]] if q[0] in ("sat", "sub") else []
                rd = pathlib.Path(a.out) / "repros"
                rd.mkdir(parents=True, exist_ok=True)
                stem = safe_name("{}__{}".format(row["name"], d["verdict"].lower()))
                ttl, ofn = rd / (stem + ".ttl"), rd / (stem + ".ofn")
                ttl.write_text(to_turtle(items, extra))
                ofn.write_text(to_fss(items, extra) + "\n")
                rec.update(axioms_before=len(row["ast"]), axioms_after=len(items), evaluations=evals,
                           turtle=str(ttl), fss=to_fss(items, extra), canonical=canonical(items),
                           features_left=sorted({f for f in row.get("features", [])
                                                 if feature_present(f, items)}))
                rec["final"] = final_record(env, [ttl], q, d["verdict"])
            elif q[0] == "entail":
                g = next(g for g in row["goals"] if g["axiom"] == q[1])
                pick = None
                for r in g["reductions"]:
                    if d["ours"] == "NOT_ENTAILED" and r["ours_consistent"] is True and r["hermit_inconsistent"] is True:
                        pick = r
                    if d["ours"] == "ENTAILED" and r["ours_consistent"] is False and r["hermit_inconsistent"] is False:
                        pick = r
                    if pick:
                        break
                if pick is None:
                    rec["error"] = "no single reduction carries the difference"
                    out.append(rec)
                    continue
                m = row["minimise"]
                path, fss, evals, err, note = minimise_subset(env, m["source"], ["reduction"], d["verdict"],
                                                              a.max_evals, m["imports"], fixed=[pick["file"]])
                if err:
                    rec["error"] = err
                    out.append(rec)
                    continue
                if note:
                    path, fss = pathlib.Path(m["source"]), original_text(m["source"])
                    rec["note"] = note
                rec.update(evaluations=evals, premise_file=str(path), reduction_file=pick["file"],
                           reduction_axioms=pick["extra"], fss=fss, canonical=fss)
                ours = env.engine([path, pick["file"]])
                hq = env.hermit([path, pick["file"]])
                oc = ours["view"]["consistent"] if ours["status"] == "ok" else None
                hc = hq.get("consistent") if hq.get("status") == "ok" else None
                rec["final"] = {"verdict": "WRONG_POSITIVE" if oc is True and hc is False else
                                ("WRONG_NEGATIVE" if oc is False and hc is True else
                                 ("AGREE" if oc is not None and oc == hc else "n/a")),
                                "ours_answer": word("consistency", oc), "hermit_answer": word("consistency", hc),
                                "ours": summarise_ours(ours), "hermit": summarise_hermit(hq)}
                rd = pathlib.Path(a.out) / "repros"
                rd.mkdir(parents=True, exist_ok=True)
                stem = safe_name("{}__{}".format(row["name"], d["verdict"].lower()))
                shutil.copy(path, rd / (stem + "_premise.owl"))
                shutil.copy(pick["file"], rd / (stem + "_reduction.owl"))
                rec["files"] = [str(rd / (stem + "_premise.owl")), str(rd / (stem + "_reduction.owl"))]
            else:
                m = row["minimise"]
                path, fss, evals, err, note = minimise_subset(env, m["source"], q, d["verdict"], a.max_evals,
                                                              m["imports"])
                if err:
                    rec["error"] = err
                    out.append(rec)
                    continue
                rd = pathlib.Path(a.out) / "repros"
                rd.mkdir(parents=True, exist_ok=True)
                stem = safe_name("{}__{}".format(row["name"], d["verdict"].lower()))
                if note:
                    # The original bytes are the repro; keep their extension
                    # so both reasoners read them as they did in the run.
                    src = pathlib.Path(m["source"])
                    dest = rd / (stem + "_original" + src.suffix)
                    shutil.copy(src, dest)
                    rec.update(evaluations=evals, fss=original_text(src), canonical=original_text(src), note=note)
                else:
                    dest = rd / (stem + ".owl")
                    shutil.copy(path, dest)
                    rec.update(evaluations=evals, fss=fss, canonical=fss)
                rec["files"] = [str(dest)]
                rec["final"] = final_record(env, [dest], q, d["verdict"])
        except Exception as exc:  # recorded, never swallowed
            rec["error"] = "{}: {}".format(type(exc).__name__, exc)
        out.append(rec)
    return out


def feature_present(f, axioms):
    text = " ".join(ax_fss(A) for A in axioms)
    if f in DT_PROBE:
        return any(p in text for p in DT_PROBE[f])
    probe = {"oneOf": "ObjectOneOf", "hasValue": "ObjectHasValue", "chain": "ObjectPropertyChain",
             "hasSelf": "ObjectHasSelf", "refl": "ReflexiveObjectProperty",
             "irrefl": "IrreflexiveObjectProperty", "asym": "AsymmetricObjectProperty",
             "pdisj": "DisjointObjectProperties", "key": "HasKey", "datatype": "Data",
             "sameAs": "SameIndividual", "differentFrom": "DifferentIndividuals",
             "npa": "NegativeObjectPropertyAssertion", "topRole": "owl:topObjectProperty",
             "chains": "ObjectPropertyChain", "key-wide": "HasKey", "key-data": "HasKey"}[f]
    return probe in text


# ---------------------------------------------------------------------------
# Planted controls and the self-test
# ---------------------------------------------------------------------------

CONTROL_TTL = """@prefix : <http://oo-dl-differential.invalid/control#> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
<http://oo-dl-differential.invalid/control> a owl:Ontology .
:A a owl:Class . :B a owl:Class . :C a owl:Class . :D a owl:Class .
:r a owl:ObjectProperty .
:A rdfs:subClassOf :B .
:B rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom :C ] .
:C owl:disjointWith :D .
:D rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom :C ] , :C .
"""
CTL = "http://oo-dl-differential.invalid/control#"


def mutations(herm):
    """(name, mutated HermiT view, verdict the comparator must report)."""
    out = []
    m = {**herm, "unsat": set(herm["unsat"]) | {CTL + "A"}}
    out.append(("hermit says A unsatisfiable", m, "WRONG_POSITIVE"))
    m = {**herm, "unsat": set(herm["unsat"]) - {CTL + "D"}}
    out.append(("hermit says D satisfiable", m, "WRONG_NEGATIVE"))
    m = {**herm, "pairs": set(herm["pairs"]) | {(CTL + "C", CTL + "B")}}
    out.append(("hermit adds C <= B", m, "WRONG_POSITIVE"))
    m = {**herm, "pairs": set(herm["pairs"]) - {(CTL + "A", CTL + "B")}}
    out.append(("hermit drops A <= B", m, "WRONG_NEGATIVE"))
    m = {**herm, "consistent": False}
    out.append(("hermit says inconsistent", m, "WRONG_POSITIVE"))
    return out


def comparator_checks():
    """Comparator checks on synthetic views: no Java, no engine."""
    failures = []

    def view(**kw):
        base = {"consistent": True, "complete": True, "flags": [], "budget": [], "unsat": set(),
                "undet": set(), "pairs": set(), "named_classes": 3, "reason_ms": 0, "foreign": set()}
        base.update(kw)
        return base

    H = {"consistent": True, "classes": {"x:A", "x:B", "x:X"}, "unsat": {"x:X"}, "pairs": {("x:A", "x:B")}}
    cases = [
        ("agree", view(unsat={"x:X"}, pairs={("x:A", "x:B")}), H, "AGREE"),
        ("missed unsat, complete", view(pairs={("x:A", "x:B")}), H, "WRONG_POSITIVE"),
        ("missed unsat, flagged", view(pairs={("x:A", "x:B")}, complete=False, flags=["owl:oneOf"]), H,
         "UNSUPPORTED"),
        ("missed unsat, budget", view(pairs={("x:A", "x:B")}, complete=False, budget=["satisfiability"]), H,
         "TIMEOUT"),
        ("undetermined class", view(pairs={("x:A", "x:B")}, complete=False, budget=["satisfiability"],
                                    undet={"x:X"}), H, "TIMEOUT"),
        ("wrong unsat even if flagged", view(unsat={"x:X", "x:A"}, complete=False, flags=["owl:oneOf"]), H,
         "WRONG_NEGATIVE"),
        ("missed pair", view(unsat={"x:X"}), H, "WRONG_POSITIVE"),
        ("extra pair", view(unsat={"x:X"}, pairs={("x:A", "x:B"), ("x:B", "x:A")}), H, "WRONG_NEGATIVE"),
        ("consistent where inconsistent, even with complete false",
         view(complete=False, budget=["satisfiability"]), {**H, "consistent": False}, "WRONG_POSITIVE"),
        ("inconsistent where consistent", view(consistent=False), H, "WRONG_NEGATIVE"),
        ("consistency unknown, flagged", view(consistent=None, complete=False, flags=["owl:hasValue"],
                                              unsat={"x:X"}, pairs={("x:A", "x:B")}), H, "UNSUPPORTED"),
        ("stray class", view(unsat={"x:X", "x:Q"}, pairs={("x:A", "x:B")}), H, "PARSE_DIFFERS"),
        ("extra pair, weakened oracle", view(unsat={"x:X"}, pairs={("x:A", "x:B"), ("x:B", "x:A")}),
         {**H, "weakened": True}, "HERMIT_UNSUPPORTED"),
        ("missed unsat, weakened oracle", view(pairs={("x:A", "x:B")}), {**H, "weakened": True},
         "WRONG_POSITIVE"),
        ("consistency withheld outside OWL 2 DL", view(consistent=None, complete=False, outside_dl=True,
                                                       unsat={"x:X"}, pairs={("x:A", "x:B")}), H, "OUTSIDE_DL"),
        ("missed unsat outside OWL 2 DL", view(pairs={("x:A", "x:B")}, complete=False, outside_dl=True), H,
         "OUTSIDE_DL"),
        ("missed unsat outside OWL 2 DL, budget", view(pairs={("x:A", "x:B")}, complete=False, outside_dl=True,
                                                       budget=["satisfiability"]), H, "TIMEOUT"),
        ("missed unsat outside OWL 2 DL, flagged", view(pairs={("x:A", "x:B")}, complete=False, outside_dl=True,
                                                        flags=["owl:oneOf"]), H, "UNSUPPORTED"),
        ("missed unsat outside OWL 2 DL, complete", view(pairs={("x:A", "x:B")}, outside_dl=True), H,
         "WRONG_POSITIVE"),
    ]
    for name, ours, herm, want in cases:
        got = case_verdict(compare_query(ours, herm))
        if got != want:
            failures.append("comparator `{}`: got {}, planted {}".format(name, got, want))
    # judge() on entailment-style committed answers.
    ctx = {"complete": False, "flags": ["owl:oneOf"], "budget": []}
    if judge(True, False, ctx, True) != "WRONG_POSITIVE":
        failures.append("judge: a committed NOT_ENTAILED that is wrong must be WRONG_POSITIVE")
    if judge(None, False, ctx, True) != "UNSUPPORTED":
        failures.append("judge: no answer under a construct flag must be UNSUPPORTED")
    # HermiT out of memory is its resource running out, not a reading failure.
    okrun = {"status": "ok", "view": view(), "wall_ms": 1}
    for status, want in (("resource_error", "TIMEOUT"), ("timeout", "TIMEOUT"), ("parse_error", "PARSE_DIFFERS")):
        got = compare_case("probe", [], okrun, {"status": status, "error": "probe"})["verdict"]
        if got != want:
            failures.append("compare_case: HermiT status {} gave {}, planted {}".format(status, got, want))
    # ddmin on a toy predicate.
    budget = {"left": 200}
    got = ddmin(list(range(20)), lambda s: 3 in s and 17 in s, budget)
    if got != [3, 17]:
        failures.append("ddmin: expected [3, 17], got {}".format(got))
    # Generated ontologies serialise and shrink.
    for fam in ("shiq", "owl2"):
        for i in range(60):
            axs, feats = Generator(7, fam, i).build()
            to_turtle(axs)
            to_fss(axs)
            for A in axs:
                if degenerate(A):
                    failures.append("generator: {} {} produced a degenerate axiom {}".format(fam, i, ax_fss(A)))
                for B in shrink_axiom(A):
                    ax_ttl(B)
    # A feature subset draws only from itself, and the name carries it.
    sub = ["hasSelf", "npa"]
    for i in range(20):
        axs, feats = Generator(7, "owl2", i, sub).build()
        if not feats or any(f not in sub for f in feats):
            failures.append("generator: the subset {} gave the features {} at {}".format(sub, feats, i))
    if (gen_tag("owl2", sub), gen_tag("owl2", FEATURES), gen_tag("shiq", sub)) != ("owl2.hasSelf.npa", "owl2", "shiq"):
        failures.append("gen_tag: a generated name does not say which feature subset made it")
    # An opt-in feature is drawn only when asked for, and then it makes a chain.
    for i in range(40):
        axs, feats = Generator(7, "owl2", i, ["chains"]).build()
        if feats != ["chains"] or not any(A[0] == "chain" for A in axs):
            failures.append("generator: --features chains gave {} with no chain at {}".format(feats, i))
    for i in range(2 * len(FEATURES)):
        _, feats = Generator(7, "owl2", i).build()
        if any(f in OPT_IN for f in feats):
            failures.append("generator: the default round-robin drew {} at {}".format(feats, i))
    # The default draw is byte for byte the one the tool made before the
    # datatype features: the digest is of that tool's output on these cases.
    h = hashlib.sha256()
    for fam in ("owl2", "shiq"):
        for i in range(3 * len(FEATURES)):
            axs, feats = Generator(7, fam, i).build()
            h.update(to_turtle(axs).encode())
            h.update(to_fss(axs).encode())
            h.update(repr(feats).encode())
    if h.hexdigest() != DEFAULT_DRAW_SHA256:
        failures.append("generator: the default draw changed ({})".format(h.hexdigest()))
    # Each datatype feature is drawn only when asked for, is present in what it
    # draws, and renders to a document that declares each data property.
    for f in DT_FEATURES:
        for i in range(40):
            axs, feats = Generator(7, "owl2", i, [f]).build()
            if feats != [f] or not feature_present(f, axs):
                failures.append("generator: --features {} gave {} without it at {}".format(f, feats, i))
                break
            ttl = to_turtle(axs)
            for d in sorted(signature(axs)[2]):
                if "g:{} a owl:DatatypeProperty .".format(d) not in ttl:
                    failures.append("generator: {} at {} uses g:{} undeclared".format(f, i, d))
    # Each key feature is drawn only when asked for, is present in what it
    # draws, and declares each data property it keys on.
    for f in KEY_FEATURES:
        for i in range(40):
            axs, feats = Generator(7, "owl2", i, [f]).build()
            if feats != [f] or not feature_present(f, axs):
                failures.append("generator: --features {} gave {} without it at {}".format(f, feats, i))
                break
            ttl = to_turtle(axs)
            for d in sorted(signature(axs)[2]):
                if "g:{} a owl:DatatypeProperty .".format(d) not in ttl:
                    failures.append("generator: {} at {} uses g:{} undeclared".format(f, i, d))
    # A generated name is a file name and part of a base IRI. A `[` in it made
    # the engine refuse every file of a subset run, which then compared nothing.
    for tag in (gen_tag("owl2", FEATURES), gen_tag("owl2", FEATURES[:6]), gen_tag("owl2", sub),
                gen_tag("owl2", ["key-wide", "key-data", "sameAs", "differentFrom"])):
        if not re.fullmatch(r"[A-Za-z0-9.-]+", tag):
            failures.append("gen_tag: {!r} has a character an IRI or a file name may not carry".format(tag))
    # HermiT is given the engine's inferred declarations only when the engine
    # says its answer assumed them, each once.
    decl = "<http://ex.org/p> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> " \
           "<http://www.w3.org/2002/07/owl#ObjectProperty> ."
    r = {"owl2_dl": {"answer_holds_for": "this_ontology_with_inferred_declarations",
                     "inferred_declarations": [{"triple": decl}, {"triple": decl + " "}, {"because": "no triple"}]}}
    if inferred_declaration_lines(r) != [decl]:
        failures.append("inferred_declaration_lines: {!r} from one declaration".format(inferred_declaration_lines(r)))
    r["owl2_dl"]["answer_holds_for"] = "this_ontology"
    if inferred_declaration_lines(r) or inferred_declaration_lines({}):
        failures.append("inferred_declaration_lines: declarations read from an answer that assumed none")
    if minimise_source({"declared_for_hermit": {"hermit_read": "/d.nt"}}, "/o.ttl") != "/d.nt" or \
            minimise_source({}, "/o.ttl") != "/o.ttl":
        failures.append("minimise_source: a case is not minimised over the document HermiT read")
    return failures


def run_controls(env):
    """Live controls through both real reasoners, then comparator mutations."""
    rows, failures = [], []
    d = pathlib.Path(env.args.work_dir) / "controls"
    d.mkdir(parents=True, exist_ok=True)
    path = d / "control.ttl"
    path.write_text(CONTROL_TTL)
    ours = env.engine([path])
    hq = env.hermit([path])
    if ours["status"] != "ok":
        return rows, ["control: the engine did not answer: {} {}".format(ours["status"], ours.get("detail"))]
    if hq.get("status") != "ok":
        return rows, ["control: HermiT did not answer: {} {}".format(hq.get("status"), hq.get("error"))]
    herm = hermit_view(hq)
    got = case_verdict(compare_query(ours["view"], herm))
    rows.append({"control": "both reasoners on the control ontology", "verdict": got, "expected": "AGREE"})
    if got != "AGREE":
        failures.append("control ontology: {} where both reasoners should agree: {}".format(
            got, compare_query(ours["view"], herm)[:3]))
    if CTL + "D" not in herm["unsat"]:
        failures.append("control ontology: HermiT does not find D unsatisfiable, so the mutations plant nothing")
    for name, mutated, want in mutations(herm):
        got = case_verdict(compare_query(ours["view"], mutated))
        rows.append({"control": name, "verdict": got, "expected": want})
        if got != want:
            failures.append("control `{}`: got {}, planted {}".format(name, got, want))
    return rows, failures


# ---------------------------------------------------------------------------
# Report
# ---------------------------------------------------------------------------

def construct_table(rows):
    """Per construct: cases using it, cases where the engine flagged it, and wrong answers on them."""
    table = collections.OrderedDict()
    for r in rows:
        if r.get("verdict") in (None,) or "constructs" not in r:
            continue
        flags = set((r.get("ours") or {}).get("constructs_not_modelled") or [])
        complete = (r.get("ours") or {}).get("complete")
        names = set(r["constructs"])
        feats = r.get("features") or []
        for f in feats:
            names.add("generated:" + f)
        for c in names:
            label = FLAG_OF.get(c)
            if c.startswith("generated:"):
                label = FEATURE_FLAG.get(c.split(":", 1)[1])
            if label is None and c not in WATCHED and not c.startswith("generated:"):
                continue
            e = table.setdefault(c, {"construct": c, "engine_label": label, "cases": 0, "flagged": 0,
                                     "complete_true": 0, "blocking_cases": 0, "flagged_wrong_cases": 0,
                                     "examples": []})
            e["cases"] += 1
            if label and label in flags:
                e["flagged"] += 1
            if complete is True:
                e["complete_true"] += 1
            if r["verdict"] in BLOCKING:
                e["blocking_cases"] += 1
                if len(e["examples"]) < 3:
                    e["examples"].append(r["name"])
            if any(d["verdict"] == "UNSUPPORTED" and d["ours"] != "UNKNOWN" for d in r.get("diffs") or []):
                e["flagged_wrong_cases"] += 1
    return sorted(table.values(), key=lambda e: (-e["blocking_cases"], e["construct"]))


def timing(rows):
    t = collections.defaultdict(list)
    for r in rows:
        tm = r.get("timing") or {}
        for k, v in tm.items():
            if v is not None:
                t[k].append(v)
    return {k: {"n": len(v), "median": pctl(v, 0.5), "p90": pctl(v, 0.9), "max": max(v), "total": sum(v)}
            for k, v in t.items()}


def asked_a_question(row):
    """Whether both reasoners answered at least one question about the case. A
    case one side could not read (PARSE_DIFFERS) compared nothing, so a corpus
    of them measured nothing."""
    if row.get("questions"):
        return True
    return any(g.get("ours") not in (None, "NOT_ASKED") for g in row.get("goals") or [])


def write_report(args, meta, controls, corpora, repros):
    out = pathlib.Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    summary = {}
    for cname, rows in corpora.items():
        diff_counts = collections.Counter(d["verdict"] for r in rows for d in r.get("diffs") or [])
        how = collections.Counter(
            "{} ({})".format(d["verdict"], "abstained" if d["ours"] == "UNKNOWN" else "answered wrongly")
            for r in rows for d in r.get("diffs") or [] if d["verdict"] in ("UNSUPPORTED", "OUTSIDE_DL", "TIMEOUT"))
        flagged_wrong_cases = sum(1 for r in rows if any(
            d["verdict"] in ("UNSUPPORTED", "OUTSIDE_DL", "TIMEOUT") and d["ours"] != "UNKNOWN"
            for d in r.get("diffs") or []))
        summary[cname] = {
            "cases": len(rows),
            "case_verdicts": dict(collections.Counter(r["verdict"] for r in rows)),
            "difference_verdicts": dict(diff_counts),
            "flagged_differences_by_kind": dict(how),
            "cases_with_a_flagged_wrong_answer": flagged_wrong_cases,
            "questions_compared": sum(r.get("questions") or 0 for r in rows),
            "hermit_given_inferred_declarations": sum(
                1 for r in rows if (r.get("declared_for_hermit") or {}).get("hermit_read")),
            "inferred_declarations_not_given": sum(
                1 for r in rows if "conversion_failed" in (r.get("declared_for_hermit") or {})),
            "timing": timing(rows),
            "constructs": construct_table(rows),
        }
    dedup = collections.OrderedDict()
    for rp in repros:
        key = (rp["verdict"], rp.get("canonical") or rp.get("error") or rp["case"])
        dedup.setdefault(key, []).append(rp)
    report = {"meta": meta, "controls": controls, "summary": summary,
              "repros": repros,
              "distinct_repros": [{"verdict": k[0], "count": len(v), "cases": [x["case"] for x in v],
                                   "first": v[0]} for k, v in dedup.items()],
              "cases": {c: [{k: v for k, v in r.items() if k not in ("ast",)} for r in rows]
                        for c, rows in corpora.items()}}
    (out / "report.json").write_text(json.dumps(report, indent=1, default=sorted))
    (out / "report.md").write_text(markdown(report))
    return report


def markdown(rep):
    L = []
    m = rep["meta"]
    L.append("# OWL 2 DL differential: engine against HermiT\n")
    L.append("Engine `{}` (sha256 `{}`), git `{}`. HermiT {} on OWL API {}, {}. Run {}.\n".format(
        m["engine"], m["engine_sha256"][:16], m["git_head"], m["hermit"], m["owlapi"], m["java"], m["started"]))
    if m.get("w3c"):
        w = m["w3c"]
        L.append("W3C tests: `{}` (sha256 `{}`), from {}. {} selected; excluded: {}.\n".format(
            w["path"], w["sha256"][:16], W3C_URL, w["selected"], dict(w["excluded"])))
    L.append("## Verdicts\n")
    L.append("| corpus | cases | case verdicts | difference verdicts |")
    L.append("|---|---|---|---|")
    for c, s in rep["summary"].items():
        L.append("| {} | {} | {} | {} |".format(c, s["cases"], ", ".join("{} {}".format(k, v) for k, v in
                                                                         sorted(s["case_verdicts"].items())),
                                             ", ".join("{} {}".format(k, v) for k, v in
                                                       sorted(s["difference_verdicts"].items())) or "none"))
    L.append("")
    L.append("Flagged differences (not blocking), by whether we abstained or answered wrongly under the flag:\n")
    for c, s in rep["summary"].items():
        if s["flagged_differences_by_kind"]:
            L.append("- {}: {}; {} case(s) with at least one wrong answer under a flag".format(
                c, ", ".join("{} {}".format(k, v) for k, v in sorted(s["flagged_differences_by_kind"].items())),
                s["cases_with_a_flagged_wrong_answer"]))
    L.append("")
    given = [(c, s["hermit_given_inferred_declarations"], s["inferred_declarations_not_given"])
             for c, s in rep["summary"].items()
             if s.get("hermit_given_inferred_declarations") or s.get("inferred_declarations_not_given")]
    if given:
        L.append("Cases outside OWL 2 DL for a missing declaration, where the engine answered with declarations "
                 "it inferred from use and HermiT was given the same document with those declarations:\n")
        for c, n, failed in given:
            L.append("- {}: {} case(s){}".format(c, n, "; the conversion failed on {}, so HermiT read the bare "
                                                    "file".format(failed) if failed else ""))
        L.append("")
    L.append("## Every case with a blocking wrong answer\n")
    for c, rows in rep["cases"].items():
        bad = [r for r in rows if r["verdict"] in BLOCKING]
        if not bad:
            continue
        L.append("### {} ({} case(s))\n".format(c, len(bad)))
        for r in bad:
            ds = [d for d in r["diffs"] if d["verdict"] in BLOCKING]
            L.append("- `{}`{}: {} wrong answer(s); our `complete` {}; e.g. {}".format(
                r["name"], " [{}]".format(", ".join(r["features"])) if r.get("features") else "", len(ds),
                ds[0].get("complete"), "; ".join("{} on {}: ours {}, HermiT {}".format(
                    d["verdict"], d["question"], d["ours"], d["hermit"]) for d in ds[:2])))
        L.append("")
    L.append("## Wrong answers, minimised\n")
    for d in rep["distinct_repros"]:
        f = d["first"]
        L.append("### {} on `{}` ({} case(s))\n".format(d["verdict"], f["question"], d["count"]))
        L.append("First case `{}`; ours {}, HermiT {}, our `complete` {}, flags {}.".format(
            f["case"], f["ours"], f["hermit"], f["complete"], f["flags"] or "none"))
        if f.get("error"):
            L.append("\nNot minimised: {}\n".format(f["error"]))
            continue
        fin = f.get("final") or {}
        L.append("{} after {} evaluations; on the {} ontology ours says {}, HermiT {} (ours: {}).".format(
            "Checked" if f.get("note") else "Minimised", f.get("evaluations"),
            "unminimised" if f.get("note") else "minimised", fin.get("ours_answer"), fin.get("hermit_answer"),
            json.dumps({k: v for k, v in (fin.get("ours") or {}).items()
                        if k in ("consistent", "complete", "unsatisfiable", "constructs_not_modelled",
                                 "budget_exhausted_in")})))
        if f.get("note"):
            L.append("Not minimised: {}.".format(f["note"]))
        if f.get("reduction_axioms"):
            L.append("Reduction axioms added to the premise: `{}`.".format("; ".join(f["reduction_axioms"])))
        L.append("\n```\n{}\n```\n".format(f.get("fss", "")))
        if d["count"] > 1:
            L.append("Also: {}\n".format(", ".join(d["cases"][1:12]) + (" ..." if d["count"] > 12 else "")))
    L.append("## Constructs\n")
    for c, s in rep["summary"].items():
        if not s["constructs"]:
            continue
        L.append("### {}\n".format(c))
        L.append("| construct | engine flag | cases | flagged | `complete: true` | cases with a blocking wrong answer | cases with a flagged wrong answer |")
        L.append("|---|---|---|---|---|---|---|")
        for e in s["constructs"]:
            L.append("| {} | {} | {} | {} | {} | {} | {} |".format(e["construct"], e["engine_label"] or "(none)",
                                                               e["cases"], e["flagged"], e["complete_true"],
                                                               e["blocking_cases"], e["flagged_wrong_cases"]))
        L.append("")
    L.append("## Timing (ms)\n")
    L.append("| corpus | measure | n | median | p90 | max | total |")
    L.append("|---|---|---|---|---|---|---|")
    for c, s in rep["summary"].items():
        for k, t in sorted(s["timing"].items()):
            L.append("| {} | {} | {} | {} | {} | {} | {} |".format(c, k, t["n"], t["median"], t["p90"], t["max"],
                                                               t["total"]))
    L.append("")
    L.append("## Cases that were not compared\n")
    for c, rows in rep["cases"].items():
        nc = [r for r in rows if r["verdict"] in ("NOT_COMPARED", "OUTSIDE_DL", "TIMEOUT", "PARSE_DIFFERS")]
        if not nc:
            continue
        L.append("### {} ({})\n".format(c, len(nc)))
        for r in nc[:400]:
            L.append("- {} `{}`: {}".format(r["verdict"], r["name"], str(r.get("detail"))[:300]))
        L.append("")
    return "\n".join(L) + "\n"


# ---------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------

def java_cp(classes, lib):
    return "{}{}{}".format(classes, os.pathsep, os.path.join(lib, "*"))


def build_java(java, lib, classes):
    javac = shutil.which("javac")
    real = os.path.realpath(shutil.which(java) or java)
    cand = os.path.join(os.path.dirname(real), "javac")
    if os.path.exists(cand):
        javac = cand
    if not javac:
        return "no javac on PATH"
    if not os.path.isdir(lib) or not any(n.lower().startswith("hermit") for n in os.listdir(lib)):
        return "no HermiT jar in {} (run benchmark/reasoner/setup_jars.sh)".format(lib)
    os.makedirs(classes, exist_ok=True)
    src = BENCH / "DlOracle.java"
    cls = pathlib.Path(classes) / "DlOracle.class"
    if not cls.exists() or cls.stat().st_mtime < src.stat().st_mtime:
        r = subprocess.run([javac, "-nowarn", "-cp", os.path.join(lib, "*"), "-d", classes, str(src)],
                           capture_output=True, text=True)
        if r.returncode != 0:
            return "javac failed: " + r.stderr[-1500:]
    return None


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--selftest", action="store_true", help="comparator checks only, no Java and no engine")
    p.add_argument("--w3c", help="path to the W3C OWL 2 test export all.rdf")
    p.add_argument("--repo", action="store_true", help="every RDF document the repository tracks")
    p.add_argument("--gen-shiq", type=int, default=0, metavar="N")
    p.add_argument("--gen-owl2", type=int, default=0, metavar="N")
    p.add_argument("--features", default="", metavar="NAMES",
                   help="comma-separated subset of FEATURES for --gen-owl2 (default: all, round-robin), "
                        "or of OPT_IN (chains, the dt-* features, key-wide and key-data), which the default never draws")
    p.add_argument("--seed", type=int, default=1)
    p.add_argument("--engine", default=DEFAULT_BIN)
    p.add_argument("--java", default="java")
    p.add_argument("--java-lib", default=DEFAULT_LIB)
    p.add_argument("--work-dir", default=str(BENCH / "results" / "dl_differential" / "work"))
    p.add_argument("--out", default=None, help="report directory (default: a timestamped one under results/)")
    p.add_argument("--jobs", type=int, default=max(1, min(8, (os.cpu_count() or 2) // 2)))
    p.add_argument("--engine-cap", type=float, default=300.0, help="wall-clock cap per engine process, seconds")
    p.add_argument("--phase-timeout-ms", type=int, default=None,
                   help="passed to `reason`; default: the engine's own (10000)")
    p.add_argument("--classify-timeout-ms", type=int, default=None,
                   help="passed to `reason`; default: the engine's own (180000)")
    p.add_argument("--hermit-timeout-ms", type=int, default=60000)
    p.add_argument("--max-bytes", type=int, default=8 * 1024 * 1024)
    p.add_argument("--limit", type=int, default=None, help="at most N cases per corpus (for a quick look)")
    p.add_argument("--only", default="", metavar="NAMES",
                   help="comma-separated case names to run alone: a W3C test id, a repository path, or a "
                        "generated name such as shiq-1-334 (with the same --seed and a large enough --gen-*)")
    p.add_argument("--minimise", choices=("blocking", "all", "none"), default="blocking")
    p.add_argument("--max-evals", type=int, default=400, help="reasoner pairs per minimisation")
    p.add_argument("--minimise-phase-timeout-ms", type=int, default=3000,
                   help="engine phase budget for minimisation candidates only")
    args = p.parse_args(argv)
    only = {s.strip() for s in args.only.split(",") if s.strip()}
    args.feature_list = [s.strip() for s in args.features.split(",") if s.strip()]
    unknown = [f for f in args.feature_list if f not in FEATURES + OPT_IN]
    if unknown:
        print("unknown feature(s) {}; FEATURES: {}; OPT_IN: {}".format(
            ", ".join(unknown), ", ".join(FEATURES), ", ".join(OPT_IN)))
        return 2

    failures = comparator_checks()
    for f in failures:
        print("SELFTEST BAD " + f, flush=True)
    if args.selftest:
        print("selftest: {} failure(s)".format(len(failures)))
        return NOT_MEASURED if failures else GREEN
    if failures:
        return NOT_MEASURED
    if not (args.w3c or args.repo or args.gen_shiq or args.gen_owl2):
        print("NOT MEASURED: no corpus given (--w3c, --repo, --gen-shiq, --gen-owl2)")
        return NOT_MEASURED
    if not os.path.exists(args.engine):
        print("NOT MEASURED: no engine at {} (cargo build --release)".format(args.engine))
        return NOT_MEASURED
    started = time.strftime("%Y-%m-%dT%H:%M:%S")
    args.out = args.out or str(BENCH / "results" / "dl_differential" / time.strftime("%Y%m%d-%H%M%S"))
    classes = os.path.join(args.work_dir, "java")
    err = build_java(args.java, args.java_lib, classes)
    if err:
        print("NOT MEASURED: " + err)
        return NOT_MEASURED
    env = Env(args, java_cp(classes, args.java_lib))
    jv = subprocess.run([args.java, "-version"], capture_output=True, text=True).stderr.splitlines()
    libs = sorted(os.listdir(args.java_lib))
    head = subprocess.run(["git", "-C", str(ROOT), "rev-parse", "--short", "HEAD"], capture_output=True,
                          text=True).stdout.strip()
    meta = {"started": started, "engine": args.engine, "engine_sha256": sha256(args.engine), "git_head": head,
            "java": jv[0] if jv else "?", "jars": libs,
            "hermit": next((n[len("HermiT-"):-4] for n in libs if n.startswith("HermiT-")), "?"),
            "owlapi": next((re.sub(r"^owlapi-[a-z]*-?", "", n)[:-4] for n in libs if n.startswith("owlapi")), "?"),
            "seed": args.seed, "phase_timeout_ms": args.phase_timeout_ms,
            "classify_timeout_ms": args.classify_timeout_ms, "hermit_timeout_ms": args.hermit_timeout_ms,
            "platform": platform.platform(), "argv": sys.argv[1:]}

    try:
        controls, cfail = run_controls(env)
        for c in controls:
            print("CONTROL {} {:<40} {}".format("ok " if c["verdict"] == c["expected"] else "BAD",
                                                c["control"], c["verdict"]), flush=True)
        if cfail:
            for f in cfail:
                print("CONTROL FAILED: " + f)
            return NOT_MEASURED

        jobs = []
        if args.w3c:
            tests, excluded = w3c_select(args.w3c)
            got = sha256(args.w3c)
            meta["w3c"] = {"path": args.w3c, "sha256": got, "url": W3C_URL, "selected": len(tests),
                           "excluded": dict(excluded), "expected_sha256": W3C_SHA256,
                           "by_status": dict(collections.Counter(s for t in tests for s in t["status"])),
                           "by_type": dict(collections.Counter(x for t in tests for x in t["types"]))}
            if got != W3C_SHA256:
                print("NOTE: {} is not the archived export this tool was measured on (sha256 {})".format(
                    args.w3c, got))
            if only:
                tests = [t for t in tests if t["id"] in only]
            jobs += [("w3c", (lambda t=t: w3c_case(env, t))) for t in tests[:args.limit]]
        if args.repo:
            files = repo_files()
            if only:
                files = [f for f in files if str(f.relative_to(ROOT)) in only]
            jobs += [("repo", (lambda f=f: repo_case(env, f))) for f in files[:args.limit]]
        for fam, n in (("shiq", args.gen_shiq), ("owl2", args.gen_owl2)):
            tag = gen_tag(fam, args.feature_list)
            idx = [i for i in range(n) if not only or "{}-{}-{}".format(tag, args.seed, i) in only]
            jobs += [("gen-" + fam, (lambda fam=fam, i=i: gen_case(env, fam, i))) for i in idx]
        if only and not jobs:
            print("NOT MEASURED: --only matched no case")
            return NOT_MEASURED

        corpora = collections.OrderedDict()
        t0 = time.monotonic()
        done = 0
        with concurrent.futures.ThreadPoolExecutor(max_workers=args.jobs) as pool:
            futs = {pool.submit(fn): cname for cname, fn in jobs}
            for fut in concurrent.futures.as_completed(futs):
                cname = futs[fut]
                try:
                    rows = fut.result()
                except Exception as exc:
                    rows = [{"corpus": cname, "name": "?", "verdict": "NOT_COMPARED", "diffs": [],
                             "detail": "driver error: {}: {}".format(type(exc).__name__, exc)}]
                for r in rows:
                    corpora.setdefault(r.get("corpus", cname), []).append(r)
                    done += 1
                    if r["verdict"] not in ("AGREE",) or done % 250 == 0:
                        print("{:<15} {:<14} {}  {}".format(r["verdict"], r.get("corpus", cname), r["name"],
                                                            str(r.get("detail"))[:160]), flush=True)
        meta["corpus_seconds"] = round(time.monotonic() - t0, 1)
        for c in corpora:
            corpora[c].sort(key=lambda r: r["name"])

        repros = []
        t1 = time.monotonic()
        to_min = [r for rows in corpora.values() for r in rows if representatives(r.get("diffs") or [], args.minimise)]
        print("minimising {} case(s)".format(len(to_min)), flush=True)
        with concurrent.futures.ThreadPoolExecutor(max_workers=args.jobs) as pool:
            for recs in pool.map(lambda r: minimise_case(env, r), to_min):
                repros += recs
        meta["minimise_seconds"] = round(time.monotonic() - t1, 1)

        split = [(r["name"], r["oracle_split"]) for rows in corpora.values() for r in rows if r.get("oracle_split")]
        meta["oracle_split"] = split
        report = write_report(args, meta, controls, corpora, repros)
    finally:
        env.close()

    print("\nreport: {}/report.md".format(args.out))
    for c, s in report["summary"].items():
        print("{:<10} {:>6} cases  {}".format(c, s["cases"], ", ".join(
            "{} {}".format(k, v) for k, v in sorted(s["case_verdicts"].items()))))
    blocking = sum(1 for rows in corpora.values() for r in rows if r["verdict"] in BLOCKING)
    unmeasured = [c for c, rows in corpora.items() if not any(asked_a_question(r) for r in rows)]
    if split:
        print("NOT MEASURED: HermiT's direct and reduced entailment answers differ on {}".format(split[:5]))
        return NOT_MEASURED
    if unmeasured:
        print("NOT MEASURED: no question was compared in {}".format(", ".join(unmeasured)))
        return NOT_MEASURED
    if blocking:
        print("RED: {} case(s) with a wrong answer our output did not flag".format(blocking))
        return RED
    print("GREEN")
    return GREEN


if __name__ == "__main__":
    sys.exit(main())
