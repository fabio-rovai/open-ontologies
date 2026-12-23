# SPDX-FileCopyrightText: 2026 Fabio Rovai
# SPDX-License-Identifier: MIT
"""Graphiti entity and edge types generated from an OWL ontology.

Graphiti takes its schema as three arguments to ``add_episode``: a dict of
entity types, a dict of edge types (both Pydantic models, whose docstrings are
what its extraction prompt shows the LLM) and an ``edge_type_map`` from a pair
of entity type names to the edge types allowed between them.
:func:`schema_from_ontology` builds all three from the classes and properties
an ontology declares, and keeps the IRI behind every name so that what Graphiti
extracts can be written back as RDF by :mod:`oo_graphiti.export`.

Two things about how Graphiti reads that schema decide the shape of the output.
It matches an edge type against the exact labels of the two nodes, plus
``Entity``, so a signature written only for ``(Person, Organisation)`` never
matches an edge from an ``Employee`` to a ``Company``: the map is therefore
expanded over every subclass of the domain and the range. And an entity type
is a flat model with no notion of a superclass, so each class's model carries
the attribute fields of its ancestors as well as its own.
"""

from __future__ import annotations

import datetime as _dt
import keyword
import re
from collections import defaultdict
from dataclasses import dataclass, field
from pathlib import Path
from typing import Optional, Union

from pydantic import BaseModel, Field, create_model
from rdflib import BNode, Graph, Literal, URIRef
from rdflib.collection import Collection
from rdflib.namespace import OWL, RDF, RDFS, SKOS, XSD

#: The label Graphiti gives every entity node, whatever its type.
ENTITY = "Entity"

#: Fields of Graphiti's ``EntityNode``. A custom entity type that declares one
#: of them is refused by ``graphiti_core``'s ``validate_entity_types``, so a
#: datatype property with one of these names is given another field name.
ENTITY_NODE_FIELDS = frozenset(
    {
        "uuid",
        "name",
        "group_id",
        "labels",
        "created_at",
        "name_embedding",
        "summary",
        "attributes",
    }
)

_PYTHON_TYPES: dict[URIRef, type] = {
    **{XSD[n]: str for n in ("string", "normalizedString", "token", "language", "Name", "NCName", "anyURI")},
    RDF.langString: str,
    RDFS.Literal: str,
    **{
        XSD[n]: int
        for n in (
            "integer",
            "int",
            "long",
            "short",
            "byte",
            "nonNegativeInteger",
            "positiveInteger",
            "nonPositiveInteger",
            "negativeInteger",
            "unsignedLong",
            "unsignedInt",
            "unsignedShort",
            "unsignedByte",
        )
    },
    **{XSD[n]: float for n in ("decimal", "double", "float")},
    XSD.boolean: bool,
    XSD.date: _dt.date,
    XSD.dateTime: _dt.datetime,
    XSD.dateTimeStamp: _dt.datetime,
}


@dataclass(frozen=True)
class GraphitiSchema:
    """What :func:`schema_from_ontology` produced, and where each name came from."""

    #: Entity type name to its model, for ``add_episode(entity_types=...)``.
    entity_types: dict[str, type[BaseModel]]
    #: Edge type name to its model, for ``add_episode(edge_types=...)``.
    edge_types: dict[str, type[BaseModel]]
    #: ``(source type, target type)`` to the edge types allowed between them.
    edge_type_map: dict[tuple[str, str], list[str]]
    #: Entity type name to the class IRI it was made from.
    class_iris: dict[str, str]
    #: Edge type name to the object property IRI it was made from.
    edge_iris: dict[str, str]
    #: Attribute field name to the datatype property IRI it was made from.
    field_iris: dict[str, str]
    #: Attribute field name to the datatype of its values, as an IRI.
    field_datatypes: dict[str, str]
    #: One sentence for every choice made on the ontology's behalf: a renamed
    #: name, a property left out and why, a datatype read as text.
    notes: list[str] = field(default_factory=list)
    #: The ontology as parsed, for ``to_trig(..., include_ontology=True)``.
    ontology: Optional[Graph] = field(default=None, repr=False, compare=False)

    def add_episode_kwargs(self) -> dict:
        """The three arguments ``Graphiti.add_episode`` takes for a custom schema."""
        return {
            "entity_types": self.entity_types,
            "edge_types": self.edge_types,
            "edge_type_map": self.edge_type_map,
        }


