// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The fact gates, the graph a reading writes, reading again, and the
//! contradiction check, run on the library with the extractor's replies
//! written by hand. Every organisation and person here is invented.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use open_ontologies::documents::gates::{
    MISSING_FIELD, NOT_A_TERM, QUOTE_NOT_IN_DOCUMENT, VALUE_NOT_IN_QUOTE, WRONG_KIND,
};
use open_ontologies::documents::names::terms_namespace;
use open_ontologies::documents::resolve::{ChunkCache, ResolveError};
use open_ontologies::documents::session::{self, Status};
use open_ontologies::documents::store::{self, BASIS_EXTRACTOR, BASIS_ONTOLOGY, ChunkOutcome};
use open_ontologies::documents::vocab::Vocabulary;
use open_ontologies::documents::{DEFAULT_BASE, store_report};
use open_ontologies::graph::{GraphStore, SOURCES_GRAPH};
use serde_json::{Value, json};

const BASE: &str = DEFAULT_BASE;

fn write(dir: &Path, name: &str, text: &str) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, text).unwrap();
    p
}

fn entity(s: &str, st: &str, p: &str, o: &str, ot: &str, single: bool, quote: &str) -> Value {
    json!({"subject": s, "subject_type": st, "predicate": p, "object": o, "object_kind": "entity",
           "object_type": ot, "single_valued": single, "quote": quote})
}

fn value(s: &str, st: &str, p: &str, o: &str, single: bool, quote: &str) -> Value {
    json!({"subject": s, "subject_type": st, "predicate": p, "object": o, "object_kind": "value",
           "single_valued": single, "quote": quote})
}

/// Read `path` into `graph` with `facts` as the extractor's reply for its
/// first chunk.
fn read(graph: &Arc<GraphStore>, path: &Path, facts: &[Value]) -> (Status, ChunkOutcome) {
    let cache = ChunkCache::new();
    let opened = session::open(graph, &cache, path).unwrap();
    if opened.status == Status::AlreadyRead {
        return (opened.status, ChunkOutcome::default());
    }
    let vocab = Vocabulary::load(graph, &terms_namespace(BASE)).unwrap();
    let outcome = store::add_chunk(
        graph,
        &vocab,
        BASE,
        &opened.record,
        &opened.extracted.chunks[0],
        facts,
    )
    .unwrap();
    (opened.status, outcome)
}

fn ask(graph: &Arc<GraphStore>, pattern: &str) -> bool {
    let q = format!("SELECT * WHERE {{ {pattern} }} LIMIT 1");
    let v: Value = serde_json::from_str(&graph.sparql_select(&q).unwrap()).unwrap();
    !v["results"].as_array().unwrap().is_empty()
}

fn reasons(o: &ChunkOutcome) -> Vec<String> {
    o.rejected.iter().map(|r| r.reason.clone()).collect()
}

const MINUTES: &str = "Board minutes of Brindle Works Ltd.\n\n\u{201c}Ada Quill has been Brindle Works\u{2019} chief executive since 2019,\u{201d} the chair said. \
The company\u{2019}s manage-\nment team grew to   twelve people in 2023\u{2013}2024.\n\nIt is based in Lowmarsh.";

