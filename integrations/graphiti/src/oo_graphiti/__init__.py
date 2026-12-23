# SPDX-FileCopyrightText: 2026 Fabio Rovai
# SPDX-License-Identifier: MIT
"""A bridge between Graphiti's temporal knowledge graphs and Open Ontologies.

:func:`schema_from_ontology` turns an OWL ontology into the entity types, edge
types and edge type map ``Graphiti.add_episode`` takes, and :func:`to_trig`
writes what Graphiti extracted back as TriG, one named graph per edge with its
valid and recorded time, for Open Ontologies to snapshot, query and validate.
"""

from .export import Export, to_trig
from .schema import GraphitiSchema, schema_from_ontology

__all__ = ["Export", "GraphitiSchema", "schema_from_ontology", "to_trig"]
