# SPDX-FileCopyrightText: 2026 Fabio Rovai
# SPDX-License-Identifier: MIT
"""One small Graphiti memory, built from Graphiti's own node and edge classes.

Alice moved from Acme to Globex on 1 March 2025, and Graphiti closed the Acme
edge at that instant when the HR episode arrived on 3 March. Bob joined Globex
on 1 September 2024 and Graphiti did NOT close his Acme edge, so from then on
the memory holds two employers for him at once, which the ontology's
functional ``worksFor`` forbids. One node carries a label the ontology has no
class for, and one edge a relation name it has no property for.

``tests/fixtures/employment.trig`` is ``to_trig`` of this scenario, and the
Rust test ``tests/graphiti_bridge_test.rs`` loads that file into Open
Ontologies. To regenerate it after a deliberate change to the exporter::

    OO_GRAPHITI_REGENERATE=1 pytest tests/test_export.py
"""

from __future__ import annotations

from datetime import date, datetime, timezone
from pathlib import Path

from graphiti_core.edges import EntityEdge
from graphiti_core.nodes import EntityNode

FIXTURES = Path(__file__).parent / "fixtures"
ONTOLOGY = FIXTURES / "employment.ttl"
TRIG = FIXTURES / "employment.trig"
GROUP = "hr-demo"


def utc(*args: int) -> datetime:
    return datetime(*args, tzinfo=timezone.utc)


def nodes() -> list[EntityNode]:
    def node(uuid, name, label, attributes=None, summary=""):
        return EntityNode(
            uuid=uuid,
            name=name,
            group_id=GROUP,
            labels=["Entity", label],
            created_at=utc(2024, 6, 10, 9, 0),
            summary=summary,
            attributes=attributes or {},
        )

    return [
        node(
            "alice",
            "Alice Moreno",
            "Employee",
            {"jobTitle": "Data engineer", "name_value": "Alice Moreno"},
            summary="Data engineer who moved from Acme to Globex in March 2025.",
        ),
        node("bob", "Bob Okafor", "Person"),
        node("acme", "Acme Ltd", "Company", {"foundedOn": date(1998, 4, 1), "headcount": 120}),
        node("globex", "Globex", "Company", {"headcount": 40}),
        node("shelter", "Riverside Shelter", "Charity"),
        node("vendor-x", "Vendor X", "Vendor"),
    ]


def edges() -> list[EntityEdge]:
    def edge(uuid, name, source, target, fact, created_at, valid_at=None, invalid_at=None, expired_at=None, episodes=()):
        return EntityEdge(
            uuid=uuid,
            group_id=GROUP,
            source_node_uuid=source,
            target_node_uuid=target,
            name=name,
            fact=fact,
            created_at=created_at,
            valid_at=valid_at,
            invalid_at=invalid_at,
            expired_at=expired_at,
            episodes=list(episodes),
        )

    return [
        edge(
            "alice-acme",
            "WORKS_FOR",
            "alice",
            "acme",
            "Alice works at Acme as a data engineer.",
            created_at=utc(2024, 6, 10, 9, 0),
            valid_at=utc(2021, 2, 1),
            invalid_at=utc(2025, 3, 1),
            expired_at=utc(2025, 3, 3, 10, 0),
            episodes=["hr-2024-06"],
        ),
        edge(
            "alice-globex",
            "WORKS_FOR",
            "alice",
            "globex",
            "Alice joined Globex on 1 March 2025.",
            created_at=utc(2025, 3, 3, 10, 0),
            valid_at=utc(2025, 3, 1),
            episodes=["hr-2025-03"],
        ),
        edge(
            "bob-acme",
            "WORKS_FOR",
            "bob",
            "acme",
            "Bob works at Acme.",
            created_at=utc(2024, 6, 10, 9, 0),
            valid_at=utc(2023, 1, 1),
            episodes=["hr-2024-06"],
        ),
        edge(
            "bob-globex",
            "WORKS_FOR",
            "bob",
            "globex",
            'Bob says "I started at Globex in September."',
            created_at=utc(2024, 11, 20, 15, 30),
            valid_at=utc(2024, 9, 1),
            episodes=["chat-2024-11"],
        ),
        edge(
            "alice-shelter",
            "VOLUNTEERS_AT",
            "alice",
            "shelter",
            "Alice volunteers at Riverside Shelter.",
            created_at=utc(2024, 6, 10, 9, 0),
            valid_at=utc(2022, 5, 1),
            episodes=["hr-2024-06"],
        ),
        edge(
            "alice-bob",
            "KNOWS",
            "alice",
            "bob",
            "Alice and Bob know each other.",
            created_at=utc(2024, 6, 10, 9, 0),
            episodes=["hr-2024-06"],
        ),
        edge(
            "bob-vendor-x",
            "SUPPLIES",
            "bob",
            "vendor-x",
            "Bob buys from Vendor X.",
            created_at=utc(2025, 1, 5, 8, 0),
            valid_at=utc(2025, 1, 1),
            episodes=["chat-2025-01"],
        ),
    ]
