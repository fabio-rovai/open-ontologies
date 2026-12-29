// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Whether the graph the `owl-dl` path reasons over is an OWL 2 DL ontology.
//!
//! # Why the tableau needs this
//!
//! The tableau in `src/tableaux.rs` reads every graph it is given. It does not
//! ask whether that graph is inside OWL 2 DL, and an answer over a graph that
//! is not is not an OWL 2 DL answer. The plainest case is a number restriction
//! on a transitive property: OWL 2 DL forbids it because satisfiability is
//! undecidable once it is allowed, so a tableau that reads it is no longer a
//! decision procedure and its `satisfiable` means nothing about the ontology.
//! Nothing in the output said so. This module says so, and names every
//! restriction the graph breaks.
//!
//! # What is checked, and on whose authority
//!
//! The W3C "OWL 2 Web Ontology Language Structural Specification and
//! Functional-Style Syntax (Second Edition)" lists in Section 3 what an OWL 2
//! DL ontology must satisfy, and the "OWL 2 Mapping to RDF Graphs (Second
//! Edition)" says, in Section 3, which RDF graphs denote an ontology at all.
//! Each violation this module reports carries the section it breaks:
//!
//! - Section 11.2, Restriction on Simple Roles, with "simple" as defined in
//!   Section 11.1.
//! - Section 11.2, Restriction on the Property Hierarchy (a regular order must
//!   exist for the property chains).
//! - Section 11.2, Restrictions on the Usage of Anonymous Individuals.
//! - Section 11.2, Restriction on owl:topDataProperty.
//! - Section 11.2, Restrictions on Datatypes, with Section 5.2 for reserved
//!   datatype IRIs and Section 9.4 for defined datatypes.
//! - Section 5.8.1, Typing Constraints of OWL 2 DL, split into the two things
//!   it requires: every entity used is declared as what it is used as, and no
//!   IRI is two kinds of property, or both a class and a datatype.
//! - Sections 2.4 and 5.1 to 5.6, the reserved vocabulary.
//! - Mapping to RDF Graphs, Section 3: lists the patterns cannot match
//!   (Table 3), restrictions that are untyped, named, or without exactly one
//!   property or constraint (Table 13), values no pattern reads (a literal in
//!   ObjectHasValue, an IRI in DataHasValue), cardinalities that are not
//!   non-negative integers, and n-ary constructs with too few operands.
//!
//! What is NOT checked is listed in [`NOT_CHECKED`] and printed beside the
//! verdict, so a clean report is never read as more than it is.
//!
//! # Reading the graph
//!
//! The input is the triple list the tableau parses (`GraphStore::all_triples`),
//! read through the same `TripleIndex` and the same `rdf:List` walker
//! (`walk_list_checked`) that the tableau, `dlp.rs` and `rulesyntax.rs` share.
//! The tableau's own `ParseResult` cannot be the input: it keeps only what the
//! tableau reasons with, in the form it reasons with. Declarations and data
//! properties are gone by the time it exists, and an irreflexive property is
//! a class axiom there, while the global restrictions are about what the
//! ontology wrote. [`Ontology::read`] collects that; [`check`] is a pure
//! function of the result.
//!
//! # The verdict, and what it does to the answer
//!
//! [`Report::answer_holds_for`] has three values. With no violation the
//! tableau's answer is an answer for this ontology, and the `owl-dl` result is
//! what it was before this module existed, plus the `owl2_dl` section.
//!
//! When every violation is a missing declaration or a restriction without
//! `rdf:type owl:Restriction`, the typing triples are read from use
//! ([`infer_declarations`]) and the tableau reads the graph with them added,
//! in a store of its own ([`run_tableau`]). The answer then holds for this
//! ontology with inferred declarations, and `consistent` and `complete` are
//! the tableau's. This matters because the tableau reads an undeclared entity
//! its own way: an assertion on a property no declaration makes an object
//! property gets no edge, and a restriction without its type is read as a
//! named class, so a graph whose repair is inconsistent came back
//! `consistent: true` from the graph as given. The triples are never written
//! to the store, and a materialising run writes only the subsumptions the
//! tableau also derives from the graph as given. An entity whose use gives it
//! two kinds of property, or does not say which kind it is, gets no reading.
//!
//! With any other violation, or no reading, the answer holds only for the
//! fragment the tableau read: the result then reports `complete: false` and
//! withholds `consistent: true`.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::tableaux::TripleIndex;

// ── Vocabulary, spelled the way `GraphStore::all_triples` spells it ─────

const RDF_NS: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const RDFS_NS: &str = "<http://www.w3.org/2000/01/rdf-schema#";
const XSD_NS: &str = "<http://www.w3.org/2001/XMLSchema#";
const OWL_NS: &str = "<http://www.w3.org/2002/07/owl#";

const RDF_TYPE: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>";
const RDF_FIRST: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#first>";
const RDF_REST: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#rest>";
const RDF_NIL: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#nil>";
const RDFS_SUBCLASS: &str = "<http://www.w3.org/2000/01/rdf-schema#subClassOf>";
const RDFS_SUBPROP: &str = "<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>";
const RDFS_DOMAIN: &str = "<http://www.w3.org/2000/01/rdf-schema#domain>";
const RDFS_RANGE: &str = "<http://www.w3.org/2000/01/rdf-schema#range>";
const RDFS_DATATYPE: &str = "<http://www.w3.org/2000/01/rdf-schema#Datatype>";
const RDFS_LITERAL: &str = "<http://www.w3.org/2000/01/rdf-schema#Literal>";

const OWL_CLASS: &str = "<http://www.w3.org/2002/07/owl#Class>";
const OWL_THING: &str = "<http://www.w3.org/2002/07/owl#Thing>";
const OWL_NOTHING: &str = "<http://www.w3.org/2002/07/owl#Nothing>";
const OWL_OBJECT_PROPERTY: &str = "<http://www.w3.org/2002/07/owl#ObjectProperty>";
const OWL_DATATYPE_PROPERTY: &str = "<http://www.w3.org/2002/07/owl#DatatypeProperty>";
const OWL_ANNOTATION_PROPERTY: &str = "<http://www.w3.org/2002/07/owl#AnnotationProperty>";
const OWL_ONTOLOGY_PROPERTY: &str = "<http://www.w3.org/2002/07/owl#OntologyProperty>";
const OWL_NAMED_INDIVIDUAL: &str = "<http://www.w3.org/2002/07/owl#NamedIndividual>";
const OWL_DATA_RANGE: &str = "<http://www.w3.org/2002/07/owl#DataRange>";
const OWL_RESTRICTION: &str = "<http://www.w3.org/2002/07/owl#Restriction>";
const OWL_ON_PROPERTY: &str = "<http://www.w3.org/2002/07/owl#onProperty>";
const OWL_ON_PROPERTIES: &str = "<http://www.w3.org/2002/07/owl#onProperties>";
const OWL_SOME_VALUES: &str = "<http://www.w3.org/2002/07/owl#someValuesFrom>";
const OWL_ALL_VALUES: &str = "<http://www.w3.org/2002/07/owl#allValuesFrom>";
const OWL_HAS_VALUE: &str = "<http://www.w3.org/2002/07/owl#hasValue>";
const OWL_HAS_SELF: &str = "<http://www.w3.org/2002/07/owl#hasSelf>";
const OWL_MIN_CARD: &str = "<http://www.w3.org/2002/07/owl#minCardinality>";
const OWL_MAX_CARD: &str = "<http://www.w3.org/2002/07/owl#maxCardinality>";
const OWL_CARD: &str = "<http://www.w3.org/2002/07/owl#cardinality>";
const OWL_MIN_QCARD: &str = "<http://www.w3.org/2002/07/owl#minQualifiedCardinality>";
const OWL_MAX_QCARD: &str = "<http://www.w3.org/2002/07/owl#maxQualifiedCardinality>";
const OWL_QCARD: &str = "<http://www.w3.org/2002/07/owl#qualifiedCardinality>";
const OWL_ON_CLASS: &str = "<http://www.w3.org/2002/07/owl#onClass>";
const OWL_ON_DATA_RANGE: &str = "<http://www.w3.org/2002/07/owl#onDataRange>";
const OWL_INTERSECTION: &str = "<http://www.w3.org/2002/07/owl#intersectionOf>";
const OWL_UNION: &str = "<http://www.w3.org/2002/07/owl#unionOf>";
const OWL_COMPLEMENT: &str = "<http://www.w3.org/2002/07/owl#complementOf>";
const OWL_ONE_OF: &str = "<http://www.w3.org/2002/07/owl#oneOf>";
const OWL_ON_DATATYPE: &str = "<http://www.w3.org/2002/07/owl#onDatatype>";
const OWL_WITH_RESTRICTIONS: &str = "<http://www.w3.org/2002/07/owl#withRestrictions>";
const OWL_DATATYPE_COMPLEMENT: &str = "<http://www.w3.org/2002/07/owl#datatypeComplementOf>";
const OWL_EQUIV_CLASS: &str = "<http://www.w3.org/2002/07/owl#equivalentClass>";
const OWL_DISJOINT_WITH: &str = "<http://www.w3.org/2002/07/owl#disjointWith>";
const OWL_DISJOINT_UNION: &str = "<http://www.w3.org/2002/07/owl#disjointUnionOf>";
const OWL_ALL_DISJOINT_CLASSES: &str = "<http://www.w3.org/2002/07/owl#AllDisjointClasses>";
const OWL_ALL_DISJOINT_PROPERTIES: &str = "<http://www.w3.org/2002/07/owl#AllDisjointProperties>";
const OWL_ALL_DIFFERENT: &str = "<http://www.w3.org/2002/07/owl#AllDifferent>";
const OWL_MEMBERS: &str = "<http://www.w3.org/2002/07/owl#members>";
const OWL_DISTINCT_MEMBERS: &str = "<http://www.w3.org/2002/07/owl#distinctMembers>";
const OWL_EQUIV_PROPERTY: &str = "<http://www.w3.org/2002/07/owl#equivalentProperty>";
const OWL_PROPERTY_DISJOINT_WITH: &str = "<http://www.w3.org/2002/07/owl#propertyDisjointWith>";
const OWL_INVERSE_OF: &str = "<http://www.w3.org/2002/07/owl#inverseOf>";
const OWL_CHAIN: &str = "<http://www.w3.org/2002/07/owl#propertyChainAxiom>";
const OWL_HAS_KEY: &str = "<http://www.w3.org/2002/07/owl#hasKey>";
const OWL_SAME_AS: &str = "<http://www.w3.org/2002/07/owl#sameAs>";
const OWL_DIFFERENT_FROM: &str = "<http://www.w3.org/2002/07/owl#differentFrom>";
const OWL_NEGATIVE_ASSERTION: &str = "<http://www.w3.org/2002/07/owl#NegativePropertyAssertion>";
const OWL_SOURCE_INDIVIDUAL: &str = "<http://www.w3.org/2002/07/owl#sourceIndividual>";
const OWL_TARGET_INDIVIDUAL: &str = "<http://www.w3.org/2002/07/owl#targetIndividual>";
const OWL_ASSERTION_PROPERTY: &str = "<http://www.w3.org/2002/07/owl#assertionProperty>";
const OWL_TARGET_VALUE: &str = "<http://www.w3.org/2002/07/owl#targetValue>";
const RDFS_CLASS: &str = "<http://www.w3.org/2000/01/rdf-schema#Class>";
const RDF_PROPERTY: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#Property>";
const OWL_FUNCTIONAL: &str = "<http://www.w3.org/2002/07/owl#FunctionalProperty>";
const OWL_INV_FUNCTIONAL: &str = "<http://www.w3.org/2002/07/owl#InverseFunctionalProperty>";
const OWL_TRANSITIVE: &str = "<http://www.w3.org/2002/07/owl#TransitiveProperty>";
const OWL_SYMMETRIC: &str = "<http://www.w3.org/2002/07/owl#SymmetricProperty>";
const OWL_ASYMMETRIC: &str = "<http://www.w3.org/2002/07/owl#AsymmetricProperty>";
const OWL_REFLEXIVE: &str = "<http://www.w3.org/2002/07/owl#ReflexiveProperty>";
const OWL_IRREFLEXIVE: &str = "<http://www.w3.org/2002/07/owl#IrreflexiveProperty>";
const OWL_TOP_OBJECT: &str = "<http://www.w3.org/2002/07/owl#topObjectProperty>";
const OWL_BOTTOM_OBJECT: &str = "<http://www.w3.org/2002/07/owl#bottomObjectProperty>";
const OWL_TOP_DATA: &str = "<http://www.w3.org/2002/07/owl#topDataProperty>";
const OWL_BOTTOM_DATA: &str = "<http://www.w3.org/2002/07/owl#bottomDataProperty>";
const XSD_STRING: &str = "<http://www.w3.org/2001/XMLSchema#string>";
const XSD_BOOLEAN: &str = "<http://www.w3.org/2001/XMLSchema#boolean>";
const RDF_PLAIN_LITERAL: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#PlainLiteral>";

/// The OWL 2 datatype map, Section 4 of the structural specification, minus
/// `rdfs:Literal`, which Section 11.2 names separately.
const DATATYPE_MAP: &[&str] = &[
    "<http://www.w3.org/2002/07/owl#real>",
    "<http://www.w3.org/2002/07/owl#rational>",
    "<http://www.w3.org/2001/XMLSchema#decimal>",
    "<http://www.w3.org/2001/XMLSchema#integer>",
    "<http://www.w3.org/2001/XMLSchema#nonNegativeInteger>",
    "<http://www.w3.org/2001/XMLSchema#nonPositiveInteger>",
    "<http://www.w3.org/2001/XMLSchema#positiveInteger>",
    "<http://www.w3.org/2001/XMLSchema#negativeInteger>",
    "<http://www.w3.org/2001/XMLSchema#long>",
    "<http://www.w3.org/2001/XMLSchema#int>",
    "<http://www.w3.org/2001/XMLSchema#short>",
    "<http://www.w3.org/2001/XMLSchema#byte>",
    "<http://www.w3.org/2001/XMLSchema#unsignedLong>",
    "<http://www.w3.org/2001/XMLSchema#unsignedInt>",
    "<http://www.w3.org/2001/XMLSchema#unsignedShort>",
    "<http://www.w3.org/2001/XMLSchema#unsignedByte>",
    "<http://www.w3.org/2001/XMLSchema#double>",
    "<http://www.w3.org/2001/XMLSchema#float>",
    "<http://www.w3.org/2001/XMLSchema#string>",
    "<http://www.w3.org/2001/XMLSchema#normalizedString>",
    "<http://www.w3.org/2001/XMLSchema#token>",
    "<http://www.w3.org/2001/XMLSchema#language>",
    "<http://www.w3.org/2001/XMLSchema#Name>",
    "<http://www.w3.org/2001/XMLSchema#NCName>",
    "<http://www.w3.org/2001/XMLSchema#NMTOKEN>",
    "<http://www.w3.org/2001/XMLSchema#boolean>",
    "<http://www.w3.org/2001/XMLSchema#hexBinary>",
    "<http://www.w3.org/2001/XMLSchema#base64Binary>",
    "<http://www.w3.org/2001/XMLSchema#anyURI>",
    "<http://www.w3.org/2001/XMLSchema#dateTime>",
    "<http://www.w3.org/2001/XMLSchema#dateTimeStamp>",
    "<http://www.w3.org/1999/02/22-rdf-syntax-ns#XMLLiteral>",
    "<http://www.w3.org/1999/02/22-rdf-syntax-ns#PlainLiteral>",
];

