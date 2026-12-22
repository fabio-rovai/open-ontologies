"""The engine reasons over, counts and saves the literals the document wrote (#515).

WHERE THE LITERAL WAS LOST. A `pyoxigraph.Store` keeps a literal of an XSD value type
by value and gives it back in the canonical form of the primitive type:
`"01"^^xsd:nonNegativeInteger` goes in and `"1"^^xsd:integer` comes out. It happens
when the quad is INSERTED, by `load`, `bulk_load`, `add`, `extend` and `INSERT DATA`
alike, so nothing that reads the store afterwards can get the literal back: two
spellings of one value on one subject and property are a single stored triple.
`ox.parse`, `ox.Literal` and `ox.serialize` keep the literal. Measured on pyoxigraph
0.5.12, 0.5.13 and 0.5.14; `test_the_literal_is_lost_when_pyoxigraph_stores_it` holds
it, and the day that test fails the side table in `as_written.py` has nothing left to
do.

WHAT THAT COST. The engine read every term back from that store, so the reasoner was
never shown `"1"^^xsd:nonNegativeInteger`, the one cardinality `cls-maxqc3` (row 33 of
the built-in table) matches, and the rule could fire on no document. A saved or
converted document carried `xsd:integer` where the one loaded said `xsd:int`, and
`stats` counted one triple where the document wrote two.

The Rust engine keeps the literal, through the patched Oxigraph `Cargo.toml` pins.
`cls_maxqc3_fires_on_the_canonical_one_and_on_nothing_else` in
`tests/same_as_rules_test.rs` is the same control and the same near misses as the
ones below, and `tests/fixtures/horn-coverage/cls-maxqc3.ttl` is where the two engines
are compared on the rule.
"""

import pyoxigraph as ox
import pytest

from open_ontologies_lite import OntologyEngine

XSD = "http://www.w3.org/2001/XMLSchema#"
SAME_AS = "<http://www.w3.org/2002/07/owl#sameAs>"
# The one spelling of the cardinality `cls-maxqc3` fires on, and the same value
# written another way.
ONE = f'"1"^^<{XSD}nonNegativeInteger>'
PADDED = f'"01"^^<{XSD}nonNegativeInteger>'

PREFIXES = """
@prefix : <http://ex.org/> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
"""

# The two triples of the issue.
TWO_SPELLINGS = (
    PREFIXES
    + """
:R owl:maxQualifiedCardinality "1"^^xsd:nonNegativeInteger .
:R :p "01"^^xsd:nonNegativeInteger .
"""
)


def ex(local):
    return f"<http://ex.org/{local}>"


def statement(literal, graph=""):
    return f"<http://ex.org/s> <http://ex.org/p> {literal} {graph}.\n"


def lines(text):
    return sorted(line for line in text.split("\n") if line)


def asserted(engine, directory, **kwargs):
    """What the reasoner started from, read out of the certificate it wrote."""
    engine.reason_horn(directory, check=False, **kwargs)
    return [
        tuple(line.split("\t"))
        for line in (directory / "asserted.tsv").read_text("utf-8").split("\n")
        if line
    ]


def conclusions(directory):
    out = set()
    for line in (directory / "horn.tsv").read_text("utf-8").split("\n"):
        if line:
            fields = line.split("\t")
            at = 2 + 2 * int(fields[1])
            out.add(tuple(fields[at : at + 3]))
    return out


def fired(report):
    return {r["name"]: r["derivations"] for r in report["certificate"]["by_rule"] if r["derivations"]}


def restricted(cardinality):
    """A qualified maximum on `:p` to `:C`, and a `:u` with two fillers in `:C`."""
    return (
        PREFIXES
        + f"""
:R owl:maxQualifiedCardinality {cardinality} ; owl:onProperty :p ; owl:onClass :C .
:u a :R ; :p :a , :b .
:a a :C .
:b a :C .
"""
    )


# ── The root cause, and the one thing the fix assumes about it ──────────────