#[test]
fn a_made_up_quote_is_rejected_and_normalised_variants_are_accepted() {
    let dir = tempfile::tempdir().unwrap();
    let p = write(dir.path(), "minutes.txt", MINUTES);
    let g = Arc::new(GraphStore::new());
    let (_, o) = read(
        &g,
        &p,
        &[
            // Made up: the minutes never say this.
            entity(
                "Brindle Works Ltd",
                "Company",
                "chief executive",
                "Ada Quill",
                "Person",
                true,
                "Ada Quill was appointed chief executive in 2019",
            ),
            // Straight quotes for curly ones.
            entity(
                "Brindle Works Ltd",
                "Company",
                "chief executive",
                "Ada Quill",
                "Person",
                true,
                "\"Ada Quill has been Brindle Works' chief executive since 2019,\"",
            ),
            // A line-end hyphen joined, extra whitespace collapsed, a hyphen for an en dash.
            value(
                "Brindle Works Ltd",
                "Company",
                "management team size",
                "twelve people",
                false,
                "The company's management team grew to twelve people in 2023-2024.",
            ),
            // The subject is a pronoun in the sentence, which is allowed.
            value(
                "Brindle Works Ltd",
                "Company",
                "based in",
                "Lowmarsh",
                true,
                "It is based in Lowmarsh.",
            ),
        ],
    );
    assert_eq!(reasons(&o), [QUOTE_NOT_IN_DOCUMENT]);
    assert_eq!(o.accepted.len(), 3);
}

#[test]
fn a_value_missing_from_its_quote_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let p = write(dir.path(), "minutes.txt", MINUTES);
    let g = Arc::new(GraphStore::new());
    let (_, o) = read(
        &g,
        &p,
        &[
            entity(
                "Brindle Works Ltd",
                "Company",
                "chief executive",
                "Bram Quill",
                "Person",
                true,
                "Ada Quill has been Brindle Works' chief executive since 2019",
            ),
            value(
                "Brindle Works Ltd",
                "Company",
                "based in",
                "Lowmarsh Quay",
                true,
                "It is based in Lowmarsh.",
            ),
        ],
    );
    assert_eq!(reasons(&o), [VALUE_NOT_IN_QUOTE, VALUE_NOT_IN_QUOTE]);
    assert!(o.accepted.is_empty());
}

#[test]
fn the_shape_gate_wants_every_field() {
    let dir = tempfile::tempdir().unwrap();
    let p = write(dir.path(), "minutes.txt", MINUTES);
    let g = Arc::new(GraphStore::new());
    let good = entity(
        "Brindle Works Ltd",
        "Company",
        "based in",
        "Lowmarsh",
        "Place",
        true,
        "It is based in Lowmarsh.",
    );
    let mut cases = Vec::new();
    for field in [
        "subject",
        "subject_type",
        "predicate",
        "object",
        "object_kind",
        "object_type",
        "single_valued",
        "quote",
    ] {
        let mut f = good.clone();
        f.as_object_mut().unwrap().remove(field);
        cases.push(f);
    }
    let mut blank = good.clone();
    blank["subject"] = json!("   ");
    cases.push(blank);
    let mut kind = good.clone();
    kind["object_kind"] = json!("thing");
    cases.push(kind);
    cases.push(json!("not an object"));
    let (_, o) = read(&g, &p, &cases);
    assert_eq!(o.rejected.len(), cases.len(), "{:?}", o.accepted);
    assert!(
        o.rejected
            .iter()
            .all(|r| r.reason.starts_with(MISSING_FIELD)),
        "{:?}",
        reasons(&o)
    );
    // A value needs no object_type.
    let dir2 = tempfile::tempdir().unwrap();
    let p2 = write(dir2.path(), "m.txt", MINUTES);
    let (_, ok) = read(
        &Arc::new(GraphStore::new()),
        &p2,
        &[value(
            "Brindle Works Ltd",
            "Company",
            "based in",
            "Lowmarsh",
            true,
            "It is based in Lowmarsh.",
        )],
    );
    assert_eq!(ok.accepted.len(), 1);
}

