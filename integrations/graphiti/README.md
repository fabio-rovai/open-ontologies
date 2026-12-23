# oo-graphiti

Graphiti uses an LLM to turn episodes into a knowledge graph that changes over time. This package does two things. It builds Graphiti's schema from an OWL ontology. It writes the graph Graphiti built back out as RDF, so Open Ontologies can check it at any date.

## Install

This package is not on PyPI yet, so you will have to install it from the repository. Python 3.11 or later is required, as graphiti-core 1.x requires it. The bridge needs only rdflib and pydantic. Graphiti is a test dependency.

```bash
pip install -e integrations/graphiti
```

## From an ontology to Graphiti's types

```python
from oo_graphiti import schema_from_ontology

schema = schema_from_ontology("employment.ttl")
await graphiti.add_episode(
    name="hr-2025-03",
    episode_body=text,
    source_description="HR system",
    reference_time=when,
    group_id="hr-demo",
    **schema.add_episode_kwargs(),
)
print(*schema.notes, sep="\n")
```

Every named class becomes an entity type, described by its definition, comment or label, which is the text Graphiti shows the LLM. Every object property becomes an edge type named in capitals with underscores. Every datatype property with a named domain becomes an attribute field on that class and on its subclasses.

Graphiti only matches an edge type when the labels of both nodes match exactly. A works-for edge from Person to Organisation will not match an Employee working for a Company. The edge type map is a list of all the subclasses of the domain and the range.

If Graphiti would not accept a name, then the name is changed and the change is written in the schema notes. For example, a property called name becomes name_value, since Graphiti already uses name.

## From Graphiti back to RDF

```python
from pathlib import Path
from oo_graphiti import to_trig

driver = graphiti.driver
nodes = await driver.entity_node_ops.get_by_group_ids(driver, ["hr-demo"])
edges = await driver.entity_edge_ops.get_by_group_ids(driver, ["hr-demo"])
export = to_trig(nodes, edges, schema, include_ontology=True)
Path("memory.trig").write_text(export.trig)
```

Each edge becomes its own named graph, holding one triple. The time bounds are put in the default graph (the layout the temporal tools read). Nodes are in one graph, with no time bounds, so they appear in every snapshot.

| Graphiti | Open Ontologies |
|---|---|
| `valid_at` | `t:validFrom` |
| `invalid_at` | `t:validTo` |
| `created_at` | `t:recordedAt` |
| `expired_at` | `gx:expiredAt`, not `t:recordedUntil` |

Graphiti marks an edge expired when it sets the date the fact stopped being true. It still keeps the fact. The export does not treat that time as the end of the record, otherwise Open Ontologies would forget a fact that the memory still holds.

Graphiti overwrites an edge when it closes it and keeps no earlier version. So a snapshot as of a date reads each edge recorded by then, with the end date it has now.

If the ontology has no name for a label, a relation or an attribute, the export will keep it anyway and count it. Nothing Graphiti extracted will be dropped.

When you load a file, that file will replace the store, so we need to pass `include_ontology=True` to write the ontology into the same file as the memory.

## Checking the memory

```text
onto_load   path: memory.trig
onto_temporal_snapshot   valid_at: 2025-06-01
onto_shacl  shapes: one-employer.ttl   valid_at: 2025-06-01
```

In the test memory, Bob joined Globex in September 2024, and Graphiti never closed his Acme job. On 1 June 2025 the shape flags Bob and nobody else. On 1 June 2024 everything conforms.

With no date, the check is refused. Reading every version at once would give Alice two employers at the same time. This has never happened.

## Tests

The Python tests check the output against Graphiti's own validators and edge matching. The Rust test loads the same fixture into Open Ontologies and pins the snapshots and the SHACL verdicts.

```bash
pip install -e "integrations/graphiti[test]"
pytest integrations/graphiti
cargo test --test graphiti_bridge_test
```