def schema_from_ontology(source: Union[str, Path, Graph], format: Optional[str] = None) -> GraphitiSchema:
    """Build Graphiti's entity types, edge types and edge type map from an ontology.

    ``source`` is a path to an RDF file or an already parsed ``rdflib.Graph``.
    Every named class becomes an entity type, every ``owl:ObjectProperty`` an
    edge type and every ``owl:DatatypeProperty`` with a named domain an
    attribute field on the entity types of that domain and its subclasses.
    """
    g = source if isinstance(source, Graph) else Graph().parse(str(source), format=format)
    notes: list[str] = []

    classes = _named_classes(g)
    children: dict[URIRef, set[URIRef]] = defaultdict(set)
    for sub, sup in g.subject_objects(RDFS.subClassOf):
        if sub in classes and sup in classes:
            children[sup].add(sub)
    for a, b in g.subject_objects(OWL.equivalentClass):
        if a in classes and b in classes:
            children[a].add(b)
            children[b].add(a)

    def descendants(c: URIRef) -> set[URIRef]:
        seen = {c}
        stack = [c]
        while stack:
            for child in children.get(stack.pop(), ()):
                if child not in seen:
                    seen.add(child)
                    stack.append(child)
        return seen

    entity_names = _Names(reserved={ENTITY})
    class_name: dict[URIRef, str] = {}
    for c in sorted(classes, key=str):
        local = _local(c)
        wanted = _identifier(local, prefix="C_")
        if wanted != local:
            notes.append(f"Class {c} is the entity type {wanted}, because Graphiti does not accept {local!r} as a label.")
        class_name[c] = entity_names.take(wanted, str(c), notes, "entity type")

    # Attribute fields, one name per datatype property across every type.
    field_names = _Names(reserved=set(ENTITY_NODE_FIELDS))
    fields_of: dict[URIRef, dict[str, tuple[type, str]]] = defaultdict(dict)
    field_iris: dict[str, str] = {}
    field_datatypes: dict[str, str] = {}
    for p in sorted(_subjects_typed(g, OWL.DatatypeProperty), key=str):
        domain, why = _endpoint(g, p, RDFS.domain, classes, descendants)
        if domain is None:
            notes.append(
                f"Datatype property {p} is left out: {why or 'it has no domain'}, "
                "and a Graphiti attribute belongs to an entity type."
            )
            continue
        if not domain:
            notes.append(f"Datatype property {p} is left out: {why}.")
            continue
        local = _local(p)
        wanted = _identifier(local, prefix="p_")
        if wanted in ENTITY_NODE_FIELDS:
            wanted = f"{wanted}_value"
            notes.append(f"Datatype property {p} is the attribute field {wanted}, because Graphiti's EntityNode already has a field {local!r}.")
        elif wanted != local:
            notes.append(f"Datatype property {p} is the attribute field {wanted}, because {local!r} is not a Python name.")
        fname = field_names.take(wanted, str(p), notes, "attribute field")
        datatype, py = _datatype(g, p, notes)
        description = _text(g, p) or _words(local)
        for c in domain:
            fields_of[c][fname] = (py, description)
        field_iris[fname] = str(p)
        field_datatypes[fname] = str(datatype)

    entity_types: dict[str, type[BaseModel]] = {}
    for c in sorted(classes, key=lambda c: class_name[c]):
        # A property's domain already holds every subclass of the class it
        # names, so a class's own entry carries what it inherits.
        name = class_name[c]
        model_fields = {
            fname: (Optional[py], Field(None, description=desc))
            for fname, (py, desc) in sorted(fields_of.get(c, {}).items())
        }
        entity_types[name] = create_model(name, __doc__=_text(g, c) or _words(_local(c)), **model_fields)

    edge_names = _Names(reserved={"RELATES_TO"})
    edge_types: dict[str, type[BaseModel]] = {}
    edge_iris: dict[str, str] = {}
    pairs: dict[tuple[str, str], set[str]] = defaultdict(set)
    for p in sorted(_subjects_typed(g, OWL.ObjectProperty), key=str):
        domain, why_d = _endpoint(g, p, RDFS.domain, classes, descendants)
        range_, why_r = _endpoint(g, p, RDFS.range, classes, descendants)
        if domain == [] or range_ == []:
            notes.append(f"Object property {p} is left out: {why_d or why_r}.")
            continue
        for why in (why_d, why_r):
            if why:
                notes.append(f"Object property {p} is allowed between any entity types, because {why}.")
        local = _local(p)
        ename = edge_names.take(_screaming(local), str(p), notes, "edge type")
        edge_types[ename] = create_model(ename, __doc__=_text(g, p) or _words(local))
        edge_iris[ename] = str(p)
        sources = [class_name[c] for c in domain] if domain else [ENTITY]
        targets = [class_name[c] for c in range_] if range_ else [ENTITY]
        for s in sources:
            for t in targets:
                pairs[(s, t)].add(ename)

    return GraphitiSchema(
        entity_types=entity_types,
        edge_types=edge_types,
        edge_type_map={k: sorted(v) for k, v in sorted(pairs.items())},
        class_iris={class_name[c]: str(c) for c in sorted(classes, key=lambda c: class_name[c])},
        edge_iris=edge_iris,
        field_iris=field_iris,
        field_datatypes=field_datatypes,
        notes=notes,
        ontology=g,
    )