#[test]
fn an_accepted_fact_is_a_plain_triple_with_one_source_node() {
    let dir = tempfile::tempdir().unwrap();
    let p = write(dir.path(), "minutes.txt", MINUTES);
    let g = Arc::new(GraphStore::new());
    let quote = "The company's management team grew to twelve people in 2023-2024.";
    let (_, o) = read(
        &g,
        &p,
        &[
            entity(
                "Brindle Works Ltd",
                "Company",
                "chief executive",
                "Ada Quill",
                "Person",
                true,
                "Ada Quill has been Brindle Works' chief executive since 2019",
            ),
            value(
                "Brindle Works Ltd",
                "Company",
                "management team size",
                "twelve people",
                false,
                quote,
            ),
        ],
    );
    assert_eq!(o.accepted.len(), 2);
    let ns = terms_namespace(BASE);
    // The facts, the types and the labels are in the default graph.
    assert!(ask(
        &g,
        &format!("<{BASE}brindle-works-ltd> <{ns}chiefExecutive> <{BASE}ada-quill>")
    ));
    assert!(ask(
        &g,
        &format!("<{BASE}brindle-works-ltd> <{ns}managementTeamSize> \"twelve people\"")
    ));
    assert!(ask(
        &g,
        &format!(
            "<{BASE}brindle-works-ltd> a <{ns}Company> ; <http://www.w3.org/2000/01/rdf-schema#label> \"Brindle Works Ltd\""
        )
    ));
    assert!(ask(&g, &format!("<{BASE}ada-quill> a <{ns}Person>")));
    // Minted terms are declared, so the graph describes itself.
    assert!(ask(
        &g,
        &format!(
            "<{ns}chiefExecutive> a <http://www.w3.org/2002/07/owl#ObjectProperty> ; <http://www.w3.org/2000/01/rdf-schema#label> \"chief executive\""
        )
    ));
    assert!(ask(
        &g,
        &format!("<{ns}managementTeamSize> a <http://www.w3.org/2002/07/owl#DatatypeProperty>")
    ));
    assert!(ask(
        &g,
        &format!("<{ns}Company> a <http://www.w3.org/2002/07/owl#Class>")
    ));
    // Nothing about sources in the default graph.
    assert!(!ask(
        &g,
        "?n <https://open-ontologies.org/provenance#quote> ?q"
    ));
    // One source node per fact, in the sources graph. Its quote is the
    // sentence as the document writes it, curly apostrophe, line-end hyphen
    // and all, not the extractor's copy the gate matched it to.
    let sentence =
        "The company\u{2019}s manage-\nment team grew to   twelve people in 2023\u{2013}2024.";
    assert_ne!(quote, sentence);
    let sp = format!(
        "GRAPH <{SOURCES_GRAPH}> {{ ?n <http://www.w3.org/1999/02/22-rdf-syntax-ns#subject> <{BASE}brindle-works-ltd> ;
           <http://www.w3.org/1999/02/22-rdf-syntax-ns#predicate> <{ns}managementTeamSize> ;
           <http://www.w3.org/1999/02/22-rdf-syntax-ns#object> \"twelve people\" ;
           <https://open-ontologies.org/provenance#quote> {} ;
           <http://www.w3.org/ns/prov#wasDerivedFrom> ?d . ?d <https://open-ontologies.org/provenance#path> {} ; <https://open-ontologies.org/provenance#sha256> ?sha }}",
        json!(sentence),
        json!(p.display().to_string())
    );
    assert!(ask(&g, &sp));
    // Start and end are offsets into the document's text, of the quote as the
    // document writes it.
    let v = &o.accepted[1];
    let doc: Vec<char> = MINUTES.chars().collect();
    let span: String = doc[v.start..v.end].iter().collect();
    assert_eq!(span, sentence);
    assert_eq!(v.quote, sentence);
}

