"""The standard-library replay, held to the Lean checker's answers.

`replay.py` is a second implementation of a check that is proved sound elsewhere,
so the only thing that makes it worth running is agreement with the original. The
last class here runs `oo-horn` and the replay over the same bytes and compares
EXIT CODES, because 1 and 2 mean different things and are never folded together.
"""

import hashlib
import json
import random
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import pytest

from open_ontologies_lite import OntologyEngine
from open_ontologies_lite.horn import replay
from open_ontologies_lite.horn.certify import CheckerUnavailable, find_checker
from open_ontologies_lite.horn.reason import run_horn
from open_ontologies_lite.horn.replay import ReplayUnreadable, replay_certificate
from open_ontologies_lite.horn.rules import (
    AtomPat,
    RulePattern,
    builtin_rules,
    builtin_rules_bytes,
)

REPO = Path(__file__).resolve().parents[2]
NAMES = ("rules.tsv", "asserted.tsv", "horn.tsv")
TYPE = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>"
ONT = """
@prefix ex: <http://ex.org/> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
ex:A rdfs:subClassOf ex:B . ex:B rdfs:subClassOf ex:C .
ex:a a ex:A . ex:acme a ex:Supplier .
ex:knows a owl:SymmetricProperty . ex:a ex:knows ex:b .
"""
USER_RULE = RulePattern(
    "every-supplier-is-compliant",
    (AtomPat("?x", TYPE, "<http://ex.org/Supplier>"),),
    AtomPat("?x", TYPE, "<http://ex.org/Compliant>"),
)


def certificate(directory, rules=None):
    engine = OntologyEngine()
    engine.load(ONT, "turtle")
    kwargs = {} if rules is None else {"rules": rules}
    run_horn(engine.store, certificate_dir=directory, **kwargs)
    return directory


def exit_code(directory):
    try:
        return 0 if replay_certificate(directory)["ok"] else 1
    except ReplayUnreadable:
        return 2


def test_the_pinned_digest_is_the_built_in_table():
    digest = hashlib.sha256(builtin_rules_bytes()).hexdigest()
    assert replay.BUILTIN_RULES_SHA256 == digest


def test_a_certificate_this_package_wrote_replays(tmp_path):
    report = replay_certificate(certificate(tmp_path))
    assert report["ok"] and report["steps"] > 0
    assert report["builtin_table"] is True
    assert {"rdfs9", "rdfs11", "prp-symp"} <= set(report["rules_cited"])


def test_a_user_rule_is_never_reported_as_built_in(tmp_path):
    rules = [*builtin_rules(), USER_RULE]
    report = replay_certificate(certificate(tmp_path, rules))
    assert report["ok"]
    assert report["builtin_table"] is False
    assert USER_RULE.name in report["rules_cited"]


def test_a_changed_conclusion_is_reported_with_its_line_and_rule(tmp_path):
    horn = certificate(tmp_path) / "horn.tsv"
    lines = horn.read_text("utf-8").split("\n")
    fields = lines[1].split("\t")
    fields[2 + 2 * int(fields[1])] = "<http://ex.org/forged>"
    lines[1] = "\t".join(fields)
    horn.write_bytes("\n".join(lines).encode("utf-8"))
    report = replay_certificate(tmp_path)
    assert (report["ok"], report["failed_line"]) == (False, 2)
    assert report["failed_rule"] == builtin_rules()[int(fields[0])].name
    assert "conclusion" in report["reason"]


def test_two_steps_that_support_each_other_are_rejected(tmp_path):
    sub = "<http://www.w3.org/2000/01/rdf-schema#subClassOf>"

    def rdfs11(a, b, c):
        index = [r.name for r in builtin_rules()].index("rdfs11")
        binds = ["3", "a", a, "b", b, "c", c]
        return "\t".join([str(index), *binds, a, sub, c, a, sub, b, b, sub, c])

    (tmp_path / "rules.tsv").write_bytes(builtin_rules_bytes())
    (tmp_path / "asserted.tsv").write_text(f"<x:c>\t{sub}\t<x:d>\n", "utf-8")
    steps = [rdfs11("<x:d>", "<x:c>", "<x:d>"), rdfs11("<x:d>", "<x:d>", "<x:c>")]
    (tmp_path / "horn.tsv").write_text("\n".join(steps) + "\n", "utf-8")
    report = replay_certificate(tmp_path)
    assert (report["ok"], report["failed_line"]) == (False, 1)


def test_the_expected_digest_catches_a_graph_replaced_with_its_steps(tmp_path):
    original = replay_certificate(certificate(tmp_path))["asserted_sha256"]
    with (tmp_path / "asserted.tsv").open("ab") as handle:
        handle.write(b"<x:s>\t<x:p>\t<x:o>\n")
    assert replay_certificate(tmp_path)["ok"]
    report = replay_certificate(tmp_path, asserted_sha256=original)
    assert (report["ok"], report["failed_file"]) == (False, "asserted.tsv")