def test_the_literal_is_lost_when_pyoxigraph_stores_it():
    """The parser hands the literal over as written; the store does not hand it back."""
    (parsed,) = ox.parse(statement(PADDED).encode(), format=ox.RdfFormat.N_TRIPLES)
    assert str(parsed.object) == PADDED

    store = ox.Store()
    store.add(parsed)
    (stored,) = store
    assert str(stored.object) == f'"1"^^<{XSD}integer>'

    # Both spellings of the value are one stored triple, so the store cannot say
    # which of them a document wrote, or that it wrote both.
    store.add(ox.Quad(parsed.subject, parsed.predicate, ox.Literal("1", datatype=ox.NamedNode(XSD + "integer"))))
    assert len(store) == 1


@pytest.mark.parametrize(
    "literal",
    [
        ox.Literal("chat"),
        ox.Literal("01"),
        ox.Literal(" 1.0 "),
        ox.Literal("chat", language="fr"),
        ox.Literal("01", language="en-gb"),
    ],
    ids=str,
)
def test_pyoxigraph_stores_a_string_as_written(literal):
    """`AsWrittenStore` asks the store how it spelled a quad only when the object is a
    typed literal or a triple term. That is sound for as long as this holds."""
    quad = ox.Quad(ox.NamedNode("http://ex.org/s"), ox.NamedNode("http://ex.org/p"), literal)
    store = ox.Store()
    store.add(quad)
    assert list(store) == [quad]


# ── (a) The engine sees the literal as written ──────────────────────────────


def test_the_reasoner_starts_from_the_literals_the_document_wrote(tmp_path):
    engine = OntologyEngine()
    engine.load(TWO_SPELLINGS)
    objects = sorted(o for _, _, o in asserted(engine, tmp_path))
    assert objects == sorted([ONE, PADDED])


def test_two_spellings_of_one_value_are_two_triples():
    engine = OntologyEngine()
    assert engine.load(PREFIXES + ':s :p "1"^^xsd:integer , "01"^^xsd:integer .') == 2
    assert engine.stats()["triples"] == 2
    assert lines(engine.dump("ntriples")) == lines(
        statement(f'"01"^^<{XSD}integer>') + statement(f'"1"^^<{XSD}integer>')
    )


@pytest.mark.parametrize("first,second", [("1", "01"), ("01", "1")])
def test_a_spelling_loaded_later_does_not_replace_the_one_loaded_before(first, second):
    """The store holds one triple for both. Whichever arrives first, both are kept."""
    engine = OntologyEngine()
    engine.load(statement(f'"{first}"^^<{XSD}integer>'), "ntriples")
    engine.load(statement(f'"{second}"^^<{XSD}integer>'), "ntriples")
    engine.load(statement(f'"{second}"^^<{XSD}integer>'), "ntriples")
    assert engine.stats()["triples"] == 2
    assert lines(engine.dump("ntriples")) == lines(
        statement(f'"01"^^<{XSD}integer>') + statement(f'"1"^^<{XSD}integer>')
    )


# What the store does to each, on pyoxigraph 0.5.13, is on the right.
AS_WRITTEN = [
    f'"1"^^<{XSD}nonNegativeInteger>',  # "1"^^xsd:integer
    f'"01"^^<{XSD}nonNegativeInteger>',  # "1"^^xsd:integer
    f'"5"^^<{XSD}int>',  # "5"^^xsd:integer
    f'"+5"^^<{XSD}integer>',  # "5"^^xsd:integer
    f'"4.0"^^<{XSD}decimal>',  # "4"^^xsd:decimal
    f'"1.0E0"^^<{XSD}double>',  # "1"^^xsd:double
    f'"1.0"^^<{XSD}float>',  # "1"^^xsd:float
    f'"1"^^<{XSD}boolean>',  # "true"^^xsd:boolean
    f'"2026-12-21T10:00:00+00:00"^^<{XSD}dateTime>',  # "2026-12-21T10:00:00Z"^^xsd:dateTime
    f'"2026-12-21T10:00:00Z"^^<{XSD}dateTimeStamp>',  # the same lexical form, ^^xsd:dateTime
    f'"PT24H"^^<{XSD}duration>',  # "P1D"^^xsd:duration
    f'"P12M"^^<{XSD}yearMonthDuration>',  # "P1Y"^^xsd:yearMonthDuration
    # Left alone by the store, and so by the engine.
    f'"99999999999999999999"^^<{XSD}nonNegativeInteger>',
    f'"abc"^^<{XSD}integer>',
    f'"2026-12-21"^^<{XSD}date>',
    '"chat"@fr',
    '"plain"',
]


