#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Fabio Rovai
# SPDX-License-Identifier: MIT
"""Does a model pick the right tool from its description?

Each case in cases.json is one request in a person's words and the tools that
are a right first call for it. The model gets the server's real tool list and
the request. Its first tool call is scored. No tool is ever run.

    # 1. Save the tool list a build advertises (no model and no API key needed)
    python3 run_tool_choice.py export --binary ../../target/debug/open-ontologies --out after.json

    # 2. Score a model on it (needs `pip install anthropic` and an API key)
    python3 run_tool_choice.py run --tools after.json --model MODEL_ID --out after-results.json

    # 3. Compare two runs, such as before and after a rewrite
    python3 run_tool_choice.py compare before-results.json after-results.json

`export --profile alignment` saves one tool profile instead of the full list.
"""

import argparse
import json
import pathlib
import subprocess
import sys
import tempfile
from collections import Counter

HERE = pathlib.Path(__file__).resolve().parent
SYSTEM = (
    "You help people work with an ontology through the tools you are given. "
    "Call the one tool that is the right first step for the request. "
    "If an argument is not stated, or a tool needs the text of a file you "
    "cannot see, use a sensible placeholder."
)


def load_cases(path=HERE / "cases.json"):
    return json.loads(pathlib.Path(path).read_text(encoding="utf-8"))["cases"]


def export_tools(binary, profile=None):
    """Ask a server for its tool list over stdio, the way a client does."""
    messages = [
        {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "tool-choice", "version": "1"}}},
        {"jsonrpc": "2.0", "method": "notifications/initialized"},
        {"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}},
    ]
    with tempfile.TemporaryDirectory() as data_dir:
        command = [str(binary), "--data-dir", data_dir, "serve"]
        if profile:
            command += ["--tool-profile", profile]
        server = subprocess.Popen(
            command, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL, text=True, encoding="utf-8",
        )
        try:
            for message in messages:
                server.stdin.write(json.dumps(message) + "\n")
            server.stdin.flush()
            for line in server.stdout:
                reply = json.loads(line)
                if reply.get("id") == 2:
                    return sorted(reply["result"]["tools"], key=lambda t: t["name"])
        finally:
            server.kill()
            server.wait()
    raise RuntimeError("the server closed before it listed its tools")


def to_api_tools(tools):
    return [
        {"name": t["name"], "description": t.get("description", ""), "input_schema": t["inputSchema"]}
        for t in tools
    ]


def first_tool(response):
    """The first tool the model called, or None if it answered in words."""
    return next((b.name for b in response.content if b.type == "tool_use"), None)


def input_tokens(usage):
    """Everything the model read, whether or not it came from the cache."""
    return (
        usage.input_tokens
        + (usage.cache_creation_input_tokens or 0)
        + (usage.cache_read_input_tokens or 0)
    )


def run(client, model, tools, cases, repeats=1):
    api_tools = to_api_tools(tools)
    advertised = {t["name"] for t in api_tools}
    # The tool list is the same in every request and is most of what is sent.
    # The marker caches it with the system prompt, so repeats cost less.
    system = [{"type": "text", "text": SYSTEM, "cache_control": {"type": "ephemeral"}}]
    rows = []
    for case in cases:
        # A profile leaves tools out. A case with no right answer left is
        # reported as skipped, because scoring it would blame the description.
        if not advertised & set(case["accept"]):
            rows.append({"id": case["id"], "skipped": "no accepted tool is advertised"})
            continue
        picks, stops, read = [], [], []
        for _ in range(repeats):
            response = client.messages.create(
                model=model, max_tokens=16000, system=system, tools=api_tools,
                messages=[{"role": "user", "content": case["task"]}],
            )
            picks.append(first_tool(response))
            stops.append(response.stop_reason)
            read.append(input_tokens(response.usage))
        rows.append({
            "id": case["id"], "accept": case["accept"], "picks": picks,
            "right": sum(p in case["accept"] for p in picks),
            "stop_reasons": stops, "input_tokens": round(sum(read) / len(read)),
        })
    return rows


def summarise(rows):
    scored = [r for r in rows if "picks" in r]
    calls = sum(len(r["picks"]) for r in scored)
    right = sum(r["right"] for r in scored)
    # A reply with no tool call names why it stopped, so an answer in words and
    # a reply that was cut off do not look the same.
    mixups = Counter(
        (r["accept"][0], pick or f"(no tool, {stop})")
        for r in scored for pick, stop in zip(r["picks"], r["stop_reasons"])
        if pick not in r["accept"]
    )
    return {
        "cases_scored": len(scored),
        "cases_skipped": len(rows) - len(scored),
        "calls": calls,
        "right": right,
        "accuracy": round(right / calls, 4) if calls else None,
        "mean_input_tokens": round(sum(r["input_tokens"] for r in scored) / len(scored)) if scored else None,
        "mixups": [{"wanted": w, "picked": p, "times": n} for (w, p), n in mixups.most_common()],
    }


def compare(before, after):
    old = {r["id"]: r for r in before["rows"] if "picks" in r}
    new = {r["id"]: r for r in after["rows"] if "picks" in r}
    shared = sorted(old.keys() & new.keys())

    def rate(row):
        return row["right"] / len(row["picks"])

    # Each run's own summary counts every case it scored. A case that only one
    # run scored would move the accuracy with no change in what the model picked.
    summaries = [summarise([rows[i] for i in shared]) for rows in (old, new)]

    def both(key):
        return [s[key] for s in summaries]

    return {
        "same_model": before["model"] == after["model"],
        "cases_compared": len(shared),
        "accuracy": both("accuracy"),
        "mean_input_tokens": both("mean_input_tokens"),
        "improved": [i for i in shared if rate(new[i]) > rate(old[i])],
        "got_worse": [i for i in shared if rate(new[i]) < rate(old[i])],
    }


def read_json(path):
    return json.loads(pathlib.Path(path).read_text(encoding="utf-8"))


def write_json(path, value):
    text = json.dumps(value, indent=1, ensure_ascii=False) + "\n"
    pathlib.Path(path).write_text(text, encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="command", required=True)
    p = sub.add_parser("export")
    p.add_argument("--binary", required=True)
    p.add_argument("--profile")
    p.add_argument("--out", required=True)
    p = sub.add_parser("run")
    p.add_argument("--tools", required=True)
    p.add_argument("--model", required=True)
    p.add_argument("--repeats", type=int, default=3)
    p.add_argument("--out", required=True)
    p = sub.add_parser("compare")
    p.add_argument("before")
    p.add_argument("after")
    args = parser.parse_args()

    if args.command == "export":
        tools = export_tools(args.binary, args.profile)
        write_json(args.out, tools)
        size = sum(len(t.get("description", "")) for t in tools)
        print(f"{len(tools)} tools, {size:,} characters of description, saved to {args.out}")
    elif args.command == "run":
        try:
            import anthropic
        except ImportError:
            sys.exit("Install the SDK first: pip install anthropic")
        rows = run(anthropic.Anthropic(), args.model, read_json(args.tools), load_cases(), args.repeats)
        result = {"model": args.model, "repeats": args.repeats, "summary": summarise(rows), "rows": rows}
        write_json(args.out, result)
        print(json.dumps(result["summary"], indent=1))
    else:
        print(json.dumps(compare(read_json(args.before), read_json(args.after)), indent=1))


if __name__ == "__main__":
    main()