@pytest.mark.parametrize("name", NAMES)
def test_a_missing_file_is_unreadable_and_not_rejected(tmp_path, name):
    (certificate(tmp_path) / name).unlink()
    with pytest.raises(ReplayUnreadable, match=name):
        replay_certificate(tmp_path)


def test_the_file_runs_alone(tmp_path):
    """Copied elsewhere and run isolated, with no site-packages to import from."""
    script = tmp_path / "copied.py"
    shutil.copy(replay.__file__, script)
    cert = certificate(tmp_path / "cert")

    def run(*extra):
        command = [sys.executable, "-I", "-S", str(script), str(cert), *extra]
        done = subprocess.run(command, capture_output=True, text=True)
        return done.returncode, json.loads(done.stdout)

    code, report = run()
    assert code == 0 and report["builtin_table"] is True
    assert run("--asserted-sha256", "0" * 64)[0] == 1
    (cert / "horn.tsv").unlink()
    assert run()[0] == 2


# ── against the Lean checker ─────────────────────────────────────────────


def committed_certificates():
    """(rules, asserted, horn) for every certificate committed for the kernels."""
    horn = REPO / "tests/fixtures/horn"
    differential = REPO / "isabelle/fixtures-differential"
    if not horn.is_dir() or not differential.is_dir():
        pytest.skip("the certificate fixtures are absent, so this is not a checkout")
    table, graph = horn / "builtin_rules.tsv", horn / "asserted.tsv"
    found = [(table, graph, c) for c in sorted(horn.glob("bad_*.tsv"))]
    found.append((table, graph, horn / "good.tsv"))
    for cert in sorted(differential.glob("*_cert.tsv")):
        # `varname_bound_cert` and `varname_unbound_cert` share `varname_rules`.
        stem = cert.name.removesuffix("_cert.tsv")
        if not (differential / f"{stem}_rules.tsv").is_file():
            stem = stem.rsplit("_", 1)[0]
        found.append(
            (
                differential / f"{stem}_rules.tsv",
                differential / f"{stem}_asserted.tsv",
                cert,
            )
        )
    return found


def mutate(files, rng):
    """Change one line of one file: edit, drop, duplicate, swap or renumber."""
    files = list(files)
    which = rng.choice((0, 1, 2, 2, 2))
    lines = files[which].decode("utf-8").split("\n")
    i = rng.randrange(len(lines))
    kind = rng.randrange(5)
    if kind == 0:
        lines.insert(i, lines[i])
    elif kind == 1:
        del lines[i]
    elif kind == 2:
        j = rng.randrange(len(lines))
        lines[i], lines[j] = lines[j], lines[i]
    else:
        fields = lines[i].split("\t")
        k = rng.randrange(len(fields))
        pool = [f for line in lines for f in line.split("\t")]
        pool += ["", "?", "?x", "x", "0", "1", "2", "-1", "+1", "007", "1_0", " 1", "²"]
        if kind == 3:
            fields[k] = rng.choice(pool)
        else:
            del fields[k]
        lines[i] = "\t".join(fields)
    files[which] = "\n".join(lines).encode("utf-8")
    return files


@pytest.fixture(scope="module")
def checker():
    try:
        return find_checker()
    except CheckerUnavailable as exc:
        pytest.skip(str(exc))


class TestAgainstTheLeanChecker:
    def compare(self, checker, cases, root):
        """Both exit codes per case. The process starts are the cost, so overlap."""

        def one(numbered):
            number, files = numbered
            directory = root / str(number)
            directory.mkdir()
            for name, data in zip(NAMES, files):
                (directory / name).write_bytes(data)
            command = [str(checker), "check", *(str(directory / n) for n in NAMES)]
            lean = subprocess.run(command, capture_output=True).returncode
            return lean, exit_code(directory)

        with ThreadPoolExecutor(4) as pool:
            return list(pool.map(one, enumerate(cases)))

    def test_every_committed_certificate_gets_the_same_exit_code(
        self, checker, tmp_path
    ):
        paths = committed_certificates()
        codes = self.compare(
            checker, [[p.read_bytes() for p in c] for c in paths], tmp_path
        )
        wrong = [(c[2].name, code) for c, code in zip(paths, codes) if len(set(code)) > 1]
        assert wrong == []
        # Agreement on one answer only would prove nothing.
        assert {lean for lean, _ in codes} == {0, 1, 2}

    def test_mutated_certificates_get_the_same_exit_code(self, checker, tmp_path):
        rng = random.Random(374)
        written = certificate(tmp_path / "written")
        bases = [[p.read_bytes() for p in c] for c in committed_certificates()]
        bases += [[(written / n).read_bytes() for n in NAMES]] * len(bases)
        cases = [mutate(rng.choice(bases), rng) for _ in range(400)]
        codes = self.compare(checker, cases, tmp_path)
        wrong = [(i, code) for i, code in enumerate(codes) if len(set(code)) > 1]
        assert wrong == []
        assert {lean for lean, _ in codes} == {0, 1, 2}
