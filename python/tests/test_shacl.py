import pytest

from open_ontologies_lite import OntologyEngine

pytest.importorskip("pyshacl", reason="needs the [shacl] extra")

from open_ontologies_lite.shacl import shacl_validate  # noqa: E402

SHAPES = """
@prefix sh:   <http://www.w3.org/ns/shacl#> .
@prefix xsd:  <http://www.w3.org/2001/XMLSchema#> .
@prefix ex:   <http://example.org/> .

ex:PersonShape a sh:NodeShape ;
  sh:targetClass ex:Person ;
  sh:property [ sh:path ex:name ; sh:minCount 1 ; sh:datatype xsd:string ;
                sh:message "A Person needs exactly one string name." ] .
"""

CONFORMING = """
@prefix ex: <http://example.org/> .
ex:ada a ex:Person ; ex:name "Ada" .
"""

VIOLATING = """
@prefix ex: <http://example.org/> .
ex:ada a ex:Person .
"""


def test_conforming_data_reports_no_violations():
    report = shacl_validate(CONFORMING, SHAPES)
    assert report["conforms"] is True
    assert report["count"] == 0
    assert report["violations"] == []


def test_violation_is_reported_with_focus_node_and_message():
    report = shacl_validate(VIOLATING, SHAPES)
    assert report["conforms"] is False
    assert report["count"] == 1
    v = report["violations"][0]
    assert v["focus_node"] == "http://example.org/ada"
    assert v["path"] == "http://example.org/name"
    assert "name" in v["message"]
    assert v["severity"] == "Violation"
    assert v["constraint"] == "MinCountConstraintComponent"
    assert report["by_severity"] == {"Violation": 1}


def test_validates_the_loaded_store_via_dump():
    """The path the MCP tool actually takes: store -> dump -> pySHACL."""
    eng = OntologyEngine()
    eng.load(VIOLATING)
    report = shacl_validate(eng.dump(), SHAPES)
    assert report["conforms"] is False
    assert report["violations"][0]["focus_node"] == "http://example.org/ada"


def test_dump_roundtrips_through_the_store():
    eng = OntologyEngine()
    eng.load(CONFORMING)
    dumped = eng.dump()
    again = OntologyEngine()
    assert again.load(dumped) == 2


def test_a_datatype_shape_sees_the_datatype_the_document_wrote():
    """#515. The MCP tool validates the union of the loaded graphs. The pyoxigraph
    store under the engine respells `"42"^^xsd:nonNegativeInteger` as
    `"42"^^xsd:integer`, and read back from it a document that conforms was
    reported as violating `sh:datatype`."""
    data = """
    @prefix ex: <http://example.org/> .
    @prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
    ex:ada a ex:Person ; ex:age "42"^^xsd:nonNegativeInteger .
    """
    shapes = """
    @prefix sh: <http://www.w3.org/ns/shacl#> .
    @prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
    @prefix ex: <http://example.org/> .
    ex:AgeShape a sh:NodeShape ;
      sh:targetClass ex:Person ;
      sh:property [ sh:path ex:age ; sh:datatype xsd:nonNegativeInteger ] .
    """
    assert shacl_validate(data, shapes)["conforms"] is True

    eng = OntologyEngine()
    eng.load(data)
    report = shacl_validate(eng.dump_union(), shapes)
    assert report["violations"] == []
    assert report["conforms"] is True