#[test]
fn the_same_normalised_label_is_one_entity_with_every_surface_form_kept() {
    let dir = tempfile::tempdir().unwrap();
    let a = write(dir.path(), "a.txt", "Brindle Works Ltd makes kettles.");
    let b = write(dir.path(), "b.txt", "BRINDLE WORKS LTD. makes teapots.");
    let g = Arc::new(GraphStore::new());
    read(
        &g,
        &a,
        &[entity(
            "Brindle Works Ltd",
            "Company",
            "makes",
            "kettles",
            "Product",
            false,
            "Brindle Works Ltd makes kettles.",
        )],
    );
    read(
        &g,
        &b,
        &[entity(
            "BRINDLE WORKS LTD.",
            "Company",
            "makes",
            "teapots",
            "Product",
            false,
            "BRINDLE WORKS LTD. makes teapots.",
        )],
    );
    let ns = terms_namespace(BASE);
    assert!(ask(
        &g,
        &format!("<{BASE}brindle-works-ltd> <{ns}makes> <{BASE}kettles>, <{BASE}teapots>")
    ));
    let labels: Value = serde_json::from_str(&g.sparql_select(&format!("SELECT ?l WHERE {{ <{BASE}brindle-works-ltd> <http://www.w3.org/2000/01/rdf-schema#label> ?l }} ORDER BY ?l")).unwrap()).unwrap();
    assert_eq!(labels["results"].as_array().unwrap().len(), 2, "{labels}");
}

const ONTOLOGY: &str = r#"
@prefix : <https://example.org/firms#> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
:Company a owl:Class ; rdfs:label "Company" .
:Person a owl:Class ; rdfs:label "Person" .
:chiefExecutive a owl:ObjectProperty, owl:FunctionalProperty ; rdfs:label "chief executive" ; rdfs:domain :Company ; rdfs:range :Person .
:headcount a owl:DatatypeProperty ; rdfs:label "headcount" .
"#;

#[test]
fn with_an_ontology_only_its_terms_are_accepted() {
    let dir = tempfile::tempdir().unwrap();
    let p = write(dir.path(), "minutes.txt", MINUTES);
    let g = Arc::new(GraphStore::new());
    g.load_turtle(ONTOLOGY, None).unwrap();
    let q = "Ada Quill has been Brindle Works' chief executive since 2019";
    let (_, o) = read(
        &g,
        &p,
        &[
            entity(
                "Brindle Works Ltd",
                "Company",
                "chief executive",
                "Ada Quill",
                "Person",
                true,
                q,
            ),
            entity(
                "Brindle Works Ltd",
                "Company",
                "chiefExecutive",
                "Ada Quill",
                "Person",
                true,
                q,
            ),
            entity(
                "Brindle Works Ltd",
                "Company",
                "managing director",
                "Ada Quill",
                "Person",
                true,
                q,
            ),
            entity(
                "Brindle Works Ltd",
                "Firm",
                "chief executive",
                "Ada Quill",
                "Person",
                true,
                q,
            ),
            entity(
                "Brindle Works Ltd",
                "Company",
                "headcount",
                "Ada Quill",
                "Person",
                true,
                q,
            ),
        ],
    );
    assert_eq!(o.accepted.len(), 2, "{:?}", reasons(&o));
    let r = reasons(&o);
    assert!(
        r[0].starts_with(NOT_A_TERM) && r[0].contains("managing director"),
        "{r:?}"
    );
    assert!(
        r[1].starts_with(NOT_A_TERM) && r[1].contains("Firm"),
        "{r:?}"
    );
    assert!(r[2].starts_with(WRONG_KIND), "{r:?}");
    assert!(ask(
        &g,
        &format!(
            "<{BASE}brindle-works-ltd> <https://example.org/firms#chiefExecutive> <{BASE}ada-quill> ; a <https://example.org/firms#Company>"
        )
    ));
    assert!(
        !ask(
            &g,
            &format!(
                "?t a <http://www.w3.org/2002/07/owl#Class> . FILTER(STRSTARTS(STR(?t), {}))",
                json!(terms_namespace(BASE))
            )
        ),
        "nothing is minted"
    );
    // The owl-dl check runs over the facts and not over their sources.
    let vocab = Vocabulary::load(&g, &terms_namespace(BASE)).unwrap();
    let checks = session::checks(&g, &vocab);
    assert_eq!(checks["owl_dl"]["consistent"], true, "{checks}");
}

