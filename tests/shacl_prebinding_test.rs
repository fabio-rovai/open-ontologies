// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! `sh:sparql` pre-binding is visible in nested groups, `BIND` and triple
//! patterns, and `$shapesGraph`/`$currentShape` resolve to the shapes graph.
//!
//! Pre-binding is substitution into the parsed query. Upstream Oxigraph's
//! substitution reached only the variables a SELECT projects and was planned
//! as if nothing were bound, so `pre-binding-003/004/005` answered `conforms:
//! true` and `shapesGraph-001` could not see `$shapesGraph` at all. The pinned
//! fork closes both; between the two, the validator wrote `VALUES` clauses
//! into the query text, which could not name a blank node (#495, #497).

use std::sync::Arc;

use open_ontologies::graph::GraphStore;
use open_ontologies::shacl::ShaclValidator;

fn validate(tag: &str, data: &str, shapes: &str) -> serde_json::Value {
    let dir = std::env::temp_dir().join(format!(
        "oo-shacl-prebinding-{}-{tag}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let data_path = dir.join("data.ttl");
    std::fs::write(&data_path, data).unwrap();

    let store = Arc::new(GraphStore::new());
    store
        .load_file(data_path.to_str().expect("temp path is UTF-8"))
        .expect("load the data");
    let report = ShaclValidator::validate(&store, shapes).expect("validate");
    serde_json::from_str(&report).expect("the report is JSON")
}

const DATA: &str = r#"
@prefix ex: <http://ex.org/> .
ex:InvalidResource ex:property "Label" .
"#;

/// `pre-binding-003`: `$this` is bound inside nested groups and filters.
#[test]
fn prebinding_reaches_nested_groups() {
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:TestShape a sh:NodeShape ;
  sh:targetNode ex:InvalidResource ;
  sh:sparql [
    sh:message "nested group" ;
    sh:select """
      SELECT $this
      WHERE {
        { { FILTER ($this = <http://ex.org/InvalidResource>) } FILTER bound($this) }
        FILTER (true)
      }""" ;
  ] .
"#;
    let report = validate("nested", DATA, shapes);
    assert_eq!(report["conforms"], false, "{report}");
    assert_eq!(report["violations"].as_array().map(Vec::len), Some(1));
    assert_eq!(
        report["violations"][0]["focus_node"],
        "http://ex.org/InvalidResource"
    );
}

/// `pre-binding-004`: `BIND` sees the initial `$this` binding.
#[test]
fn prebinding_reaches_bind() {
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:TestShape a sh:NodeShape ;
  sh:targetNode ex:InvalidResource ;
  sh:sparql [
    sh:message "bind" ;
    sh:select """
      SELECT $this
      WHERE {
        BIND ($this AS ?that) .
        FILTER (?that = <http://ex.org/InvalidResource>)
      }""" ;
  ] .
"#;
    let report = validate("bind", DATA, shapes);
    assert_eq!(report["conforms"], false, "{report}");
    assert_eq!(report["violations"].as_array().map(Vec::len), Some(1));
}

/// `pre-binding-005`: `$this` is bound in a triple pattern.
#[test]
fn prebinding_reaches_triple_patterns() {
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:TestShape a sh:NodeShape ;
  sh:targetNode ex:InvalidResource ;
  sh:sparql [
    sh:message "triple" ;
    sh:select """
      SELECT $this
      WHERE {
        { FILTER bound($this) }
        $this <http://ex.org/property> "Label" .
        FILTER bound($this)
      }""" ;
  ] .
"#;
    let report = validate("triple", DATA, shapes);
    assert_eq!(report["conforms"], false, "{report}");
    assert_eq!(report["violations"].as_array().map(Vec::len), Some(1));
}

/// `shapesGraph-001`: `$shapesGraph` names a graph that contains the shapes,
/// and `$currentShape` is the shape being evaluated.
#[test]
fn prebinding_exposes_the_shapes_graph() {
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:TestShape a sh:NodeShape ;
  sh:targetNode ex:InvalidResource ;
  ex:property 42 ;
  sh:sparql [
    sh:message "shapes graph" ;
    sh:select """
      SELECT $this
      WHERE {
        FILTER bound($shapesGraph) .
        GRAPH $shapesGraph {
          FILTER bound($currentShape) .
          $currentShape <http://ex.org/property> 42
        }
      }""" ;
  ] .
"#;
    let report = validate("shapes-graph", DATA, shapes);
    assert_eq!(report["conforms"], false, "{report}");
    assert_eq!(report["violations"].as_array().map(Vec::len), Some(1));
}

// ── False-clean paths found in review of PR #4 ─────────────────────────────
//
// Each test below fails on the tree before the fix. The two `<` tests fail
// because the scanner mistook `<` (the comparison operator) for the start of
// an IRI reference and swallowed the group text, so `VALUES ?this` was never
// injected. The `?` test fails because only the `$shapesGraph` spelling was
// detected. The mixed-focus test fails because one blank focus node routed
// EVERY focus onto substitution and lost `$shapesGraph`, and the message test
// because the focus node was never recorded on the result row. The named-graph
// test fails because pre-binding ran against a temporary store with no query
// dataset, so data in named graphs was invisible to an unguarded pattern.

fn focus_nodes(report: &serde_json::Value) -> Vec<String> {
    report["violations"]
        .as_array()
        .map(|vs| {
            vs.iter()
                .map(|v| v["focus_node"].as_str().unwrap_or_default().to_string())
                .collect()
        })
        .unwrap_or_default()
}

/// `?o < 5` is a comparison, not an IRI. `$this` occurs only in a FILTER, so
/// with no `VALUES` injection it is unbound, the filter fails, and the shape
/// reads clean over data that violates it.
#[test]
fn less_than_comparison_still_binds_this() {
    let data = r#"
@prefix ex: <http://ex.org/> .
ex:A ex:value 3 .
"#;
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:LessThanShape a sh:NodeShape ;
  sh:targetNode ex:A ;
  sh:sparql [
    sh:message "value below five" ;
    sh:select """
      SELECT $this
      WHERE {
        ?s <http://ex.org/value> ?o .
        FILTER ($this = <http://ex.org/A>)
        FILTER ($o < 5)
      }""" ;
  ] .
"#;
    let report = validate("less-than", data, shapes);
    assert_eq!(report["conforms"], false, "{report}");
    assert_eq!(focus_nodes(&report), vec!["http://ex.org/A".to_string()]);
}

/// Same operator, two focus nodes. A's value is 7 so its query has no
/// solution; B's is 3. With no injection `$this` is unbound inside the triple
/// pattern, which then matches B's value for BOTH focuses and blames every
/// focus for one node's violation.
#[test]
fn less_than_comparison_does_not_cross_focus_nodes() {
    let data = r#"
@prefix ex: <http://ex.org/> .
ex:A ex:value 7 .
ex:B ex:value 3 .
"#;
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:LessThanShape a sh:NodeShape ;
  sh:targetNode ex:A, ex:B ;
  sh:sparql [
    sh:message "value below five" ;
    sh:select """
      SELECT $this
      WHERE {
        $this <http://ex.org/value> ?o .
        FILTER (?o < 5)
      }""" ;
  ] .
"#;
    let report = validate("less-than-two-focus", data, shapes);
    assert_eq!(report["conforms"], false, "{report}");
    assert_eq!(focus_nodes(&report), vec!["http://ex.org/B".to_string()]);
}

/// `?shapesGraph` and `$shapesGraph` are one variable, and so are `?this` and
/// `$this`. Detecting only the `$` spelling ran the query against the real
/// store, where `$shapesGraph` is unbound and the constraint silently returns
/// no rows. The two spellings must produce the same violation, including when
/// a single query mixes them.
#[test]
fn question_mark_spelling_is_prebound() {
    let data = r#"
@prefix ex: <http://ex.org/> .
ex:A ex:value 3 .
"#;
    let shapes = |select: &str| {
        format!(
            r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:QuestionMarkShape a sh:NodeShape ;
  sh:targetNode ex:A ;
  sh:sparql [
    sh:message "variable spelling" ;
    sh:select """
{select}""" ;
  ] .
"#
        )
    };
    let dollar = shapes(
        r#"      SELECT $this
      WHERE {
        $this <http://ex.org/value> ?o .
        FILTER bound($shapesGraph)
        GRAPH $shapesGraph { $currentShape a <http://www.w3.org/ns/shacl#NodeShape> }
      }"#,
    );
    let question = shapes(
        r#"      SELECT ?this
      WHERE {
        ?this <http://ex.org/value> ?o .
        FILTER bound(?shapesGraph)
        GRAPH ?shapesGraph { ?currentShape a <http://www.w3.org/ns/shacl#NodeShape> }
      }"#,
    );
    let mixed = shapes(
        r#"      SELECT $this
      WHERE {
        ?this <http://ex.org/value> ?o .
        FILTER bound(?shapesGraph)
        GRAPH $shapesGraph { ?currentShape a <http://www.w3.org/ns/shacl#NodeShape> }
      }"#,
    );
    let mut focus_lists = Vec::new();
    for (tag, shapes) in [
        ("question-mark-dollar", &dollar),
        ("question-mark-question", &question),
        ("question-mark-mixed", &mixed),
    ] {
        let report = validate(tag, data, shapes);
        assert_eq!(report["conforms"], false, "{tag}: {report}");
        focus_lists.push(focus_nodes(&report));
    }
    assert_eq!(
        focus_lists,
        vec![vec!["http://ex.org/A".to_string()]; 3],
        "the `?` and `$` spellings must agree"
    );
}

/// One blank focus node in the set must not cost the IRI focuses their
/// `$shapesGraph` binding. The old `.any()` sent all focuses down the
/// substitution path, which never built the shapes graph.
#[test]
fn mixed_blank_and_iri_focus_keeps_the_shapes_graph() {
    let data = r#"
@prefix ex: <http://ex.org/> .
ex:A ex:value 7 .
_:blank ex:value 3 .
"#;
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:MixedShape a sh:NodeShape ;
  sh:targetSubjectsOf ex:value ;
  ex:probe true ;
  sh:sparql [
    sh:message "mixed focus" ;
    sh:select """
      SELECT $this
      WHERE {
        $this <http://ex.org/value> ?o .
        FILTER bound($shapesGraph)
        GRAPH $shapesGraph { $currentShape <http://ex.org/probe> true }
      }""" ;
  ] .
"#;
    let report = validate("mixed-focus", data, shapes);
    assert_eq!(report["conforms"], false, "{report}");
    assert!(
        focus_nodes(&report).contains(&"http://ex.org/A".to_string()),
        "{report}"
    );
}

/// `{$this}` in `sh:message` must expand even when the WHERE clause never
/// mentions `$this`; the old path only had a `this` binding when the query
/// itself selected it.
#[test]
fn message_template_sees_this_without_a_where_mention() {
    let data = r#"
@prefix ex: <http://ex.org/> .
ex:A ex:value 1 .
"#;
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:MessageShape a sh:NodeShape ;
  sh:targetNode ex:A ;
  sh:sparql [
    sh:message "focus is {$this}" ;
    sh:select """
      SELECT $this
      WHERE { ?s ?p ?o }""" ;
  ] .
"#;
    let report = validate("message-this", data, shapes);
    assert_eq!(report["conforms"], false, "{report}");
    let messages: Vec<String> = report["violations"]
        .as_array()
        .map(|vs| {
            vs.iter()
                .map(|v| v["message"].as_str().unwrap_or_default().to_string())
                .collect()
        })
        .unwrap_or_default();
    assert!(
        messages.iter().any(|m| m.contains("http://ex.org/A")),
        "{messages:?}"
    );
}

/// Data that lives in a NAMED graph, read by an UNGUARDED pattern of a
/// `sh:sparql` constraint that also reads `$shapesGraph`. The temporary store
/// carried the quads but not the query dataset, so the union the scope defines
/// was lost and the constraint read clean.
#[test]
fn named_graph_data_is_visible_to_an_unguarded_pattern() {
    let data = r#"
@prefix ex:  <http://ex.org/> .
@prefix t:   <https://open-ontologies.org/temporal#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

ex:g1 { ex:A ex:value 42 . }
{
  ex:g1 t:validFrom  "2024-01-01"^^xsd:date ;
       t:recordedAt "2024-01-02T00:00:00Z"^^xsd:dateTime .
}
"#;
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:NamedGraphShape a sh:NodeShape ;
  sh:targetNode ex:A ;
  sh:sparql [
    sh:message "named graph data" ;
    sh:select """
      SELECT $this
      WHERE {
        $this <http://ex.org/value> 42 .
        GRAPH $shapesGraph { $currentShape a <http://www.w3.org/ns/shacl#NodeShape> }
      }""" ;
  ] .
"#;
    let store = Arc::new(GraphStore::new());
    store
        .load_content(data, oxigraph::io::RdfFormat::TriG)
        .expect("TriG parses");
    let report: serde_json::Value = serde_json::from_str(
        &ShaclValidator::validate_scoped(
            &store,
            shapes,
            &open_ontologies::temporal::ScopeRequest::Snapshot {
                valid_at: Some("2025-01-01".to_string()),
                as_of: None,
            },
        )
        .expect("validate"),
    )
    .expect("the report is JSON");
    assert_eq!(report["conforms"], false, "{report}");
    assert_eq!(focus_nodes(&report), vec!["http://ex.org/A".to_string()]);
}

/// `'` is legal inside an IRI reference (SPARQL's IRIREF excludes only
/// `<>"{}|^`\` and control characters and space), so `<http://ex.org/o'brien>`
/// is one token. The scanner treated the quote as the end of a would-be IRI
/// and then as the start of a string literal that ran to the end of the query,
/// so no brace matched, no `VALUES ?this` was injected anywhere, and the query
/// ran with `$this` unbound. Here that unbound query asks whether ANY node is
/// in the team; one is, so the NOT EXISTS removes the only solution and the
/// run answered `conforms: true` although ex:bad is not in the team.
#[test]
fn an_apostrophe_inside_an_iri_does_not_drop_the_prebinding() {
    let data = r#"
@prefix ex: <http://ex.org/> .
ex:good a ex:Person ; ex:team <http://ex.org/o'brien> .
ex:bad a ex:Person .
"#;
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:TeamShape a sh:NodeShape ;
  sh:targetClass ex:Person ;
  sh:sparql [
    sh:message "not in the team" ;
    sh:select """
      SELECT $this
      WHERE {
        FILTER NOT EXISTS { $this <http://ex.org/team> <http://ex.org/o'brien> }
      }""" ;
  ] .
"#;
    let report = validate("apostrophe-iri", data, shapes);
    assert_eq!(report["conforms"], false, "{report}");
    assert_eq!(focus_nodes(&report), vec!["http://ex.org/bad".to_string()]);
}

/// SHACL Appendix A forbids MINUS in a pre-bound query, and the validator
/// refuses it. The refusal scan blanked every `<` up to the next `>` as if it
/// began an IRI, so after the comparison `?a < 18` (no `>` follows) the MINUS
/// was invisible to it: the query ran, the VALUES-injected `$this` made the
/// MINUS remove the focus node's only solution, and the run answered
/// `conforms: true` instead of refusing. Written with `>` the same query was
/// refused, so the verdict depended on which way a comparison pointed.
#[test]
fn minus_after_a_less_than_comparison_is_still_refused() {
    let data = r#"
@prefix ex: <http://ex.org/> .
ex:x ex:age 17 ; ex:exempt true .
"#;
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:MinorShape a sh:NodeShape ;
  sh:targetNode ex:x ;
  sh:sparql [
    sh:message "minor" ;
    sh:select """
      SELECT $this
      WHERE {
        $this <http://ex.org/age> ?a .
        FILTER (?a < 18)
        MINUS { $this <http://ex.org/exempt> true }
      }""" ;
  ] .
"#;
    let report = validate("minus-after-less-than", data, shapes);
    assert!(report["conforms"].is_null(), "MINUS must be refused: {report}");
    let skipped = report["skipped_constraints"]
        .as_array()
        .expect("skipped_constraints array");
    assert!(
        skipped
            .iter()
            .any(|s| s["reason"].as_str().is_some_and(|r| r.contains("MINUS"))),
        "the refusal names MINUS: {report}"
    );
}

/// A group whose body opens with a multi-byte character. The subquery check
/// sliced the body at a keyword's byte length (`body[..3]` for ASK), which is
/// inside `名` here, so the validator panicked: the CLI exited 101 and a
/// `serve` tool call never answered. Non-ASCII variable names are legal
/// SPARQL (VARNAME admits the PN_CHARS ranges).
#[test]
fn a_group_opening_with_a_multibyte_variable_does_not_panic() {
    let data = r#"
@prefix ex: <http://ex.org/> .
ex:x ex:age 17 .
"#;
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:OwnerShape a sh:NodeShape ;
  sh:targetNode ex:x ;
  sh:sparql [
    sh:message "no owner" ;
    sh:select """
      SELECT $this
      WHERE {
        $this <http://ex.org/age> ?a .
        FILTER NOT EXISTS { ?名前 <http://ex.org/owner> $this }
      }""" ;
  ] .
"#;
    let report = validate("multibyte-group", data, shapes);
    assert_eq!(report["conforms"], false, "{report}");
    assert_eq!(focus_nodes(&report), vec!["http://ex.org/x".to_string()]);
}

/// #495: a blank focus node is pre-bound inside a nested group, as an IRI one
/// is. The blank node went through substitution, and the planner folded
/// `{ FILTER(bound($this)) }` to an empty group because nothing in it binds
/// `$this`, so the blank person under 18 passed and the run reported only the
/// IRI one. With only the blank node in the data it answered `conforms: true`.
#[test]
fn a_blank_focus_is_prebound_inside_a_nested_group() {
    let data = r#"
@prefix ex: <http://ex.org/> .
ex:iri a ex:Person ; ex:age 17 .
[] a ex:Person ; ex:age 17 .
"#;
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:Adult a sh:NodeShape ;
  sh:targetClass ex:Person ;
  sh:sparql [
    sh:message "under 18" ;
    sh:select """
      SELECT $this WHERE {
        $this <http://ex.org/age> ?a .
        { FILTER(bound($this)) }
        FILTER(?a < 18)
      }""" ] .
"#;
    let report = validate("blank-nested", data, shapes);
    assert_eq!(report["conforms"], false, "{report}");
    let focus = focus_nodes(&report);
    assert_eq!(focus.len(), 2, "both persons are under 18: {report}");
    assert!(focus.contains(&"http://ex.org/iri".to_string()), "{report}");
    assert!(
        focus.iter().any(|f| f.starts_with("_:")),
        "the blank person must be reported: {report}"
    );
}

/// #497: a comment between a group's brace and a sub-SELECT. The text
/// injector read the first characters after the brace to tell a subquery from
/// a group, missed the SELECT behind the comment, and wrote `VALUES` in front
/// of it, so the query did not parse and the run was skipped with a bare
/// "expected OPTIONAL".
#[test]
fn a_comment_before_a_sub_select_does_not_break_the_query() {
    let data = r#"
@prefix ex: <http://ex.org/> .
ex:a a ex:Person ; ex:name "A" .
ex:b a ex:Person .
"#;
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:Named a sh:NodeShape ; sh:targetClass ex:Person ;
  sh:sparql [ sh:message "no name" ; sh:select """SELECT $this WHERE {
     { # people
       SELECT $this WHERE { $this a <http://ex.org/Person> }
     }
     FILTER NOT EXISTS { $this <http://ex.org/name> ?n }
   }""" ] .
"#;
    let report = validate("comment-subselect", data, shapes);
    assert_eq!(report["conforms"], false, "{report}");
    assert_eq!(focus_nodes(&report), vec!["http://ex.org/b".to_string()]);
}

/// #497: `$currentShape` on a blank property shape. A blank node cannot be
/// written into a `VALUES` clause, so the injected query did not parse and the
/// run was skipped with a bare "expected UNDEF"; naming the shape with an IRI
/// was the only way to evaluate it.
#[test]
fn current_shape_is_prebound_on_a_blank_property_shape() {
    let data = r#"
@prefix ex: <http://ex.org/> .
ex:a a ex:Person ; ex:name "A" .
ex:b a ex:Person .
"#;
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:S a sh:NodeShape ; sh:targetClass ex:Person ;
  sh:property [ sh:path ex:name ;
    sh:sparql [ sh:message "flag" ; sh:select """SELECT $this WHERE {
      $this <http://ex.org/name> ?n .
      GRAPH $shapesGraph { $currentShape <http://www.w3.org/ns/shacl#path> <http://ex.org/name> }
    }""" ] ] .
"#;
    let report = validate("blank-current-shape", data, shapes);
    assert_eq!(report["conforms"], false, "{report}");
    assert_eq!(focus_nodes(&report), vec!["http://ex.org/a".to_string()]);
}

/// #496: the store a `$shapesGraph` constraint runs on is built once per run
/// and shared. Each of these two shapes reads its own `sh:message` through
/// `$currentShape`, so a store or a binding carried over from the first
/// constraint would report the wrong focus node or the wrong message.
#[test]
fn constraints_that_share_the_shapes_graph_store_keep_their_own_bindings() {
    let data = r#"
@prefix ex: <http://ex.org/> .
ex:a a ex:A .
ex:b a ex:B .
"#;
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:SA a sh:NodeShape ; sh:targetClass ex:A ; ex:tag "from SA" ;
  sh:sparql [ sh:select """SELECT $this ?message WHERE {
    GRAPH $shapesGraph { $currentShape <http://ex.org/tag> ?message } }""" ] .
ex:SB a sh:NodeShape ; sh:targetClass ex:B ; ex:tag "from SB" ;
  sh:sparql [ sh:select """SELECT $this ?message WHERE {
    GRAPH $shapesGraph { $currentShape <http://ex.org/tag> ?message } }""" ] .
"#;
    let report = validate("shared-store", data, shapes);
    let violations = report["violations"].as_array().expect("violations array");
    let mut seen: Vec<(String, String)> = violations
        .iter()
        .map(|v| {
            (
                v["focus_node"].as_str().unwrap_or_default().to_string(),
                v["message"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect();
    seen.sort();
    assert_eq!(
        seen,
        vec![
            ("http://ex.org/a".to_string(), "from SA".to_string()),
            ("http://ex.org/b".to_string(), "from SB".to_string()),
        ],
        "{report}"
    );
}