/// The datatypes whose values are integers, for the `NN_INT(n)` pattern of
/// the mapping's Table 13: a cardinality literal must have a non-negative
/// integer as its VALUE, so `"1"^^xsd:string` does not match it.
const INTEGER_DATATYPES: &[&str] = &[
    "<http://www.w3.org/2001/XMLSchema#integer>",
    "<http://www.w3.org/2001/XMLSchema#nonNegativeInteger>",
    "<http://www.w3.org/2001/XMLSchema#positiveInteger>",
    "<http://www.w3.org/2001/XMLSchema#nonPositiveInteger>",
    "<http://www.w3.org/2001/XMLSchema#long>",
    "<http://www.w3.org/2001/XMLSchema#int>",
    "<http://www.w3.org/2001/XMLSchema#short>",
    "<http://www.w3.org/2001/XMLSchema#byte>",
    "<http://www.w3.org/2001/XMLSchema#unsignedLong>",
    "<http://www.w3.org/2001/XMLSchema#unsignedInt>",
    "<http://www.w3.org/2001/XMLSchema#unsignedShort>",
    "<http://www.w3.org/2001/XMLSchema#unsignedByte>",
];

/// Section 5.5: the annotation properties OWL 2 builds in.
const BUILT_IN_ANNOTATION_PROPERTIES: &[&str] = &[
    "<http://www.w3.org/2000/01/rdf-schema#label>",
    "<http://www.w3.org/2000/01/rdf-schema#comment>",
    "<http://www.w3.org/2000/01/rdf-schema#seeAlso>",
    "<http://www.w3.org/2000/01/rdf-schema#isDefinedBy>",
    "<http://www.w3.org/2002/07/owl#deprecated>",
    "<http://www.w3.org/2002/07/owl#versionInfo>",
    "<http://www.w3.org/2002/07/owl#priorVersion>",
    "<http://www.w3.org/2002/07/owl#backwardCompatibleWith>",
    "<http://www.w3.org/2002/07/owl#incompatibleWith>",
];

/// Reserved IRIs that the mapping uses as PREDICATES of its own patterns, so a
/// triple with one of them is structure, never an assertion. Anything else in
/// a reserved namespace used as a predicate is a property named by reserved
/// vocabulary, which Sections 5.3 to 5.5 forbid.
const STRUCTURAL_PREDICATES: &[&str] = &[
    RDF_TYPE,
    RDF_FIRST,
    RDF_REST,
    RDFS_SUBCLASS,
    RDFS_SUBPROP,
    RDFS_DOMAIN,
    RDFS_RANGE,
    OWL_ON_PROPERTY,
    OWL_ON_PROPERTIES,
    OWL_SOME_VALUES,
    OWL_ALL_VALUES,
    OWL_HAS_VALUE,
    OWL_HAS_SELF,
    OWL_MIN_CARD,
    OWL_MAX_CARD,
    OWL_CARD,
    OWL_MIN_QCARD,
    OWL_MAX_QCARD,
    OWL_QCARD,
    OWL_ON_CLASS,
    OWL_ON_DATA_RANGE,
    OWL_INTERSECTION,
    OWL_UNION,
    OWL_COMPLEMENT,
    OWL_ONE_OF,
    OWL_ON_DATATYPE,
    OWL_WITH_RESTRICTIONS,
    OWL_DATATYPE_COMPLEMENT,
    OWL_EQUIV_CLASS,
    OWL_DISJOINT_WITH,
    OWL_DISJOINT_UNION,
    OWL_MEMBERS,
    OWL_DISTINCT_MEMBERS,
    OWL_EQUIV_PROPERTY,
    OWL_PROPERTY_DISJOINT_WITH,
    OWL_INVERSE_OF,
    OWL_CHAIN,
    OWL_HAS_KEY,
    OWL_SAME_AS,
    OWL_DIFFERENT_FROM,
    OWL_SOURCE_INDIVIDUAL,
    OWL_TARGET_INDIVIDUAL,
    OWL_ASSERTION_PROPERTY,
    OWL_TARGET_VALUE,
    "<http://www.w3.org/2002/07/owl#imports>",
    "<http://www.w3.org/2002/07/owl#versionIRI>",
    "<http://www.w3.org/2002/07/owl#annotatedSource>",
    "<http://www.w3.org/2002/07/owl#annotatedProperty>",
    "<http://www.w3.org/2002/07/owl#annotatedTarget>",
    // SWRL rules and the facets of a datatype restriction are structure too;
    // the facets are checked nowhere else, see `NOT_CHECKED`.
    "<http://www.w3.org/2001/XMLSchema#minInclusive>",
    "<http://www.w3.org/2001/XMLSchema#maxInclusive>",
    "<http://www.w3.org/2001/XMLSchema#minExclusive>",
    "<http://www.w3.org/2001/XMLSchema#maxExclusive>",
    "<http://www.w3.org/2001/XMLSchema#minLength>",
    "<http://www.w3.org/2001/XMLSchema#maxLength>",
    "<http://www.w3.org/2001/XMLSchema#length>",
    "<http://www.w3.org/2001/XMLSchema#pattern>",
    "<http://www.w3.org/2001/XMLSchema#totalDigits>",
    "<http://www.w3.org/2001/XMLSchema#fractionDigits>",
    "<http://www.w3.org/1999/02/22-rdf-syntax-ns#langRange>",
];

/// Reserved IRIs that are the vocabulary of `rdf:type` itself: a type triple
/// with one of these as object is a declaration or structure, not a class
/// assertion. Anything else reserved in that position is a class named by
/// reserved vocabulary (Section 5.1).
const STRUCTURAL_TYPES: &[&str] = &[
    OWL_CLASS,
    OWL_THING,
    OWL_NOTHING,
    OWL_OBJECT_PROPERTY,
    OWL_DATATYPE_PROPERTY,
    OWL_ANNOTATION_PROPERTY,
    OWL_ONTOLOGY_PROPERTY,
    OWL_NAMED_INDIVIDUAL,
    OWL_DATA_RANGE,
    OWL_RESTRICTION,
    OWL_ALL_DISJOINT_CLASSES,
    OWL_ALL_DISJOINT_PROPERTIES,
    OWL_ALL_DIFFERENT,
    OWL_NEGATIVE_ASSERTION,
    OWL_FUNCTIONAL,
    OWL_INV_FUNCTIONAL,
    OWL_TRANSITIVE,
    OWL_SYMMETRIC,
    OWL_ASYMMETRIC,
    OWL_REFLEXIVE,
    OWL_IRREFLEXIVE,
    RDFS_DATATYPE,
    "<http://www.w3.org/2002/07/owl#Ontology>",
    "<http://www.w3.org/2002/07/owl#Axiom>",
    "<http://www.w3.org/2002/07/owl#Annotation>",
    "<http://www.w3.org/2002/07/owl#DeprecatedClass>",
    "<http://www.w3.org/2002/07/owl#DeprecatedProperty>",
    RDFS_CLASS,
    RDF_PROPERTY,
    "<http://www.w3.org/1999/02/22-rdf-syntax-ns#List>",
];

/// The construct named by the defect of a restriction with no
/// `rdf:type owl:Restriction`, the one mapping defect a typing triple repairs.
pub const UNTYPED_RESTRICTION: &str = "rdf:type owl:Restriction";

/// What this module does not look at. Printed beside every verdict.
pub const NOT_CHECKED: &[&str] = &[
    "Mapping to RDF Graphs Section 3.2.5 requires the graph to be empty once every pattern has \
     been matched. Only the patterns named in the violations here are checked; any other \
     triple the reverse mapping would leave behind (for example `x rdf:type rdf:Property` on \
     an IRI typed nothing else) is not detected",
    "Mapping to RDF Graphs Table 4: the graph is not required to carry exactly one owl:Ontology \
     header, because the store holds whatever was loaded, headers or not",
    "imports: only the triples in the store are checked; an owl:imports target that was not \
     loaded is not fetched, and its axioms are not part of this verdict",
    "Section 5.7: lexical forms are not checked against the lexical space of their datatype, \
     except that a cardinality must be a non-negative integer",
    "Section 7.5: constraining facets are not checked against the facet space of the datatype \
     they restrict",
    "Sections 7.1, 7.2, 8.4, 9.3.5 and 9.4: the arity of data ranges is not checked",
    "literals in annotation assertions and ontology annotations: their datatypes are not \
     checked against the datatype map. The OWL API's OWL2DLProfile does not check them either",
    "Section 3.1 ontology and version IRIs, and Section 2.4's requirement that every IRI be \
     absolute: the store only holds IRIs its parser accepted",
    "Mapping Tables 12 and 13 write `rdf:type owl:Class` on every blank-node Boolean class \
     expression and enumeration, and `rdf:type rdfs:Datatype` on every blank-node data range. A \
     blank node carrying owl:intersectionOf, owl:unionOf, owl:complementOf, owl:oneOf, \
     owl:onDatatype or owl:datatypeComplementOf without that type is read as if it had it, \
     which is how the OWL API and the tableau both read it. A restriction without \
     `rdf:type owl:Restriction` IS reported, because the tableau reads it as a named class, \
     and the type is one of the triples inferred_declarations can add",
    "Section 11.2, the third condition on the anonymous individual graph (each tree holds an \
     anonymous individual with at most one assertion linking it to a named individual): read as \
     written it rejects the example Section 11.2 gives as allowed, where _:a1 is linked to \
     a:Francis, a:Meg, a:Chris and a:Stewie, so it is not applied. The forest condition and the \
     one-assertion-per-pair condition are",
];

fn is_iri(t: &str) -> bool {
    t.starts_with('<')
}
fn is_blank(t: &str) -> bool {
    t.starts_with("_:")
}
fn is_literal(t: &str) -> bool {
    t.starts_with('"')
}
fn is_reserved(t: &str) -> bool {
    [RDF_NS, RDFS_NS, XSD_NS, OWL_NS].iter().any(|ns| t.starts_with(ns))
}

/// The datatype of a literal in N-Triples spelling: `"v"^^<dt>`, `"v"@lang`
/// (`rdf:PlainLiteral` in OWL 2) or `"v"` (`xsd:string`).
fn literal_datatype(lit: &str) -> String {
    if lit.ends_with('>')
        && let Some(i) = lit.rfind("\"^^<")
    {
        return lit[i + 3..].to_string();
    }
    if let Some(close) = lit.rfind('"')
        && lit[close..].starts_with("\"@")
    {
        return RDF_PLAIN_LITERAL.to_string();
    }
    XSD_STRING.to_string()
}

/// The lexical form of a literal in N-Triples spelling, unescaped only as far
/// as a cardinality or a boolean needs.
fn literal_lexical(lit: &str) -> &str {
    let rest = &lit[1..];
    match rest.rfind('"') {
        Some(end) => &rest[..end],
        None => rest,
    }
}

// ── The structural reading ──────────────────────────────────────────────

/// The six kinds of entity a declaration can introduce (Section 5.8).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EntityKind {
    Class,
    Datatype,
    ObjectProperty,
    DataProperty,
    AnnotationProperty,
    NamedIndividual,
}

impl EntityKind {
    pub fn word(self) -> &'static str {
        match self {
            EntityKind::Class => "Class",
            EntityKind::Datatype => "Datatype",
            EntityKind::ObjectProperty => "ObjectProperty",
            EntityKind::DataProperty => "DataProperty",
            EntityKind::AnnotationProperty => "AnnotationProperty",
            EntityKind::NamedIndividual => "NamedIndividual",
        }
    }

    fn rdf_type(self) -> &'static str {
        match self {
            EntityKind::Class => "owl:Class",
            EntityKind::Datatype => "rdfs:Datatype",
            EntityKind::ObjectProperty => "owl:ObjectProperty",
            EntityKind::DataProperty => "owl:DatatypeProperty",
            EntityKind::AnnotationProperty => "owl:AnnotationProperty",
            EntityKind::NamedIndividual => "owl:NamedIndividual",
        }
    }

    /// The class a declaration of this kind types its entity with (Table 7).
    fn rdf_type_iri(self) -> &'static str {
        match self {
            EntityKind::Class => OWL_CLASS,
            EntityKind::Datatype => RDFS_DATATYPE,
            EntityKind::ObjectProperty => OWL_OBJECT_PROPERTY,
            EntityKind::DataProperty => OWL_DATATYPE_PROPERTY,
            EntityKind::AnnotationProperty => OWL_ANNOTATION_PROPERTY,
            EntityKind::NamedIndividual => OWL_NAMED_INDIVIDUAL,
        }
    }

    fn owl_api_undeclared(self) -> &'static str {
        match self {
            EntityKind::Class => "UseOfUndeclaredClass",
            EntityKind::Datatype => "UseOfUndeclaredDatatype",
            EntityKind::ObjectProperty => "UseOfUndeclaredObjectProperty",
            EntityKind::DataProperty => "UseOfUndeclaredDataProperty",
            EntityKind::AnnotationProperty | EntityKind::NamedIndividual => {
                "UseOfUndeclaredAnnotationProperty"
            }
        }
    }

    fn is_property(self) -> bool {
        matches!(
            self,
            EntityKind::ObjectProperty | EntityKind::DataProperty | EntityKind::AnnotationProperty
        )
    }

    /// Section 5.8.1: two kinds no IRI may be at once.
    fn excludes(self, other: EntityKind) -> bool {
        self != other
            && ((self.is_property() && other.is_property())
                || matches!(
                    (self, other),
                    (EntityKind::Class, EntityKind::Datatype) | (EntityKind::Datatype, EntityKind::Class)
                ))
    }
}

/// An object property expression: a named property or its inverse.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ope {
    pub property: String,
    pub inverse: bool,
}

impl Ope {
    pub fn named(property: &str) -> Self {
        Ope { property: property.to_string(), inverse: false }
    }
    /// `INV(OPE)` of Section 11.1.
    pub fn inv(&self) -> Self {
        Ope { property: self.property.clone(), inverse: !self.inverse }
    }
    pub fn render(&self) -> String {
        if self.inverse {
            format!("ObjectInverseOf({})", self.property)
        } else {
            self.property.clone()
        }
    }
}

/// An object property expression standing where Section 11.2 requires a simple
/// one, with the construct that puts it there.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SimpleUse {
    pub construct: &'static str,
    pub ope: Ope,
}

/// `SubObjectPropertyOf( ObjectPropertyChain( chain ) sup )`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Chain {
    pub chain: Vec<Ope>,
    pub sup: Ope,
}

/// How an IRI is used, with the first place it was seen so a violation can
/// say where to look.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Uses {
    pub count: usize,
    pub first: String,
}

impl Uses {
    fn describe(&self) -> String {
        if self.count == 1 {
            format!("once, as {}", self.first)
        } else {
            format!("{} times, the first as {}", self.count, self.first)
        }
    }
}

