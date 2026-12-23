# SPDX-FileCopyrightText: 2026 Fabio Rovai
# SPDX-License-Identifier: MIT
"""Graphiti nodes and edges written as TriG that Open Ontologies can check.

Each edge becomes its own named graph holding one triple, and its bounds are
described in the default graph with the temporal vocabulary
``https://open-ontologies.org/temporal#``, which is the layout
``onto_temporal_snapshot``, ``onto_temporal_query`` and the scoped
``onto_shacl`` and ``onto_reason`` read. Nodes, which Graphiti does not date,
go in one undescribed graph, so they are in scope at every instant.

The mapping of Graphiti's clocks:

* ``valid_at`` and ``invalid_at`` are ``t:validFrom`` and ``t:validTo``. Both
  read the same way, a half-open period, so an edge Graphiti closed at the
  instant its successor starts meets that successor and never overlaps it.
* ``created_at`` is ``t:recordedAt``: the moment the store first held the
  triple.
* ``expired_at`` is kept as ``gx:expiredAt`` and is NOT ``t:recordedUntil``.
  Graphiti sets it when it closes an edge's valid period, and keeps the edge:
  the fact still stands, with an end date. Closing the recorded interval would
  tell Open Ontologies the memory stopped believing a fact it still holds.

Graphiti overwrites an edge when it closes it and keeps no earlier version,
so a snapshot ``as_of`` an instant reads each edge recorded by then with the
bounds it has now.
"""

from __future__ import annotations

import datetime as _dt
from dataclasses import dataclass, field
from decimal import Decimal
from typing import Any, Iterable, Mapping
from urllib.parse import quote

from .schema import ENTITY, GraphitiSchema

TEMPORAL = "https://open-ontologies.org/temporal#"
GX = "https://open-ontologies.org/graphiti#"
RDF_TYPE = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type"
RDFS_LABEL = "http://www.w3.org/2000/01/rdf-schema#label"
XSD = "http://www.w3.org/2001/XMLSchema#"

_PREFIXES = (
    ("t", TEMPORAL),
    ("gx", GX),
    ("rdf", "http://www.w3.org/1999/02/22-rdf-syntax-ns#"),
    ("rdfs", "http://www.w3.org/2000/01/rdf-schema#"),
    ("xsd", XSD),
)


@dataclass
class Export:
    """The TriG, and a count of everything the schema had no IRI for."""

    trig: str
    #: Node labels that are not an entity type of the schema, written as
    #: ``gx:label`` literals.
    unmapped_labels: dict[str, int] = field(default_factory=dict)
    #: Edge names that are not an edge type of the schema, ``RELATES_TO``
    #: among them, written under ``<base>relation/``.
    unmapped_edge_names: dict[str, int] = field(default_factory=dict)
    #: Attribute keys that are not a field of the schema, written under
    #: ``<base>attribute/``.
    unmapped_attributes: dict[str, int] = field(default_factory=dict)


def to_trig(
    nodes: Iterable[Any],
    edges: Iterable[Any],
    schema: GraphitiSchema,
    base: str = "urn:graphiti:",
    include_ontology: bool = False,
) -> Export:
    """Write Graphiti ``EntityNode`` and ``EntityEdge`` objects as TriG.

    Objects are read by attribute, so dicts with the same keys work as well.
    The output depends on the content alone: nodes and edges are written in
    uuid order and every triple in a fixed order, so the same graph always
    gives the same bytes.

    ``onto_load`` replaces the store it loads into, so a memory checked
    against its ontology has to arrive as one file. ``include_ontology``
    writes the ontology the schema was built from into the default graph,
    where a snapshot reads its schema. Blank nodes in the ontology keep the
    labels rdflib gave them when it parsed the file, which differ from one
    parse to the next.
    """
    if include_ontology and schema.ontology is None:
        raise ValueError("include_ontology needs a schema built by schema_from_ontology")
    out = Export(trig="")
    node_triples: list[tuple[str, str, str]] = []
    for node in sorted(nodes, key=lambda n: _get(n, "uuid")):
        s = _iri(f"{base}node/{_get(node, 'uuid')}")
        for label in sorted(set(_get(node, "labels") or []) - {ENTITY}):
            if label in schema.class_iris:
                node_triples.append((s, "a", _iri(schema.class_iris[label])))
            else:
                node_triples.append((s, "gx:label", _string(label)))
                out.unmapped_labels[label] = out.unmapped_labels.get(label, 0) + 1
        node_triples.append((s, "rdfs:label", _string(_get(node, "name"))))
        node_triples.append((s, "gx:groupId", _string(_get(node, "group_id"))))
        if _get(node, "created_at") is not None:
            node_triples.append((s, "gx:createdAt", _datetime(_get(node, "created_at"))))
        if _get(node, "summary"):
            node_triples.append((s, "gx:summary", _string(_get(node, "summary"))))
        node_triples.extend(_attributes(s, _get(node, "attributes") or {}, schema, base, out))

    edge_blocks: list[tuple[str, tuple[str, str, str]]] = []
    descriptions: list[tuple[str, str, str]] = []
    for edge in sorted(edges, key=lambda e: _get(e, "uuid")):
        g = _iri(f"{base}edge/{_get(edge, 'uuid')}")
        name = _get(edge, "name")
        if name in schema.edge_iris:
            p = _iri(schema.edge_iris[name])
        else:
            p = _iri(f"{base}relation/{quote(name, safe='')}")
            out.unmapped_edge_names[name] = out.unmapped_edge_names.get(name, 0) + 1
        s = _iri(f"{base}node/{_get(edge, 'source_node_uuid')}")
        o = _iri(f"{base}node/{_get(edge, 'target_node_uuid')}")
        edge_blocks.append((g, (s, p, o)))
        for attr, pred in (
            ("valid_at", "t:validFrom"),
            ("invalid_at", "t:validTo"),
            ("created_at", "t:recordedAt"),
            ("expired_at", "gx:expiredAt"),
        ):
            if _get(edge, attr) is not None:
                descriptions.append((g, pred, _datetime(_get(edge, attr))))
        descriptions.append((g, "gx:relation", _string(name)))
        if _get(edge, "fact"):
            descriptions.append((g, "gx:fact", _string(_get(edge, "fact"))))
        descriptions.append((g, "gx:groupId", _string(_get(edge, "group_id"))))
        for episode in sorted(_get(edge, "episodes") or []):
            descriptions.append((g, "gx:episode", _string(episode)))
        descriptions.extend(_attributes(g, _get(edge, "attributes") or {}, schema, base, out))

    lines = [f"@prefix {p}: <{iri}> ." for p, iri in _PREFIXES]
    lines.append("")
    if node_triples:
        lines.append(f"{_iri(base + 'nodes')} {{")
        lines.extend(f"  {s} {p} {o} ." for s, p, o in node_triples)
        lines.append("}")
        lines.append("")
    for g, (s, p, o) in edge_blocks:
        lines.append(f"{g} {{ {s} {p} {o} . }}")
    if edge_blocks:
        lines.append("")
    ontology = (
        sorted(tuple(term.n3() for term in triple) for triple in schema.ontology) if include_ontology else []
    )
    if ontology or descriptions:
        lines.append("{")
        lines.extend(f"  {s} {p} {o} ." for s, p, o in ontology)
        lines.extend(f"  {s} {p} {o} ." for s, p, o in descriptions)
        lines.append("}")
    out.trig = "\n".join(lines).rstrip("\n") + "\n"
    return out


