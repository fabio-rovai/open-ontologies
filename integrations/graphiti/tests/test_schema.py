# SPDX-FileCopyrightText: 2026 Fabio Rovai
# SPDX-License-Identifier: MIT
"""The generated schema, checked against Graphiti's own code wherever it has some.

Graphiti decides whether an edge type applies by matching node labels in
``_edge_types_for_endpoints`` and enforces signatures in
``enforce_edge_type_signatures``; it refuses an entity type in
``validate_entity_types``. The tests call those functions rather than restate
what they do, so a change in Graphiti that breaks the bridge fails here.
"""

from __future__ import annotations

import datetime as dt
from typing import Optional

import pytest
from graphiti_core.edges import EntityEdge
from graphiti_core.errors import EntityTypeValidationError
from graphiti_core.helpers import validate_node_labels
from graphiti_core.nodes import EntityNode
from graphiti_core.utils.maintenance.edge_operations import (
    DEFAULT_EDGE_NAME,
    _edge_types_for_endpoints,
    enforce_edge_type_signatures,
)
from graphiti_core.utils.ontology_utils.entity_types_utils import validate_entity_types
from pydantic import create_model
from rdflib import Graph

from oo_graphiti import schema_from_ontology

from scenario import ONTOLOGY, utc

EX = "https://example.org/employment#"


@pytest.fixture(scope="module")
def schema():
    return schema_from_ontology(ONTOLOGY)


def _node(uuid: str, label: str) -> EntityNode:
    return EntityNode(uuid=uuid, name=uuid, group_id="g", labels=["Entity", label])


def _edge(name: str, source: str, target: str) -> EntityEdge:
    return EntityEdge(
        group_id="g",
        source_node_uuid=source,
        target_node_uuid=target,
        name=name,
        fact="f",
        created_at=utc(2025, 1, 1),
    )


def _matching(schema, source_label: str, target_label: str) -> set[str]:
    nodes = {"s": _node("s", source_label), "t": _node("t", target_label)}
    return set(_edge_types_for_endpoints(_edge("X", "s", "t"), nodes, schema.edge_types, schema.edge_type_map))


def _parse(ttl: str) -> Graph:
    prefixes = (
        "@prefix : <https://example.org/x#> .\n"
        "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n"
        "@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n"
        "@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n"
    )
    return Graph().parse(data=prefixes + ttl, format="turtle")


def test_every_named_class_is_an_entity_type_described_by_its_definition(schema):
    assert sorted(schema.entity_types) == ["Charity", "Company", "Employee", "Organisation", "Person"]
    # skos:definition first, then rdfs:comment: the docstring is what Graphiti
    # puts in front of the LLM as the type's description.
    assert schema.entity_types["Person"].__doc__ == "A human being."
    assert schema.entity_types["Company"].__doc__ == "An organisation that trades for profit."
    assert schema.class_iris["Employee"] == EX + "Employee"


def test_a_subclass_carries_the_fields_of_its_superclasses(schema):
    fields = {name: set(model.model_fields) for name, model in schema.entity_types.items()}
    assert fields["Person"] == {"name_value"}
    assert fields["Employee"] == {"name_value", "jobTitle"}
    assert fields["Organisation"] == fields["Company"] == fields["Charity"] == {"foundedOn", "headcount"}
    company = schema.entity_types["Company"].model_fields
    assert company["headcount"].annotation == Optional[int]
    assert company["foundedOn"].annotation == Optional[dt.date]
    assert company["headcount"].description == "How many people the organisation employs."


def test_graphiti_accepts_the_entity_types(schema):
    assert validate_entity_types(schema.entity_types)
    validate_node_labels(list(schema.entity_types))


def test_the_rename_of_name_is_what_graphiti_needs(schema):
    # The ontology's datatype property is called `name`, which is a field of
    # Graphiti's EntityNode. Declared as it is, Graphiti refuses the type.
    as_declared = create_model("Person", name=(Optional[str], None))
    with pytest.raises(EntityTypeValidationError):
        validate_entity_types({"Person": as_declared})
    assert schema.field_iris["name_value"] == EX + "name"
    assert any("name_value" in note and "EntityNode" in note for note in schema.notes)


def test_an_edge_between_subclasses_matches_in_graphiti(schema):
    assert _matching(schema, "Employee", "Company") == {"WORKS_FOR", "KNOWS"}
    assert _matching(schema, "Employee", "Charity") == {"WORKS_FOR", "VOLUNTEERS_AT", "KNOWS"}
    assert _matching(schema, "Person", "Company") == {"WORKS_FOR", "KNOWS"}
    # The wrong way round, or between two organisations, only the property
    # with no domain or range applies.
    assert _matching(schema, "Company", "Person") == {"KNOWS"}
    assert _matching(schema, "Company", "Charity") == {"KNOWS"}