/// The parts of an RDF graph the OWL 2 DL conditions are stated over.
///
/// Everything here is what the graph SAYS; nothing is judged until [`check`].
/// The one exception is `mapping_defects`: a graph that the reverse mapping
/// cannot read at all has no structure to judge, so the defect is recorded
/// where it is met.
#[derive(Clone, Debug, Default)]
pub struct Ontology {
    /// Declarations: Table 7 of the mapping, with Table 6's OWL 1 forms.
    pub declared: BTreeMap<String, BTreeSet<EntityKind>>,
    /// Positions that fix the kind of the IRI in them.
    pub used: BTreeMap<String, BTreeMap<EntityKind, Uses>>,
    /// Properties used only where the RDF does not say which kind they are
    /// (an assertion's predicate, `rdfs:subPropertyOf` between two undeclared
    /// properties, `owl:FunctionalProperty` alone).
    pub property_uses: BTreeMap<String, Uses>,
    /// `x p "literal"` with `p` used nowhere else.
    pub literal_valued: BTreeSet<String>,
    pub sub_object_properties: Vec<(Ope, Ope)>,
    pub equivalent_object_properties: Vec<(Ope, Ope)>,
    pub inverse_object_properties: Vec<(Ope, Ope)>,
    pub symmetric: Vec<Ope>,
    pub transitive: Vec<Ope>,
    pub chains: Vec<Chain>,
    pub simple_required: Vec<SimpleUse>,
    /// `owl:FunctionalProperty` on a property whose kind is settled only once
    /// every use has been read.
    pub functional: Vec<String>,
    /// `ObjectPropertyAssertion( p s o )`.
    pub object_property_assertions: Vec<(String, String, String)>,
    /// Anonymous individuals in the four axiom types and two class
    /// expressions Section 11.2 keeps them out of.
    pub anonymous_in_forbidden: Vec<(String, &'static str)>,
    /// `DatatypeDefinition( DT DR )`: the datatypes `DR` mentions, once per
    /// definition.
    pub datatype_definitions: BTreeMap<String, Vec<BTreeSet<String>>>,
    /// Datatypes in `DatatypeRestriction( DT ... )`.
    pub restricted_datatypes: BTreeSet<String>,
    /// Datatypes of literals outside annotations.
    pub literal_datatypes: BTreeMap<String, Uses>,
    /// Triples that use `owl:topDataProperty` anywhere but the super-property
    /// of `rdfs:subPropertyOf`.
    pub top_data_property_uses: Vec<String>,
    pub reserved_individuals: BTreeMap<String, Uses>,
    /// IRIs typed `rdfs:Class` or `rdf:Property` and nothing the mapping reads
    /// as a declaration. Table 5 drops those triples only beside an OWL
    /// declaration, so on their own they declare nothing.
    pub rdfs_typed: BTreeMap<String, &'static str>,
    pub reserved_annotation_properties: BTreeMap<String, Uses>,
    pub mapping_defects: Vec<Violation>,
    /// Blank nodes that carry `owl:onProperty` and no `rdf:type owl:Restriction`.
    pub untyped_restrictions: BTreeSet<String>,
    /// IRIs that are the individual of a `ClassAssertion`.
    pub asserted_individuals: BTreeSet<String>,
}

impl Ontology {
    /// Read the triples the tableau reads, in `GraphStore::all_triples`
    /// spelling.
    pub fn read(triples: &[(String, String, String)]) -> Self {
        Reader::new(triples).run()
    }

    fn declares(&self, iri: &str, kind: EntityKind) -> bool {
        built_in(iri, kind) || self.declared.get(iri).is_some_and(|k| k.contains(&kind))
    }
}

/// Table 5 of the structural specification: the declarations every ontology
/// has without writing them.
fn built_in(iri: &str, kind: EntityKind) -> bool {
    match kind {
        EntityKind::Class => iri == OWL_THING || iri == OWL_NOTHING,
        EntityKind::ObjectProperty => iri == OWL_TOP_OBJECT || iri == OWL_BOTTOM_OBJECT,
        EntityKind::DataProperty => iri == OWL_TOP_DATA || iri == OWL_BOTTOM_DATA,
        EntityKind::Datatype => iri == RDFS_LITERAL || DATATYPE_MAP.contains(&iri),
        EntityKind::AnnotationProperty => BUILT_IN_ANNOTATION_PROPERTIES.contains(&iri),
        EntityKind::NamedIndividual => false,
    }
}

fn built_in_any(iri: &str) -> Option<EntityKind> {
    [
        EntityKind::Class,
        EntityKind::ObjectProperty,
        EntityKind::DataProperty,
        EntityKind::Datatype,
        EntityKind::AnnotationProperty,
    ]
    .into_iter()
    .find(|&k| built_in(iri, k))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PropKind {
    Object,
    Data,
    Annotation,
    /// Declared as two kinds of property. That is reported once, as a typing
    /// conflict, and the axioms on it are not read as either kind, so one
    /// punned property does not cascade into a violation per axiom.
    Conflicted,
    Unknown,
}

struct Reader<'a> {
    triples: &'a [(String, String, String)],
    index: TripleIndex,
    types: HashMap<&'a str, BTreeSet<&'a str>>,
    by_subject: HashMap<&'a str, Vec<(&'a str, &'a str)>>,
    /// The kind-fixing uses read before the axioms, so that how an axiom
    /// reads a property never depends on the order the triples come in.
    settled: BTreeMap<String, BTreeSet<EntityKind>>,
    out: Ontology,
    /// Which list head first claimed each list cell, for Table 3's "lists
    /// that share tails, and lists that cross".
    cells: HashMap<String, String>,
    walked_heads: BTreeSet<String>,
}

impl<'a> Reader<'a> {
    fn new(triples: &'a [(String, String, String)]) -> Self {
        let mut types: HashMap<&'a str, BTreeSet<&'a str>> = HashMap::new();
        let mut by_subject: HashMap<&'a str, Vec<(&'a str, &'a str)>> = HashMap::new();
        for (s, p, o) in triples {
            if p == RDF_TYPE {
                types.entry(s.as_str()).or_default().insert(o.as_str());
            }
            by_subject.entry(s.as_str()).or_default().push((p.as_str(), o.as_str()));
        }
        Reader {
            triples,
            index: TripleIndex::new(triples),
            types,
            by_subject,
            settled: BTreeMap::new(),
            out: Ontology::default(),
            cells: HashMap::new(),
            walked_heads: BTreeSet::new(),
        }
    }

    fn has_type(&self, node: &str, ty: &str) -> bool {
        self.types.get(node).is_some_and(|t| t.contains(ty))
    }

    fn defect(&mut self, construct: &str, entities: Vec<String>, detail: String) {
        self.out.mapping_defects.push(Violation {
            kind: Kind::RdfMapping,
            construct: construct.to_string(),
            entities,
            detail,
            owl_api: None,
        });
    }

    fn use_as(&mut self, iri: &str, kind: EntityKind, position: &str) {
        if !is_iri(iri) {
            return;
        }
        let u = self.out.used.entry(iri.to_string()).or_default().entry(kind).or_default();
        if u.count == 0 {
            u.first = position.to_string();
        }
        u.count += 1;
    }

    fn property_use(&mut self, iri: &str, position: &str) {
        if !is_iri(iri) {
            return;
        }
        let u = self.out.property_uses.entry(iri.to_string()).or_default();
        if u.count == 0 {
            u.first = position.to_string();
        }
        u.count += 1;
    }

    /// The kind of property a node is, from declarations alone.
    fn prop_kind(&self, node: &str) -> PropKind {
        if is_blank(node) {
            return if self.index.object(node, OWL_INVERSE_OF).is_some() {
                PropKind::Object
            } else {
                PropKind::Unknown
            };
        }
        let declared: Vec<PropKind> = [
            (EntityKind::ObjectProperty, PropKind::Object),
            (EntityKind::DataProperty, PropKind::Data),
            (EntityKind::AnnotationProperty, PropKind::Annotation),
        ]
        .into_iter()
        .filter(|(k, _)| self.out.declares(node, *k))
        .map(|(_, p)| p)
        .collect();
        match declared.as_slice() {
            [one] => return *one,
            [] => {}
            _ => return PropKind::Conflicted,
        }
        let settled = self.settled.get(node);
        let has = |k: EntityKind| settled.is_some_and(|s| s.contains(&k));
        match (has(EntityKind::ObjectProperty), has(EntityKind::DataProperty)) {
            (true, false) => PropKind::Object,
            (false, true) => PropKind::Data,
            _ => PropKind::Unknown,
        }
    }

    /// A data range, as the reverse mapping tells one from a class expression:
    /// a declared or built-in datatype, any IRI in the `xsd:` namespace, or a
    /// blank node typed `rdfs:Datatype` (Table 12).
    fn is_data_range(&self, node: &str) -> bool {
        if is_iri(node) {
            return self.out.declares(node, EntityKind::Datatype)
                || node.starts_with(XSD_NS)
                || node == RDFS_LITERAL
                || node.starts_with("<http://www.w3.org/1999/02/22-rdf-syntax-ns#")
                    && (node.ends_with("PlainLiteral>")
                        || node.ends_with("XMLLiteral>")
                        || node.ends_with("langString>"));
        }
        self.has_type(node, RDFS_DATATYPE)
            || self.has_type(node, OWL_DATA_RANGE)
            || self.index.object(node, OWL_ON_DATATYPE).is_some()
            || self.index.object(node, OWL_DATATYPE_COMPLEMENT).is_some()
    }

    /// The object property expression a node denotes (Table 11).
    fn ope(&mut self, node: &str, position: &str) -> Option<Ope> {
        if is_iri(node) {
            self.use_as(node, EntityKind::ObjectProperty, position);
            return Some(Ope::named(node));
        }
        if is_blank(node) {
            let of = self.index.objects(node, OWL_INVERSE_OF);
            if of.len() == 1 && is_iri(&of[0]) {
                self.use_as(&of[0], EntityKind::ObjectProperty, position);
                return Some(Ope { property: of[0].clone(), inverse: true });
            }
            self.defect(
                "ObjectInverseOf",
                vec![node.to_string()],
                format!(
                    "a blank node used as an object property expression must carry exactly one \
                     owl:inverseOf naming an object property (Mapping Table 11); this one carries {}",
                    of.len()
                ),
            );
        }
        None
    }

    /// Walk the `rdf:List` at `head`, reporting what Table 3 forbids.
    fn list(&mut self, owner: &str, predicate: &str, head: &str) -> Vec<String> {
        let (items, defect) = self.index.walk_list_checked(head);
        let what = predicate.trim_start_matches(OWL_NS).trim_end_matches('>');
        if let Some(d) = defect {
            let why = d.describe();
            self.defect(
                "rdf:List",
                vec![owner.to_string()],
                format!(
                    "the owl:{what} list of {owner} is malformed: {why} (Mapping Table 3)"
                ),
            );
        }
        if self.walked_heads.insert(head.to_string()) {
            let mut cell = head.to_string();
            for _ in 0..crate::tableaux::MAX_LIST_CELLS {
                if cell == RDF_NIL {
                    break;
                }
                let firsts = self.index.objects(&cell, RDF_FIRST).len();
                let rests = self.index.objects(&cell, RDF_REST);
                if firsts > 1 || rests.len() > 1 {
                    self.defect(
                        "rdf:List",
                        vec![owner.to_string()],
                        format!(
                            "a cell of the owl:{what} list of {owner} has {firsts} rdf:first and \
                             {} rdf:rest, so two lists match one set of nodes (Mapping Table 3)",
                            rests.len()
                        ),
                    );
                }
                if let Some(prev) = self.cells.get(&cell)
                    && prev != head
                {
                    let prev = prev.clone();
                    self.defect(
                        "rdf:List",
                        vec![owner.to_string()],
                        format!(
                            "the owl:{what} list of {owner} shares the cell {cell} with the list \
                             starting at {prev}: lists that share tails or cross do not match the \
                             list pattern (Mapping Table 3)"
                        ),
                    );
                    break;
                }
                self.cells.insert(cell.clone(), head.to_string());
                match rests.first() {
                    Some(r) => cell = r.clone(),
                    None => break,
                }
            }
        }
        items
    }

    fn arity(&mut self, construct: &str, owner: &str, n: usize, min: usize, owl_api: &'static str) {
        if n < min {
            self.out.mapping_defects.push(Violation {
                kind: Kind::RdfMapping,
                construct: construct.to_string(),
                entities: vec![owner.to_string()],
                detail: format!(
                    "{construct} needs at least {min} operand(s) and {owner} gives it {n}; the \
                     mapping's patterns carry the bound (`n ≥ {min}`), so this graph does not map \
                     to the construct at all"
                ),
                owl_api: Some(owl_api),
            });
        }
    }

    fn individual(&mut self, node: &str, position: &str) {
        if is_iri(node) && is_reserved(node) {
            let u = self.out.reserved_individuals.entry(node.to_string()).or_default();
            if u.count == 0 {
                u.first = position.to_string();
            }
            u.count += 1;
        }
    }

    fn literal(&mut self, lit: &str, position: &str) {
        let dt = literal_datatype(lit);
        let u = self.out.literal_datatypes.entry(dt).or_default();
        if u.count == 0 {
            u.first = position.to_string();
        }
        u.count += 1;
    }

    fn class(&mut self, node: &str, position: &str) {
        if is_iri(node) {
            self.use_as(node, EntityKind::Class, position);
        }
    }

    fn datatype(&mut self, node: &str, position: &str) {
        if is_iri(node) {
            self.use_as(node, EntityKind::Datatype, position);
        }
    }

    fn run(mut self) -> Ontology {
        self.declarations();
        self.restrictions();
        self.expressions();
        self.settle();
        self.axioms();
        self.top_data_property();
        self.out
    }

    /// Freeze the kinds the restrictions fixed, plus the object properties
    /// `owl:inverseOf`, chains and the object-only characteristics name, before
    /// any axiom is read against them.
    fn settle(&mut self) {
        let mut settled: BTreeMap<String, BTreeSet<EntityKind>> = BTreeMap::new();
        for (iri, uses) in &self.out.used {
            settled.entry(iri.clone()).or_default().extend(uses.keys().copied());
        }
        let mut object = |x: &str| {
            if is_iri(x) {
                settled.entry(x.to_string()).or_default().insert(EntityKind::ObjectProperty);
            }
        };
        for (s, p, o) in self.triples {
            match p.as_str() {
                OWL_INVERSE_OF => {
                    object(s);
                    object(o);
                }
                OWL_CHAIN => {
                    object(s);
                    for i in self.index.walk_list_checked(o).0 {
                        object(&i);
                    }
                }
                RDF_TYPE if matches!(o.as_str(), OWL_ASYMMETRIC | OWL_REFLEXIVE | OWL_IRREFLEXIVE) => object(s),
                _ => {}
            }
        }
        self.settled = settled;
    }

    /// Table 7, with Table 6 (OWL 1 characteristics that imply an object
    /// property) and Table 5's `owl:OntologyProperty`.
    fn declarations(&mut self) {
        for (s, ts) in &self.types {
            if !is_iri(s) {
                continue;
            }
            for t in ts {
                if *t == RDFS_CLASS {
                    self.out.rdfs_typed.insert(s.to_string(), "rdfs:Class");
                }
                if *t == RDF_PROPERTY {
                    self.out.rdfs_typed.insert(s.to_string(), "rdf:Property");
                }
                let kind = match *t {
                    OWL_CLASS => EntityKind::Class,
                    RDFS_DATATYPE => EntityKind::Datatype,
                    OWL_OBJECT_PROPERTY | OWL_TRANSITIVE | OWL_SYMMETRIC | OWL_INV_FUNCTIONAL => {
                        EntityKind::ObjectProperty
                    }
                    OWL_DATATYPE_PROPERTY => EntityKind::DataProperty,
                    OWL_ANNOTATION_PROPERTY | OWL_ONTOLOGY_PROPERTY => EntityKind::AnnotationProperty,
                    OWL_NAMED_INDIVIDUAL => EntityKind::NamedIndividual,
                    _ => continue,
                };
                self.out.declared.entry(s.to_string()).or_default().insert(kind);
            }
        }
    }

