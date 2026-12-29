# SPDX-FileCopyrightText: 2026 Fabio Rovai
# SPDX-License-Identifier: MIT
"""`benchmark/tool_choice` compares two runs on the cases both of them scored.

A tool profile can leave a case with no accepted tool, and that run then skips
it. If the case had been failing, a score over every case would rise although
the model picked the same tools as before.
"""

import importlib.util
import pathlib

SCRIPT = pathlib.Path(__file__).resolve().parents[2] / "benchmark/tool_choice/run_tool_choice.py"


def load_script():
    spec = importlib.util.spec_from_file_location("run_tool_choice_under_test", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def scored(case_id, pick, tokens):
    return {
        "id": case_id, "accept": ["onto_stats"], "picks": [pick],
        "right": int(pick == "onto_stats"), "stop_reasons": ["tool_use"], "input_tokens": tokens,
    }


def test_a_case_only_one_run_scored_does_not_move_the_score():
    script = load_script()
    passing = scored("count", "onto_stats", 100)
    failing = scored("dropped", "onto_query", 300)
    skipped = {"id": "dropped", "skipped": "no accepted tool is advertised"}

    def result(rows):
        return {"model": "m", "summary": script.summarise(rows), "rows": rows}

    both_cases, one_case = result([passing, failing]), result([passing, skipped])
    assert [r["summary"]["accuracy"] for r in (both_cases, one_case)] == [0.5, 1.0]

    for before, after in ((both_cases, one_case), (one_case, both_cases)):
        compared = script.compare(before, after)
        assert compared["cases_compared"] == 1
        assert compared["accuracy"] == [1.0, 1.0]
        assert compared["mean_input_tokens"] == [100, 100]
        assert compared["improved"] == compared["got_worse"] == []
