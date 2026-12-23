# SPDX-FileCopyrightText: 2026 Fabio Rovai
# SPDX-License-Identifier: MIT
"""The TriG export of a Graphiti memory.

The bytes are pinned to ``tests/fixtures/employment.trig``, which the Rust
test ``tests/graphiti_bridge_test.rs`` loads into Open Ontologies, so a change
to the exporter shows up here and its consequence for snapshots and SHACL
shows up there.
"""

from __future__ import annotations

import os
import random
from datetime import datetime, timedelta, timezone

import pytest
from rdflib import Dataset, Literal, Namespace, URIRef
from rdflib.namespace import XSD

from oo_graphiti import schema_from_ontology, to_trig

from scenario import ONTOLOGY, TRIG, edges, nodes, utc

T = Namespace("https://open-ontologies.org/temporal#")
GX = Namespace("https://open-ontologies.org/graphiti#")
EX = Namespace("https://example.org/employment#")


@pytest.fixture(scope="module")
def schema():
    return schema_from_ontology(ONTOLOGY)


@pytest.fixture(scope="module")
def export(schema):
    return to_trig(nodes(), edges(), schema)


def _dataset(trig: str) -> Dataset:
    ds = Dataset()
    ds.parse(data=trig, format="trig")
    return ds


def test_export_is_the_fixture_the_rust_test_loads(export):
    if os.environ.get("OO_GRAPHITI_REGENERATE") == "1":
        TRIG.write_text(export.trig)
    assert export.trig == TRIG.read_text()


def test_output_depends_on_content_not_on_order(schema, export):
    shuffled_nodes, shuffled_edges = nodes(), edges()
    random.Random(7).shuffle(shuffled_nodes)
    random.Random(7).shuffle(shuffled_edges)
    assert to_trig(shuffled_nodes, shuffled_edges, schema).trig == export.trig


def test_each_edge_is_one_named_graph_holding_one_triple(export):
    ds = _dataset(export.trig)
    edge_graphs = [g for g in ds.graphs() if str(g.identifier).startswith("urn:graphiti:edge/")]
    assert len(edge_graphs) == len(edges())
    assert all(len(g) == 1 for g in edge_graphs)
    alice_acme = ds.graph(URIRef("urn:graphiti:edge/alice-acme"))
    assert set(alice_acme) == {
        (URIRef("urn:graphiti:node/alice"), EX.worksFor, URIRef("urn:graphiti:node/acme")),
    }


def test_graphiti_clocks_map_onto_the_temporal_vocabulary(export):
    default = _dataset(export.trig).default_graph
    g = URIRef("urn:graphiti:edge/alice-acme")
    assert default.value(g, T.validFrom) == Literal("2021-02-01T00:00:00Z", datatype=XSD.dateTime)
    assert default.value(g, T.validTo) == Literal("2025-03-01T00:00:00Z", datatype=XSD.dateTime)
    assert default.value(g, T.recordedAt) == Literal("2024-06-10T09:00:00Z", datatype=XSD.dateTime)
    assert default.value(g, GX.expiredAt) == Literal("2025-03-03T10:00:00Z", datatype=XSD.dateTime)
    # An edge with no valid_at is "since always": no lower bound at all.
    assert default.value(URIRef("urn:graphiti:edge/alice-bob"), T.validFrom) is None


def test_expired_at_never_closes_the_recorded_interval(export):
    # Graphiti expires an edge when it closes the fact's valid period, and the
    # fact still stands. A recordedUntil would make Open Ontologies drop it.
    assert (None, T.recordedUntil, None) not in _dataset(export.trig).default_graph
    assert "recordedUntil" not in export.trig


def test_nodes_are_typed_by_the_ontology_and_timeless(export):
    ds = _dataset(export.trig)
    node_graph = ds.graph(URIRef("urn:graphiti:nodes"))
    alice = URIRef("urn:graphiti:node/alice")
    assert (alice, URIRef("http://www.w3.org/1999/02/22-rdf-syntax-ns#type"), EX.Employee) in node_graph
    assert node_graph.value(alice, EX.jobTitle) == Literal("Data engineer")
    assert node_graph.value(alice, EX.name) == Literal("Alice Moreno")
    acme = URIRef("urn:graphiti:node/acme")
    assert node_graph.value(acme, EX.foundedOn) == Literal("1998-04-01", datatype=XSD.date)
    assert node_graph.value(acme, EX.headcount) == Literal("120", datatype=XSD.nonNegativeInteger)
    # No validity description names the node graph, so it is in every snapshot.
    assert (URIRef("urn:graphiti:nodes"), None, None) not in ds.default_graph