    /// Table 13's restrictions, one blank node at a time.
    fn restrictions(&mut self) {
        let mut nodes: BTreeSet<&str> = BTreeSet::new();
        for (s, p, o) in self.triples {
            if (p == RDF_TYPE && o == OWL_RESTRICTION) || p == OWL_ON_PROPERTY || p == OWL_ON_PROPERTIES {
                nodes.insert(s.as_str());
            }
        }
        for r in nodes {
            self.restriction(r);
        }
    }

    fn restriction(&mut self, r: &str) {
        if !self.has_type(r, OWL_RESTRICTION) {
            self.defect(
                UNTYPED_RESTRICTION,
                vec![r.to_string()],
                format!(
                    "{r} carries owl:onProperty but is not typed owl:Restriction, and every \
                     restriction pattern of Mapping Table 13 needs that type; the tableau reads \
                     such a node as a named class, not as a restriction"
                ),
            );
            if is_blank(r) {
                self.out.untyped_restrictions.insert(r.to_string());
            }
            return;
        }
        if is_iri(r) {
            self.defect(
                "owl:Restriction",
                vec![r.to_string()],
                format!(
                    "{r} is an IRI typed owl:Restriction; Mapping Table 13 reads a restriction \
                     only from a blank node"
                ),
            );
        }
        let props = self.index.objects(r, OWL_ON_PROPERTY);
        let n_props = self.index.objects(r, OWL_ON_PROPERTIES);
        if props.len() + n_props.len() != 1 {
            self.defect(
                "owl:Restriction",
                vec![r.to_string()],
                format!(
                    "a restriction needs exactly one owl:onProperty or owl:onProperties (Mapping \
                     Table 13) and {r} carries {} owl:onProperty and {} owl:onProperties: {}",
                    props.len(),
                    n_props.len(),
                    props.join(", ")
                ),
            );
        }
        const CONSTRAINTS: [&str; 10] = [
            OWL_SOME_VALUES,
            OWL_ALL_VALUES,
            OWL_HAS_VALUE,
            OWL_HAS_SELF,
            OWL_MIN_CARD,
            OWL_MAX_CARD,
            OWL_CARD,
            OWL_MIN_QCARD,
            OWL_MAX_QCARD,
            OWL_QCARD,
        ];
        let present: Vec<(&str, Vec<String>)> = CONSTRAINTS
            .iter()
            .map(|c| (*c, self.index.objects(r, c)))
            .filter(|(_, v)| !v.is_empty())
            .collect();
        let on_class = self.index.objects(r, OWL_ON_CLASS);
        let on_range = self.index.objects(r, OWL_ON_DATA_RANGE);
        if present.len() != 1 || present[0].1.len() != 1 {
            let found: Vec<String> = present
                .iter()
                .map(|(c, v)| format!("{} x{}", c.trim_start_matches(OWL_NS).trim_end_matches('>'), v.len()))
                .collect();
            self.defect(
                "owl:Restriction",
                vec![r.to_string()],
                format!(
                    "a restriction needs exactly one constraint with exactly one value (Mapping \
                     Table 13) and {r} carries {}",
                    if found.is_empty() { "none".to_string() } else { found.join(", ") }
                ),
            );
        }
        let Some((constraint, values)) = present.first().cloned() else { return };
        let qualified = matches!(constraint, OWL_MIN_QCARD | OWL_MAX_QCARD | OWL_QCARD);
        if qualified && on_class.len() + on_range.len() != 1 {
            self.defect(
                "owl:Restriction",
                vec![r.to_string()],
                format!(
                    "a qualified cardinality needs exactly one owl:onClass or owl:onDataRange \
                     (Mapping Table 13) and {r} carries {}",
                    on_class.len() + on_range.len()
                ),
            );
        }
        if !qualified && !(on_class.is_empty() && on_range.is_empty()) {
            self.defect(
                "owl:Restriction",
                vec![r.to_string()],
                format!(
                    "{r} carries owl:onClass or owl:onDataRange beside a constraint that is not a \
                     qualified cardinality, which no pattern of Mapping Table 13 reads"
                ),
            );
        }
        let value = values[0].clone();
        let cardinality = matches!(
            constraint,
            OWL_MIN_CARD | OWL_MAX_CARD | OWL_CARD | OWL_MIN_QCARD | OWL_MAX_QCARD | OWL_QCARD
        );
        if cardinality {
            let lexical_ok = is_literal(&value) && {
                let lex = literal_lexical(&value);
                !lex.is_empty() && lex.bytes().all(|b| b.is_ascii_digit())
            };
            let dt_ok = is_literal(&value) && INTEGER_DATATYPES.contains(&literal_datatype(&value).as_str());
            if !(lexical_ok && dt_ok) {
                self.defect(
                    "cardinality",
                    vec![r.to_string()],
                    format!(
                        "the cardinality {value} of {r} is not a literal whose value is a \
                         non-negative integer, which the NN_INT(n) of Mapping Table 13 requires"
                    ),
                );
            }
        }
        if constraint == OWL_HAS_SELF && value != format!("\"true\"^^{XSD_BOOLEAN}") {
            self.defect(
                "ObjectHasSelf",
                vec![r.to_string()],
                format!(
                    "owl:hasSelf must be \"true\"^^xsd:boolean (Mapping Table 13) and {r} \
                     carries {value}"
                ),
            );
        }

        // n-ary data restrictions over owl:onProperties.
        if props.is_empty() {
            if let Some(head) = n_props.first() {
                let items = self.list(r, OWL_ON_PROPERTIES, head);
                for p in &items {
                    self.use_as(p, EntityKind::DataProperty, "a member of owl:onProperties");
                }
                if let OWL_SOME_VALUES | OWL_ALL_VALUES = constraint {
                    self.datatype(&value, "the data range of an n-ary data restriction");
                }
            }
            return;
        }
        let p = props[0].clone();
        let pk = self.prop_kind(&p);
        let object = match constraint {
            OWL_SOME_VALUES | OWL_ALL_VALUES => match pk {
                PropKind::Object => true,
                PropKind::Data => false,
                _ => !self.is_data_range(&value),
            },
            OWL_HAS_VALUE => match pk {
                PropKind::Object => true,
                PropKind::Data => false,
                _ => !is_literal(&value),
            },
            OWL_HAS_SELF => true,
            OWL_MIN_QCARD | OWL_MAX_QCARD | OWL_QCARD => on_range.is_empty(),
            // An unqualified cardinality says nothing about the kind of its
            // property. Declared, the declaration decides; undeclared, the
            // tableau reads it as a role, so that is the reading checked.
            _ => pk != PropKind::Data,
        };
        let construct = match (constraint, object) {
            (OWL_SOME_VALUES, true) => "ObjectSomeValuesFrom",
            (OWL_SOME_VALUES, false) => "DataSomeValuesFrom",
            (OWL_ALL_VALUES, true) => "ObjectAllValuesFrom",
            (OWL_ALL_VALUES, false) => "DataAllValuesFrom",
            (OWL_HAS_VALUE, true) => "ObjectHasValue",
            (OWL_HAS_VALUE, false) => "DataHasValue",
            (OWL_HAS_SELF, _) => "ObjectHasSelf",
            (OWL_MIN_CARD | OWL_MIN_QCARD, true) => "ObjectMinCardinality",
            (OWL_MIN_CARD | OWL_MIN_QCARD, false) => "DataMinCardinality",
            (OWL_MAX_CARD | OWL_MAX_QCARD, true) => "ObjectMaxCardinality",
            (OWL_MAX_CARD | OWL_MAX_QCARD, false) => "DataMaxCardinality",
            (_, true) => "ObjectExactCardinality",
            (_, false) => "DataExactCardinality",
        };
        let position = format!("the property of {construct}");
        if object {
            if let Some(ope) = self.ope(&p, &position)
                && (cardinality || constraint == OWL_HAS_SELF)
            {
                self.out.simple_required.push(SimpleUse { construct, ope });
            }
            match constraint {
                OWL_SOME_VALUES | OWL_ALL_VALUES => self.class(&value, &format!("the filler of {construct}")),
                OWL_HAS_VALUE => {
                    if is_blank(&value) {
                        self.out.anonymous_in_forbidden.push((value.clone(), "ObjectHasValue"));
                    } else if is_literal(&value) {
                        self.defect(
                            "ObjectHasValue",
                            vec![r.to_string(), p.clone()],
                            format!(
                                "{r} restricts the object property {p} to the literal {value}, \
                                 which no pattern of Mapping Table 13 reads"
                            ),
                        );
                    } else {
                        self.individual(&value, "the value of ObjectHasValue");
                    }
                }
                _ => {}
            }
            for c in &on_class {
                self.class(c, "owl:onClass");
            }
        } else {
            if is_iri(&p) {
                self.use_as(&p, EntityKind::DataProperty, &position);
            }
            match constraint {
                OWL_SOME_VALUES | OWL_ALL_VALUES => self.datatype(&value, &format!("the data range of {construct}")),
                OWL_HAS_VALUE if is_literal(&value) => self.literal(&value, "the value of DataHasValue"),
                OWL_HAS_VALUE => self.defect(
                    "DataHasValue",
                    vec![r.to_string(), p.clone()],
                    format!(
                        "{r} restricts the data property {p} to {value}, which is not a literal, \
                         and no pattern of Mapping Table 13 reads that"
                    ),
                ),
                _ => {}
            }
            for d in &on_range {
                self.datatype(d, "owl:onDataRange");
            }
        }
    }