def test_a_map_written_only_for_the_stated_domain_and_range_misses_subclasses(schema):
    # Why the map is expanded: Graphiti matches exact labels, so the signature
    # the ontology states, (Person, Organisation), says nothing about an
    # Employee working for a Company.
    unexpanded = {("Person", "Organisation"): ["WORKS_FOR"]}
    nodes = {"s": _node("s", "Employee"), "t": _node("t", "Company")}
    assert _edge_types_for_endpoints(_edge("X", "s", "t"), nodes, schema.edge_types, unexpanded) == {}


def test_graphiti_enforces_the_signature_against_an_edge_the_wrong_way_round(schema):
    nodes = {"s": _node("s", "Company"), "t": _node("t", "Person")}
    backwards = _edge("WORKS_FOR", "s", "t")
    matching = [_edge_types_for_endpoints(backwards, nodes, schema.edge_types, schema.edge_type_map)]
    kept, _ = enforce_edge_type_signatures([backwards], matching, schema.edge_type_map, strict_edge_types=False)
    assert [e.name for e in kept] == [DEFAULT_EDGE_NAME]
    backwards = _edge("WORKS_FOR", "s", "t")
    kept, _ = enforce_edge_type_signatures([backwards], matching, schema.edge_type_map, strict_edge_types=True)
    assert kept == []


def test_a_property_with_no_domain_or_range_joins_any_entities(schema):
    assert schema.edge_type_map[("Entity", "Entity")] == ["KNOWS"]
    assert schema.edge_iris["KNOWS"] == EX + "knows"


def test_add_episode_kwargs_are_the_three_schema_arguments(schema):
    kwargs = schema.add_episode_kwargs()
    assert set(kwargs) == {"entity_types", "edge_types", "edge_type_map"}
    assert kwargs["edge_types"]["WORKS_FOR"].__doc__ == "The organisation that employs a person."


def test_a_union_domain_covers_each_member_and_its_subclasses():
    g = _parse(
        """
        :A a owl:Class . :B a owl:Class . :B1 a owl:Class ; rdfs:subClassOf :B . :C a owl:Class .
        :p a owl:ObjectProperty ; rdfs:domain [ owl:unionOf ( :A :B ) ] ; rdfs:range :C .
        """
    )
    s = schema_from_ontology(g)
    assert {k for k, v in s.edge_type_map.items() if "P" in v} == {("A", "C"), ("B", "C"), ("B1", "C")}


def test_two_domains_are_an_intersection_and_an_empty_one_leaves_the_property_out():
    g = _parse(
        """
        :A a owl:Class . :B a owl:Class . :AB a owl:Class ; rdfs:subClassOf :A , :B . :C a owl:Class .
        :both a owl:ObjectProperty ; rdfs:domain :A , :B ; rdfs:range :C .
        :X a owl:Class . :Y a owl:Class .
        :never a owl:ObjectProperty ; rdfs:domain :X , :Y .
        """
    )
    s = schema_from_ontology(g)
    assert {k for k, v in s.edge_type_map.items() if "BOTH" in v} == {("AB", "C")}
    assert "NEVER" not in s.edge_types
    assert any("never" in note and "left out" in note for note in s.notes)


def test_a_complex_domain_is_read_as_any_entity_and_said_so():
    g = _parse(
        """
        :A a owl:Class . :r a owl:ObjectProperty .
        :p a owl:ObjectProperty ; rdfs:domain [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom :A ] .
        """
    )
    s = schema_from_ontology(g)
    assert s.edge_type_map[("Entity", "Entity")] == ["P", "R"]
    assert any("#p" in note and "any entity types" in note for note in s.notes)


def test_a_datatype_property_with_no_domain_is_left_out_and_said_so():
    s = schema_from_ontology(_parse(":A a owl:Class . :code a owl:DatatypeProperty ; rdfs:range xsd:string ."))
    assert s.field_iris == {}
    assert any("#code" in note and "left out" in note for note in s.notes)


def test_names_graphiti_would_refuse_are_rewritten_and_collisions_numbered():
    g = _parse(
        """
        :real-estate a owl:Class .
        :Entity a owl:Class .
        <https://example.org/other#real_estate> a owl:Class .
        :class a owl:DatatypeProperty ; rdfs:domain :Entity .
        :hasPart a owl:ObjectProperty .
        :HTTPServer a owl:Class .
        """
    )
    s = schema_from_ontology(g)
    assert set(s.entity_types) == {"real_estate", "real_estate_2", "Entity_2", "HTTPServer"}
    assert "class_" in s.entity_types["Entity_2"].model_fields
    assert "HAS_PART" in s.edge_types
    validate_node_labels(list(s.entity_types))
    assert validate_entity_types(s.entity_types)
    assert any("real_estate_2" in note for note in s.notes)
    assert any("Entity_2" in note for note in s.notes)


def test_a_datatype_with_no_python_type_is_read_as_text_and_said_so():
    s = schema_from_ontology(
        _parse(":A a owl:Class . :took a owl:DatatypeProperty ; rdfs:domain :A ; rdfs:range xsd:duration .")
    )
    assert s.entity_types["A"].model_fields["took"].annotation == Optional[str]
    assert s.field_datatypes["took"] == "http://www.w3.org/2001/XMLSchema#duration"
    assert any("duration" in note for note in s.notes)