@pytest.mark.parametrize("literal", AS_WRITTEN)
def test_a_dumped_or_saved_document_has_the_literal_the_one_loaded_had(literal, tmp_path):
    engine = OntologyEngine()
    engine.load(statement(literal), "ntriples")
    assert engine.dump("ntriples") == statement(literal)
    assert engine.dump("nquads") == statement(literal)

    for name in ("out.nt", "out.ttl", "out.rdf", "out.nq"):
        path = tmp_path / name
        engine.save(str(path))
        (saved,) = ox.parse(path=str(path))
        assert str(saved.object) == literal, name

    (union,) = ox.parse(engine.dump_union(), format=ox.RdfFormat.TURTLE)
    assert str(union.object) == literal


@pytest.mark.parametrize("literal", AS_WRITTEN)
def test_a_converted_document_has_the_literal_the_source_had(literal):
    turtle = OntologyEngine.convert(statement(literal), "ntriples", "turtle")
    assert OntologyEngine.convert(turtle, "turtle", "ntriples") == statement(literal)


def test_a_literal_in_a_named_graph_is_kept_as_written(tmp_path):
    graph = "<http://ex.org/g> "
    engine = OntologyEngine()
    engine.load(statement(PADDED, graph) + statement(f'"7"^^<{XSD}int>'), "nquads")

    assert lines(engine.dump("nquads")) == lines(
        statement(PADDED, graph) + statement(f'"7"^^<{XSD}int>')
    )
    # A triples-only format writes the default graph alone, as it did.
    assert engine.dump("ntriples") == statement(f'"7"^^<{XSD}int>')
    assert asserted(engine, tmp_path / "named", graphs=["http://ex.org/g"]) == [
        (ex("s"), ex("p"), PADDED)
    ]
    assert asserted(engine, tmp_path / "default") == [(ex("s"), ex("p"), f'"7"^^<{XSD}int>')]
    assert sorted(o for _, _, o in asserted(engine, tmp_path / "all", graphs="all")) == sorted(
        [PADDED, f'"7"^^<{XSD}int>']
    )


def test_a_literal_inside_a_triple_term_is_kept_as_written():
    line = f"<http://ex.org/s> <http://ex.org/p> <<( <http://ex.org/a> <http://ex.org/b> {PADDED} )>> .\n"
    engine = OntologyEngine()
    engine.load(line, "ntriples")
    assert engine.dump("ntriples") == line


def test_clear_forgets_how_the_cleared_literals_were_written():
    engine = OntologyEngine()
    engine.load(statement(f'"01"^^<{XSD}integer>'), "ntriples")
    engine.clear()
    assert engine.stats()["triples"] == 0
    engine.load(statement(f'"1"^^<{XSD}integer>'), "ntriples")
    assert engine.dump("ntriples") == statement(f'"1"^^<{XSD}integer>')


# ── (b) cls-maxqc3 fires through the Python engine ──────────────────────────


def test_cls_maxqc3_fires_through_the_python_engine(tmp_path):
    """The control of the Rust test, through `OntologyEngine`.

    The Rust engine, handed this document and the same table (`reason --rules`),
    writes these four steps and no other: measured on 22 December 2026, and
    compared on every run by the coverage fixture. The table row has no guard on
    `?y1` and `?y2`, so each filler is identified with itself as well as with the
    other. The hardcoded arm of the `owl-rl-ext` profile leaves the reflexive pair
    out and writes two.
    """
    engine = OntologyEngine()
    engine.load(restricted('"1"^^xsd:nonNegativeInteger'))
    report = engine.reason_horn(tmp_path, check=False)

    assert fired(report) == {"cls-maxqc3": 4}
    a, b = ex("a"), ex("b")
    assert conclusions(tmp_path) == {
        (a, SAME_AS, a),
        (a, SAME_AS, b),
        (b, SAME_AS, a),
        (b, SAME_AS, b),
    }
    assert (ex("R"), "<http://www.w3.org/2002/07/owl#maxQualifiedCardinality>", ONE) in asserted(
        engine, tmp_path / "again"
    )