def test_what_the_ontology_has_no_name_for_is_counted_and_kept(export):
    assert export.unmapped_labels == {"Vendor": 1}
    assert export.unmapped_edge_names == {"SUPPLIES": 1}
    assert export.unmapped_attributes == {}
    ds = _dataset(export.trig)
    supplies = ds.graph(URIRef("urn:graphiti:edge/bob-vendor-x"))
    assert {p for _, p, _ in supplies} == {URIRef("urn:graphiti:relation/SUPPLIES")}
    assert ds.graph(URIRef("urn:graphiti:nodes")).value(URIRef("urn:graphiti:node/vendor-x"), GX.label) == Literal(
        "Vendor"
    )


def test_quotes_and_newlines_in_a_fact_survive(schema):
    edge = edges()[0]
    edge.fact = 'He said "yes"\nthen left\\.'
    trig = to_trig([], [edge], schema).trig
    default = _dataset(trig).default_graph
    assert default.value(URIRef(f"urn:graphiti:edge/{edge.uuid}"), GX.fact) == Literal(edge.fact)


def test_an_offset_is_normalised_to_utc(schema):
    edge = edges()[1]
    edge.valid_at = datetime(2025, 3, 1, 2, 0, tzinfo=timezone(timedelta(hours=2)))
    edge.created_at = datetime(2025, 3, 3, 10, 0, 0, 250000, tzinfo=timezone.utc)
    trig = to_trig([], [edge], schema).trig
    assert '"2025-03-01T00:00:00Z"^^xsd:dateTime' in trig
    assert '"2025-03-03T10:00:00.25Z"^^xsd:dateTime' in trig


def test_a_value_that_does_not_fit_its_datatype_is_kept_typed_as_declared(schema):
    # Coercing "about 40" to a number, or dropping it, would hide exactly what
    # a sh:datatype check is there to report.
    globex = nodes()[3]
    globex.attributes = {"headcount": "about 40", "nickname": "GX"}
    out = to_trig([globex], [], schema)
    assert '"about 40"^^xsd:nonNegativeInteger' in out.trig
    assert out.unmapped_attributes == {"nickname": 1}
    assert '<urn:graphiti:attribute/nickname> "GX"' in out.trig


def test_an_identifier_that_cannot_be_an_iri_is_refused(schema):
    edge = edges()[0]
    edge.uuid = "has space"
    with pytest.raises(ValueError, match="cannot be written as an IRI"):
        to_trig([], [edge], schema)


def test_dicts_with_graphiti_field_names_export_the_same(schema, export):
    as_dicts_nodes = [n.model_dump() for n in nodes()]
    as_dicts_edges = [e.model_dump() for e in edges()]
    assert to_trig(as_dicts_nodes, as_dicts_edges, schema).trig == export.trig


def test_the_ontology_can_travel_in_the_same_file(schema, export):
    # onto_load replaces the store, so the ontology has to arrive with the
    # memory. Its triples go in the default graph, and the memory is unchanged.
    combined = to_trig(nodes(), edges(), schema, include_ontology=True).trig
    ds = _dataset(combined)
    assert (EX.Employee, URIRef("http://www.w3.org/2000/01/rdf-schema#subClassOf"), EX.Person) in ds.default_graph
    assert len(ds.default_graph) == len(_dataset(export.trig).default_graph) + len(schema.ontology)
    memory_only = _dataset(export.trig)
    for g in memory_only.graphs():
        if g.identifier != memory_only.default_graph.identifier:
            assert set(ds.graph(g.identifier)) == set(g)


def test_including_an_ontology_needs_one(schema):
    from dataclasses import replace

    with pytest.raises(ValueError, match="include_ontology"):
        to_trig([], [], replace(schema, ontology=None), include_ontology=True)
