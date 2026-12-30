"""Replay a Horn certificate with nothing but the Python standard library.

This file imports nothing from this package, so it can be copied out of it and
run alone by someone who trusts neither the package nor its dependencies:

    python replay.py CERTIFICATE_DIR [--asserted-sha256 HEX]

It exits 0 when every step replays, 1 when one does not and 2 when a file cannot
be read, which are the exit codes of `oo-horn`.

# What a replay is worth

It applies the check that `checkHornStep` in `lean/OOCert/Horn.lean` applies, and
it carries no proof. `oo-horn` is proved sound and this is not, so a report says
that the steps replay and never that a conclusion is entailed; that word is the
Lean checker's to use. `tests/test_horn_replay.py` compares the two on every
committed certificate and on mutations of them.

`builtin_table` says whether `rules.tsv` is the built-in table byte for byte. If
it is false, the rules are assumptions of whoever wrote them, and a replay says
nothing about whether they are true.

`asserted_sha256` identifies the graph that was replayed. A forger can replace
the graph and the steps together, so compare the digest with one that did not
come with the certificate.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import sys
from pathlib import Path
from typing import NamedTuple

Triple = tuple[str, str, str]

# SHA-256 of tables/builtin_rules.tsv. Written out because this file has to work
# without the table beside it; the test suite fails if the two differ.
BUILTIN_RULES_SHA256 = "1e3a0ca757bfe5146049d16ea15fa2736aef7be40625697193f31c5bb9b600e7"


class ReplayUnreadable(ValueError):
    """A certificate file is missing or cannot be parsed. Not a rejection."""


class _Rule(NamedTuple):
    name: str
    body: tuple[Triple, ...]
    head: Triple


class _Step(NamedTuple):
    line: int
    rule: int
    binds: list[tuple[str, str]]
    conclusion: Triple
    premises: tuple[Triple, ...]


def replay_certificate(
    certificate_dir: str | Path, *, asserted_sha256: str | None = None
) -> dict:
    """Replay the certificate in ``certificate_dir`` and report on it.

    ``ok`` is true when every step replays. When it is false, ``failed_file``,
    ``failed_line``, ``failed_rule`` and ``reason`` say where and why. Pass
    ``asserted_sha256`` to also require that ``asserted.tsv`` has that digest.

    Raises ``ReplayUnreadable`` when a file is missing or malformed.
    """
    directory = Path(certificate_dir)
    rules_raw, asserted_raw, horn_raw = (
        _read(directory, name) for name in ("rules.tsv", "asserted.tsv", "horn.tsv")
    )
    rules = _parse_rules(rules_raw)
    known = {
        _triples(fields, "asserted.tsv", line, 1)[0]
        for line, fields in _rows(asserted_raw, "asserted.tsv")
    }
    steps = _parse_steps(horn_raw)
    digest = hashlib.sha256(asserted_raw).hexdigest()
    report = {
        "ok": True,
        "asserted": len(known),
        "steps": len(steps),
        "rules_cited": [],
        "builtin_table": hashlib.sha256(rules_raw).hexdigest() == BUILTIN_RULES_SHA256,
        "asserted_sha256": digest,
    }

    def rejected(file: str, reason: str, line=None, rule=None) -> dict:
        return {
            **report,
            "ok": False,
            "failed_file": file,
            "failed_line": line,
            "failed_rule": rule,
            "reason": reason,
        }

    if asserted_sha256 is not None and asserted_sha256.strip().lower() != digest:
        return rejected("asserted.tsv", "the digest is not the expected one")

    # A conclusion is known only after its own step has been checked. Adding it
    # any earlier would let a step, or a cycle of them, support itself.
    cited: dict[str, None] = {}
    for step in steps:
        if step.rule >= len(rules):
            return rejected("horn.tsv", "the rule is not in rules.tsv", step.line)
        rule = rules[step.rule]
        problem = _problem(step, rule, known)
        if problem:
            return rejected("horn.tsv", problem, step.line, rule.name)
        known.add(step.conclusion)
        cited[rule.name] = None
    return {**report, "rules_cited": list(cited)}


def _problem(step: _Step, rule: _Rule, known: set[Triple]) -> str | None:
    """Why the step does not follow from the rule, or None if it does."""
    env = dict(step.binds)
    if len(env) != len(step.binds):
        return "a variable is bound twice"
    needed = {t[1:] for atom in (*rule.body, rule.head) for t in atom if t[:1] == "?"}
    unbound = sorted(needed - env.keys())
    if unbound:
        return "unbound variables: " + ", ".join(unbound)

    def inst(atom: Triple) -> Triple:
        s, p, o = (env[t[1:]] if t[:1] == "?" else t for t in atom)
        return s, p, o

    if step.premises != tuple(inst(atom) for atom in rule.body):
        return "the premises are not the rule body under these bindings"
    for premise in step.premises:
        if premise not in known:
            return "premise neither asserted nor derived earlier: " + " ".join(premise)
    if step.conclusion != inst(rule.head):
        return "the conclusion is not the rule head under these bindings"
    return None


def _read(directory: Path, name: str) -> bytes:
    try:
        return (directory / name).read_bytes()
    except OSError as exc:
        raise ReplayUnreadable(f"cannot read {name}: {exc.strerror}") from exc


def _rows(raw: bytes, name: str) -> list[tuple[int, list[str]]]:
    """Numbered lines, split on LF and tab alone, as the Lean parser does."""
    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError as exc:
        raise ReplayUnreadable(f"{name} is not UTF-8") from exc
    return [(n, ln.split("\t")) for n, ln in enumerate(text.split("\n"), 1) if ln]


def _triples(
    fields: list[str], name: str, line: int, count: int | None = None
) -> tuple[Triple, ...]:
    if len(fields) % 3 or (count is not None and len(fields) != 3 * count):
        raise ReplayUnreadable(f"{name} line {line}: wrong number of fields")
    return tuple(
        (fields[i], fields[i + 1], fields[i + 2]) for i in range(0, len(fields), 3)
    )


def _number(fields: list[str], index: int, name: str, line: int) -> int:
    text = fields[index] if index < len(fields) else ""
    if not (text.isascii() and text.isdigit()):
        raise ReplayUnreadable(f"{name} line {line}: field {index + 1} is not a number")
    # Python refuses to convert very long digit strings. Any number this long is
    # past the end of every table, so its exact value does not matter.
    digits = text.lstrip("0") or "0"
    return int(digits) if len(digits) <= 18 else 10**18


def _parse_rules(raw: bytes) -> list[_Rule]:
    name, rules = "rules.tsv", []
    for line, fields in _rows(raw, name):
        body = _number(fields, 1, name, line)
        atoms = _triples(fields[2:], name, line, body + 1)
        rules.append(_Rule(fields[0], atoms[:-1], atoms[-1]))
    return rules


def _parse_steps(raw: bytes) -> list[_Step]:
    name, steps = "horn.tsv", []
    for line, fields in _rows(raw, name):
        rule = _number(fields, 0, name, line)
        end = 2 + 2 * _number(fields, 1, name, line)
        atoms = _triples(fields[end:], name, line)
        if not atoms:
            raise ReplayUnreadable(f"{name} line {line}: no conclusion")
        binds = list(zip(fields[2:end:2], fields[3:end:2]))
        steps.append(_Step(line, rule, binds, atoms[0], atoms[1:]))
    return steps


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Replay a Horn certificate.")
    parser.add_argument("certificate_dir", type=Path)
    parser.add_argument(
        "--asserted-sha256",
        metavar="HEX",
        help="digest asserted.tsv must have, from a source other than the certificate",
    )
    args = parser.parse_args(argv)
    try:
        report = replay_certificate(
            args.certificate_dir, asserted_sha256=args.asserted_sha256
        )
    except ReplayUnreadable as exc:
        print(json.dumps({"ok": False, "unreadable": str(exc)}))
        return 2
    print(json.dumps(report, indent=2))
    return 0 if report["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