#[test]
fn terms_minted_by_an_earlier_read_do_not_close_the_vocabulary() {
    let dir = tempfile::tempdir().unwrap();
    let a = write(dir.path(), "a.txt", "Brindle Works Ltd makes kettles.");
    let b = write(dir.path(), "b.txt", "Brindle Works Ltd employs Ada Quill.");
    let g = Arc::new(GraphStore::new());
    read(
        &g,
        &a,
        &[entity(
            "Brindle Works Ltd",
            "Company",
            "makes",
            "kettles",
            "Product",
            false,
            "Brindle Works Ltd makes kettles.",
        )],
    );
    assert!(matches!(
        Vocabulary::load(&g, &terms_namespace(BASE)).unwrap(),
        Vocabulary::Open { .. }
    ));
    let (_, o) = read(
        &g,
        &b,
        &[entity(
            "Brindle Works Ltd",
            "Company",
            "employs",
            "Ada Quill",
            "Person",
            false,
            "Brindle Works Ltd employs Ada Quill.",
        )],
    );
    assert_eq!(o.accepted.len(), 1, "{:?}", reasons(&o));
}

#[test]
fn an_unchanged_file_is_skipped_and_a_changed_one_replaces_its_facts() {
    let dir = tempfile::tempdir().unwrap();
    let p = write(
        dir.path(),
        "release.txt",
        "Calder Mills appointed Odile Brack as auditor.",
    );
    let g = Arc::new(GraphStore::new());
    let first = [entity(
        "Calder Mills",
        "Company",
        "auditor",
        "Odile Brack",
        "Person",
        true,
        "Calder Mills appointed Odile Brack as auditor.",
    )];
    let (status, o) = read(&g, &p, &first);
    assert_eq!((status, o.accepted.len()), (Status::Read, 1));
    let (status, _) = read(&g, &p, &first);
    assert_eq!(status, Status::AlreadyRead);
    let ns = terms_namespace(BASE);
    assert!(ask(
        &g,
        &format!("<{BASE}calder-mills> <{ns}auditor> <{BASE}odile-brack>")
    ));

    std::fs::write(&p, "Calder Mills appointed Ines Marlow as auditor.").unwrap();
    let (status, o) = read(
        &g,
        &p,
        &[entity(
            "Calder Mills",
            "Company",
            "auditor",
            "Ines Marlow",
            "Person",
            true,
            "Calder Mills appointed Ines Marlow as auditor.",
        )],
    );
    assert_eq!((status, o.accepted.len()), (Status::ReadAgain, 1));
    assert!(ask(
        &g,
        &format!("<{BASE}calder-mills> <{ns}auditor> <{BASE}ines-marlow>")
    ));
    assert!(
        !ask(
            &g,
            &format!("<{BASE}calder-mills> <{ns}auditor> <{BASE}odile-brack>")
        ),
        "the old fact went"
    );
    assert!(
        !ask(&g, &format!("<{BASE}odile-brack> ?p ?o")),
        "and so did its entity's type and label"
    );
    assert_eq!(store::kept(&g).unwrap(), 1);
    assert_eq!(store::documents(&g).unwrap().len(), 1);
}

#[test]
fn a_fact_two_documents_support_survives_one_of_them_changing() {
    let dir = tempfile::tempdir().unwrap();
    let a = write(dir.path(), "a.txt", "Calder Mills is based in Lowmarsh.");
    let b = write(
        dir.path(),
        "b.txt",
        "As before, Calder Mills is based in Lowmarsh.",
    );
    let g = Arc::new(GraphStore::new());
    let fact = |q: &str| value("Calder Mills", "Company", "based in", "Lowmarsh", true, q);
    read(&g, &a, &[fact("Calder Mills is based in Lowmarsh.")]);
    read(&g, &b, &[fact("Calder Mills is based in Lowmarsh.")]);
    assert_eq!(store::kept(&g).unwrap(), 2);
    std::fs::write(&a, "Calder Mills makes looms.").unwrap();
    let (status, _) = read(&g, &a, &[]);
    assert_eq!(status, Status::ReadAgain);
    let ns = terms_namespace(BASE);
    assert!(
        ask(
            &g,
            &format!("<{BASE}calder-mills> <{ns}basedIn> \"Lowmarsh\"")
        ),
        "b.txt still supports it"
    );
    assert!(ask(&g, &format!("<{BASE}calder-mills> a <{ns}Company>")));
    assert_eq!(store::kept(&g).unwrap(), 1);
}