    /// Tables 12 and 13's Boolean and enumeration constructors, and datatype
    /// restrictions.
    fn expressions(&mut self) {
        const CONSTRUCTORS: [&str; 6] = [
            OWL_INTERSECTION,
            OWL_UNION,
            OWL_COMPLEMENT,
            OWL_ONE_OF,
            OWL_ON_DATATYPE,
            OWL_DATATYPE_COMPLEMENT,
        ];
        let mut nodes: BTreeSet<&str> = BTreeSet::new();
        for (s, p, _) in self.triples {
            if CONSTRUCTORS.contains(&p.as_str()) {
                nodes.insert(s.as_str());
            }
        }
        for x in nodes {
            let present: Vec<&str> = CONSTRUCTORS
                .iter()
                .copied()
                .filter(|c| !self.index.objects(x, c).is_empty())
                .collect();
            let mut constructors = present.len();
            if self.has_type(x, OWL_RESTRICTION) {
                constructors += 1;
            }
            if constructors > 1 {
                let names: Vec<&str> = present
                    .iter()
                    .map(|c| c.trim_start_matches(OWL_NS).trim_end_matches('>'))
                    .collect();
                self.defect(
                    "class expression",
                    vec![x.to_string()],
                    format!(
                        "{x} carries more than one constructor ({}{}), and each pattern of \
                         Mapping Tables 12 and 13 reads exactly one",
                        names.join(", "),
                        if self.has_type(x, OWL_RESTRICTION) { ", owl:Restriction" } else { "" }
                    ),
                );
            }
            let data = self.is_data_range(x) && !self.has_type(x, OWL_CLASS);
            if is_iri(x) && data {
                self.defect(
                    "DatatypeDefinition",
                    vec![x.to_string()],
                    format!(
                        "the named datatype {x} carries a data range constructor itself; Mapping \
                         Table 12 reads a data range only from a blank node, and a named datatype \
                         is defined by `{x} owl:equivalentClass _:dr` (Table 16)"
                    ),
                );
            }
            if is_iri(x) && !data {
                // Table 18: an OWL 1 `:C owl:unionOf ( ... )` on a named class.
                self.class(x, "a named class defined by a Boolean constructor");
            }
            for c in present {
                let values = self.index.objects(x, c);
                if values.len() > 1 {
                    self.defect(
                        "class expression",
                        vec![x.to_string()],
                        format!(
                            "{x} carries {} values for {}, and the pattern reads one",
                            values.len(),
                            c.trim_start_matches(OWL_NS).trim_end_matches('>')
                        ),
                    );
                }
                let v = values[0].clone();
                match c {
                    OWL_INTERSECTION | OWL_UNION => {
                        let items = self.list(x, c, &v);
                        let construct = match (c, data) {
                            (OWL_INTERSECTION, false) => "ObjectIntersectionOf",
                            (OWL_INTERSECTION, true) => "DataIntersectionOf",
                            (_, false) => "ObjectUnionOf",
                            (_, true) => "DataUnionOf",
                        };
                        self.arity(construct, x, items.len(), 2, "InsufficientOperands");
                        for i in &items {
                            if data {
                                self.datatype(i, &format!("an operand of {construct}"));
                            } else {
                                self.class(i, &format!("an operand of {construct}"));
                            }
                        }
                    }
                    OWL_COMPLEMENT => {
                        if data {
                            self.datatype(&v, "the operand of DataComplementOf");
                        } else {
                            self.class(&v, "the operand of ObjectComplementOf");
                        }
                    }
                    OWL_DATATYPE_COMPLEMENT => self.datatype(&v, "the operand of DataComplementOf"),
                    OWL_ONE_OF => {
                        let items = self.list(x, c, &v);
                        let literals = items.iter().any(|i| is_literal(i));
                        // Table 18 reads an empty enumeration on a NAMED class
                        // as owl:Nothing; on a blank node nothing reads it.
                        if is_blank(x) {
                            self.arity(
                                if literals { "DataOneOf" } else { "ObjectOneOf" },
                                x,
                                items.len(),
                                1,
                                "EmptyOneOfAxiom",
                            );
                        }
                        for i in &items {
                            if is_literal(i) {
                                self.literal(i, "a member of DataOneOf");
                            } else if is_blank(i) {
                                self.out.anonymous_in_forbidden.push((i.clone(), "ObjectOneOf"));
                            } else {
                                self.individual(i, "a member of ObjectOneOf");
                            }
                        }
                    }
                    OWL_ON_DATATYPE => {
                        self.datatype(&v, "the datatype of DatatypeRestriction");
                        if is_iri(&v) {
                            self.out.restricted_datatypes.insert(v.clone());
                        }
                        if let Some(head) = self.index.object(x, OWL_WITH_RESTRICTIONS) {
                            let facets = self.list(x, OWL_WITH_RESTRICTIONS, &head);
                            for f in facets {
                                let values: Vec<&str> = self
                                    .by_subject
                                    .get(f.as_str())
                                    .map(|pairs| {
                                        pairs.iter().filter(|(fp, fv)| *fp != RDF_TYPE && is_literal(fv)).map(|(_, fv)| *fv).collect()
                                    })
                                    .unwrap_or_default();
                                for fv in values {
                                    self.literal(fv, "a facet value of DatatypeRestriction");
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// Table 16's axioms and Table 10's assertions.
    fn axioms(&mut self) {
        let triples = self.triples;
        for (s, p, o) in triples {
            let (s, p, o) = (s.as_str(), p.as_str(), o.as_str());
            match p {
                RDF_FIRST | RDF_REST => {}
                RDFS_SUBCLASS => {
                    self.class(s, "rdfs:subClassOf");
                    self.class(o, "rdfs:subClassOf");
                }
                OWL_DISJOINT_WITH => {
                    self.class(s, "owl:disjointWith");
                    self.class(o, "owl:disjointWith");
                }
                OWL_EQUIV_CLASS => {
                    if self.is_data_range(s) || self.is_data_range(o) {
                        self.datatype(s, "DatatypeDefinition");
                        let mut mentioned = BTreeSet::new();
                        self.mentioned_datatypes(o, &mut mentioned, 0);
                        if is_iri(s) {
                            self.out.datatype_definitions.entry(s.to_string()).or_default().push(mentioned);
                        }
                        if is_iri(o) {
                            self.datatype(o, "DatatypeDefinition");
                        }
                    } else {
                        self.class(s, "owl:equivalentClass");
                        self.class(o, "owl:equivalentClass");
                    }
                }
                OWL_DISJOINT_UNION => {
                    self.class(s, "owl:disjointUnionOf");
                    let items = self.list(s, p, o);
                    self.arity("DisjointUnion", s, items.len(), 2, "InsufficientOperands");
                    for i in &items {
                        self.class(i, "an operand of DisjointUnion");
                    }
                }
                OWL_MEMBERS | OWL_DISTINCT_MEMBERS => self.members(s, p, o),
                RDFS_SUBPROP | OWL_EQUIV_PROPERTY | OWL_PROPERTY_DISJOINT_WITH => {
                    self.property_pair(s, p, o)
                }
                OWL_INVERSE_OF => {
                    if is_blank(s) {
                        continue;
                    }
                    let a = self.ope(s, "owl:inverseOf");
                    let b = self.ope(o, "owl:inverseOf");
                    if let (Some(a), Some(b)) = (a, b) {
                        self.out.inverse_object_properties.push((a, b));
                    }
                }
                OWL_CHAIN => {
                    let sup = self.ope(s, "the super-property of a property chain");
                    let items = self.list(s, p, o);
                    self.arity("ObjectPropertyChain", s, items.len(), 2, "InsufficientPropertyExpressions");
                    let chain: Vec<Ope> = items
                        .iter()
                        .filter_map(|i| self.ope(i, "a member of a property chain"))
                        .collect();
                    if let Some(sup) = sup
                        && chain.len() == items.len()
                        && chain.len() >= 2
                    {
                        self.out.chains.push(Chain { chain, sup });
                    }
                }
                OWL_HAS_KEY => {
                    self.class(s, "owl:hasKey");
                    let items = self.list(s, p, o);
                    self.arity("HasKey", s, items.len(), 1, "InsufficientPropertyExpressions");
                    for i in &items {
                        if is_blank(i) {
                            let _ = self.ope(i, "a key property");
                        } else {
                            self.property_use(i, "a key property");
                        }
                    }
                }
                RDFS_DOMAIN => {
                    let pk = self.prop_kind(s);
                    match pk {
                        PropKind::Annotation | PropKind::Conflicted => {}
                        PropKind::Object | PropKind::Data => self.class(o, "rdfs:domain"),
                        PropKind::Unknown => self.property_use(s, "rdfs:domain"),
                    }
                }
                RDFS_RANGE => match self.prop_kind(s) {
                    PropKind::Annotation | PropKind::Conflicted => {}
                    PropKind::Object => self.class(o, "rdfs:range of an object property"),
                    PropKind::Data => self.datatype(o, "rdfs:range of a data property"),
                    PropKind::Unknown => {
                        if self.is_data_range(o) {
                            self.use_as(s, EntityKind::DataProperty, "rdfs:range with a datatype");
                            self.datatype(o, "rdfs:range of a data property");
                        } else {
                            self.property_use(s, "rdfs:range");
                        }
                    }
                },
                OWL_SAME_AS | OWL_DIFFERENT_FROM => {
                    let construct =
                        if p == OWL_SAME_AS { "SameIndividual" } else { "DifferentIndividuals" };
                    for x in [s, o] {
                        if is_blank(x) {
                            self.out.anonymous_in_forbidden.push((x.to_string(), construct));
                        } else {
                            self.individual(x, construct);
                        }
                    }
                }
                OWL_SOURCE_INDIVIDUAL | OWL_TARGET_INDIVIDUAL => {
                    let construct = if self.index.object(s, OWL_TARGET_VALUE).is_some() {
                        "NegativeDataPropertyAssertion"
                    } else {
                        "NegativeObjectPropertyAssertion"
                    };
                    if is_blank(o) {
                        self.out.anonymous_in_forbidden.push((o.to_string(), construct));
                    } else {
                        self.individual(o, construct);
                    }
                }
                OWL_ASSERTION_PROPERTY => {
                    if self.index.object(s, OWL_TARGET_VALUE).is_some() {
                        self.use_as(o, EntityKind::DataProperty, "NegativeDataPropertyAssertion");
                    } else {
                        let _ = self.ope(o, "NegativeObjectPropertyAssertion");
                    }
                }
                OWL_TARGET_VALUE => {
                    if is_literal(o) {
                        self.literal(o, "NegativeDataPropertyAssertion");
                    }
                }
                RDF_TYPE => self.type_triple(s, o),
                _ if STRUCTURAL_PREDICATES.contains(&p) => {}
                _ => self.assertion(s, p, o),
            }
        }
    }

    fn mentioned_datatypes(&self, node: &str, out: &mut BTreeSet<String>, depth: usize) {
        if depth > 32 {
            return;
        }
        if is_iri(node) {
            out.insert(node.to_string());
            return;
        }
        for c in [OWL_ON_DATATYPE, OWL_DATATYPE_COMPLEMENT] {
            if let Some(v) = self.index.object(node, c) {
                self.mentioned_datatypes(&v, out, depth + 1);
            }
        }
        for c in [OWL_INTERSECTION, OWL_UNION] {
            if let Some(head) = self.index.object(node, c) {
                for i in self.index.walk_list_checked(&head).0 {
                    self.mentioned_datatypes(&i, out, depth + 1);
                }
            }
        }
    }

    fn members(&mut self, s: &str, p: &str, o: &str) {
        let items = self.list(s, p, o);
        if self.has_type(s, OWL_ALL_DISJOINT_CLASSES) {
            self.arity("DisjointClasses", s, items.len(), 2, "InsufficientOperands");
            for i in &items {
                self.class(i, "a member of AllDisjointClasses");
            }
        } else if self.has_type(s, OWL_ALL_DISJOINT_PROPERTIES) {
            let object = items.iter().any(|i| self.prop_kind(i) == PropKind::Object)
                || items.iter().all(|i| self.prop_kind(i) == PropKind::Unknown);
            if object {
                self.arity("DisjointObjectProperties", s, items.len(), 2, "InsufficientPropertyExpressions");
                for i in &items {
                    if let Some(ope) = self.ope(i, "a member of AllDisjointProperties") {
                        self.out
                            .simple_required
                            .push(SimpleUse { construct: "DisjointObjectProperties", ope });
                    }
                }
            } else {
                self.arity("DisjointDataProperties", s, items.len(), 2, "InsufficientPropertyExpressions");
                for i in &items {
                    self.use_as(i, EntityKind::DataProperty, "a member of AllDisjointProperties");
                }
            }
        } else if self.has_type(s, OWL_ALL_DIFFERENT) {
            self.arity("DifferentIndividuals", s, items.len(), 2, "InsufficientIndividuals");
            for i in &items {
                if is_blank(i) {
                    self.out.anonymous_in_forbidden.push((i.clone(), "DifferentIndividuals"));
                } else {
                    self.individual(i, "a member of AllDifferent");
                }
            }
        }
    }

    /// `rdfs:subPropertyOf`, `owl:equivalentProperty`, `owl:propertyDisjointWith`.
    fn property_pair(&mut self, s: &str, p: &str, o: &str) {
        let (ks, ko) = (self.prop_kind(s), self.prop_kind(o));
        let word = p.trim_start_matches(RDFS_NS).trim_start_matches(OWL_NS).trim_end_matches('>');
        if ks == PropKind::Conflicted || ko == PropKind::Conflicted {
            return;
        }
        let known = |k: PropKind| matches!(k, PropKind::Object | PropKind::Data | PropKind::Annotation);
        // `SubDataPropertyOf( DPE owl:topDataProperty )` is legal, and the
        // built-in declaration of owl:topDataProperty makes it a DataProperty.
        if known(ks) && known(ko) && ks != ko {
            let name = |k: PropKind| match k {
                PropKind::Object => "an object property",
                PropKind::Data => "a data property",
                _ => "an annotation property",
            };
            self.out.mapping_defects.push(Violation {
                kind: Kind::TypingConflict,
                construct: format!("{word} between two kinds of property"),
                entities: vec![s.to_string(), o.to_string()],
                detail: format!(
                    "{s} {word} {o} relates {} to {}; no axiom of the structural specification \
                     relates two kinds of property, so the triple maps to nothing (Mapping Table \
                     16), and no declaration can repair it without punning one of the two (§5.8.1)",
                    name(ks),
                    name(ko)
                ),
                owl_api: Some("IllegalPunning"),
            });
            return;
        }
        let kind = if ks == PropKind::Object || ko == PropKind::Object {
            PropKind::Object
        } else if ks == PropKind::Data || ko == PropKind::Data {
            PropKind::Data
        } else if ks == PropKind::Annotation || ko == PropKind::Annotation {
            PropKind::Annotation
        } else if self.out.used.get(s).is_some_and(|u| u.contains_key(&EntityKind::ObjectProperty))
            || self.out.used.get(o).is_some_and(|u| u.contains_key(&EntityKind::ObjectProperty))
        {
            PropKind::Object
        } else {
            PropKind::Unknown
        };
        match kind {
            PropKind::Object => {
                let a = self.ope(s, word);
                let b = self.ope(o, word);
                let (Some(a), Some(b)) = (a, b) else { return };
                match p {
                    RDFS_SUBPROP => self.out.sub_object_properties.push((a, b)),
                    OWL_EQUIV_PROPERTY => self.out.equivalent_object_properties.push((a, b)),
                    _ => {
                        self.out
                            .simple_required
                            .push(SimpleUse { construct: "DisjointObjectProperties", ope: a });
                        self.out
                            .simple_required
                            .push(SimpleUse { construct: "DisjointObjectProperties", ope: b });
                    }
                }
            }
            PropKind::Data => {
                self.use_as(s, EntityKind::DataProperty, word);
                // `SubDataPropertyOf( DPE owl:topDataProperty )` is the one
                // place Section 11.2 lets owl:topDataProperty stand.
                if !(p == RDFS_SUBPROP && o == OWL_TOP_DATA) {
                    self.use_as(o, EntityKind::DataProperty, word);
                }
            }
            PropKind::Annotation => {
                self.use_as(s, EntityKind::AnnotationProperty, word);
                self.use_as(o, EntityKind::AnnotationProperty, word);
            }
            PropKind::Unknown | PropKind::Conflicted => {
                self.property_use(s, word);
                self.property_use(o, word);
            }
        }
    }

    fn type_triple(&mut self, s: &str, o: &str) {
        match o {
            OWL_FUNCTIONAL => {
                if is_blank(s) {
                    if let Some(ope) = self.ope(s, "FunctionalObjectProperty") {
                        self.out.simple_required.push(SimpleUse { construct: "FunctionalObjectProperty", ope });
                    }
                } else {
                    self.property_use(s, "owl:FunctionalProperty");
                    self.out.functional.push(s.to_string());
                }
            }
            OWL_INV_FUNCTIONAL | OWL_IRREFLEXIVE | OWL_ASYMMETRIC => {
                let construct = match o {
                    OWL_INV_FUNCTIONAL => "InverseFunctionalObjectProperty",
                    OWL_IRREFLEXIVE => "IrreflexiveObjectProperty",
                    _ => "AsymmetricObjectProperty",
                };
                if let Some(ope) = self.ope(s, construct) {
                    self.out.simple_required.push(SimpleUse { construct, ope });
                }
            }
            OWL_REFLEXIVE => {
                let _ = self.ope(s, "ReflexiveObjectProperty");
            }
            OWL_TRANSITIVE => {
                if let Some(ope) = self.ope(s, "TransitiveObjectProperty") {
                    self.out.transitive.push(ope);
                }
            }
            OWL_SYMMETRIC => {
                if let Some(ope) = self.ope(s, "SymmetricObjectProperty") {
                    self.out.symmetric.push(ope);
                }
            }
            OWL_NAMED_INDIVIDUAL => self.individual(s, "Declaration(NamedIndividual)"),
            _ if STRUCTURAL_TYPES.contains(&o) => {}
            _ if is_literal(o) => {}
            _ => {
                // ClassAssertion( o s ).
                if is_iri(o) && is_reserved(o) {
                    self.use_as(o, EntityKind::Class, "the class of a ClassAssertion");
                } else {
                    self.class(o, "the class of a ClassAssertion");
                }
                if !is_blank(s) {
                    self.individual(s, "the individual of a ClassAssertion");
                    if is_iri(s) {
                        self.out.asserted_individuals.insert(s.to_string());
                    }
                }
            }
        }
    }

    /// `s p o` with `p` outside the mapping's own vocabulary.
    fn assertion(&mut self, s: &str, p: &str, o: &str) {
        if is_reserved(p) && !BUILT_IN_ANNOTATION_PROPERTIES.contains(&p) && !self.out.declares(p, EntityKind::ObjectProperty) && !self.out.declares(p, EntityKind::DataProperty) {
            let u = self.out.reserved_annotation_properties.entry(p.to_string()).or_default();
            if u.count == 0 {
                u.first = format!("the predicate of {s} {p} {o}");
            }
            u.count += 1;
            return;
        }
        match self.prop_kind(p) {
            PropKind::Object => {
                if is_literal(o) {
                    self.use_as(p, EntityKind::DataProperty, "a literal-valued assertion");
                } else {
                    self.use_as(p, EntityKind::ObjectProperty, "ObjectPropertyAssertion");
                    self.out
                        .object_property_assertions
                        .push((p.to_string(), s.to_string(), o.to_string()));
                    for x in [s, o] {
                        if !is_blank(x) {
                            self.individual(x, "ObjectPropertyAssertion");
                        }
                    }
                }
            }
            PropKind::Data => {
                if is_literal(o) {
                    self.use_as(p, EntityKind::DataProperty, "DataPropertyAssertion");
                    self.literal(o, "DataPropertyAssertion");
                    if !is_blank(s) {
                        self.individual(s, "DataPropertyAssertion");
                    }
                } else {
                    self.use_as(p, EntityKind::ObjectProperty, "an assertion whose value is not a literal");
                }
            }
            PropKind::Annotation | PropKind::Conflicted => {}
            PropKind::Unknown => {
                self.property_use(p, "the predicate of an assertion");
                if is_literal(o) {
                    self.out.literal_valued.insert(p.to_string());
                }
            }
        }
    }

    /// Section 11.2: owl:topDataProperty only as the super-property of a
    /// SubDataPropertyOf.
    fn top_data_property(&mut self) {
        for (s, p, o) in self.triples {
            let allowed = (p == RDFS_SUBPROP && o == OWL_TOP_DATA)
                || (s == OWL_TOP_DATA
                    && (p == RDF_TYPE && o == OWL_DATATYPE_PROPERTY
                        || BUILT_IN_ANNOTATION_PROPERTIES.contains(&p.as_str())
                        || self.out.declares(p, EntityKind::AnnotationProperty)));
            if !allowed && (s == OWL_TOP_DATA || p == OWL_TOP_DATA || o == OWL_TOP_DATA) {
                self.out.top_data_property_uses.push(format!("{s} {p} {o}"));
            }
        }
    }
}

// ── The check ───────────────────────────────────────────────────────────

/// Which restriction a violation breaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    SimpleRoles,
    PropertyHierarchy,
    AnonymousIndividuals,
    TopDataProperty,
    Datatypes,
    Undeclared,
    TypingConflict,
    ReservedVocabulary,
    RdfMapping,
}

impl Kind {
    pub fn id(self) -> &'static str {
        match self {
            Kind::SimpleRoles => "restriction_on_simple_roles",
            Kind::PropertyHierarchy => "restriction_on_the_property_hierarchy",
            Kind::AnonymousIndividuals => "restrictions_on_the_usage_of_anonymous_individuals",
            Kind::TopDataProperty => "restriction_on_owl_top_data_property",
            Kind::Datatypes => "restrictions_on_datatypes",
            Kind::Undeclared => "typing_constraints_undeclared_entity",
            Kind::TypingConflict => "typing_constraints_conflicting_kinds",
            Kind::ReservedVocabulary => "reserved_vocabulary",
            Kind::RdfMapping => "mapping_to_rdf_graphs",
        }
    }

    pub fn restriction(self) -> &'static str {
        match self {
            Kind::SimpleRoles => "Restriction on Simple Roles",
            Kind::PropertyHierarchy => "Restriction on the Property Hierarchy",
            Kind::AnonymousIndividuals => "Restrictions on the Usage of Anonymous Individuals",
            Kind::TopDataProperty => "Restriction on owl:topDataProperty",
            Kind::Datatypes => "Restrictions on Datatypes",
            Kind::Undeclared => "Typing Constraints of OWL 2 DL: an entity used is declared",
            Kind::TypingConflict => {
                "Typing Constraints of OWL 2 DL: no IRI is two kinds of property, or a class and a datatype"
            }
            Kind::ReservedVocabulary => "Reserved vocabulary",
            Kind::RdfMapping => "Mapping from RDF Graphs to the Structural Specification",
        }
    }

    pub fn section(self) -> &'static str {
        match self {
            Kind::SimpleRoles => "OWL 2 Structural Specification §11.2 (simple: §11.1)",
            Kind::PropertyHierarchy => "OWL 2 Structural Specification §11.2 (→ and INV: §11.1)",
            Kind::AnonymousIndividuals | Kind::TopDataProperty => "OWL 2 Structural Specification §11.2",
            Kind::Datatypes => "OWL 2 Structural Specification §11.2, §5.2, §9.4",
            Kind::Undeclared | Kind::TypingConflict => "OWL 2 Structural Specification §5.8.1",
            Kind::ReservedVocabulary => "OWL 2 Structural Specification §2.4, §5.1-§5.6",
            Kind::RdfMapping => "OWL 2 Mapping to RDF Graphs §3",
        }
    }
}

/// One way the graph is outside OWL 2 DL.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Violation {
    pub kind: Kind,
    /// The axiom or expression type of the structural specification at fault.
    pub construct: String,
    pub entities: Vec<String>,
    pub detail: String,
    /// The `org.semanticweb.owlapi.profiles.violations` class the OWL API's
    /// `OWL2DLProfile` reports for the same thing, where it reports one.
    pub owl_api: Option<&'static str>,
}

impl Violation {
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "kind": self.kind.id(),
            "restriction": self.kind.restriction(),
            "section": self.kind.section(),
            "construct": self.construct,
            "entities": self.entities,
            "detail": self.detail,
            "owl_api": self.owl_api,
        })
    }
}

fn v(kind: Kind, construct: &str, entities: Vec<String>, detail: String, owl_api: Option<&'static str>) -> Violation {
    Violation { kind, construct: construct.to_string(), entities, detail, owl_api }
}

/// Every way `o` is outside OWL 2 DL, sorted and without duplicates. A pure
/// function of the reading.
pub fn check(o: &Ontology) -> Vec<Violation> {
    let mut out: Vec<Violation> = o.mapping_defects.clone();
    let kinds = effective_kinds(o);
    typing(o, &kinds, &mut out);
    reserved(o, &kinds, &mut out);
    let arrows = hierarchy(o);
    simple_roles(o, &kinds, &arrows, &mut out);
    property_hierarchy(o, &arrows, &mut out);
    anonymous_individuals(o, &mut out);
    top_data_property(o, &mut out);
    datatypes(o, &kinds, &mut out);
    out.sort();
    out.dedup();
    out
}

/// What each IRI is, as far as declarations and kind-fixing uses say.
fn effective_kinds(o: &Ontology) -> BTreeMap<String, BTreeSet<EntityKind>> {
    let mut k: BTreeMap<String, BTreeSet<EntityKind>> = o.declared.clone();
    for (iri, uses) in &o.used {
        k.entry(iri.clone()).or_default().extend(uses.keys().copied());
    }
    k
}

/// Why an IRI the author probably meant as declared is not.
fn rdfs_note(o: &Ontology, iri: &str) -> String {
    match o.rdfs_typed.get(iri) {
        Some(t) => format!(
            ". It is typed {t}, which Mapping Table 7 does not read as a declaration (Table 5 \
             drops that triple only beside an OWL declaration)"
        ),
        None => String::new(),
    }
}

fn typing(o: &Ontology, kinds: &BTreeMap<String, BTreeSet<EntityKind>>, out: &mut Vec<Violation>) {
    // Declared as two kinds Section 5.8.1 keeps apart.
    for (iri, decl) in &o.declared {
        let d: Vec<EntityKind> = decl.iter().copied().collect();
        for (i, a) in d.iter().enumerate() {
            for b in &d[i + 1..] {
                if a.excludes(*b) {
                    let api = if a.is_property() { "IllegalPunning" } else { "DatatypeIRIAlsoUsedAsClassIRI" };
                    out.push(v(
                        Kind::TypingConflict,
                        &format!("Declaration({}) and Declaration({})", a.word(), b.word()),
                        vec![iri.clone()],
                        format!("{iri} is declared both {} and {}", a.rdf_type(), b.rdf_type()),
                        Some(api),
                    ));
                }
            }
        }
    }
    // Used as a kind.
    for (iri, uses) in &o.used {
        for (kind, u) in uses {
            if *kind == EntityKind::NamedIndividual || o.declares(iri, *kind) {
                continue;
            }
            let declared_other: Vec<EntityKind> = o
                .declared
                .get(iri)
                .map(|d| d.iter().copied().filter(|d| d.excludes(*kind)).collect())
                .unwrap_or_default();
            let built_in_other = built_in_any(iri).filter(|b| b.excludes(*kind));
            let used_other: Vec<EntityKind> =
                uses.keys().copied().filter(|other| other.excludes(*kind)).collect();
            if let Some(other) = declared_other.first().copied().or(built_in_other) {
                out.push(v(
                    Kind::TypingConflict,
                    &format!("{} used as {}", other.word(), kind.word()),
                    vec![iri.clone()],
                    format!(
                        "{iri} is declared {} and used as {} ({})",
                        other.rdf_type(),
                        kind.word(),
                        u.describe()
                    ),
                    Some("IllegalPunning"),
                ));
            } else if !used_other.is_empty() {
                let mut both = vec![*kind];
                both.extend(used_other.iter().copied());
                both.sort();
                if both[0] == *kind {
                    out.push(v(
                        Kind::TypingConflict,
                        &format!("used as {}", both.iter().map(|k| k.word()).collect::<Vec<_>>().join(" and ")),
                        vec![iri.clone()],
                        format!(
                            "{iri} is used as {}, which Section 5.8.1 forbids for one IRI and no \
                             declaration can repair",
                            both.iter().map(|k| k.word()).collect::<Vec<_>>().join(" and ")
                        ),
                        Some("IllegalPunning"),
                    ));
                }
            } else if !(is_reserved(iri) && (*kind == EntityKind::Class || kind.is_property())) {
                // A reserved IRI used as a class or property is reported once,
                // as reserved vocabulary, which no declaration can repair.
                if *kind == EntityKind::Datatype && is_reserved(iri) {
                    continue;
                }
                out.push(v(
                    Kind::Undeclared,
                    &format!("Declaration({})", kind.word()),
                    vec![iri.clone()],
                    format!(
                        "{iri} is used as {} ({}) and never declared {}{}",
                        kind.word(),
                        u.describe(),
                        kind.rdf_type(),
                        rdfs_note(o, iri)
                    ),
                    Some(kind.owl_api_undeclared()),
                ));
            }
        }
    }
    // Used as a property of a kind the graph does not fix.
    for (iri, u) in &o.property_uses {
        let k = kinds.get(iri);
        if k.is_some_and(|k| k.iter().any(|k| k.is_property())) || built_in_any(iri).is_some_and(|b| b.is_property()) {
            continue;
        }
        if is_reserved(iri) {
            continue;
        }
        // `owl:FunctionalProperty` is an object or a data property axiom; the
        // tableau reads a property typed with it as an object property.
        let functional = o.functional.contains(iri);
        let (construct, reading, api) = if functional {
            ("Declaration(ObjectProperty)", "an object property, which is how the tableau reads a property typed owl:FunctionalProperty", None)
        } else {
            (
                "Declaration(AnnotationProperty)",
                "an annotation property, which is how the OWL API reads it, and the tableau makes no edge for it",
                Some("UseOfUndeclaredAnnotationProperty"),
            )
        };
        out.push(v(
            Kind::Undeclared,
            construct,
            vec![iri.clone()],
            format!(
                "{iri} is used as a property ({}) and declared as no kind of \
                 property, so the mapping cannot read the axioms it is in; read here as {reading}{}",
                u.describe(),
                rdfs_note(o, iri)
            ),
            api,
        ));
    }
}

fn reserved(o: &Ontology, kinds: &BTreeMap<String, BTreeSet<EntityKind>>, out: &mut Vec<Violation>) {
    for (iri, ks) in kinds {
        if !is_reserved(iri) {
            continue;
        }
        for k in ks {
            let (ok, api, section) = match k {
                EntityKind::Class => (built_in(iri, *k), "UseOfReservedVocabularyForClassIRI", "§5.1"),
                EntityKind::ObjectProperty => {
                    (built_in(iri, *k), "UseOfReservedVocabularyForObjectPropertyIRI", "§5.3")
                }
                EntityKind::DataProperty => (built_in(iri, *k), "UseOfReservedVocabularyForDataPropertyIRI", "§5.4"),
                EntityKind::AnnotationProperty => {
                    (built_in(iri, *k), "UseOfReservedVocabularyForAnnotationPropertyIRI", "§5.5")
                }
                EntityKind::NamedIndividual => (false, "UseOfReservedVocabularyForIndividualIRI", "§5.6.1"),
                // Reserved datatypes are judged with the other datatypes.
                EntityKind::Datatype => (true, "", ""),
            };
            if !ok {
                out.push(v(
                    Kind::ReservedVocabulary,
                    k.word(),
                    vec![iri.clone()],
                    format!("{iri} is in the reserved vocabulary and is used or declared as {} ({section})", k.word()),
                    Some(api),
                ));
            }
        }
    }
    for (iri, u) in &o.reserved_individuals {
        out.push(v(
            Kind::ReservedVocabulary,
            "NamedIndividual",
            vec![iri.clone()],
            format!("{iri} is in the reserved vocabulary and is used as an individual ({}) (§5.6.1)", u.first),
            Some("UseOfReservedVocabularyForIndividualIRI"),
        ));
    }
    for (iri, u) in &o.reserved_annotation_properties {
        out.push(v(
            Kind::ReservedVocabulary,
            "AnnotationProperty",
            vec![iri.clone()],
            format!(
                "{iri} is in the reserved vocabulary, is not one of the built-in annotation \
                 properties of §5.5, and is used as a property ({})",
                u.describe()
            ),
            Some("UseOfReservedVocabularyForAnnotationPropertyIRI"),
        ));
    }
}

/// The relation `→` of Section 11.1 as adjacency over object property
/// expressions, closed under `INV`.
fn hierarchy(o: &Ontology) -> HashMap<Ope, BTreeSet<Ope>> {
    let mut arrows: HashMap<Ope, BTreeSet<Ope>> = HashMap::new();
    let mut add = |a: &Ope, b: &Ope| {
        arrows.entry(a.clone()).or_default().insert(b.clone());
        arrows.entry(a.inv()).or_default().insert(b.inv());
    };
    for (a, b) in &o.sub_object_properties {
        add(a, b);
    }
    for (a, b) in &o.equivalent_object_properties {
        add(a, b);
        add(b, a);
    }
    for (a, b) in &o.inverse_object_properties {
        add(a, &b.inv());
        add(&b.inv(), a);
    }
    for a in &o.symmetric {
        add(a, &a.inv());
    }
    arrows
}

fn reachable(arrows: &HashMap<Ope, BTreeSet<Ope>>, from: &Ope) -> BTreeSet<Ope> {
    let mut seen: BTreeSet<Ope> = BTreeSet::new();
    let mut stack = vec![from.clone()];
    while let Some(x) = stack.pop() {
        if !seen.insert(x.clone()) {
            continue;
        }
        if let Some(next) = arrows.get(&x) {
            stack.extend(next.iter().cloned());
        }
    }
    seen
}

fn simple_roles(
    o: &Ontology,
    kinds: &BTreeMap<String, BTreeSet<EntityKind>>,
    arrows: &HashMap<Ope, BTreeSet<Ope>>,
    out: &mut Vec<Violation>,
) {
    // Composite, Section 11.1: the top and bottom object properties, the
    // super-property of a chain and its inverse, a transitive property and its
    // inverse.
    let mut composite: BTreeMap<Ope, String> = BTreeMap::new();
    for p in [OWL_TOP_OBJECT, OWL_BOTTOM_OBJECT] {
        let ope = Ope::named(p);
        composite.insert(ope.inv(), format!("{p} is composite by definition"));
        composite.insert(ope, format!("{p} is composite by definition"));
    }
    for c in &o.chains {
        let why = format!(
            "{} is the super-property of ObjectPropertyChain({})",
            c.sup.render(),
            c.chain.iter().map(Ope::render).collect::<Vec<_>>().join(" ")
        );
        composite.entry(c.sup.inv()).or_insert_with(|| why.clone());
        composite.entry(c.sup.clone()).or_insert(why);
    }
    for t in &o.transitive {
        let why = format!("{} is transitive", t.render());
        composite.entry(t.inv()).or_insert_with(|| why.clone());
        composite.entry(t.clone()).or_insert(why);
    }
    // Non-simple: everything a composite expression reaches under →*.
    let mut non_simple: BTreeMap<Ope, (Ope, String)> = BTreeMap::new();
    for (c, why) in &composite {
        for x in reachable(arrows, c) {
            non_simple.entry(x).or_insert_with(|| (c.clone(), why.clone()));
        }
    }
    let mut required = o.simple_required.clone();
    for p in &o.functional {
        let k = kinds.get(p);
        let object = k.is_some_and(|k| k.contains(&EntityKind::ObjectProperty))
            || built_in(p, EntityKind::ObjectProperty);
        if object {
            required.push(SimpleUse { construct: "FunctionalObjectProperty", ope: Ope::named(p) });
        }
    }
    for SimpleUse { construct, ope } in required {
        if let Some((by, why)) = non_simple.get(&ope) {
            let api = match construct {
                "ObjectMinCardinality" | "ObjectMaxCardinality" | "ObjectExactCardinality" => {
                    "UseOfNonSimplePropertyInCardinalityRestriction"
                }
                "ObjectHasSelf" => "UseOfNonSimplePropertyInObjectHasSelf",
                "FunctionalObjectProperty" => "UseOfNonSimplePropertyInFunctionalPropertyAxiom",
                "InverseFunctionalObjectProperty" => "UseOfNonSimplePropertyInInverseFunctionalObjectPropertyAxiom",
                "IrreflexiveObjectProperty" => "UseOfNonSimplePropertyInIrreflexivePropertyAxiom",
                "AsymmetricObjectProperty" => "UseOfNonSimplePropertyInAsymmetricObjectPropertyAxiom",
                _ => "UseOfNonSimplePropertyInDisjointPropertiesAxiom",
            };
            let via = if by == &ope {
                String::new()
            } else {
                format!(", and {} →* {}", by.render(), ope.render())
            };
            out.push(v(
                Kind::SimpleRoles,
                construct,
                vec![ope.property.clone()],
                format!(
                    "{construct} needs a simple object property and {} is not: {why}{via}",
                    ope.render()
                ),
                Some(api),
            ));
        }
    }
}

fn property_hierarchy(o: &Ontology, arrows: &HashMap<Ope, BTreeSet<Ope>>, out: &mut Vec<Violation>) {
    // The order every regular order must contain: for each chain, the
    // elements Section 11.2 requires below its super-property. Sources are
    // kept modulo INV, which is what `OP1 < OP2 iff INV(OP1) < OP2` says; the
    // targets are named, because the mapping only writes a chain on a named
    // super-property.
    let mut less: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut chains_of: BTreeMap<String, Vec<&Chain>> = BTreeMap::new();
    let mut bad: BTreeMap<String, String> = BTreeMap::new();
    for c in &o.chains {
        let sup = &c.sup;
        chains_of.entry(sup.property.clone()).or_default().push(c);
        let n = c.chain.len();
        if sup.property == OWL_TOP_OBJECT && !sup.inverse {
            continue;
        }
        if n == 2 && c.chain[0] == *sup && c.chain[1] == *sup {
            continue;
        }
        let range: Vec<usize> = if c.chain[0] == *sup && c.chain[n - 1] == *sup {
            bad.entry(sup.property.clone()).or_insert_with(|| {
                format!("{} is both the first and the last element of its own chain", sup.render())
            });
            continue;
        } else if c.chain[0] == *sup {
            (1..n).collect()
        } else if c.chain[n - 1] == *sup {
            (0..n - 1).collect()
        } else {
            (0..n).collect()
        };
        for i in range {
            less.entry(sup.property.clone()).or_default().insert(c.chain[i].property.clone());
        }
    }
    // Every property reachable from each chain super-property under `→*`
    // (modulo INV), and its inverse index: for any property `p`, the chain
    // super-properties `r` with `r →* p`.
    let mut reach_names: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut chain_heads_below: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for r in less.keys() {
        let names: BTreeSet<String> = reachable(arrows, &Ope::named(r))
            .into_iter()
            .map(|ope| ope.property)
            .collect();
        for y in &names {
            chain_heads_below.entry(y.clone()).or_default().push(r.clone());
        }
        reach_names.insert(r.clone(), names);
    }
    // Transitive closure of `<` composed with `→*`: if `x < r`, `r →* p`
    // (including `r == p`), and `p < q`, then `x < q`. Closing under `→*`
    // catches mixed cycles alternating chain constraints and
    // `SubObjectPropertyOf` / `InverseObjectProperties` edges (e.g.
    // `nS < hX → mX < lS → nS`), matching `role_automata` and OWL API.
    let mut changed = true;
    while changed {
        changed = false;
        let snapshot = less.clone();
        for (q, below) in &snapshot {
            for p in below {
                if let Some(heads) = chain_heads_below.get(p) {
                    let entry = less.get_mut(q).expect("present");
                    for r in heads {
                        if let Some(further) = snapshot.get(r) {
                            for x in further {
                                if entry.insert(x.clone()) {
                                    changed = true;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    for (p, below) in &less {
        let reach = &reach_names[p];
        for x in below {
            if x == p {
                bad.entry(p.clone()).or_insert_with(|| {
                    format!("no strict order can put {p} below itself, and its chains need it")
                });
            } else if reach.contains(x) {
                bad.entry(p.clone()).or_insert_with(|| {
                    format!(
                        "its chains need {x} < {p}, and {p} →* {x} in the property hierarchy, \
                         which the second condition forbids"
                    )
                });
            }
        }
    }
    for (p, why) in bad {
        let chains = chains_of.get(&p).cloned().unwrap_or_default();
        let mut entities: BTreeSet<String> = BTreeSet::new();
        entities.insert(p.clone());
        for c in &chains {
            for e in &c.chain {
                entities.insert(e.property.clone());
            }
        }
        out.push(v(
            Kind::PropertyHierarchy,
            "SubObjectPropertyOf(ObjectPropertyChain)",
            entities.into_iter().collect(),
            format!(
                "no regular order exists for the chains with super-property {p} ({}): {why}",
                chains
                    .iter()
                    .map(|c| format!(
                        "ObjectPropertyChain({})",
                        c.chain.iter().map(Ope::render).collect::<Vec<_>>().join(" ")
                    ))
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
            Some("UseOfPropertyInChainCausesCycle"),
        ));
    }
}

fn anonymous_individuals(o: &Ontology, out: &mut Vec<Violation>) {
    for (b, construct) in &o.anonymous_in_forbidden {
        out.push(v(
            Kind::AnonymousIndividuals,
            construct,
            vec![b.clone()],
            format!("the anonymous individual {b} occurs in {construct}, which Section 11.2 forbids"),
            None,
        ));
    }
    // The anonymous individual graph F.
    let mut pair_count: BTreeMap<(String, String), usize> = BTreeMap::new();
    let mut nodes: BTreeSet<String> = BTreeSet::new();
    for (_, s, t) in &o.object_property_assertions {
        if is_blank(s) && is_blank(t) {
            let key = if s <= t { (s.clone(), t.clone()) } else { (t.clone(), s.clone()) };
            *pair_count.entry(key).or_default() += 1;
            nodes.insert(s.clone());
            nodes.insert(t.clone());
        }
    }
    for ((a, b), n) in &pair_count {
        if *n > 1 && a != b {
            out.push(v(
                Kind::AnonymousIndividuals,
                "ObjectPropertyAssertion",
                vec![a.clone(), b.clone()],
                format!(
                    "{n} object property assertions connect the anonymous individuals {a} and \
                     {b}; Section 11.2 allows at most one"
                ),
                None,
            ));
        }
    }
    // Union-find over the edges: an edge inside one tree closes a cycle.
    let ids: BTreeMap<&String, usize> = nodes.iter().enumerate().map(|(i, n)| (n, i)).collect();
    let mut parent: Vec<usize> = (0..ids.len()).collect();
    fn find(parent: &mut [usize], x: usize) -> usize {
        let mut r = x;
        while parent[r] != r {
            r = parent[r];
        }
        let mut c = x;
        while parent[c] != r {
            let next = parent[c];
            parent[c] = r;
            c = next;
        }
        r
    }
    let mut cyclic: BTreeSet<usize> = BTreeSet::new();
    for (a, b) in pair_count.keys() {
        let (x, y) = (ids[a], ids[b]);
        let (rx, ry) = (find(&mut parent, x), find(&mut parent, y));
        if rx == ry {
            cyclic.insert(rx);
        } else {
            parent[rx] = ry;
        }
    }
    let mut trees: BTreeMap<usize, Vec<&String>> = BTreeMap::new();
    for (n, &i) in &ids {
        let r = find(&mut parent, i);
        trees.entry(r).or_default().push(n);
    }
    let cyclic: BTreeSet<usize> = cyclic.into_iter().map(|r| find(&mut parent, r)).collect();
    for (root, members) in &trees {
        let names: Vec<String> = members.iter().map(|m| (*m).clone()).collect();
        if cyclic.contains(root) {
            out.push(v(
                Kind::AnonymousIndividuals,
                "ObjectPropertyAssertion",
                names.clone(),
                format!(
                    "the object property assertions between the anonymous individuals {} form a \
                     cycle, and Section 11.2 requires them to form a forest",
                    names.join(", ")
                ),
                None,
            ));
        }
    }
}

fn top_data_property(o: &Ontology, out: &mut Vec<Violation>) {
    for t in &o.top_data_property_uses {
        out.push(v(
            Kind::TopDataProperty,
            "owl:topDataProperty",
            vec![OWL_TOP_DATA.to_string()],
            format!(
                "owl:topDataProperty may occur only as the super-property of SubDataPropertyOf, \
                 and occurs in: {t}"
            ),
            None,
        ));
    }
}

fn datatypes(o: &Ontology, kinds: &BTreeMap<String, BTreeSet<EntityKind>>, out: &mut Vec<Violation>) {
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    for (iri, ks) in kinds {
        if ks.contains(&EntityKind::Datatype) {
            let first = o
                .used
                .get(iri)
                .and_then(|u| u.get(&EntityKind::Datatype))
                .map(|u| u.first.clone())
                .unwrap_or_else(|| "Declaration(Datatype)".to_string());
            seen.insert(iri.clone(), first);
        }
    }
    for (dt, u) in &o.literal_datatypes {
        seen.entry(dt.clone()).or_insert_with(|| format!("the datatype of a literal in {}", u.first));
    }
    for (dt, first) in &seen {
        let builtin = dt == RDFS_LITERAL || DATATYPE_MAP.contains(&dt.as_str());
        let defs = o.datatype_definitions.get(dt).map(|d| d.len()).unwrap_or(0);
        let satisfied = usize::from(builtin) + usize::from(defs == 1);
        if satisfied == 1 && defs <= 1 {
            continue;
        }
        let why = if builtin {
            format!("{dt} is a built-in datatype and is also defined by {defs} DatatypeDefinition axiom(s)")
        } else if defs > 1 {
            format!("{dt} is defined by {defs} DatatypeDefinition axioms, and exactly one is allowed")
        } else if is_reserved(dt) {
            format!(
                "{dt} is in the reserved vocabulary but not in the OWL 2 datatype map (§4), so it \
                 identifies no OWL 2 datatype (§5.2); used in {first}"
            )
        } else {
            format!(
                "{dt} is neither rdfs:Literal, nor in the OWL 2 datatype map, nor defined by a \
                 DatatypeDefinition axiom; used in {first}"
            )
        };
        // The OWL API reports a reserved datatype outside the map as
        // undeclared, and a declared datatype with no definition not at all.
        let api = if builtin {
            Some("UseOfBuiltInDatatypeInDatatypeDefinition")
        } else if is_reserved(dt) || !o.declares(dt, EntityKind::Datatype) {
            Some("UseOfUndeclaredDatatype")
        } else {
            None
        };
        out.push(v(Kind::Datatypes, "Datatype", vec![dt.clone()], why, api));
    }
    // Section 9.4: a defined datatype has no facets and no lexical space.
    for dt in o.datatype_definitions.keys() {
        if o.restricted_datatypes.contains(dt) {
            out.push(v(
                Kind::Datatypes,
                "DatatypeRestriction",
                vec![dt.clone()],
                format!("{dt} is defined by a DatatypeDefinition and restricted by facets, which §9.4 forbids"),
                Some("UseOfDefinedDatatypeInDatatypeRestriction"),
            ));
        }
        if o.literal_datatypes.contains_key(dt) {
            out.push(v(
                Kind::Datatypes,
                "Literal",
                vec![dt.clone()],
                format!("{dt} is defined by a DatatypeDefinition and is the datatype of a literal, which §9.4 forbids"),
                Some("UseOfDefinedDatatypeInLiteral"),
            ));
        }
    }
    // Acyclic definitions.
    let mut stack_state: BTreeMap<&String, u8> = BTreeMap::new();
    fn visit<'b>(
        dt: &'b String,
        defs: &'b BTreeMap<String, Vec<BTreeSet<String>>>,
        state: &mut BTreeMap<&'b String, u8>,
        cyclic: &mut BTreeSet<String>,
    ) {
        match state.get(dt) {
            Some(1) => {
                cyclic.insert(dt.clone());
                return;
            }
            Some(2) => return,
            _ => {}
        }
        state.insert(dt, 1);
        if let Some(ds) = defs.get(dt) {
            for d in ds {
                for x in d {
                    if let Some((k, _)) = defs.get_key_value(x) {
                        visit(k, defs, state, cyclic);
                    }
                }
            }
        }
        state.insert(dt, 2);
    }
    let mut cyclic = BTreeSet::new();
    for dt in o.datatype_definitions.keys() {
        visit(dt, &o.datatype_definitions, &mut stack_state, &mut cyclic);
    }
    for dt in cyclic {
        out.push(v(
            Kind::Datatypes,
            "DatatypeDefinition",
            vec![dt.clone()],
            format!("the datatype definitions through {dt} are cyclic, and Section 11.2 requires a strict order"),
            Some("CycleInDatatypeDefinition"),
        ));
    }
}

// ── Reading undeclared entities from their use ──────────────────────────

/// A typing triple the graph lacks, added in memory so the tableau reads an
/// undeclared entity, or a restriction without its type, as what its use says
/// it is. The predicate is always `rdf:type`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct InferredDeclaration {
    pub subject: String,
    /// A declaration class of Mapping Table 7, or `owl:Restriction`.
    pub object: String,
    /// The use the triple is read from.
    pub because: String,
}

impl InferredDeclaration {
    /// The triple, in `GraphStore::all_triples` spelling.
    pub fn triple(&self) -> (String, String, String) {
        (self.subject.clone(), RDF_TYPE.to_string(), self.object.clone())
    }

    /// The triple as one N-Triples statement.
    pub fn ntriple(&self) -> String {
        format!("{} {RDF_TYPE} {} .", self.subject, self.object)
    }

    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({ "triple": self.ntriple(), "because": self.because })
    }
}

/// Whether a typing triple can repair a violation: a missing declaration, or
/// a restriction without `rdf:type owl:Restriction`.
fn repairable(v: &Violation) -> bool {
    v.kind == Kind::Undeclared || (v.kind == Kind::RdfMapping && v.construct == UNTYPED_RESTRICTION)
}

/// Rounds of reading. A round can expose uses the one before could not see:
/// typing a restriction makes its property and filler read, and typing one
/// property fixes the kind of a property related to it by
/// `rdfs:subPropertyOf`. Each round adds at least one triple or ends the loop.
const INFERENCE_ROUNDS: usize = 16;

/// The typing triples one reading of `o` says are missing, or why the use of
/// some entity does not say what it is.
///
/// - A kind-fixing use (`Ontology::used`) gives that kind: an `rdf:type`
///   object or a `rdfs:subClassOf` operand is a class, the property of an
///   `owl:someValuesFrom` a class is an object property, and so on.
/// - A property whose kind nothing fixes (`Ontology::property_uses`) is read
///   from the objects of the assertions it is the predicate of: IRIs and blank
///   nodes make it an object property, literals a data property. Both, or no
///   assertion at all, is not a reading. Both is final; none is returned as
///   `unknown`, because a later round may fix the kind through a related
///   property.
/// - A blank node with `owl:onProperty` and no type gets
///   `rdf:type owl:Restriction`.
/// - An IRI that is the individual of a class assertion is a named individual.
#[allow(clippy::type_complexity)]
fn from_use(
    o: &Ontology,
    all: &[(String, String, String)],
) -> Result<(BTreeMap<(String, &'static str), String>, Vec<String>), Vec<String>> {
    let kinds = effective_kinds(o);
    let mut out: BTreeMap<(String, &'static str), String> = BTreeMap::new();
    for (iri, uses) in &o.used {
        if is_reserved(iri) {
            continue;
        }
        for (kind, u) in uses {
            if *kind == EntityKind::NamedIndividual || o.declares(iri, *kind) {
                continue;
            }
            out.insert(
                (iri.clone(), kind.rdf_type_iri()),
                format!("used as {} {}", kind.word(), u.describe()),
            );
        }
    }

    let pending: BTreeSet<&str> = o
        .property_uses
        .keys()
        .filter(|iri| {
            !is_reserved(iri)
                && !kinds.get(*iri).is_some_and(|k| k.iter().any(|k| k.is_property()))
                && !built_in_any(iri).is_some_and(|b| b.is_property())
        })
        .map(String::as_str)
        .collect();
    let mut objects: HashMap<&str, (usize, usize)> = HashMap::new();
    for (_, p, obj) in all {
        if pending.contains(p.as_str()) {
            let c = objects.entry(p.as_str()).or_default();
            if is_literal(obj) {
                c.1 += 1;
            } else {
                c.0 += 1;
            }
        }
    }
    let mut conflicts = Vec::new();
    let mut unknown = Vec::new();
    for iri in pending {
        let u = &o.property_uses[iri];
        match objects.get(iri).copied().unwrap_or_default() {
            (0, 0) => unknown.push(format!(
                "{iri} is used as a property ({}) and is the predicate of no assertion, so its use \
                 does not say which kind of property it is",
                u.describe()
            )),
            (n, 0) => {
                out.insert(
                    (iri.to_string(), OWL_OBJECT_PROPERTY),
                    format!("the predicate of {n} assertion(s), each with an IRI or blank node as its object"),
                );
            }
            (0, l) => {
                out.insert(
                    (iri.to_string(), OWL_DATATYPE_PROPERTY),
                    format!("the predicate of {l} assertion(s), each with a literal as its object"),
                );
            }
            (n, l) => conflicts.push(format!(
                "{iri} is the predicate of {n} assertion(s) with an IRI or blank node as the object \
                 and {l} with a literal, so its use says it is both an object property and a data \
                 property, which Section 5.8.1 forbids"
            )),
        }
    }
    if !conflicts.is_empty() {
        return Err(conflicts);
    }

    for r in &o.untyped_restrictions {
        out.insert(
            (r.clone(), OWL_RESTRICTION),
            "carries owl:onProperty, and every restriction pattern of Mapping Table 13 types its node \
             owl:Restriction"
                .to_string(),
        );
    }
    for s in &o.asserted_individuals {
        if !is_reserved(s) && !o.declares(s, EntityKind::NamedIndividual) {
            out.insert((s.clone(), OWL_NAMED_INDIVIDUAL), "the individual of a class assertion".to_string());
        }
    }
    Ok((out, unknown))
}

/// The typing triples that make `triples` an OWL 2 DL ontology as far as
/// checked, read from use, or every reason there is none.
///
/// The reading is repeated until a round finds nothing new, and it is taken
/// only if the graph plus every triple added has no violation at all. Any
/// violation a typing triple cannot repair ends it, and so does an entity
/// whose use gives it two kinds or none.
pub fn infer_declarations(triples: &[(String, String, String)]) -> Result<Vec<InferredDeclaration>, Vec<String>> {
    let mut all: Vec<(String, String, String)> = triples.to_vec();
    let mut added: Vec<InferredDeclaration> = Vec::new();
    let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
    for _ in 0..INFERENCE_ROUNDS {
        let o = Ontology::read(&all);
        let violations = check(&o);
        let blocking: Vec<String> = violations
            .iter()
            .filter(|v| !repairable(v))
            .map(|v| format!("{} ({}): {}", v.kind.id(), v.construct, v.detail))
            .collect();
        if !blocking.is_empty() {
            return Err(blocking);
        }
        let (new, unknown) = from_use(&o, &all)?;
        let mut grew = false;
        for ((subject, object), because) in new {
            if seen.insert((subject.clone(), object.to_string())) {
                let d = InferredDeclaration { subject, object: object.to_string(), because };
                all.push(d.triple());
                added.push(d);
                grew = true;
            }
        }
        if !grew {
            if violations.is_empty() {
                return Ok(added);
            }
            if !unknown.is_empty() {
                return Err(unknown);
            }
            return Err(violations.iter().map(|v| format!("{} ({}): {}", v.kind.id(), v.construct, v.detail)).collect());
        }
    }
    Err(vec![format!(
        "the reading from use found new triples in each of {INFERENCE_ROUNDS} rounds and was stopped"
    )])
}

// ── The report ──────────────────────────────────────────────────────────

/// What the tableau's answer is an answer for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnswerHoldsFor {
    /// The graph is inside OWL 2 DL as far as checked.
    ThisOntology,
    /// The graph is outside OWL 2 DL only for want of typing triples, and the
    /// tableau read it with them added.
    ThisOntologyWithInferredDeclarations,
    /// The graph is outside OWL 2 DL.
    OnlyTheFragmentTheTableauRead,
}

impl AnswerHoldsFor {
    pub fn id(self) -> &'static str {
        match self {
            AnswerHoldsFor::ThisOntology => "this_ontology",
            AnswerHoldsFor::ThisOntologyWithInferredDeclarations => "this_ontology_with_inferred_declarations",
            AnswerHoldsFor::OnlyTheFragmentTheTableauRead => "only_the_fragment_the_tableau_read",
        }
    }
}

/// The verdict over one graph.
#[derive(Clone, Debug)]
pub struct Report {
    pub violations: Vec<Violation>,
    /// The typing triples the tableau reads the graph with. Set only when
    /// every violation is one a typing triple repairs and each entity's use
    /// says what it is.
    pub inferred: Option<Vec<InferredDeclaration>>,
    /// Why no such reading was taken, when every violation is one a typing
    /// triple could repair.
    pub not_inferred: Vec<String>,
}

impl Report {
    pub fn in_owl2_dl(&self) -> bool {
        self.violations.is_empty()
    }

    /// With no violation the answer is for this ontology. With only missing
    /// declarations and untyped restrictions, and a reading of each from use,
    /// it is for the ontology with those typing triples added. Otherwise it
    /// holds only for the fragment the tableau read.
    pub fn answer_holds_for(&self) -> AnswerHoldsFor {
        if self.violations.is_empty() {
            AnswerHoldsFor::ThisOntology
        } else if self.inferred.is_some() {
            AnswerHoldsFor::ThisOntologyWithInferredDeclarations
        } else {
            AnswerHoldsFor::OnlyTheFragmentTheTableauRead
        }
    }

    /// True when every violation is a missing declaration, so declaring the
    /// entities named is all the repair the graph needs as far as checked.
    pub fn only_missing_declarations(&self) -> bool {
        !self.violations.is_empty() && self.violations.iter().all(|v| v.kind == Kind::Undeclared)
    }

    /// True when every violation is one a typing triple repairs.
    pub fn repairable_by_typing(&self) -> bool {
        !self.violations.is_empty() && self.violations.iter().all(repairable)
    }

    pub fn to_json(&self) -> serde_json::Value {
        let holds = self.answer_holds_for();
        let mut by_kind: BTreeMap<&str, usize> = BTreeMap::new();
        for x in &self.violations {
            *by_kind.entry(x.kind.id()).or_default() += 1;
        }
        let inferred: &[InferredDeclaration] = self.inferred.as_deref().unwrap_or(&[]);
        let means = match holds {
            AnswerHoldsFor::ThisOntology => "The graph is inside OWL 2 DL as far as the restrictions \
                 checked here go (see not_checked). The answer is an answer for this ontology."
                .to_string(),
            AnswerHoldsFor::ThisOntologyWithInferredDeclarations => format!(
                "The graph as given is outside OWL 2 DL ({} violation(s) below), and every violation \
                 is a missing declaration or a restriction without its rdf:type. The tableau read \
                 the graph with the {} typing triple(s) in inferred_declarations added, each read \
                 from how the entity is used, and with them the graph is inside OWL 2 DL as far as \
                 checked. The answer is an answer for that ontology. The triples were added in \
                 memory for this run and are not in the store, and a materialising run writes only \
                 subsumptions the tableau also derives from the graph as given.",
                self.violations.len(),
                inferred.len()
            ),
            AnswerHoldsFor::OnlyTheFragmentTheTableauRead => {
                let mut m = format!(
                    "The graph is OUTSIDE OWL 2 DL ({} violation(s) below), so this is NOT an \
                     OWL 2 DL answer for it. The answer holds only for the fragment of the graph \
                     the tableau read: `complete` is false, and a `consistent: true` is withheld \
                     as null.",
                    self.violations.len()
                );
                if self.repairable_by_typing() {
                    m.push_str(
                        " Every violation is a missing declaration or a restriction without its \
                         rdf:type, but the use of some entity does not say what it is (see \
                         not_inferred), so no reading with the missing typing triples was taken.",
                    );
                }
                m
            }
        };
        serde_json::json!({
            "in_owl2_dl": self.in_owl2_dl(),
            "answer_holds_for": holds.id(),
            "means": means,
            "violation_count": self.violations.len(),
            "only_missing_declarations": self.only_missing_declarations(),
            "violations_by_kind": by_kind,
            "violations": self.violations.iter().map(Violation::to_json).collect::<Vec<_>>(),
            "inferred_declarations": inferred.iter().map(InferredDeclaration::to_json).collect::<Vec<_>>(),
            "not_inferred": self.not_inferred,
            "not_checked": NOT_CHECKED,
        })
    }
}

/// Check a triple list in `GraphStore::all_triples` spelling.
pub fn check_triples(triples: &[(String, String, String)]) -> Report {
    let mut report = Report { violations: check(&Ontology::read(triples)), inferred: None, not_inferred: Vec::new() };
    if report.repairable_by_typing() {
        match infer_declarations(triples) {
            Ok(d) => report.inferred = Some(d),
            Err(why) => report.not_inferred = why,
        }
    }
    report
}

/// Check everything in the store, which is what the `owl-dl` tableau reads.
pub fn check_graph(graph: &crate::graph::GraphStore) -> anyhow::Result<Report> {
    Ok(check_triples(&graph.all_triples()?))
}

/// Put the verdict on an `owl-dl` result, and stop the result reading as an
/// OWL 2 DL answer when the graph is not an OWL 2 DL ontology.
///
/// Only two fields change, and only when the answer holds for the fragment
/// the tableau read: `complete` becomes `false`, and a `consistent: true`
/// becomes `null`, the value the tableau already prints when it read a weaker
/// axiom set than the graph states. A `consistent: false` is kept: a clash the
/// tableau closed is a consequence of the axioms it read, and those hold in
/// every model of the graph. When the answer holds for this ontology, or for
/// it with inferred declarations, nothing but the `owl2_dl` section is added.
pub fn annotate(result: &mut serde_json::Value, report: &Report) {
    if !result.is_object() {
        return;
    }
    result["owl2_dl"] = report.to_json();
    if report.answer_holds_for() == AnswerHoldsFor::OnlyTheFragmentTheTableauRead {
        result["complete"] = serde_json::Value::Bool(false);
        if result["consistent"] == serde_json::Value::Bool(true) {
            result["consistent"] = serde_json::Value::Null;
        }
    }
}

/// The `(class, superclass)` pairs of a tableau result's `classification`,
/// which are exactly the `rdfs:subClassOf` triples a materialising run
/// writes.
fn subsumptions(result: &serde_json::Value) -> BTreeSet<(String, String)> {
    let mut out = BTreeSet::new();
    for row in result["classification"].as_array().into_iter().flatten() {
        let Some(class) = row["class"].as_str() else { continue };
        for sup in row["superclasses"].as_array().into_iter().flatten() {
            if let Some(sup) = sup.as_str() {
                out.insert((class.to_string(), sup.to_string()));
            }
        }
    }
    out
}

/// Run the `owl-dl` tableau over `graph` and put the OWL 2 DL verdict on the
/// result, as a JSON string.
///
/// The verdict is judged on the graph as given, before a materialising run
/// adds to it. When it holds for the ontology with inferred declarations,
/// the tableau reads a copy of the graph in a store of its own with those
/// triples added, and nothing it reads that copy as is written to `graph`
/// except subsumptions the tableau also derives from `graph` as given.
pub fn run_tableau(graph: &std::sync::Arc<crate::graph::GraphStore>, materialize: bool) -> anyhow::Result<String> {
    use crate::tableaux::DlReasoner;
    let triples = graph.all_triples()?;
    let mut report = check_triples(&triples);
    let mut lines = String::new();
    let reading = std::sync::Arc::new(crate::graph::GraphStore::new());
    if let Some(extra) = report.inferred.as_deref() {
        for (s, p, o) in &triples {
            lines.push_str(&format!("{s} {p} {o} .\n"));
        }
        for d in extra {
            lines.push_str(&d.ntriple());
            lines.push('\n');
        }
        // A term the store holds and N-Triples cannot spell leaves the graph
        // with no reading, not the run with an error.
        if let Err(e) = reading.load_ntriples(&lines) {
            report.inferred = None;
            report.not_inferred = vec![format!("the graph could not be copied into a store of its own: {e}")];
        }
    }
    if report.inferred.is_none() {
        let raw = DlReasoner::run(graph, materialize)?;
        let mut parsed: serde_json::Value = serde_json::from_str(&raw)?;
        if !parsed.is_object() {
            return Ok(raw);
        }
        annotate(&mut parsed, &report);
        return Ok(parsed.to_string());
    }
    drop(lines);
    let initial_triples = graph.triple_count();
    // Run first, so that under OO_DL_MODEL_DIR the certificates left on disk
    // are those of the reading the result reports.
    let as_given = if materialize {
        let raw = DlReasoner::run(graph, false)?;
        Some(subsumptions(&serde_json::from_str(&raw)?))
    } else {
        None
    };
    let mut parsed: serde_json::Value = serde_json::from_str(&DlReasoner::run(&reading, false)?)?;
    let mut written = 0usize;
    let mut held_back = 0usize;
    if let Some(as_given) = as_given {
        let mut out = String::new();
        for (class, sup) in subsumptions(&parsed) {
            if as_given.contains(&(class.clone(), sup.clone())) {
                out.push_str(&format!("{class} {RDFS_SUBCLASS} {sup} .\n"));
                written += 1;
            } else {
                held_back += 1;
            }
        }
        if !out.is_empty() {
            graph.load_ntriples(&out)?;
        }
    }
    parsed["initial_triples"] = initial_triples.into();
    parsed["final_triples"] = graph.triple_count().into();
    parsed["inferred_count"] = written.into();
    annotate(&mut parsed, &report);
    if materialize {
        parsed["owl2_dl"]["materialised"] = serde_json::json!({
            "written": written,
            "held_back": held_back,
            "note": "Subsumptions the tableau derives only with the inferred declarations are \
                     reported in classification and not written to the store.",
        });
    }
    Ok(parsed.to_string())
}
