"""A pyoxigraph store that gives every literal back as the document wrote it.

A `pyoxigraph.Store` keeps a literal of an XSD value type by value. Whatever was
written, what comes back is the canonical form of the primitive type:

    written                                        given back
    "1"^^xsd:nonNegativeInteger                    "1"^^xsd:integer
    "01"^^xsd:nonNegativeInteger                   "1"^^xsd:integer
    "5"^^xsd:int                                   "5"^^xsd:integer
    "4.0"^^xsd:decimal                             "4"^^xsd:decimal
    "1.0E0"^^xsd:double                            "1"^^xsd:double
    "1"^^xsd:boolean                               "true"^^xsd:boolean
    "2026-12-21T10:00:00+00:00"^^xsd:dateTime      "2026-12-21T10:00:00Z"^^xsd:dateTime
    "PT24H"^^xsd:duration                          "P1D"^^xsd:duration

The literal is lost when the quad is inserted, whichever of `load`, `bulk_load`,
`add`, `extend` and `INSERT DATA` inserts it, and two spellings of one value on
one subject and property become a single stored triple. So no reader of the
store can recover what was written: iteration, `quads_for_pattern`, `dump` and
SPARQL results all give the store's spelling. `ox.parse` gives the document's.
Measured on pyoxigraph 0.5.12, 0.5.13 and 0.5.14 (#515).

A reasoner cannot work from that. The Lean checkers compare terms as strings,
and the built-in rule `cls-maxqc3` names the literal `"1"^^xsd:nonNegativeInteger`,
which such a store never holds. The Rust engine does not have the problem,
because it builds against an Oxigraph patched to keep the literal (#335); a
wheel from PyPI cannot be patched.

# What this does about it

`AsWrittenStore` parses a document with `ox.parse`, puts each quad into a
`pyoxigraph.Store`, and asks the store how it spelled the ones it could have
respelled. Where the answer differs from the document, the document's spelling
is remembered beside the stored quad. Reading goes through the store and
substitutes what was remembered, so a quad comes back once for every spelling a
document gave it, in the store's own order.

The store stays the one record of WHICH quads there are, and it is the same
object SPARQL runs against. Keeping every parsed quad instead would have needed
no question to the store at all, and was measured at about a kilobyte a quad on
top of it (49 MB to 97 MB of peak memory for the 47,224 quads of
`case-studies/skills-england-occupational-maps/ontology/occupational-map.ttl`);
what is remembered here is the respelled quads alone, which in that file is
none. It would also have made a second record of the graph, which a quad put
into `.store` directly would not be in.

# What it does not do

SPARQL is answered by the pyoxigraph store. A query matches a literal by value
and a result carries the store's spelling. The 0.5 evaluator does the same to a
literal typed in the query text, with nothing stored at all, so this is not
something a store can change.

A quad added to or removed from `.store` directly is honoured: it is read, or
not read, as the store has it. One added that way is read in the store's
spelling, or in a document's where a document wrote the same value.
"""

from __future__ import annotations

from typing import Iterator

import pyoxigraph as ox

_XSD_STRING = ox.NamedNode("http://www.w3.org/2001/XMLSchema#string")


def _may_be_respelled(term) -> bool:
    """Is this an object the store might hand back spelled another way?

    A literal with a datatype of its own, or a triple term, which can hold one.
    A plain string and a language-tagged string are stored as written, and
    `test_pyoxigraph_stores_a_string_as_written` fails if that stops being so.
    They are most of the literals in an ontology, which is why they are not
    asked about.
    """
    if isinstance(term, ox.Literal):
        return term.language is None and term.datatype != _XSD_STRING
    return isinstance(term, ox.Triple)


class AsWrittenStore:
    """A `pyoxigraph.Store`, and the spelling of every quad it respelled.

    `load`, `dump`, `quads_for_pattern`, iteration, `len` and `clear` are the
    `pyoxigraph.Store` methods of the same names, so this goes wherever a store
    is read. `.store` is the store itself, for SPARQL.
    """

    def __init__(self) -> None:
        self.store = ox.Store()
        # A stored quad the documents spelled differently -> every spelling
        # they gave it, in the order they arrived. A dict for its ordering.
        self._written: dict[ox.Quad, dict[ox.Quad, None]] = {}

    def load(self, input=None, format=None, *, path=None, base_iri=None) -> None:
        """Parse one document and add its quads.

        The document is parsed twice. The first pass keeps nothing and is there
        for its syntax error, so a document that does not parse adds none of its
        quads, as with `Store.load`. The second pass adds a quad at a time and
        never holds the document as a list of terms.

        Blank nodes are renamed, as `Store.load` renames them: a label is scoped
        to its document, and two documents that both say `_:x` do not mean the
        same node.
        """
        if hasattr(input, "read"):
            input = input.read()

        def quads():
            return ox.parse(input, format, path=path, base_iri=base_iri, rename_blank_nodes=True)

        for _ in quads():
            pass
        for quad in quads():
            self.add(quad)

    def add(self, quad: ox.Quad) -> None:
        """Add one quad, and remember its spelling if the store changes it."""
        if not _may_be_respelled(quad.object):
            self.store.add(quad)
            return
        stored = self._stored(quad)
        if stored is None:
            # Nothing held this value, so whatever was remembered about it
            # belonged to a quad that has since been taken out of the store.
            self.store.add(quad)
            stored = self._stored(quad)
            self._written.pop(stored, None)
            if stored != quad:
                self._written[stored] = {quad: None}
        elif stored in self._written:
            self._written[stored][quad] = None
        elif stored != quad:
            # The value was there under the store's own spelling, and nothing
            # was remembered: that spelling is one a document wrote, or one
            # put into the store directly. It stays, beside the new one.
            self._written[stored] = {stored: None, quad: None}

    def _stored(self, quad: ox.Quad) -> ox.Quad | None:
        """The quad as the store spells it, if the store holds its value.

        The store matches an object by value, so the pattern finds the quad
        under whatever spelling it was given.
        """
        return next(
            self.store.quads_for_pattern(quad.subject, quad.predicate, quad.object, quad.graph_name),
            None,
        )

    def quads_for_pattern(self, subject, predicate, object, graph_name=None) -> Iterator[ox.Quad]:
        """The quads the store matches, each as the documents wrote it.

        The matching is the store's, so an object is still matched by value.
        """
        for stored in self.store.quads_for_pattern(subject, predicate, object, graph_name):
            yield from self._written.get(stored, (stored,))

    def __iter__(self) -> Iterator[ox.Quad]:
        return self.quads_for_pattern(None, None, None)

    def __len__(self) -> int:
        return len(self.store) + sum(
            len(spellings) - 1
            for stored, spellings in self._written.items()
            if stored in self.store
        )

    def clear(self) -> None:
        self.store.clear()
        self._written.clear()

    def dump(self, output=None, format=None, *, from_graph=None):
        """Serialise every quad, or the triples of one graph, as written."""
        if from_graph is None:
            return ox.serialize(iter(self), output, format)
        triples = (quad.triple for quad in self.quads_for_pattern(None, None, None, from_graph))
        return ox.serialize(triples, output, format)