def _attributes(subject: str, attributes: Mapping[str, Any], schema: GraphitiSchema, base: str, out: Export):
    triples = []
    for key in sorted(attributes):
        values = attributes[key]
        if values is None:
            continue
        if key in schema.field_iris:
            pred = _iri(schema.field_iris[key])
            datatype = schema.field_datatypes[key]
        else:
            pred = _iri(f"{base}attribute/{quote(key, safe='')}")
            datatype = None
            out.unmapped_attributes[key] = out.unmapped_attributes.get(key, 0) + 1
        for value in values if isinstance(values, (list, tuple)) else [values]:
            if value is not None:
                triples.append((subject, pred, _literal(value, datatype)))
    return triples


def _literal(value: Any, datatype: str | None) -> str:
    """A literal typed as the ontology says, whatever Python type Graphiti stored.

    A value that does not fit the datatype is written as it is, typed as
    declared: an ill-typed literal is exactly what a SHACL ``sh:datatype``
    check exists to report, and coercing it here would hide it.
    """
    if isinstance(value, bool):
        lexical = "true" if value else "false"
    elif isinstance(value, _dt.datetime):
        lexical = _utc(value)
        datatype = datatype or XSD + "dateTime"
    elif isinstance(value, _dt.date):
        lexical = value.isoformat()
        datatype = datatype or XSD + "date"
    elif isinstance(value, int):
        lexical = str(value)
        datatype = datatype or XSD + "integer"
    elif isinstance(value, float):
        lexical = format(Decimal(repr(value)), "f") if datatype == XSD + "decimal" else repr(value)
        datatype = datatype or XSD + "double"
    else:
        lexical = str(value)
    if datatype is None or datatype == XSD + "string":
        return _string(lexical)
    return _typed(lexical, datatype)


def _datetime(value: Any) -> str:
    return _typed(_utc(value), XSD + "dateTime")


def _utc(value: Any) -> str:
    """An instant as ``xsd:dateTime`` in UTC. A naive one is UTC, as Graphiti reads it."""
    if isinstance(value, str):
        value = _dt.datetime.fromisoformat(value.replace("Z", "+00:00"))
    if value.tzinfo is None:
        value = value.replace(tzinfo=_dt.timezone.utc)
    value = value.astimezone(_dt.timezone.utc)
    text = value.strftime("%Y-%m-%dT%H:%M:%S")
    if value.microsecond:
        text += f".{value.microsecond:06d}".rstrip("0")
    return text + "Z"


def _typed(lexical: str, datatype: str) -> str:
    if datatype.startswith(XSD):
        return f"{_quoted(lexical)}^^xsd:{datatype[len(XSD):]}"
    return f"{_quoted(lexical)}^^{_iri(datatype)}"


def _string(text: Any) -> str:
    return _quoted(str(text))


def _quoted(text: str) -> str:
    escaped = []
    for ch in text:
        if ch == "\\":
            escaped.append("\\\\")
        elif ch == '"':
            escaped.append('\\"')
        elif ch == "\n":
            escaped.append("\\n")
        elif ch == "\r":
            escaped.append("\\r")
        elif ch == "\t":
            escaped.append("\\t")
        elif ord(ch) < 0x20 or ord(ch) == 0x7F:
            escaped.append(f"\\u{ord(ch):04X}")
        else:
            escaped.append(ch)
    return '"' + "".join(escaped) + '"'


_IRI_FORBIDDEN = set('<>"{}|^`\\ ') | {chr(c) for c in range(0x21)}


def _iri(iri: str) -> str:
    bad = sorted({ch for ch in iri if ch in _IRI_FORBIDDEN})
    if bad:
        raise ValueError(f"{iri!r} cannot be written as an IRI: it contains {bad!r}")
    return f"<{iri}>"


def _get(obj: Any, key: str) -> Any:
    if isinstance(obj, Mapping):
        return obj.get(key)
    return getattr(obj, key, None)