@pytest.mark.parametrize(
    "cardinality",
    [
        '"01"^^xsd:nonNegativeInteger',
        '"1"^^xsd:integer',
        "1",
        '"1"^^xsd:int',
        '"1"^^xsd:positiveInteger',
        '"0"^^xsd:nonNegativeInteger',
        '"2"^^xsd:nonNegativeInteger',
    ],
)
def test_cls_maxqc3_fires_on_no_other_spelling_of_the_cardinality(cardinality, tmp_path):
    """The rule compares the cardinality by its spelling, as the checkers do. Every
    one of the first five is stored as the same `"1"^^xsd:integer`, so an engine
    that read the store back could tell none of them from the control."""
    engine = OntologyEngine()
    engine.load(restricted(cardinality))
    report = engine.reason_horn(tmp_path, check=False)
    assert fired(report) == {}
    assert conclusions(tmp_path) == set()


# ── What the fix must not cost ──────────────────────────────────────────────


def test_two_documents_that_reuse_a_blank_node_label_keep_their_nodes_apart():
    """A blank node label is scoped to its document. `Store.load` renamed every
    one, and `ox.parse` does not unless it is asked to."""
    engine = OntologyEngine()
    engine.load(f'_:x <http://ex.org/p> "01"^^<{XSD}int> .\n', "ntriples")
    engine.load(f'_:x <http://ex.org/p> "02"^^<{XSD}int> .\n', "ntriples")
    subjects = {line.split(" ")[0] for line in lines(engine.dump("ntriples"))}
    assert len(subjects) == 2 and "_:x" not in subjects


def test_a_document_that_does_not_parse_loads_none_of_its_triples():
    engine = OntologyEngine()
    engine.load(statement(PADDED), "ntriples")
    broken = (
        f'<http://ex.org/t> <http://ex.org/p> "02"^^<{XSD}int> .\n'
        "<http://ex.org/t> <http://ex.org/p> oops .\n"
    )
    with pytest.raises(SyntaxError):
        engine.load(broken, "ntriples")
    assert engine.stats()["triples"] == 1
    assert engine.dump("ntriples") == statement(PADDED)


def test_a_quad_put_into_the_store_directly_is_still_reasoned_over_and_saved(tmp_path):
    """`engine.store` stays the one record of which quads there are. A quad that
    did not come through `load` is read as the store spells it, since nothing
    else is known about it."""
    engine = OntologyEngine()
    engine.load(statement(PADDED), "ntriples")
    engine.store.add(
        ox.Quad(
            ox.NamedNode("http://ex.org/t"),
            ox.NamedNode("http://ex.org/p"),
            ox.Literal("02", datatype=ox.NamedNode(XSD + "int")),
        )
    )
    direct = f'<http://ex.org/t> <http://ex.org/p> "2"^^<{XSD}integer> .\n'
    assert lines(engine.dump("ntriples")) == lines(statement(PADDED) + direct)
    assert engine.stats()["triples"] == 2
    assert len(asserted(engine, tmp_path)) == 2

    engine.store.remove(next(iter(engine.store.quads_for_pattern(ox.NamedNode("http://ex.org/s"), None, None))))
    assert engine.dump("ntriples") == direct
    assert engine.stats()["triples"] == 1


def test_sparql_still_answers_from_the_store():
    """The limit that is left. A query is answered by the pyoxigraph store, which
    compares by value and spells a result its own way: matching `1` finds the
    literal written `"01"`, and the row carries `"1"`. The 0.5 evaluator does the
    same to a literal typed in the query text, so no store could change it."""
    engine = OntologyEngine()
    engine.load(statement(f'"01"^^<{XSD}integer>'), "ntriples")
    assert engine.query("ASK { ?s ?p 1 }")["boolean"] is True
    assert engine.query("SELECT ?o WHERE { ?s ?p ?o }")["rows"] == [{"o": "1"}]
    assert engine.query(f'SELECT ("01"^^<{XSD}integer> AS ?o) WHERE {{}}')["rows"] == [{"o": "1"}]