class _Names:
    """Hands out unique names, numbering a second claimant rather than merging it."""

    def __init__(self, reserved: set[str]):
        self._taken = set(reserved)

    def take(self, wanted: str, iri: str, notes: list[str], kind: str) -> str:
        name, n = wanted, 2
        while name in self._taken:
            name, n = f"{wanted}_{n}", n + 1
        if name != wanted:
            notes.append(f"{iri} is the {kind} {name}, because {wanted} was already taken.")
        self._taken.add(name)
        return name


def _named_classes(g: Graph) -> set[URIRef]:
    classes = {c for t in (OWL.Class, RDFS.Class) for c in g.subjects(RDF.type, t) if isinstance(c, URIRef)}
    return classes - {OWL.Thing, OWL.Nothing, RDFS.Resource}


def _subjects_typed(g: Graph, t: URIRef) -> set[URIRef]:
    return {s for s in g.subjects(RDF.type, t) if isinstance(s, URIRef)}


def _endpoint(g, p, pred, classes, descendants) -> tuple[Optional[list[URIRef]], Optional[str]]:
    """The named classes a property's domain (or range) covers.

    ``None`` means no restriction: any entity type. An empty list means the
    stated classes share no subclass, so the property can join nothing.
    Several ``rdfs:domain`` statements are an intersection, as in OWL.
    """
    values = [v for v in g.objects(p, pred) if v != OWL.Thing]
    if not values:
        return None, None
    covered: list[set[URIRef]] = []
    for v in values:
        if isinstance(v, URIRef) and v in classes:
            covered.append(descendants(v))
            continue
        members = _union_members(g, v)
        if members is not None and all(m in classes for m in members):
            covered.append(set().union(*(descendants(m) for m in members)))
            continue
        word = "domain" if pred == RDFS.domain else "range"
        return None, f"its {word} {v} is not a named class or a union of them"
    result = set.intersection(*covered)
    if not result:
        word = "domain" if pred == RDFS.domain else "range"
        return [], f"no class falls under every {word} it states"
    return sorted(result, key=str), None


def _union_members(g: Graph, node) -> Optional[list]:
    if not isinstance(node, BNode):
        return None
    head = g.value(node, OWL.unionOf)
    if head is None:
        return None
    return list(Collection(g, head))


def _datatype(g: Graph, p: URIRef, notes: list[str]) -> tuple[URIRef, type]:
    ranges = sorted({r for r in g.objects(p, RDFS.range) if isinstance(r, URIRef)}, key=str)
    if not ranges:
        return XSD.string, str
    if len(ranges) > 1:
        notes.append(f"Datatype property {p} states {len(ranges)} ranges; its values are read as text.")
        return XSD.string, str
    py = _PYTHON_TYPES.get(ranges[0])
    if py is None:
        notes.append(f"Datatype property {p} has the range {ranges[0]}, which has no Python type here; its values are read as text.")
        return ranges[0], str
    return ranges[0], py


def _text(g: Graph, s) -> Optional[str]:
    """The definition, else the comment, else the label, English or untagged first."""
    for pred in (SKOS.definition, RDFS.comment, RDFS.label):
        values = [o for o in g.objects(s, pred) if isinstance(o, Literal)]
        if not values:
            continue
        english = sorted(str(v) for v in values if v.language is None or v.language.lower().startswith("en"))
        return (english or sorted(str(v) for v in values))[0]
    return None


def _local(iri) -> str:
    m = re.search(r"[^#/:]+$", str(iri))
    return m.group(0) if m else "Thing"


def _identifier(local: str, prefix: str) -> str:
    name = re.sub(r"[^A-Za-z0-9_]", "_", local)
    if not re.match(r"[A-Za-z]", name):
        name = prefix + name
    if keyword.iskeyword(name):
        name = f"{name}_"
    return name


def _screaming(local: str) -> str:
    s = re.sub(r"(?<=[a-z0-9])(?=[A-Z])", "_", local)
    s = re.sub(r"(?<=[A-Z])(?=[A-Z][a-z])", "_", s)
    s = re.sub(r"[^A-Za-z0-9]+", "_", s).strip("_").upper()
    if not s or not s[0].isalpha():
        s = "R_" + s
    return s


def _words(local: str) -> str:
    s = re.sub(r"(?<=[a-z0-9])(?=[A-Z])", " ", local)
    return re.sub(r"[_\-]+", " ", s).strip().lower() or local