#[test]
fn adding_a_chunk_twice_replaces_its_facts() {
    let dir = tempfile::tempdir().unwrap();
    let p = write(dir.path(), "a.txt", "Calder Mills is based in Lowmarsh.");
    let g = Arc::new(GraphStore::new());
    let cache = ChunkCache::new();
    let opened = session::open(&g, &cache, &p).unwrap();
    let vocab = Vocabulary::load(&g, &terms_namespace(BASE)).unwrap();
    let f = [value(
        "Calder Mills",
        "Company",
        "based in",
        "Lowmarsh",
        true,
        "Calder Mills is based in Lowmarsh.",
    )];
    for _ in 0..2 {
        store::add_chunk(
            &g,
            &vocab,
            BASE,
            &opened.record,
            &opened.extracted.chunks[0],
            &f,
        )
        .unwrap();
    }
    assert_eq!(store::kept(&g).unwrap(), 1);
    store::add_chunk(
        &g,
        &vocab,
        BASE,
        &opened.record,
        &opened.extracted.chunks[0],
        &[],
    )
    .unwrap();
    assert_eq!(store::kept(&g).unwrap(), 0);
    assert!(
        !ask(&g, &format!("<{BASE}calder-mills> ?p ?o")),
        "an empty second reply leaves nothing behind"
    );
}

#[test]
fn a_stale_chunk_id_is_refused_after_its_file_changes() {
    let dir = tempfile::tempdir().unwrap();
    let p = write(dir.path(), "a.txt", "Calder Mills is based in Lowmarsh.");
    let g = Arc::new(GraphStore::new());
    let cache = ChunkCache::new();
    let opened = session::open(&g, &cache, &p).unwrap();
    let id = open_ontologies::documents::chunk::chunk_id(&opened.record.sha256, 0);
    assert!(session::resolve_chunk(&g, &cache, &id).is_ok());
    std::fs::write(&p, "Calder Mills is based in Highmarsh.").unwrap();
    assert!(matches!(
        session::resolve_chunk(&g, &cache, &id),
        Err(ResolveError::Stale(_))
    ));
    assert!(matches!(
        session::resolve_chunk(&g, &ChunkCache::new(), &id),
        Err(ResolveError::Stale(_))
    ));
    // Read again: the old id names a version the store no longer holds, and is
    // still stale rather than unknown.
    session::open(&g, &cache, &p).unwrap();
    match session::resolve_chunk(&g, &ChunkCache::new(), &id) {
        Err(ResolveError::Stale(why)) => assert!(why.contains("read again"), "{why}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(
        session::resolve_chunk(&g, &cache, "0123456789abcdef:0").unwrap_err(),
        ResolveError::Unknown
    );
}

#[test]
fn two_documents_naming_two_chief_executives_are_one_contradiction_with_both_quotes() {
    let dir = tempfile::tempdir().unwrap();
    let a = write(
        dir.path(),
        "minutes.txt",
        "Ada Quill is the chief executive of Brindle Works Ltd.",
    );
    let b = write(
        dir.path(),
        "release.txt",
        "Brindle Works Ltd named Bram Oake chief executive.",
    );
    let g = Arc::new(GraphStore::new());
    read(
        &g,
        &a,
        &[entity(
            "Brindle Works Ltd",
            "Company",
            "chief executive",
            "Ada Quill",
            "Person",
            true,
            "Ada Quill is the chief executive of Brindle Works Ltd.",
        )],
    );
    read(
        &g,
        &b,
        &[entity(
            "Brindle Works Ltd",
            "Company",
            "chief executive",
            "Bram Oake",
            "Person",
            true,
            "Brindle Works Ltd named Bram Oake chief executive.",
        )],
    );
    let cs = store::conflicts(&g).unwrap();
    assert_eq!(cs.len(), 1);
    let c = &cs[0];
    assert_eq!(
        (c.subject.as_str(), c.predicate.as_str(), c.basis.as_str()),
        ("Brindle Works Ltd", "chief executive", BASIS_EXTRACTOR)
    );
    let got: Vec<(String, String, String)> = c
        .values
        .iter()
        .map(|v| {
            (
                v.value.clone(),
                Path::new(&v.document)
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
                v.quote.clone(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            (
                "Ada Quill".to_string(),
                "minutes.txt".to_string(),
                "Ada Quill is the chief executive of Brindle Works Ltd.".to_string()
            ),
            (
                "Bram Oake".to_string(),
                "release.txt".to_string(),
                "Brindle Works Ltd named Bram Oake chief executive.".to_string()
            ),
        ]
    );
    let report = store_report(&g).unwrap();
    assert!(
        report["summary"].as_str().unwrap().contains(
            "Found 1 contradiction: Brindle Works Ltd's chief executive is Ada Quill (minutes.txt) and Bram Oake (release.txt)."
        ),
        "{}",
        report["summary"]
    );
}

#[test]
fn agreement_a_multi_valued_property_and_one_quote_are_not_contradictions() {
    let dir = tempfile::tempdir().unwrap();
    let g = Arc::new(GraphStore::new());
    let a = write(
        dir.path(),
        "a.txt",
        "Ada Quill is the chief executive of Brindle Works Ltd. Its directors are Ada Quill and Bram Oake.",
    );
    let b = write(
        dir.path(),
        "b.txt",
        "ADA QUILL is the chief executive of Brindle Works Ltd. Bram Oake is a director of Brindle Works Ltd.",
    );
    read(
        &g,
        &a,
        &[
            entity(
                "Brindle Works Ltd",
                "Company",
                "chief executive",
                "Ada Quill",
                "Person",
                true,
                "Ada Quill is the chief executive of Brindle Works Ltd.",
            ),
            // Two values from one quote are a list, not a disagreement.
            entity(
                "Brindle Works Ltd",
                "Company",
                "director",
                "Ada Quill",
                "Person",
                true,
                "Its directors are Ada Quill and Bram Oake.",
            ),
            entity(
                "Brindle Works Ltd",
                "Company",
                "director",
                "Bram Oake",
                "Person",
                true,
                "Its directors are Ada Quill and Bram Oake.",
            ),
        ],
    );
    read(
        &g,
        &b,
        &[
            // The same person in other capitals is the same entity.
            entity(
                "Brindle Works Ltd",
                "Company",
                "chief executive",
                "ADA QUILL",
                "Person",
                true,
                "ADA QUILL is the chief executive of Brindle Works Ltd.",
            ),
            // Not single-valued anywhere: two officers are not a disagreement.
            entity(
                "Brindle Works Ltd",
                "Company",
                "officer",
                "Bram Oake",
                "Person",
                false,
                "Bram Oake is a director of Brindle Works Ltd.",
            ),
            entity(
                "Brindle Works Ltd",
                "Company",
                "officer",
                "ADA QUILL",
                "Person",
                false,
                "ADA QUILL is the chief executive of Brindle Works Ltd.",
            ),
        ],
    );
    assert_eq!(store::kept(&g).unwrap(), 6, "every fact passed the gates");
    assert!(
        store::conflicts(&g).unwrap().is_empty(),
        "{:?}",
        store::conflicts(&g).unwrap()
    );
}

#[test]
fn an_ontology_functional_property_is_the_basis_even_when_the_extractor_says_otherwise() {
    let dir = tempfile::tempdir().unwrap();
    let g = Arc::new(GraphStore::new());
    g.load_turtle(ONTOLOGY, None).unwrap();
    let a = write(
        dir.path(),
        "a.txt",
        "Ada Quill is the chief executive of Brindle Works Ltd.",
    );
    let b = write(
        dir.path(),
        "b.txt",
        "Bram Oake is the chief executive of Brindle Works Ltd.",
    );
    read(
        &g,
        &a,
        &[entity(
            "Brindle Works Ltd",
            "Company",
            "chief executive",
            "Ada Quill",
            "Person",
            false,
            "Ada Quill is the chief executive of Brindle Works Ltd.",
        )],
    );
    read(
        &g,
        &b,
        &[entity(
            "Brindle Works Ltd",
            "Company",
            "chief executive",
            "Bram Oake",
            "Person",
            false,
            "Bram Oake is the chief executive of Brindle Works Ltd.",
        )],
    );
    let cs = store::conflicts(&g).unwrap();
    assert_eq!(cs.len(), 1);
    assert_eq!(cs[0].basis, BASIS_ONTOLOGY);
}

#[test]
fn values_conflict_on_their_text_and_not_its_case() {
    let dir = tempfile::tempdir().unwrap();
    let g = Arc::new(GraphStore::new());
    let a = write(dir.path(), "a.txt", "Calder Mills was founded in 1911.");
    let b = write(dir.path(), "b.txt", "Calder Mills was founded in 1912.");
    let c = write(dir.path(), "c.txt", "Calder Mills: FOUNDED IN 1911.");
    read(
        &g,
        &a,
        &[value(
            "Calder Mills",
            "Company",
            "founded in",
            "1911",
            true,
            "Calder Mills was founded in 1911.",
        )],
    );
    read(
        &g,
        &c,
        &[value(
            "Calder Mills",
            "Company",
            "founded in",
            "1911",
            true,
            "Calder Mills: FOUNDED IN 1911.",
        )],
    );
    assert!(store::conflicts(&g).unwrap().is_empty());
    read(
        &g,
        &b,
        &[value(
            "Calder Mills",
            "Company",
            "founded in",
            "1912",
            true,
            "Calder Mills was founded in 1912.",
        )],
    );
    let cs = store::conflicts(&g).unwrap();
    assert_eq!(cs.len(), 1);
    assert_eq!(cs[0].values.len(), 3);
}

#[test]
fn the_report_lists_rejected_facts_and_chunks_no_one_added() {
    let dir = tempfile::tempdir().unwrap();
    let g = Arc::new(GraphStore::new());
    let long = format!(
        "{}\n\n{}",
        "Calder Mills makes looms. ".repeat(200),
        "Calder Mills is based in Lowmarsh. ".repeat(100)
    );
    let p = write(dir.path(), "a.txt", &long);
    let cache = ChunkCache::new();
    let opened = session::open(&g, &cache, &p).unwrap();
    assert!(opened.extracted.chunks.len() >= 2);
    let vocab = Vocabulary::load(&g, &terms_namespace(BASE)).unwrap();
    store::add_chunk(
        &g,
        &vocab,
        BASE,
        &opened.record,
        &opened.extracted.chunks[0],
        &[value(
            "Calder Mills",
            "Company",
            "makes",
            "looms",
            false,
            "Calder Mills makes no looms.",
        )],
    )
    .unwrap();
    let report = store_report(&g).unwrap();
    assert_eq!(report["dropped"], 1);
    assert_eq!(report["rejected"][0]["reason"], QUOTE_NOT_IN_DOCUMENT);
    assert_eq!(
        report["rejected"][0]["fact"]["quote"],
        "Calder Mills makes no looms."
    );
    assert_eq!(
        report["pending_chunks"].as_array().unwrap().len(),
        opened.extracted.chunks.len() - 1
    );
    let summary = report["summary"].as_str().unwrap();
    assert!(
        summary.contains("Dropped 1 whose quote is not in the document."),
        "{summary}"
    );
    assert!(summary.contains("handed out"), "{summary}");
}
