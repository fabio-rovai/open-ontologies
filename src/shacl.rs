// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

use crate::graph::{GraphStore, ReadScope};
use crate::temporal::{ScopeManifest, ScopeRequest};
use oxigraph::io::{RdfFormat, RdfParser};
use oxigraph::model::{GraphName, Literal, NamedNode, Quad, Term, Variable};
use oxigraph::sparql::{QueryResults, SparqlEvaluator};
use oxigraph::store::Store;
use spargebra::SparqlParser;
use spargebra::algebra::{
    AggregateExpression, Expression, GraphPattern, OrderExpression, PropertyPathExpression,
};
use spargebra::term::{NamedNodePattern, TriplePattern};
use spargebra::Query;
use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use std::sync::Arc;

/// The named graph a `$shapesGraph` query sees while it runs.
const SHAPES_GRAPH_IRI: &str = "urn:open-ontologies:shapes-graph";

/// SHACL validator that checks data in a `GraphStore` against SHACL shapes.
///
/// Shapes are parsed from inline Turtle into a temporary Oxigraph store.
/// Constraints are translated into SPARQL queries run against the main graph.
/// Supports the core constraints `sh:minCount`, `sh:maxCount`, `sh:datatype`,
/// `sh:class`, `sh:pattern`, `sh:hasValue`, `sh:in`, `sh:nodeKind`, `sh:or`,
/// `sh:not`, the inclusive and exclusive range bounds, and SPARQL-based
/// constraints via `sh:sparql`. Apart from `sh:or` and `sh:sparql`, those are
/// read under `sh:property` only: the same predicate asserted directly on the
/// node shape is not evaluated, and the whitelist at the node-shape complement
/// below is what decides that.
///
/// All four target forms select focus nodes: `sh:targetClass` (including the
/// implicit class target), `sh:targetNode`, `sh:targetSubjectsOf` and
/// `sh:targetObjectsOf`. A `sh:PropertyShape` carrying its own `sh:targetClass`
/// is a target-bearing shape too, not only a node shape reached through
/// `sh:property`; the W3C `path-strange` cases are written that way.
///
/// All seven SHACL 2.3.1 path forms translate to SPARQL 1.1 property paths:
/// a predicate IRI, `sh:inversePath`, an `rdf:List` sequence,
/// `sh:alternativePath`, and the `sh:zeroOrMorePath`, `sh:oneOrMorePath` and
/// `sh:zeroOrOnePath` repetitions. A path node is read by the path-form
/// predicate it carries, so a named IRI carrying one is resolved as that form
/// and not as an edge named after the node; a list head wins over a form
/// predicate on the same node, because SHACL writes the sequence that way and
/// the suite expects it. A cyclic list or self-referencing node is refused and
/// reported, never followed.
///
/// Any constraint the validator cannot execute is recorded in
/// `skipped_constraints` and suppresses the conformance verdict: `conforms`
/// becomes null rather than true. That holds wherever the constraint sits: on a
/// property shape (`sh:minLength`, `sh:xone`, a `sh:not` nesting a form that is
/// not evaluated), or on the node shape itself (`sh:closed`, `sh:deactivated`).
/// A target that selects no nodes reaches the same null verdict by the other
/// route, `unmatched_shapes`. Reporting success for rules that were never run is
/// the one failure mode this validator must not have.
///
/// A node shape's OWN constraints (the value constraints asserted on the shape
/// rather than under `sh:property`) are evaluated against the focus node
/// itself, which is what SHACL defines as the value nodes of a node shape:
/// `sh:class`, `sh:datatype`, `sh:nodeKind`, `sh:hasValue`, `sh:in`,
/// `sh:pattern` (with `sh:flags`), `sh:minLength`, `sh:maxLength` and the four
/// range bounds, for every one of the four target forms. Until this existed
/// every one of them was recorded as skipped and 31 of the 32 `core/node`
/// cases in the W3C suite came back UNDETERMINED. The node-level constructs
/// this validator still does not evaluate (`sh:closed`, `sh:not`, `sh:and`,
/// `sh:or`, `sh:xone`, `sh:node`, `sh:languageIn`, `sh:equals`, `sh:disjoint`,
/// the qualified forms) are recorded in `skipped_constraints` whatever target
/// form selected the shape, and suppress the verdict.
pub struct ShaclValidator;

/// One run's report, before it is written out in any format.
///
/// The verdict is read from here and not from the text: the CLI's exit code is
/// a function of `conforms`, and a Turtle report has no `conforms` key to read
/// (`gate_exit_code` in `src/main.rs`, #329).
pub struct ShaclReport {
    /// The JSON report, with each violation's [`RdfTerms`] still attached.
    report: serde_json::Value,
}

impl ShaclReport {
    /// The three-valued verdict: `Some(true)` conforms, `Some(false)` does
    /// not, `None` undetermined.
    pub fn conforms(&self) -> Option<bool> {
        self.report["conforms"].as_bool()
    }

    /// The JSON report exactly as `onto_shacl` has always returned it.
    pub fn to_json_string(&self) -> String {
        let mut report = self.report.clone();
        if let Some(vs) = report["violations"].as_array_mut() {
            for v in vs {
                if let Some(obj) = v.as_object_mut() {
                    obj.remove(crate::shacl_report::RDF_TERMS_KEY);
                }
            }
        }
        report.to_string()
    }

    /// The report in `format`. JSON is [`to_json_string`](Self::to_json_string);
    /// Turtle and N-Triples are a W3C `sh:ValidationReport` graph.
    pub fn render(&self, format: crate::shacl_report::ReportFormat) -> anyhow::Result<String> {
        match format {
            crate::shacl_report::ReportFormat::Json => Ok(self.to_json_string()),
            rdf => crate::shacl_report::to_rdf(&self.report, rdf),
        }
    }
}

struct PropertyEvalCtx<'a> {
    graph: &'a Arc<GraphStore>,
    scope: &'a ReadScope,
    shapes_store: &'a Store,
    shape_iri: String,
    focus_pattern: &'a str,
    violations: &'a mut Vec<serde_json::Value>,
    skipped: &'a mut Vec<serde_json::Value>,
    path_forms: &'a mut HashMap<String, serde_json::Value>,
    not_clauses: &'a HashMap<String, Vec<String>>,
    in_alternatives: &'a HashMap<String, Vec<String>>,
    or_alternatives: &'a HashMap<String, Vec<String>>,
    provenance_var: Option<&'a str>,
}

/// Evaluate the property-shape constraints carried by one `sh:property` row.
/// The root property loop and the nested `sh:property` traversal both call
/// this, so a constraint is evaluated in exactly one place and reports the
/// same wording at every nesting depth.
fn evaluate_property_shape(
    ctx: &mut PropertyEvalCtx<'_>,
    prop: &HashMap<String, String>,
) -> anyhow::Result<()> {
    let fp = ctx.focus_pattern;
    // Identifies THIS property shape among any that share its path.
    // sh:or, sh:in and sh:not are collected per shape and looked up
    // by this term; keying them by path merged sibling blocks into
    // one and returned a clean run over data that broke both.
    let prop_key = prop.get("prop").cloned();
    // The shape that carries these constraints, for `source_shape`.
    // A blank property shape reports its blank label, which is what
    // pyshacl does and is still more identity than collapsing every
    // sibling onto the node shape's IRI.
    let constraint_shape = prop_key.clone().unwrap_or_else(|| ctx.shape_iri.clone());
    let raw_path = match prop.get("path") {
        Some(p) => strip_angle_brackets(p),
        None => return Ok(()),
    };

    // sh:path is resolved by walking the path node the shapes
    // ctx.graph actually holds, so every SHACL 2.3.1 form is a SPARQL
    // property path here: predicate, inverse, sequence,
    // alternative, and the three repetition forms. What is
    // refused is refused by the resolver with the reason it could
    // not be read, and reaches `skipped_constraints`, which
    // suppresses the verdict. A path this validator cannot
    // translate must not be silently read as a direct edge or as
    // a clean pass; the W3C `strange` cases are exactly that
    // failure, where a sequence node also carried sh:inversePath
    // and the old predicate test read the inverse alone.
    let path = match PathResolver::new(ctx.shapes_store)
        .resolve(&raw_path)
        .map_err(|e| e.to_string())
    {
        Ok(p) => p,
        Err(reason) => {
            ctx.skipped.push(serde_json::json!({
                "shape": strip_angle_brackets(&ctx.shape_iri),
                "path": raw_path,
                "reason": format!("unsupported property path: {reason}"),
            }));
            return Ok(());
        }
    };
    ctx.path_forms.insert(path.display(), path.rdf_json());
    let (path, path_expr) = (path.display(), path.sparql());

    let message = prop
        .get("message")
        .map(|m| strip_quotes(m))
        .unwrap_or_default();

    // sh:severity, defaulting to sh:Violation per the SHACL spec.
    let severity = prop
        .get("severity")
        .map(|s| severity_name(s))
        .unwrap_or_else(|| "Violation".to_string());
    let rdf = RdfTerms::new(
        prop.get("severity").cloned(),
        prop.get("message").cloned().filter(|_| !message.is_empty()),
    );

    // sh:minCount. A bound that is not a non-negative integer is
    // recorded as ctx.skipped, as sh:minLength is. It used to read as 0
    // through `unwrap_or(0)`, so `sh:minCount "one"` ran no check and
    // a node with no value came back `conforms: true` (#321).
    // A bound of 0 holds of every focus node, so no query is run.
    if let Some(min_count) = prop
        .get("minCount")
        .and_then(|raw| count_bound(raw, "minCount", &ctx.shape_iri, Some(&path), ctx.skipped))
        .filter(|&n| n > 0)
    {
        let query = format!(
            r#"SELECT ?focus (COUNT(DISTINCT ?val) AS ?cnt) WHERE {{
                {fp}
                OPTIONAL {{ ?focus {path_expr} ?val }}
            }} GROUP BY ?focus HAVING (COUNT(DISTINCT ?val) < {min_count})"#
        );
        let results = graph_sparql_select(ctx.graph, ctx.scope, &query)?;
        for row in &results {
            if let Some(focus) = row.get("focus") {
                let msg = if message.is_empty() {
                    format!(
                        "Property <{}> has fewer than {} values",
                        path, min_count
                    )
                } else {
                    message.clone()
                };
                ctx.violations.push(attribute(&constraint_shape, &ctx.shape_iri, &rdf, serde_json::json!({
                    "severity": severity,
                    "focus_node": strip_angle_brackets(focus),
                    "path": path,
                    "constraint": "minCount",
                    "message": msg,
                })));
            }
        }
    }

    // sh:maxCount. The old fallback was `u64::MAX`, a bound no count
    // reaches, so `sh:maxCount -1` never fired (#321).
    if let Some(max_count) = prop
        .get("maxCount")
        .and_then(|raw| count_bound(raw, "maxCount", &ctx.shape_iri, Some(&path), ctx.skipped))
    {
        let query = format!(
            r#"SELECT ?focus (COUNT(DISTINCT ?val) AS ?cnt) WHERE {{
                {fp}
                ?focus {path_expr} ?val .
            }} GROUP BY ?focus HAVING (COUNT(DISTINCT ?val) > {max_count})"#
        );
        let results = graph_sparql_select(ctx.graph, ctx.scope, &query)?;
        for row in &results {
            if let Some(focus) = row.get("focus") {
                let msg = if message.is_empty() {
                    format!(
                        "Property <{}> has more than {} values",
                        path, max_count
                    )
                } else {
                    message.clone()
                };
                ctx.violations.push(attribute(&constraint_shape, &ctx.shape_iri, &rdf, serde_json::json!({
                    "severity": severity,
                    "focus_node": strip_angle_brackets(focus),
                    "path": path,
                    "constraint": "maxCount",
                    "message": msg,
                })));
            }
        }
    }

    // sh:class. Every value node must be a SHACL instance of the class,
    // which the specification defines as reachable by rdf:type followed by
    // zero or more rdfs:subClassOf steps. A literal is never a SHACL
    // instance of anything, and the anti-join below excludes literals for
    // free because a literal cannot appear in subject position.
    if let Some(cls_str) = prop.get("class") {
        let cls = strip_angle_brackets(cls_str);
        let projection = match ctx.provenance_var {
            Some(v) => format!("?{v} ?focus ?val"),
            None => "?focus ?val".to_string(),
        };
        let query = format!(
            r#"SELECT DISTINCT {projection} WHERE {{
                {{ {fp} }}
                ?focus {path_expr} ?val .
                FILTER NOT EXISTS {{
                    ?val <http://www.w3.org/1999/02/22-rdf-syntax-ns#type>/<http://www.w3.org/2000/01/rdf-schema#subClassOf>* <{cls}> .
                }}
            }}"#
        );
        let results = graph_sparql_select(ctx.graph, ctx.scope, &query)?;
        for row in &results {
            if let Some(focus) = row.get("focus") {
                let msg = if message.is_empty() {
                    format!("Value is not a SHACL instance of <{}>", cls)
                } else {
                    message.clone()
                };
                ctx.violations.push(attribute(&constraint_shape, &ctx.shape_iri, &rdf, serde_json::json!({
                    "severity": severity,
                    "focus_node": strip_angle_brackets(focus),
                    "value": row.get("val").map(|v| strip_angle_brackets(v)),
                    "path": path,
                    "constraint": "class",
                    "message": msg,
                })));
            }
        }
    }

    // sh:datatype
    if let Some(dt_str) = prop.get("datatype") {
        let dt = strip_angle_brackets(dt_str);
        // One evaluator gave two answers to one constraint. SHACL
        // 4.1.2 makes a literal whose lexical form is outside its
        // datatype's lexical space a violation, `DATATYPE()` alone
        // cannot see that, and `datatype_conforms` is the helper that
        // can. The node-shape path above has spliced it in since it
        // was written; this path never did. Measured over one
        // store: `"aldi"^^xsd:integer` and `"31/02/2026"^^xsd:date`
        // each reported one violation through a node shape and
        // `conforms: true` through `sh:property`, so which answer a
        // shapes ctx.graph got was decided by where its author wrote
        // the constraint.
        //
        // This closed the divergence and, at the time, NOT the
        // wider gap: the date regex was syntactic, so
        // `"2026-02-31"^^xsd:date` matched it and a day that does
        // not exist conformed on both paths. That is engine defect
        // E1 and it is closed now. For `xsd:date` and
        // `xsd:dateTime` the regex IS the calendar, leap years
        // included (`CALENDAR_DATE`), so it judges the form the way
        // `parseDateBody` in `lean/Shacl/Term.lean` does, and
        // because it lives in `datatype_conforms` every site that
        // asks the datatype question asks it in the same words. See
        // decision 0018.
        //
        // The filter is the negation of `datatype_conforms`, which
        // cannot be a type error. `DATATYPE(?val) != <dt>` was one
        // for an IRI or blank-node value, and FILTER drops a row
        // whose test errors, so a value that is not a literal at
        // all passed `sh:datatype` here (#333).
        let conforms = datatype_conforms(&dt, "val");
        let query = format!(
            r#"SELECT DISTINCT ?focus ?val WHERE {{
                {fp}
                ?focus {path_expr} ?val .
                FILTER(!{conforms})
            }}"#
        );
        let results = graph_sparql_select(ctx.graph, ctx.scope, &query)?;
        for row in &results {
            if let Some(focus) = row.get("focus") {
                let msg = if message.is_empty() {
                    format!(
                        "Value does not have datatype <{}>",
                        dt
                    )
                } else {
                    message.clone()
                };
                ctx.violations.push(attribute(&constraint_shape, &ctx.shape_iri, &rdf, serde_json::json!({
                    "severity": severity,
                    "focus_node": strip_angle_brackets(focus),
                    "value": row.get("val").map(|v| strip_angle_brackets(v)),
                    "path": path,
                    "constraint": "datatype",
                    "message": msg,
                })));
            }
        }
    }

    // sh:pattern (regex over the string form of each value node,
    // per SHACL; `sh:flags` is not supported and simply absent
    // from real-world shapes we have seen so far).
    if let Some(pattern_raw) = prop.get("pattern") {
        let pattern = strip_quotes(pattern_raw);
        let escaped = pattern.replace('\\', "\\\\").replace('"', "\\\"");
        let query = format!(
            r#"SELECT DISTINCT ?focus ?val WHERE {{
                {fp}
                ?focus {path_expr} ?val .
                FILTER(!REGEX(STR(?val), "{escaped}"))
            }}"#
        );
        let results = graph_sparql_select(ctx.graph, ctx.scope, &query)?;
        for row in &results {
            if let Some(focus) = row.get("focus") {
                let msg = if message.is_empty() {
                    format!("Value does not match pattern {}", pattern)
                } else {
                    message.clone()
                };
                ctx.violations.push(attribute(&constraint_shape, &ctx.shape_iri, &rdf, serde_json::json!({
                    "severity": severity,
                    "focus_node": strip_angle_brackets(focus),
                    "value": row.get("val").map(|v| strip_angle_brackets(v)),
                    "path": path,
                    "constraint": "pattern",
                    "message": msg,
                })));
            }
        }
    }

    // sh:or over a property shape: each value on the path must
    // satisfy at least one member of the list. The alternatives were
    // collected for this shape above and are keyed by path.
    //
    // The general form nests arbitrary shapes and is not attempted.
    // What is evaluated is the form that occurs in practice, a list
    // of leaf alternatives each carrying exactly one of sh:datatype,
    // sh:class or sh:hasValue. The motivating case is a date recorded
    // at day, month or year precision: three sh:datatype members that
    // no single constraint can express. A list containing any other
    // form was sent to `ctx.skipped` above rather than evaluated, because
    // a disjunction evaluated over only the alternatives that happened
    // to be understood is not the disjunction that was written, and
    // would report a violation for a value the shape permits.
    if let Some(clauses) = prop_key.as_ref().and_then(|k| ctx.or_alternatives.get(k)) {
        let disjunction = clauses.join(" || ");
        let query = format!(
            r#"SELECT DISTINCT ?focus ?val WHERE {{
                {fp}
                ?focus {path_expr} ?val .
                FILTER(!({disjunction}))
            }}"#
        );
        let results = graph_sparql_select(ctx.graph, ctx.scope, &query)?;
        for row in &results {
            if let Some(focus) = row.get("focus") {
                let msg = if message.is_empty() {
                    "Value satisfies none of the sh:or alternatives".to_string()
                } else {
                    message.clone()
                };
                ctx.violations.push(attribute(&constraint_shape, &ctx.shape_iri, &rdf, serde_json::json!({
                    "severity": severity,
                    "focus_node": strip_angle_brackets(focus),
                    "value": row.get("val").map(|v| strip_angle_brackets(v)),
                    "path": path,
                    "constraint": "or",
                    "message": msg,
                })));
            }
        }
    }

    // sh:minLength / sh:maxLength over the string form of each value
    // node. SHACL measures the lexical form of a literal and the
    // string of an IRI, and makes a blank node a violation of either
    // bound because it has no string form to measure. Both bounds are
    // inclusive.
    for (key, constraint, cmp, wording) in [
        ("minLength", "minLength", "<", "shorter than"),
        ("maxLength", "maxLength", ">", "longer than"),
    ] {
        let Some(bound_raw) = prop.get(key) else {
            continue;
        };
        let Ok(bound) = strip_quotes(bound_raw).parse::<u64>() else {
            ctx.skipped.push(serde_json::json!({
                "shape": strip_angle_brackets(&ctx.shape_iri),
                "constraint": format!("sh:{constraint}"),
                "path": path,
                "reason": "bound is not a non-negative integer; it was not evaluated",
            }));
            continue;
        };
        let query = format!(
            r#"SELECT DISTINCT ?focus ?val WHERE {{
                {fp}
                ?focus {path_expr} ?val .
                FILTER(isBlank(?val) || STRLEN(STR(?val)) {cmp} {bound})
            }}"#
        );
        for row in &graph_sparql_select(ctx.graph, ctx.scope, &query)? {
            if let Some(focus) = row.get("focus") {
                let msg = if message.is_empty() {
                    format!("Value is {wording} {bound} characters")
                } else {
                    message.clone()
                };
                ctx.violations.push(attribute(&constraint_shape, &ctx.shape_iri, &rdf, serde_json::json!({
                    "severity": severity,
                    "focus_node": strip_angle_brackets(focus),
                    "value": row.get("val").map(|v| strip_angle_brackets(v)),
                    "path": path,
                    "constraint": constraint,
                    "message": msg,
                })));
            }
        }
    }

    // sh:lessThan / sh:lessThanOrEquals compare the values of this
    // path against the values of another property on the SAME focus
    // node, which is why they take a predicate and not a value.
    //
    // SHACL 4.5.3/4.5.4: one result per failing (focus node,
    // value node, comparison value) triple — the value node is
    // `sh:value` and the comparison value has no result field, so
    // `?otherVal` stays in the projection even though the report
    // cannot show it. DISTINCT over (focus, val) alone would
    // collapse a value node failing against two comparison values
    // into one result, which is why lessThan-002 (1,2 against
    // "a","b") is four results and not two.
    //
    // A pair that cannot be ordered (comparing a string to an
    // integer) makes the SPARQL comparison an error rather than
    // false. SHACL does not say an errored comparison is a pass, and
    // a bare `FILTER(!(?val < ?otherVal))` dropped it, so such a
    // pair went unreported and the shape came back clean. Wrapping
    // the satisfying comparison in COALESCE(_, false) — the same
    // template the inclusive/exclusive bounds below use — makes an
    // errored comparison "does not return true", which is a
    // violation.
    for (key, constraint, ok_cmp) in [
        ("lessThan", "lessThan", "<"),
        ("lessThanOrEquals", "lessThanOrEquals", "<="),
    ] {
        let Some(other_raw) = prop.get(key) else {
            continue;
        };
        let other = strip_angle_brackets(other_raw);
        let query = format!(
            r#"SELECT DISTINCT ?focus ?val ?otherVal WHERE {{
                {fp}
                ?focus {path_expr} ?val .
                ?focus <{other}> ?otherVal .
                FILTER(!COALESCE(?val {ok_cmp} ?otherVal, false))
            }}"#
        );
        for row in &graph_sparql_select(ctx.graph, ctx.scope, &query)? {
            if let Some(focus) = row.get("focus") {
                let msg = if message.is_empty() {
                    format!("Value is not {ok_cmp} the value of <{other}>")
                } else {
                    message.clone()
                };
                ctx.violations.push(attribute(&constraint_shape, &ctx.shape_iri, &rdf, serde_json::json!({
                    "severity": severity,
                    "focus_node": strip_angle_brackets(focus),
                    "value": row.get("val").map(|v| strip_angle_brackets(v)),
                    "path": path,
                    "constraint": constraint,
                    "message": msg,
                })));
            }
        }
    }

    // sh:node: every value on the path must conform to another
    // node shape. The referenced shape is compiled into a boolean
    // expression over the value node; if any part of it cannot be
    // compiled the whole constraint is recorded as unevaluated,
    // because a half-checked nested shape reads as a clean one.
    //
    // SHACL 4.7.1 pairs each violation with the value node that
    // failed the referenced shape, so `?nodeval` is projected and
    // emitted as `sh:value`. It was selected but not projected in
    // the report before: one result per (focus, value) pair is
    // what the specification asks for, and two values failing the
    // same nested shape is two results, not one.
    if let Some(node_ref) = prop.get("node") {
        match compile_node_shape(ctx.shapes_store, node_ref.trim(), "nodeval", 0) {
            Some(expr) => {
                let query = format!(
                    r#"SELECT DISTINCT ?focus ?nodeval WHERE {{
                        {fp}
                        ?focus {path_expr} ?nodeval .
                        FILTER(!({expr}))
                    }}"#
                );
                for row in &graph_sparql_select(ctx.graph, ctx.scope, &query)? {
                    if let Some(focus) = row.get("focus") {
                        let msg = if message.is_empty() {
                            format!(
                                "Value does not conform to <{}>",
                                strip_angle_brackets(node_ref)
                            )
                        } else {
                            message.clone()
                        };
                        ctx.violations.push(attribute(&constraint_shape, &ctx.shape_iri, &rdf, serde_json::json!({
                            "severity": severity,
                            "focus_node": strip_angle_brackets(focus),
                            "value": row.get("nodeval").map(|v| strip_angle_brackets(v)),
                            "path": path,
                            "constraint": "node",
                            "message": msg,
                        })));
                    }
                }
            }
            None => ctx.skipped.push(serde_json::json!({
                "shape": strip_angle_brackets(&ctx.shape_iri),
                "constraint": "sh:node",
                "path": path,
                "node_shape": strip_angle_brackets(node_ref),
                "reason": "the referenced shape uses a form that cannot be compiled, \
                           or nests deeper than the bound; it was not evaluated",
            })),
        }
    }

    // sh:not: no value on the path may satisfy the nested shape.
    // The clauses were collected for this shape above and keyed by
    // path; a value matching one of them is the violation, which is
    // the sh:or filter with the negation removed rather than added.
    if let Some(clauses) = prop_key.as_ref().and_then(|k| ctx.not_clauses.get(k)) {
        let conjunction = clauses.join(" && ");
        let query = format!(
            r#"SELECT DISTINCT ?focus ?val WHERE {{
                {fp}
                ?focus {path_expr} ?val .
                FILTER({conjunction})
            }}"#
        );
        let results = graph_sparql_select(ctx.graph, ctx.scope, &query)?;
        for row in &results {
            if let Some(focus) = row.get("focus") {
                let msg = if message.is_empty() {
                    "Value satisfies a shape forbidden by sh:not".to_string()
                } else {
                    message.clone()
                };
                ctx.violations.push(attribute(&constraint_shape, &ctx.shape_iri, &rdf, serde_json::json!({
                    "severity": severity,
                    "focus_node": strip_angle_brackets(focus),
                    "value": row.get("val").map(|v| strip_angle_brackets(v)),
                    "path": path,
                    "constraint": "not",
                    "message": msg,
                })));
            }
        }
    }

    // sh:in: the value must be one of an enumerated list of terms.
    // Members arrive from the shapes store in N-Triples form, which is
    // valid SPARQL as written, so no term needs rebuilding.
    if let Some(members) = prop_key.as_ref().and_then(|k| ctx.in_alternatives.get(k)) {
        let list = members.join(", ");
        let query = format!(
            r#"SELECT DISTINCT ?focus ?val WHERE {{
                {fp}
                ?focus {path_expr} ?val .
                FILTER(?val NOT IN ({list}))
            }}"#
        );
        let results = graph_sparql_select(ctx.graph, ctx.scope, &query)?;
        for row in &results {
            if let Some(focus) = row.get("focus") {
                let msg = if message.is_empty() {
                    "Value is not one of the permitted sh:in terms".to_string()
                } else {
                    message.clone()
                };
                ctx.violations.push(attribute(&constraint_shape, &ctx.shape_iri, &rdf, serde_json::json!({
                    "severity": severity,
                    "focus_node": strip_angle_brackets(focus),
                    "value": row.get("val").map(|v| strip_angle_brackets(v)),
                    "path": path,
                    "constraint": "in",
                    "message": msg,
                })));
            }
        }
    }

    // sh:nodeKind. A node kind this implementation does not recognise
    // reaches ctx.skipped rather than passing: an unrecognised kind is not
    // a satisfied one.
    if let Some(nk_raw) = prop.get("nodeKind") {
        let nk = strip_angle_brackets(nk_raw);
        let kind = nk.rsplit('#').next().unwrap_or_default();
        let test = match kind {
            "IRI" => Some("isIRI(?val)".to_string()),
            "Literal" => Some("isLiteral(?val)".to_string()),
            "BlankNode" => Some("isBlank(?val)".to_string()),
            "BlankNodeOrIRI" => Some("(isBlank(?val) || isIRI(?val))".to_string()),
            "IRIOrLiteral" => Some("(isIRI(?val) || isLiteral(?val))".to_string()),
            "BlankNodeOrLiteral" => {
                Some("(isBlank(?val) || isLiteral(?val))".to_string())
            }
            _ => None,
        };
        match test {
            Some(t) => {
                let query = format!(
                    r#"SELECT DISTINCT ?focus ?val WHERE {{
                        {fp}
                        ?focus {path_expr} ?val .
                        FILTER(!{t})
                    }}"#
                );
                let results = graph_sparql_select(ctx.graph, ctx.scope, &query)?;
                for row in &results {
                    if let Some(focus) = row.get("focus") {
                        let msg = if message.is_empty() {
                            format!("Value is not of node kind {}", kind)
                        } else {
                            message.clone()
                        };
                        ctx.violations.push(attribute(&constraint_shape, &ctx.shape_iri, &rdf, serde_json::json!({
                            "severity": severity,
                            "focus_node": strip_angle_brackets(focus),
                            "value": row.get("val").map(|v| strip_angle_brackets(v)),
                            "path": path,
                            "constraint": "nodeKind",
                            "message": msg,
                        })));
                    }
                }
            }
            None => ctx.skipped.push(serde_json::json!({
                "shape": strip_angle_brackets(&ctx.shape_iri),
                "constraint": "sh:nodeKind",
                "path": path,
                "reason": "node kind not recognised; it was not evaluated",
            })),
        }
    }

    // sh:hasValue: every focus node must carry the exact term at
    // least once on the path. The term arrives from the shapes
    // store in N-Triples form (`<iri>` or `"lit"^^<dt>`), which is
    // valid SPARQL as-is.
    if let Some(has_value_term) = prop.get("hasValue") {
        let term = has_value_term.trim();
        let query = format!(
            r#"SELECT ?focus WHERE {{
                {fp}
                FILTER NOT EXISTS {{ ?focus {path_expr} {term} }}
            }}"#
        );
        let results = graph_sparql_select(ctx.graph, ctx.scope, &query)?;
        for row in &results {
            if let Some(focus) = row.get("focus") {
                let msg = if message.is_empty() {
                    format!("Required value {} is not present", term)
                } else {
                    message.clone()
                };
                ctx.violations.push(attribute(&constraint_shape, &ctx.shape_iri, &rdf, serde_json::json!({
                    "severity": severity,
                    "focus_node": strip_angle_brackets(focus),
                    "path": path,
                    "constraint": "hasValue",
                    "message": msg,
                })));
            }
        }
    }

    // sh:minInclusive, sh:maxInclusive, sh:minExclusive and
    // sh:maxExclusive. SHACL 4.3.1-4.3.4: a value node is a violation
    // wherever the SATISFYING comparison does not return true. A type
    // error (a string or date against a numeric bound) and NaN both
    // "do not return true", so they are ctx.violations, not passes. We flag
    // on the negated satisfying comparison wrapped in COALESCE(_, false):
    // an errored comparison collapses to false, whose negation flags it,
    // instead of an affirmative FILTER silently dropping the row. The
    // bound arrives from the shapes store in N-Triples form, valid SPARQL
    // as-is, exactly as for sh:hasValue above.
    for (key, satisfy_op, label) in [
        ("minInclusive", ">=", "sh:minInclusive"),
        ("maxInclusive", "<=", "sh:maxInclusive"),
        ("minExclusive", ">", "sh:minExclusive"),
        ("maxExclusive", "<", "sh:maxExclusive"),
    ] {
        if let Some(bound_raw) = prop.get(key) {
            let bound = bound_raw.trim();
            let query = format!(
                r#"SELECT DISTINCT ?focus ?val WHERE {{
                    {fp}
                    ?focus {path_expr} ?val .
                    FILTER(!COALESCE(?val {satisfy_op} {bound}, false))
                }}"#
            );
            let results = graph_sparql_select(ctx.graph, ctx.scope, &query)?;
            for row in &results {
                if let Some(focus) = row.get("focus") {
                    let msg = if message.is_empty() {
                        format!("Value violates {} {}", label, bound)
                    } else {
                        message.clone()
                    };
                    ctx.violations.push(attribute(&constraint_shape, &ctx.shape_iri, &rdf, serde_json::json!({
                        "severity": severity,
                        "focus_node": strip_angle_brackets(focus),
                        "value": row.get("val").map(|v| strip_angle_brackets(v)),
                        "path": path,
                        "constraint": key,
                        "message": msg,
                    })));
                }
            }
        }
    }
    Ok(())
}

impl ShaclValidator {
    /// Validate the data in `graph` against SHACL shapes (inline Turtle).
    /// Returns a JSON report: `{conforms, violation_count, violations[]}`.
    ///
    /// Every violation names the shape that produced it (`source_shape`), the
    /// W3C constraint component (`source_constraint_component`) and, where a
    /// path is known, `result_path`, so a report written as one shape per rule
    /// can be read back as the findings table it is (#131). The keys that
    /// predate those (`constraint`, `focus_node`, `message`, `severity`,
    /// `path`) are unchanged.
    ///
    /// `value` is the offending value node (`sh:value`) wherever the query
    /// that found the violation binds one (#318). The value queries selected it
    /// all along and the report dropped it, so whoever repaired the data had to
    /// query the store again for what the validator already knew. It is absent
    /// where SHACL gives a result no value (`sh:minCount`, `sh:maxCount`,
    /// `sh:hasValue`, the qualified counts). `sh:lessThan`,
    /// `sh:lessThanOrEquals` and `sh:node` used to be on that list because
    /// their queries selected `DISTINCT ?focus`. SHACL 4.5.3 and 4.5.4 pair a
    /// result with the failing value node and emit one result per failing
    /// (value node, comparison value) pair, so `sh:value` repeats when one
    /// value fails against several comparison values. SHACL 4.7.1 pairs a
    /// `sh:node` result with the value node that fails the referenced shape
    /// and emits one per (focus node, value node) pair.
    ///
    /// Reads the whole store. Over a store that uses the temporal vocabulary
    /// that is now REFUSED rather than done silently — see
    /// [`validate_scoped`](Self::validate_scoped), which this delegates to.
    pub fn validate(graph: &Arc<GraphStore>, shapes_ttl: &str) -> anyhow::Result<String> {
        Self::validate_scoped(graph, shapes_ttl, &ScopeRequest::Unscoped)
    }

    /// [`validate`](Self::validate) over a stated set of graphs (#108).
    ///
    /// Every data-side query of the run is evaluated against exactly the
    /// graphs the scope names. Before this, the union of every graph was the
    /// only dataset available and no argument could change it, so a store
    /// holding one entity's versions in one named graph each was validated
    /// against the union of its versions: a `sh:maxCount 1` saw one value per
    /// version at once and reported a violation that was wrong at every
    /// instant.
    ///
    /// The scope reaches `sh:sparql` too. A constraint someone wrote can
    /// contain a `GRAPH` block, so restricting the default graph alone would
    /// leave an escape open; the dataset's available named graphs are
    /// restricted to the same set, which is the same reason
    /// `Temporal::query_at` wraps a caller's pattern in `FROM NAMED`.
    ///
    /// What is NOT scoped: `class_exists` and `property_exists`, which
    /// `check_shapes` uses to decide whether a shape references something that
    /// exists. A declaration is context-free and has the same answer at every
    /// instant, so narrowing it would report a live shape as referencing a
    /// missing class whenever the version that declared it fell out of scope.
    pub fn validate_scoped(
        graph: &Arc<GraphStore>,
        shapes_ttl: &str,
        request: &ScopeRequest,
    ) -> anyhow::Result<String> {
        Ok(Self::report_scoped(graph, shapes_ttl, request)?.to_json_string())
    }

    /// [`validate_scoped`](Self::validate_scoped), returned as a
    /// [`ShaclReport`] so the caller can choose the serialisation (#318) and
    /// read the verdict without parsing whichever one it chose.
    pub fn report_scoped(
        graph: &Arc<GraphStore>,
        shapes_ttl: &str,
        request: &ScopeRequest,
    ) -> anyhow::Result<ShaclReport> {
        let (scope, manifest) = crate::temporal::resolve(graph, request)?;
        Self::validate_in_scope(graph, shapes_ttl, &scope, &manifest)
    }

    fn validate_in_scope(
        graph: &Arc<GraphStore>,
        shapes_ttl: &str,
        scope: &ReadScope,
        manifest: &ScopeManifest,
    ) -> anyhow::Result<ShaclReport> {
        // 1. Parse shapes Turtle into a temporary store
        let shapes_store = Store::new()?;
        let reader = Cursor::new(shapes_ttl.as_bytes());
        let parser = RdfParser::from_format(RdfFormat::Turtle).for_reader(reader);
        for quad in parser {
            shapes_store.insert(&quad?)?;
        }

        // 2. Find all sh:NodeShape with sh:targetClass
        let shapes = query_solutions(
            &shapes_store,
            r#"
            PREFIX sh: <http://www.w3.org/ns/shacl#>
            PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
            PREFIX owl: <http://www.w3.org/2002/07/owl#>
            SELECT DISTINCT ?shape ?targetClass WHERE {
                { ?shape a sh:NodeShape ; sh:targetClass ?targetClass . }
                UNION
                { ?shape a sh:PropertyShape ; sh:targetClass ?targetClass . }
                UNION
                { ?shape a sh:NodeShape, rdfs:Class . BIND(?shape AS ?targetClass) }
                UNION
                { ?shape a sh:NodeShape, owl:Class . BIND(?shape AS ?targetClass) }
            }
            "#,
        )?;

        // sh:targetClass selects SHACL instances, which the specification defines as
        // reachable by rdf:type followed by zero or more rdfs:subClassOf steps, not by a
        // direct rdf:type alone. Matching the direct type only made every shape targeting
        // a superclass silently select nothing: a shapes graph targeting an abstract
        // Assertion class over data typed with its concrete subclasses reported
        // `conforms: true` having evaluated no focus nodes at all.
        let mut violations: Vec<serde_json::Value> = Vec::new();
        // The path tree behind each display string, for the RDF report. A
        // property shape's JSON `path` is the canonical display form, which
        // drops the angle brackets and so cannot be parsed back into SHACL's
        // blank-node structure; the tree is carried beside it in the hidden
        // `_rdf_terms` channel and never reaches the JSON renderer.
        let mut path_forms: HashMap<String, serde_json::Value> = HashMap::new();
        let mut skipped: Vec<serde_json::Value> = Vec::new();

        // All four target forms, each reduced to a SPARQL pattern that binds one
        // focus variable. Reducing them to a pattern rather than to a class keeps
        // every constraint below written once: the constraint queries do not know
        // which form selected the node they are checking.
        //
        // `sh:targetClass` selects SHACL instances, which is rdf:type followed by
        // zero or more rdfs:subClassOf steps, not a direct rdf:type.
        //
        // The other three are explicit. `sh:targetNode` names its focus node
        // outright and selects it whether or not that node appears anywhere in
        // the data: checked against pyshacl, which reports a MinCount violation
        // on a targetNode absent from the data rather than an empty target. A
        // VALUES clause reproduces that, where a triple pattern would not.
        //
        // Until this existed the three explicit forms were recorded as skipped,
        // which was honest but empty: a shapes graph written to the specification
        // got no verdict at all.
        let mut targets: Vec<(String, &'static str, String)> = Vec::new();
        for row in &shapes {
            if let (Some(shape), Some(tc)) = (row.get("shape"), row.get("targetClass")) {
                targets.push((shape.clone(), "class", strip_angle_brackets(tc)));
            }
        }
        for (pred, kind) in [
            ("sh:targetNode", "node"),
            ("sh:targetSubjectsOf", "subjectsOf"),
            ("sh:targetObjectsOf", "objectsOf"),
        ] {
            let q = format!(
                r#"PREFIX sh: <http://www.w3.org/ns/shacl#>
                   SELECT DISTINCT ?shape ?t WHERE {{ ?shape {} ?t . }}"#,
                pred
            );
            for row in &query_solutions(&shapes_store, &q)? {
                if let (Some(shape), Some(t)) = (row.get("shape"), row.get("t")) {
                    targets.push((shape.clone(), kind, t.trim().to_string()));
                }
            }
        }
        let mut unmatched: Vec<serde_json::Value> = Vec::new();
        let mut focus_nodes_total: u64 = 0;
        // One row per TARGET DECLARATION, carrying the number
        // `count_focus_nodes` returned for it. The number was already computed
        // and only the report threw it away: `focus_nodes_total` is a sum, and
        // a sum cannot be un-added.
        //
        // That matters because `conforms` is decided from the sum. A shapes
        // graph whose load-bearing shape selects nothing gets a `true` verdict
        // as soon as any other shape selects one node, since `nothing_matched`
        // compares the TOTAL against zero. `unmatched_shapes` names the empty
        // shape, so the evidence was already in the report, but a reader had
        // to know to go and look for a key that is empty on every ordinary
        // run. This gives every target its own number, so "which shapes
        // actually ran" is answered by reading one field rather than by
        // inferring it from the absence of another. Fixture A1 in
        // `tests/adversarial_shacl_test.rs` is the attack it makes visible.
        //
        // Per TARGET DECLARATION and not per SHAPE, deliberately. A shape
        // carrying two declarations has one focus-node set, which the loop
        // below walks once, but two answers to "how many nodes does this
        // declaration select" — and that is the question these rows answer.
        // Adding them up per shape would produce a number that is not a count
        // of distinct focus nodes, for exactly the reason `focus_nodes` is
        // documented as inflatable further down.
        //
        // The verdict is NOT computed from this. `conforms` keeps SHACL's
        // meaning, and a gate that wants to refuse a vacuous load-bearing
        // shape needs a word of its own rather than a second writer on that
        // field. See decision 0018.
        let mut focus_by_target: Vec<serde_json::Value> = Vec::new();

        // A constraint asserted on the node shape itself (`sh:closed`, a
        // node-level `sh:not`, `sh:nodeKind`, `sh:and`, `sh:or`, `sh:xone`,
        // `sh:in`, `sh:node`) never reaches the per-property complement in
        // the loop below, which starts one sh:property hop under the shape.
        // Before this complement existed, `sh:closed true` over data carrying
        // an undeclared predicate returned `conforms: true`.
        //
        // It covers every discovered shape in one query, for two reasons.
        // First, the shape is bound as a variable and matched to the
        // discovery row by its printed term, not spliced into the query text:
        // a shape written `[] a sh:NodeShape` prints as `_:label`, and a
        // blank-node label inside a SPARQL query is a non-distinguished
        // variable, not a name, so splicing it enumerated every predicate in
        // the shapes graph and routed the property shape's own sh:path to
        // skipped. Second, discovery yields one row per (shape, target class)
        // and a node constraint belongs to the shape, so running the
        // complement per row recorded `sh:closed` once per target class. It
        // is restricted to discovered shapes, like the property complement:
        // a shape with no target selects no focus nodes under SHACL, so its
        // constraints not running is what the specification asks for, not a
        // gap. (This clause used to also except shapes using a target form the
        // validator lacked. There are none left: all four core forms select.)
        //
        // The whitelist is the predicates the validator reads on the shape
        // node (the four target forms, all of which now select focus nodes,
        // plus sh:property and sh:sparql) and the annotation predicates,
        // which are never constraints. Any other sh: predicate lands in
        // skipped, even one a later change starts to evaluate, because a
        // whitelist that tracks what is implemented drifts the first time
        // someone adds a constraint and forgets the list. `sh:deactivated` is
        // The property-constraint family is exempt ONLY on a shape that carries
        // `sh:path`, because only then is it evaluated, by the property
        // machinery treating the shape as its own property shape. Exempting it
        // unconditionally was a regression measured at once: twenty tests moved
        // out of "undetermined" and into "wrong answer", because the validator
        // stopped saying it had not evaluated a node-level `sh:datatype` and
        // started reporting a clean run instead. The conformance ratchet caught
        // it. A false clean is worse than an honest null, which is the whole
        // reason the third answer exists.
        //
        // deliberately absent: SHACL says a deactivated shape must not be
        // evaluated and this validator evaluates it anyway, so the predicate
        // is not implemented and must reach skipped like any other.
        //
        // Two predicates are exempt at a FALSE value, and only at a false
        // value, because at that value there is nothing left to implement.
        // `sh:closed false` is the SHACL default and imposes no closed-shape
        // restriction; `sh:deactivated false` says evaluate this shape, which
        // is exactly what this validator does. Both are honoured in full, so
        // recording them suppresses the verdict on a run in which nothing was
        // missed. That is a false undetermined, and it costs as much as the
        // false clean this complement exists to prevent: a null that fires on
        // a complete run teaches the reader to ignore null, which destroys
        // the signal the third answer carries. The value is read by value and
        // not by lexical form, so "0"^^xsd:boolean is false like any other
        // spelling. `sh:deactivated true` is unaffected and still reaches
        // skipped, for the reason above.
        //
        // The isLiteral/datatype pair in front of the equality is defensive
        // and, measured on this evaluator, changes no answer today: oxigraph
        // answers `"false"^^xsd:string = false` with false, so an unreadable
        // control stays skipped with or without it. It is kept because SPARQL
        // 1.1 does not require that. RDFterm-equal is a type error on two
        // literals that are neither the same term nor comparable, an error
        // inside FILTER drops the solution rather than failing loudly, and a
        // dropped solution here means a control this validator cannot read
        // never reaches skipped: the false clean, arriving through the one
        // code path written to prevent it, on an evaluator upgrade nobody
        // would think to test for. Testing isLiteral, then the datatype, then
        // the equality keeps every operand of the conjunction false rather
        // than errored, on any evaluator. Being unmutatable is the point of
        // it, so do not delete it for want of a reddening test.
        //
        // `sh:ignoredProperties` is knowingly not exempt and is not
        // whitelisted. It modifies `sh:closed` rather than constraining
        // anything by itself, so wherever it has an effect the shape also
        // carries `sh:closed true`, which is recorded here and suppresses the
        // verdict anyway. Carrying it without that is a shape that asks for
        // nothing, and reporting it costs a report nobody is reading.
        //
        // The complement is restricted to the sh: namespace. A shape that is
        // also an rdfs:Class or owl:Class (an implicit class target) carries
        // the class's own axioms on the same subject (rdfs:subClassOf,
        // rdfs:label, owl:equivalentClass), and an unrestricted complement
        // would report those as constraints and turn every such run
        // undetermined. A constraint is by definition a predicate in the sh:
        // namespace; a predicate from any other namespace on a shape node is
        // an annotation or an axiom, never a constraint.
        // Every shape that selects focus nodes by any of the four target
        // forms, not just the two the `sh:targetClass` query returns. Built
        // from `targets` for that reason: reading `shapes` here filtered out
        // any shape targeted only by `sh:targetNode`, `sh:targetSubjectsOf` or
        // `sh:targetObjectsOf`, so a constraint on such a shape that this
        // validator does not evaluate was dropped with no `skipped_constraints`
        // entry and the run returned `conforms: true`. Pinned by
        // `tests/shacl_node_target_skip_test.rs`.
        let discovered: HashSet<&str> = targets
            .iter()
            .map(|(shape, _, _)| shape.as_str())
            .collect();
        let unknown_on_node = query_solutions(
            &shapes_store,
            r#"
            PREFIX sh: <http://www.w3.org/ns/shacl#>
            PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
            SELECT DISTINCT ?shape ?pred WHERE {
                ?shape a sh:NodeShape ; ?pred ?o .
                FILTER(STRSTARTS(STR(?pred), "http://www.w3.org/ns/shacl#") && ?pred NOT IN (
                    sh:targetClass, sh:targetNode, sh:targetSubjectsOf,
                    sh:targetObjectsOf, sh:property, sh:sparql, sh:or,
                    sh:message, sh:severity, sh:name, sh:description,
                    sh:order, sh:group
                )
                && !(EXISTS { ?shape sh:path ?_selfPathNC } && ?pred IN (
                    sh:path, sh:minCount, sh:maxCount, sh:datatype, sh:class,
                    sh:pattern, sh:hasValue, sh:in, sh:nodeKind, sh:not,
                    sh:minLength, sh:maxLength, sh:lessThan, sh:lessThanOrEquals,
                    sh:minInclusive, sh:maxInclusive, sh:minExclusive, sh:maxExclusive,
                    sh:qualifiedValueShape, sh:qualifiedMinCount, sh:qualifiedMaxCount,
                    sh:node
                )) && !(?pred IN (sh:closed, sh:deactivated)
                    && isLiteral(?o) && datatype(?o) = xsd:boolean && ?o = false
                ) && !(NOT EXISTS { ?shape sh:path ?_selfPathNL } && ?pred IN (
                    sh:class, sh:datatype, sh:nodeKind, sh:hasValue, sh:in,
                    sh:pattern, sh:flags, sh:minLength, sh:maxLength,
                    sh:minInclusive, sh:maxInclusive, sh:minExclusive, sh:maxExclusive
                )))
            }
            "#,
        )?;
        for row in &unknown_on_node {
            let (Some(shape), Some(pred)) = (row.get("shape"), row.get("pred")) else {
                continue;
            };
            if !discovered.contains(shape.as_str()) {
                continue;
            }
            skipped.push(serde_json::json!({
                "shape": strip_angle_brackets(shape),
                "constraint": strip_angle_brackets(pred),
                "reason": "node-shape constraint not implemented; it was not evaluated",
            }));
        }

        // SHACL 2.1.3: a shape's focus nodes are the UNION of the nodes its
        // target declarations select, and validation is per focus node. A node
        // selected by two declarations is ONE focus node, not two. Walking the
        // declarations one at a time checked it once per declaration, so every
        // result it produced was reported once per declaration: `ex:John`
        // typed as a target class AND named by `sh:targetNode` came back with
        // six results where the specification's five are right, and a node
        // selected by both `sh:targetSubjectsOf` and `sh:targetNode` likewise
        // (W3C core/node/class-003, core/targets/targetSubjectsOf-002).
        //
        // Grouped rather than deduplicated downstream, because SHACL 5.3
        // emits one result per solution and collapsing results would break
        // agreement where two identical results are both correct. The fix has
        // to be at the point the focus nodes are computed.
        let mut shape_order: Vec<String> = Vec::new();
        let mut targets_by_shape: HashMap<String, Vec<(String, String)>> = HashMap::new();
        for (shape, kind, target_value) in &targets {
            if !targets_by_shape.contains_key(shape) {
                shape_order.push(shape.clone());
            }
            targets_by_shape
                .entry(shape.clone())
                .or_default()
                .push(((*kind).to_string(), target_value.clone()));
        }

        // The custom components are read once, here, because two passes need
        // them: the custom-component pass below evaluates them, and the nested
        // property-shape pass needs their parameter IRIs to recognise a nested
        // shape that carries one. That second use is a false clean: a nested
        // property shape carrying `ex:lang` was neither evaluated (the pass
        // walks one sh:property hop) nor recorded, so its shape read as
        // conforming. It is now recorded as unevaluated.
        let components = custom_constraint_components(&shapes_store)?;
        let mut custom_parameter_iris: HashSet<String> = HashSet::new();
        for component in &components {
            for parameter in &component.parameters {
                custom_parameter_iris.insert(strip_angle_brackets(&parameter.path).to_string());
            }
        }

        // How many nodes does each declaration select? A shape whose target
        // appears nowhere in the data evaluates every one of its constraints
        // against the empty set and contributes no violations, which is
        // indistinguishable in the report from a shape that checked its nodes
        // and found them sound. Counted per declaration and reported per
        // declaration, for the reason given where these rows are declared.
        for (shape_term, kind, target_value) in &targets {
            let focus_pattern = format!(
                "{{ SELECT DISTINCT ?focus WHERE {{ {} . }} }}",
                target_pattern(kind, target_value, "focus")
            );
            let focus_count = count_focus_nodes(graph, scope, &focus_pattern)?;
            focus_nodes_total += focus_count;
            focus_by_target.push(serde_json::json!({
                "shape": strip_angle_brackets(shape_term),
                "target_form": *kind,
                "target": strip_angle_brackets(target_value),
                "focus_nodes": focus_count,
            }));
            if focus_count == 0 {
                let mut entry = serde_json::json!({
                    "shape": strip_angle_brackets(shape_term),
                    "target_form": *kind,
                    "target": strip_angle_brackets(target_value),
                });
                // `target_class` is the key callers already read for the common
                // form. Keep emitting it rather than renaming it under them.
                if *kind == "class" {
                    entry["target_class"] = serde_json::json!(target_value);
                }
                unmatched.push(entry);
            }
        }

        for shape_term in &shape_order {
            let shape_targets: &[(String, String)] = targets_by_shape
                .get(shape_term)
                .map(|t| t.as_slice())
                .unwrap_or(&[]);
            // A DISTINCT subquery, not a bare pattern. `sh:targetClass` compiles
            // to `?focus rdf:type/rdfs:subClassOf* <target>`, which matches once
            // per path, so a node typed as two subclasses of the target binds
            // `?focus` twice and every constraint below checks it twice. The
            // aggregate constraints hid it by grouping on `?focus`; the ones
            // that select `?focus ?val` did not, and reported each violation
            // once per path. Issue #168, found by a differential oracle against
            // pySHACL.
            //
            // The union of the shape's declarations is what is deduplicated
            // here, which also collapses a node two declarations both select.
            let focus_pattern = format!(
                "{{ SELECT DISTINCT ?focus WHERE {{ {} . }} }}",
                union_target_pattern(shape_targets, "focus")
            );

            // 3. Find property constraints for this shape
            let shape_iri = shape_term.clone();
            // Bound into the queries below rather than spliced into their text.
            // See `query_solutions_bound`: a blank node shape spliced as
            // `_:label` is a wildcard, not a reference.
            let shape_node = match shape_iri.parse::<Term>() {
                Ok(t) => t,
                Err(e) => {
                    skipped.push(serde_json::json!({
                        "shape": strip_angle_brackets(&shape_iri),
                        "reason": format!("shape term could not be read back as a term: {e}"),
                    }));
                    continue;
                }
            };

            // 2b. The node shape's OWN value constraints, evaluated against the
            // focus node. SHACL 2.1.2: for a node shape the value nodes are the
            // focus node itself, so every check below is the property-shape
            // form with the focus node standing in for the path's values. Only
            // shapes without `sh:path` come here; a shape carrying one is a
            // property shape and is handled by the loop that follows.
            //
            // Each (predicate, object) pair is one constraint, so a shape with
            // two `sh:class` values is checked twice and reports twice, as the
            // specification asks. Collected as rows rather than OPTIONALs for
            // that reason: an OPTIONAL per predicate multiplies the rows and
            // would report every constraint once per value of every other.
            let node_own = query_solutions_bound(
                &shapes_store,
                r#"
                PREFIX sh: <http://www.w3.org/ns/shacl#>
                SELECT ?shape ?pred ?obj WHERE {
                    ?shape ?pred ?obj .
                    FILTER NOT EXISTS { ?shape sh:path ?_ownPath }
                    FILTER(?pred IN (
                        sh:class, sh:datatype, sh:nodeKind, sh:hasValue, sh:pattern,
                        sh:minLength, sh:maxLength, sh:minInclusive, sh:maxInclusive,
                        sh:minExclusive, sh:maxExclusive, sh:flags, sh:message, sh:severity
                    ))
                }
                "#,
                "shape",
                &shape_node,
            )?;
            // `sh:in` is a list and is collected by its own query. It is
            // collected BEFORE the emptiness test on purpose: a node shape whose
            // only constraint is `sh:in` has an empty `node_own`, and gating the
            // whole block on that returned `conforms: true` with no record.
            let in_members: Vec<String> = query_solutions_bound(
                &shapes_store,
                r#"
                PREFIX sh: <http://www.w3.org/ns/shacl#>
                PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
                SELECT ?shape ?member WHERE {
                    ?shape sh:in/rdf:rest*/rdf:first ?member .
                    FILTER NOT EXISTS { ?shape sh:path ?_ownPathIn }
                }
                "#,
                "shape",
                &shape_node,
            )?
            .iter()
            .filter_map(|r| r.get("member").map(|m| m.trim().to_string()))
            .collect();
            if !node_own.is_empty() || !in_members.is_empty() {
                let own: Vec<(String, String)> = node_own
                    .iter()
                    .filter_map(|r| Some((short_sh(r.get("pred")?), r.get("obj")?.trim().to_string())))
                    .collect();
                let pick = |k: &str| own.iter().find(|(p, _)| p == k).map(|(_, v)| v.clone());
                let own_message = pick("message").map(|m| strip_quotes(&m)).unwrap_or_default();
                let own_severity = pick("severity")
                    .map(|s| severity_name(&s))
                    .unwrap_or_else(|| "Violation".to_string());
                let own_flags = pick("flags").map(|f| strip_quotes(&f));
                let own_rdf = RdfTerms::new(
                    pick("severity"),
                    pick("message").filter(|_| !own_message.is_empty()),
                );

                // (constraint, SPARQL test that is TRUE for a violating focus node, default message)
                let mut checks: Vec<(String, String, String)> = Vec::new();
                for (pred, obj) in &own {
                    match pred.as_str() {
                        "class" => {
                            let cls = strip_angle_brackets(obj);
                            checks.push((
                                "class".into(),
                                format!("NOT EXISTS {{ ?focus <http://www.w3.org/1999/02/22-rdf-syntax-ns#type>/<http://www.w3.org/2000/01/rdf-schema#subClassOf>* <{cls}> }}"),
                                format!("Value is not a SHACL instance of <{cls}>"),
                            ));
                        }
                        "datatype" => {
                            let dt = strip_angle_brackets(obj);
                            // A literal whose lexical form is not in the
                            // datatype's lexical space is ill-typed and violates
                            // sh:datatype (SHACL 4.1.2), and DATATYPE() alone
                            // cannot see that: "aldi"^^xsd:integer answers
                            // xsd:integer. `datatype_conforms` tests both, and
                            // for `xsd:date` and `xsd:dateTime` the lexical test
                            // is the calendar itself, so an impossible day is
                            // caught here without a second pass (decision 0018).
                            checks.push((
                                "datatype".into(),
                                format!("!{}", datatype_conforms(&dt, "focus")),
                                format!("Value does not have datatype <{dt}>"),
                            ));
                        }
                        "nodeKind" => match node_kind_test(&strip_angle_brackets(obj), "focus") {
                            Some(test) => checks.push((
                                "nodeKind".into(),
                                format!("!({test})"),
                                format!("Value is not of node kind <{}>", strip_angle_brackets(obj)),
                            )),
                            None => skipped.push(serde_json::json!({
                                "shape": strip_angle_brackets(&shape_iri),
                                "constraint": "sh:nodeKind",
                                "reason": format!("unknown node kind {obj}; it was not evaluated"),
                            })),
                        },
                        "hasValue" => checks.push((
                            "hasValue".into(),
                            format!("?focus != {obj}"),
                            format!("Value is not {obj}"),
                        )),
                        "pattern" => {
                            let pattern = strip_quotes(obj);
                            let escaped = pattern.replace('\\', "\\\\").replace('"', "\\\"");
                            let flags = own_flags
                                .as_ref()
                                .map(|f| format!(", \"{}\"", f.replace('\\', "\\\\").replace('"', "\\\"")))
                                .unwrap_or_default();
                            // A blank node has no string form to match and is a
                            // violation of any pattern (SHACL 4.4.3).
                            checks.push((
                                "pattern".into(),
                                format!("(isBlank(?focus) || !REGEX(STR(?focus), \"{escaped}\"{flags}))"),
                                format!("Value does not match pattern {pattern}"),
                            ));
                        }
                        "minLength" | "maxLength" => {
                            let Ok(bound) = strip_quotes(obj).parse::<u64>() else {
                                skipped.push(serde_json::json!({
                                    "shape": strip_angle_brackets(&shape_iri),
                                    "constraint": format!("sh:{pred}"),
                                    "reason": "bound is not a non-negative integer; it was not evaluated",
                                }));
                                continue;
                            };
                            let (cmp, wording) =
                                if pred == "minLength" { ("<", "shorter than") } else { (">", "longer than") };
                            checks.push((
                                pred.clone(),
                                format!("(isBlank(?focus) || STRLEN(STR(?focus)) {cmp} {bound})"),
                                format!("Value is {wording} {bound} characters"),
                            ));
                        }
                        "minInclusive" | "maxInclusive" | "minExclusive" | "maxExclusive" => {
                            let ok = match pred.as_str() {
                                "minInclusive" => ">=",
                                "maxInclusive" => "<=",
                                "minExclusive" => ">",
                                _ => "<",
                            };
                            // A value that cannot be compared with the bound (a
                            // string against an integer, an IRI against anything)
                            // is a violation under SHACL 4.5, and a comparison
                            // error inside FILTER would otherwise drop the row
                            // and hide it. COALESCE turns the error into false,
                            // which is the reported outcome.
                            checks.push((
                                pred.clone(),
                                format!("!COALESCE(?focus {ok} {obj}, false)"),
                                format!("Value is not {ok} {obj}"),
                            ));
                        }
                        _ => {}
                    }
                }
                if !in_members.is_empty() {
                    checks.push((
                        "in".into(),
                        format!("?focus NOT IN ({})", in_members.join(", ")),
                        "Value is not one of the permitted sh:in terms".into(),
                    ));
                }
                for (constraint, test, default_msg) in checks {
                    let query = format!(
                        r#"SELECT DISTINCT ?focus WHERE {{
                            {focus_pattern}
                            FILTER({test})
                        }}"#
                    );
                    for row in &graph_sparql_select(graph, scope, &query)? {
                        if let Some(focus) = row.get("focus") {
                            let msg = if own_message.is_empty() { default_msg.clone() } else { own_message.clone() };
                            let mut v = serde_json::json!({
                                "severity": own_severity,
                                "focus_node": strip_angle_brackets(focus),
                                "constraint": constraint,
                                "message": msg,
                            });
                            // The value node of a node shape is the focus node
                            // (SHACL 2.1.2), so every result here names it as
                            // `value`, except `sh:hasValue`: SHACL 4.8.2 reports the
                            // ABSENCE of a term and gives the result no value,
                            // and W3C core/node/hasValue-001 expects none.
                            if constraint != "hasValue" {
                                v["value"] = serde_json::json!(strip_angle_brackets(focus));
                            }
                            violations.push(attribute(&shape_iri, &shape_iri, &own_rdf, v));
                        }
                    }
                }
            }

            let props = query_solutions_bound(
                &shapes_store,
                &format!(
                    r#"
                    PREFIX sh: <http://www.w3.org/ns/shacl#>
                    SELECT ?shape ?prop ?path ?minCount ?maxCount ?datatype ?class ?pattern ?hasValue ?nodeKind ?minInclusive ?maxInclusive ?minExclusive ?maxExclusive ?minLength ?maxLength ?lessThan ?lessThanOrEquals ?node ?message ?severity WHERE {{
{}
                        ?prop sh:path ?path .
                        OPTIONAL {{ ?prop sh:class ?class }}
                        OPTIONAL {{ ?prop sh:minCount ?minCount }}
                        OPTIONAL {{ ?prop sh:maxCount ?maxCount }}
                        OPTIONAL {{ ?prop sh:datatype ?datatype }}
                        OPTIONAL {{ ?prop sh:pattern ?pattern }}
                        OPTIONAL {{ ?prop sh:hasValue ?hasValue }}
                        OPTIONAL {{ ?prop sh:nodeKind ?nodeKind }}
                        OPTIONAL {{ ?prop sh:minInclusive ?minInclusive }}
                        OPTIONAL {{ ?prop sh:maxInclusive ?maxInclusive }}
                        OPTIONAL {{ ?prop sh:minExclusive ?minExclusive }}
                        OPTIONAL {{ ?prop sh:maxExclusive ?maxExclusive }}
                        OPTIONAL {{ ?prop sh:minLength ?minLength }}
                        OPTIONAL {{ ?prop sh:maxLength ?maxLength }}
                        OPTIONAL {{ ?prop sh:lessThan ?lessThan }}
                        OPTIONAL {{ ?prop sh:lessThanOrEquals ?lessThanOrEquals }}
                        OPTIONAL {{ ?prop sh:node ?node }}
                        OPTIONAL {{ ?prop sh:message ?message }}
                        OPTIONAL {{ ?prop sh:severity ?severity }}
                    }}
                    "#,
                    PROPERTY_SHAPES_OF
                ),
                "shape",
                &shape_node,
            )?;

            // Any constraint predicate on a property shape that this implementation
            // does not evaluate must be reported, not ignored. Before this check,
            // `sh:not` was invisible: it was never collected, never evaluated, and
            // never recorded, so a shape whose only constraint was `sh:not` returned
            // `conforms: true` over data that violated it.
            //
            // The target predicates and the shape-level constructs are listed
            // alongside the property constraints because a shape carrying
            // `sh:path` is now its own property shape, so this complement sees
            // every predicate on it and not only the ones under `sh:property`.
            // Without them a root property shape reported its own `sh:targetNode`
            // as a constraint nobody implemented, which suppressed a verdict
            // the validator had in fact reached.
            //
            // Restricted to the SHACL namespace, exactly as the node-shape
            // complement above already is. A predicate from any other namespace
            // on a shape is an annotation or an axiom, never a constraint, and
            // treating one as unimplemented cost the verdict: a shapes graph
            // that merely documented itself with `rdfs:label` came back
            // `conforms: null` with the label recorded as a constraint this
            // validator could not evaluate. Seven tests in the W3C suite turn
            // on that alone. A false undetermined is not free; it teaches the
            // reader to ignore null, which destroys the signal the third answer
            // carries.
            let unknown = query_solutions_bound(
                &shapes_store,
                &format!(
                    r#"
                    PREFIX sh: <http://www.w3.org/ns/shacl#>
                    SELECT DISTINCT ?shape ?pred WHERE {{
{}
                        ?prop ?pred ?o .
                        FILTER(STRSTARTS(STR(?pred), "http://www.w3.org/ns/shacl#") && ?pred NOT IN (
                            sh:path, sh:minCount, sh:maxCount, sh:datatype,
                            sh:class, sh:pattern, sh:hasValue, sh:message, sh:severity,
                            sh:minInclusive, sh:maxInclusive,
                            sh:minExclusive, sh:maxExclusive,
                            sh:or, sh:in, sh:nodeKind, sh:not,
                            sh:minLength, sh:maxLength,
                            sh:lessThan, sh:lessThanOrEquals,
                            sh:qualifiedValueShape, sh:qualifiedMinCount,
                            sh:qualifiedMaxCount,
                            sh:node,
                            sh:name, sh:description, sh:order, sh:group,
                            sh:targetClass, sh:targetNode, sh:targetSubjectsOf,
                            sh:targetObjectsOf, sh:property, sh:sparql, sh:deactivated
                        ))
                    }}
                    "#,
                    PROPERTY_SHAPES_OF
                ),
                "shape",
                &shape_node,
            )?;
            for row in &unknown {
                if let Some(pred) = row.get("pred") {
                    skipped.push(serde_json::json!({
                        "shape": strip_angle_brackets(&shape_iri),
                        "constraint": strip_angle_brackets(pred),
                        "reason": "constraint not implemented; it was not evaluated",
                    }));
                }
            }

            // sh:or alternatives for this shape, collected once and keyed by the
            // property shape's own printed term.
            //
            // They cannot be looked up per property shape the obvious way: a
            // property shape is almost always a blank node, and a blank-node
            // label written into a SPARQL query is a fresh variable rather than
            // a reference to that node, so `?prop sh:or ...` with the label
            // substituted matches every property shape in the file instead of
            // one. Binding ?prop and matching on the printed term avoids naming
            // the blank node in query text while still telling two blocks apart.
            //
            // This was keyed by sh:path, which merged every property shape
            // sharing a path into one constraint. Two blocks became one
            // conjunction that no value could satisfy, so both reported nothing
            // and the run came back CLEAN. Same defect in sh:in and sh:not.
            let mut or_alternatives: HashMap<String, Vec<String>> = HashMap::new();
            let mut or_unsupported: HashSet<String> = HashSet::new();
            let or_rows = query_solutions_bound(
                &shapes_store,
                &format!(
                    r#"
                    PREFIX sh: <http://www.w3.org/ns/shacl#>
                    PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
                    SELECT ?shape ?prop ?path ?datatype ?class ?hasValue ?other WHERE {{
{}
                        ?prop sh:path ?path .
                        ?prop sh:or/rdf:rest*/rdf:first ?member .
                        OPTIONAL {{ ?member sh:datatype ?datatype }}
                        OPTIONAL {{ ?member sh:class ?class }}
                        OPTIONAL {{ ?member sh:hasValue ?hasValue }}
                        OPTIONAL {{
                            ?member ?other ?_v .
                            FILTER(?other NOT IN (sh:datatype, sh:class, sh:hasValue, rdf:type))
                        }}
                    }}
                    "#,
                    PROPERTY_SHAPES_OF
                ),
                "shape",
                &shape_node,
            )?;
            let mut or_paths: HashMap<String, String> = HashMap::new();
            for row in &or_rows {
                let p = match row.get("prop") {
                    Some(p) => p.clone(),
                    None => continue,
                };
                or_paths.insert(
                    p.clone(),
                    row.get("path").map(|x| strip_angle_brackets(x)).unwrap_or_default(),
                );
                if row.get("other").is_some() {
                    or_unsupported.insert(p);
                    continue;
                }
                let clause = if let Some(dt) = row.get("datatype") {
                    datatype_conforms(&strip_angle_brackets(dt), "val")
                } else if let Some(c) = row.get("class") {
                    format!(
                        "EXISTS {{ ?val <http://www.w3.org/1999/02/22-rdf-syntax-ns#type>/<http://www.w3.org/2000/01/rdf-schema#subClassOf>* <{}> }}",
                        strip_angle_brackets(c)
                    )
                } else if let Some(hv) = row.get("hasValue") {
                    format!("?val = {}", hv.trim())
                } else {
                    or_unsupported.insert(p);
                    continue;
                };
                or_alternatives.entry(p).or_default().push(clause);
            }
            for p in &or_unsupported {
                or_alternatives.remove(p);
                skipped.push(serde_json::json!({
                    "shape": strip_angle_brackets(&shape_iri),
                    "constraint": "sh:or",
                    "path": or_paths.get(p).cloned().unwrap_or_default(),
                    "reason": "sh:or members use a constraint form that is not implemented; \
                               the disjunction was not evaluated",
                }));
            }

            // sh:not over a property shape, keyed by path for the same
            // blank-node reason as sh:or above.
            //
            // The nested shape is applied to each value node of the path, so a
            // violation is a value that CONFORMS to it. That inverts the sense
            // of every clause: where sh:or reports the values satisfying none of
            // its members, sh:not reports the values satisfying its one member.
            //
            // Only the leaf forms already evaluated in their positive sense are
            // attempted. Anything else goes to `skipped` and suppresses the
            // verdict, because a negation that never ran is precisely the false
            // clean this validator exists to prevent: in the Scottish land
            // register build a layer-2 shapes graph expressed its rule this way,
            // and 198 real violations were reported as a clean run.
            let mut not_clauses: HashMap<String, Vec<String>> = HashMap::new();
            let mut not_unsupported: HashSet<String> = HashSet::new();
            let not_rows = query_solutions_bound(
                &shapes_store,
                &format!(
                    r#"
                    PREFIX sh: <http://www.w3.org/ns/shacl#>
                    PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
                    SELECT ?shape ?prop ?path ?datatype ?class ?hasValue ?pattern ?other WHERE {{
{}
                        ?prop sh:path ?path .
                        ?prop sh:not ?inner .
                        OPTIONAL {{ ?inner sh:datatype ?datatype }}
                        OPTIONAL {{ ?inner sh:class ?class }}
                        OPTIONAL {{ ?inner sh:hasValue ?hasValue }}
                        OPTIONAL {{ ?inner sh:pattern ?pattern }}
                        OPTIONAL {{
                            ?inner ?other ?_v .
                            FILTER(?other NOT IN (
                                sh:datatype, sh:class, sh:hasValue, sh:pattern, rdf:type
                            ))
                        }}
                    }}
                    "#,
                    PROPERTY_SHAPES_OF
                ),
                "shape",
                &shape_node,
            )?;
            let mut not_paths: HashMap<String, String> = HashMap::new();
            for row in &not_rows {
                let p = match row.get("prop") {
                    Some(p) => p.clone(),
                    None => continue,
                };
                not_paths.insert(
                    p.clone(),
                    row.get("path").map(|x| strip_angle_brackets(x)).unwrap_or_default(),
                );
                if row.get("other").is_some() {
                    not_unsupported.insert(p);
                    continue;
                }
                let clause = if let Some(dt) = row.get("datatype") {
                    datatype_conforms(&strip_angle_brackets(dt), "val")
                } else if let Some(c) = row.get("class") {
                    format!(
                        "EXISTS {{ ?val <http://www.w3.org/1999/02/22-rdf-syntax-ns#type>/<http://www.w3.org/2000/01/rdf-schema#subClassOf>* <{}> }}",
                        strip_angle_brackets(c)
                    )
                } else if let Some(hv) = row.get("hasValue") {
                    format!("?val = {}", hv.trim())
                } else if let Some(pattern_raw) = row.get("pattern") {
                    let escaped = strip_quotes(pattern_raw)
                        .replace('\\', "\\\\")
                        .replace('"', "\\\"");
                    format!("REGEX(STR(?val), \"{escaped}\")")
                } else {
                    // `sh:not` present with no readable nested constraint. Not
                    // evaluable, so not silently dropped.
                    not_unsupported.insert(p);
                    continue;
                };
                not_clauses.entry(p).or_default().push(clause);
            }
            for p in &not_unsupported {
                not_clauses.remove(p);
                skipped.push(serde_json::json!({
                    "shape": strip_angle_brackets(&shape_iri),
                    "constraint": "sh:not",
                    "path": not_paths.get(p).cloned().unwrap_or_default(),
                    "reason": "sh:not nests a constraint form that is not implemented; \
                               the negation was not evaluated",
                }));
            }

            // sh:or asserted on the node shape itself, over member SHAPES rather
            // than leaf constraints: the focus node must conform to at least one.
            // The per-property sh:or below handles the other form, a list of leaf
            // alternatives for the values of one path.
            //
            // The Italian register vertical expresses a rule this way to keep its
            // layer core-only: either the assertion is conformant, or it records
            // why not.
            //
            // The members are written inline, so they are blank nodes, and the
            // shape compiler cannot be pointed at them: a blank-node label inside
            // a SPARQL query is a fresh variable, not a reference to that node.
            // Their contents are therefore read through the parent in one query
            // and grouped by the member's printed term, the same way property
            // shapes are handled. That confines this form to one level: a member
            // that itself nests sh:node is not compiled, and says so.
            let node_or_rows = query_solutions_bound(
                &shapes_store,
                &format!(
                    r#"
                    PREFIX sh: <http://www.w3.org/ns/shacl#>
                    PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
                    SELECT ?shape ?member ?path ?minCount ?maxCount ?class ?datatype ?nodeKind ?hasValue ?other WHERE {{
                        {} sh:or/rdf:rest*/rdf:first ?member .
                        ?member sh:property ?prop .
                        ?prop sh:path ?path .
                        OPTIONAL {{ ?prop sh:minCount ?minCount }}
                        OPTIONAL {{ ?prop sh:maxCount ?maxCount }}
                        OPTIONAL {{ ?prop sh:class ?class }}
                        OPTIONAL {{ ?prop sh:datatype ?datatype }}
                        OPTIONAL {{ ?prop sh:nodeKind ?nodeKind }}
                        OPTIONAL {{ ?prop sh:hasValue ?hasValue }}
                        OPTIONAL {{
                            ?prop ?other ?_v .
                            FILTER(?other NOT IN (
                                sh:path, sh:minCount, sh:maxCount, sh:class,
                                sh:datatype, sh:nodeKind, sh:hasValue,
                                sh:name, sh:description, sh:message, sh:severity,
                                sh:order, sh:group,
                                <http://www.w3.org/1999/02/22-rdf-syntax-ns#type>
                            ))
                        }}
                    }}
                    "#,
                    "?shape"
                ),
                "shape",
                &shape_node,
            )?;
            if !node_or_rows.is_empty() {
                let mut per_member: HashMap<String, Vec<String>> = HashMap::new();
                let mut uncompilable = false;
                for (i, row) in node_or_rows.iter().enumerate() {
                    let (Some(member), Some(path_raw)) = (row.get("member"), row.get("path")) else {
                        uncompilable = true;
                        break;
                    };
                    if row.get("other").is_some() || !path_raw.trim().starts_with('<') {
                        uncompilable = true;
                        break;
                    }
                    let path = strip_angle_brackets(path_raw);
                    let v = format!("orv{i}");
                    let mut clauses: Vec<String> = Vec::new();
                    if let Some(min) = row.get("minCount") {
                        match strip_quotes(min).parse::<u64>().ok() {
                            Some(0) => {}
                            Some(1) => clauses.push(format!("EXISTS {{ ?focus <{path}> ?{v} }}")),
                            _ => {
                                uncompilable = true;
                                break;
                            }
                        }
                    }
                    if let Some(max) = row.get("maxCount") {
                        match strip_quotes(max).parse::<u64>().ok() {
                            Some(0) => clauses.push(format!("NOT EXISTS {{ ?focus <{path}> ?{v} }}")),
                            Some(1) => clauses.push(format!(
                                "NOT EXISTS {{ ?focus <{path}> ?{v}a . ?focus <{path}> ?{v}b . FILTER(?{v}a != ?{v}b) }}"
                            )),
                            _ => {
                                uncompilable = true;
                                break;
                            }
                        }
                    }
                    if let Some(hv) = row.get("hasValue") {
                        clauses.push(format!("EXISTS {{ ?focus <{path}> {} }}", hv.trim()));
                    }
                    if let Some(c) = row.get("class") {
                        clauses.push(format!(
                            "NOT EXISTS {{ ?focus <{path}> ?{v} . FILTER NOT EXISTS {{ ?{v} <http://www.w3.org/1999/02/22-rdf-syntax-ns#type>/<http://www.w3.org/2000/01/rdf-schema#subClassOf>* <{}> }} }}",
                            strip_angle_brackets(c)
                        ));
                    }
                    if let Some(dt) = row.get("datatype") {
                        let dt = strip_angle_brackets(dt);
                        clauses.push(format!(
                            "NOT EXISTS {{ ?focus <{path}> ?{v} . FILTER(!{}) }}",
                            datatype_conforms(&dt, &v)
                        ));
                    }
                    if let Some(nk) = row.get("nodeKind") {
                        match node_kind_test(&strip_angle_brackets(nk), &v) {
                            Some(test) => clauses.push(format!(
                                "NOT EXISTS {{ ?focus <{path}> ?{v} . FILTER(!({test})) }}"
                            )),
                            None => {
                                uncompilable = true;
                                break;
                            }
                        }
                    }
                    if clauses.is_empty() {
                        uncompilable = true;
                        break;
                    }
                    per_member.entry(member.clone()).or_default().extend(clauses);
                }
                if uncompilable || per_member.is_empty() {
                    skipped.push(serde_json::json!({
                        "shape": strip_angle_brackets(shape_term),
                        "constraint": "sh:or",
                        "reason": "a member shape uses a form that cannot be compiled; \
                                   the disjunction was not evaluated",
                    }));
                } else {
                    let mut members: Vec<String> = per_member
                        .values()
                        .map(|c| format!("({})", c.join(" && ")))
                        .collect();
                    members.sort();
                    let disjunction = members.join(" || ");
                    let node_terms = query_solutions(
                        &shapes_store,
                        &format!(
                            r#"PREFIX sh: <http://www.w3.org/ns/shacl#>
                               SELECT ?m ?sev WHERE {{
                                   OPTIONAL {{ {shape_term} sh:message ?m }}
                                   OPTIONAL {{ {shape_term} sh:severity ?sev }}
                               }}"#
                        ),
                    )?;
                    let node_term = |k: &str| node_terms.first().and_then(|r| r.get(k).cloned());
                    let node_message_term = node_term("m");
                    let node_message =
                        node_message_term.as_deref().map(strip_quotes).unwrap_or_default();
                    // The node shape's sh:severity, as on every other path.
                    // This one wrote "Violation" whatever was declared, and
                    // the RDF report followed it with sh:Violation.
                    let node_severity_term = node_term("sev");
                    let node_severity = node_severity_term
                        .as_deref()
                        .map(severity_name)
                        .unwrap_or_else(|| "Violation".to_string());
                    let node_or_rdf = RdfTerms::new(
                        node_severity_term,
                        node_message_term.filter(|_| !node_message.is_empty()),
                    );
                    let query = format!(
                        r#"SELECT DISTINCT ?focus WHERE {{
                            {focus_pattern}
                            FILTER(!({disjunction}))
                        }}"#
                    );
                    for row in &graph_sparql_select(graph, scope, &query)? {
                        if let Some(focus) = row.get("focus") {
                            let msg = if node_message.is_empty() {
                                "Node conforms to none of the sh:or member shapes".to_string()
                            } else {
                                node_message.clone()
                            };
                            violations.push(attribute(&shape_iri, &shape_iri, &node_or_rdf, serde_json::json!({
                                "severity": node_severity,
                                "focus_node": strip_angle_brackets(focus),
                                "value": strip_angle_brackets(focus),
                                "constraint": "or",
                                "message": msg,
                            })));
                        }
                    }
                }
            }

            // sh:qualifiedValueShape with sh:qualifiedMinCount / sh:qualifiedMaxCount:
            // how many of a path's value nodes conform to a nested shape.
            //
            // Collected as independent entries, deliberately NOT keyed by path the
            // way sh:or, sh:in and sh:not are. One shape may carry several qualified
            // constraints on the same path, each with its own nested shape, bounds
            // and message: the investment-fund vertical requires exactly one SEC
            // series identifier and at least one LEI, both on ifo:identifiedBy.
            // Keying by path merges the two into one rule and drops a bound.
            //
            // Binding ?prop keeps two blocks distinct even when they share a path
            // and a nested class, which DISTINCT over the other columns would fold
            // together.
            let qualified_rows = query_solutions_bound(
                &shapes_store,
                &format!(
                    r#"
                    PREFIX sh: <http://www.w3.org/ns/shacl#>
                    PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
                    SELECT ?shape ?prop ?path ?class ?datatype ?hasValue ?other ?qmin ?qmax ?message ?severity WHERE {{
{}
                        ?prop sh:path ?path ; sh:qualifiedValueShape ?q .
                        OPTIONAL {{ ?q sh:class ?class }}
                        OPTIONAL {{ ?q sh:datatype ?datatype }}
                        OPTIONAL {{ ?q sh:hasValue ?hasValue }}
                        OPTIONAL {{
                            ?q ?other ?_v .
                            FILTER(?other NOT IN (sh:class, sh:datatype, sh:hasValue, rdf:type))
                        }}
                        OPTIONAL {{ ?prop sh:qualifiedMinCount ?qmin }}
                        OPTIONAL {{ ?prop sh:qualifiedMaxCount ?qmax }}
                        OPTIONAL {{ ?prop sh:message ?message }}
                        OPTIONAL {{ ?prop sh:severity ?severity }}
                    }}
                    "#,
                    PROPERTY_SHAPES_OF
                ),
                "shape",
                &shape_node,
            )?;
            for row in &qualified_rows {
                let Some(path_raw) = row.get("path") else {
                    continue;
                };
                let q_shape = row.get("prop").cloned().unwrap_or_else(|| shape_iri.clone());
                // The qualified count joins through the same translated path
                // the rest of the property shape uses. Before this it spliced
                // the raw path into `?focus <{path}> ?val`, so a compound
                // path reached the query as `<a/b>` and returned a hard parse
                // error instead of a report.
                let q_path = match PathResolver::new(&shapes_store)
                    .resolve(path_raw)
                    .map_err(|e| e.to_string())
                {
                    Ok(p) => p,
                    Err(reason) => {
                        skipped.push(serde_json::json!({
                            "shape": strip_angle_brackets(&shape_iri),
                            "constraint": "sh:qualifiedValueShape",
                            "path": strip_angle_brackets(path_raw),
                            "reason": format!("unsupported property path: {reason}"),
                        }));
                        continue;
                    }
                };
                path_forms.insert(q_path.display(), q_path.rdf_json());
                let q_path_expr = q_path.sparql();
                let q_path = q_path.display();
                let q_message = row.get("message").map(|m| strip_quotes(m)).unwrap_or_default();
                let q_severity = row
                    .get("severity")
                    .map(|s| severity_name(s))
                    .unwrap_or_else(|| "Violation".to_string());
                let q_rdf = RdfTerms::new(
                    row.get("severity").cloned(),
                    row.get("message").cloned().filter(|_| !q_message.is_empty()),
                );

                let clause = if row.get("other").is_some() {
                    None
                } else if let Some(c) = row.get("class") {
                    Some(format!(
                        "EXISTS {{ ?val <http://www.w3.org/1999/02/22-rdf-syntax-ns#type>/<http://www.w3.org/2000/01/rdf-schema#subClassOf>* <{}> }}",
                        strip_angle_brackets(c)
                    ))
                } else if let Some(dt) = row.get("datatype") {
                    Some(datatype_conforms(&strip_angle_brackets(dt), "val"))
                } else {
                    row.get("hasValue").map(|hv| format!("?val = {}", hv.trim()))
                };
                let Some(clause) = clause else {
                    skipped.push(serde_json::json!({
                        "shape": strip_angle_brackets(&shape_iri),
                        "constraint": "sh:qualifiedValueShape",
                        "path": q_path,
                        "reason": "the nested shape uses a form that cannot be evaluated; \
                                   the qualified count was not taken",
                    }));
                    continue;
                };
                // A malformed qualified bound used to `continue` past the whole
                // row with no record, so the qualified constraint vanished and
                // the verdict could still be true (#321). It is now skipped by
                // name, which nulls the verdict; a well-formed sibling bound on
                // the same row is still evaluated.
                let q_min = row
                    .get("qmin")
                    .and_then(|v| count_bound(v, "qualifiedMinCount", &shape_iri, Some(&q_path), &mut skipped));
                let q_max = row
                    .get("qmax")
                    .and_then(|v| count_bound(v, "qualifiedMaxCount", &shape_iri, Some(&q_path), &mut skipped));
                if q_min.is_none() && q_max.is_none() {
                    continue;
                }
                // OPTIONAL, so a focus node matching nothing still returns a row
                // with a count of zero. An inner join would hide exactly the nodes
                // a minimum count exists to catch.
                let query = format!(
                    r#"SELECT ?focus (COUNT(DISTINCT ?val) AS ?n) WHERE {{
                        {focus_pattern}
                        OPTIONAL {{ ?focus {q_path_expr} ?val . FILTER({clause}) }}
                    }} GROUP BY ?focus"#
                );
                for result in &graph_sparql_select(graph, scope, &query)? {
                    let (Some(focus), Some(n_raw)) = (result.get("focus"), result.get("n")) else {
                        continue;
                    };
                    let Ok(n) = strip_quotes(n_raw).parse::<u64>() else {
                        continue;
                    };
                    for (bound, breached, constraint, wording) in [
                        (q_min, q_min.is_some_and(|m| n < m), "qualifiedMinCount", "fewer than"),
                        (q_max, q_max.is_some_and(|m| n > m), "qualifiedMaxCount", "more than"),
                    ] {
                        if !breached {
                            continue;
                        }
                        let msg = if q_message.is_empty() {
                            format!(
                                "{n} value(s) conform to the qualified shape, {wording} the required {}",
                                bound.unwrap_or_default()
                            )
                        } else {
                            q_message.clone()
                        };
                        violations.push(attribute(&q_shape, &shape_iri, &q_rdf, serde_json::json!({
                            "severity": q_severity,
                            "focus_node": strip_angle_brackets(focus),
                            "path": q_path,
                            "constraint": constraint,
                            "message": msg,
                        })));
                    }
                }
            }

            // sh:in alternatives, collected per shape and keyed by path for the
            // same blank-node reason as sh:or above.
            let mut in_alternatives: HashMap<String, Vec<String>> = HashMap::new();
            let in_rows = query_solutions_bound(
                &shapes_store,
                &format!(
                    r#"
                    PREFIX sh: <http://www.w3.org/ns/shacl#>
                    PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
                    SELECT ?shape ?prop ?path ?member WHERE {{
{}
                        ?prop sh:path ?path .
                        ?prop sh:in/rdf:rest*/rdf:first ?member .
                    }}
                    "#,
                    PROPERTY_SHAPES_OF
                ),
                "shape",
                &shape_node,
            )?;
            for row in &in_rows {
                if let (Some(p), Some(m)) = (row.get("prop"), row.get("member")) {
                    in_alternatives
                        .entry(p.clone())
                        .or_default()
                        .push(m.trim().to_string());
                }
            }

            // 4. For each constraint, run SPARQL queries against the main graph
            for prop in &props {
                let mut ctx = PropertyEvalCtx {
                    graph,
                    scope,
                    shapes_store: &shapes_store,
                    shape_iri: shape_iri.clone(),
                    focus_pattern: &focus_pattern,
                    violations: &mut violations,
                    skipped: &mut skipped,
                    path_forms: &mut path_forms,
                    not_clauses: &not_clauses,
                    in_alternatives: &in_alternatives,
                    or_alternatives: &or_alternatives,
                    provenance_var: None,
                };
                evaluate_property_shape(&mut ctx, prop)?;

                // A property shape's own sh:property applies to its value
                // nodes. Walk that chain here, so the same loop that evaluates
                // a root property shape also starts its nested shapes; the
                // recursive call below evaluates each deeper link with the
                // same `evaluate_property_shape`.
                let prop_term = prop
                    .get("prop")
                    .cloned()
                    .unwrap_or_else(|| shape_iri.clone());
                let prop_node = match prop_term.parse::<Term>() {
                    Ok(t) => t,
                    Err(e) => {
                        skipped.push(serde_json::json!({
                            "shape": strip_angle_brackets(&shape_iri),
                            "reason": format!("property shape term could not be read back: {e}"),
                        }));
                        continue;
                    }
                };
                let Some(raw_path) = prop.get("path") else {
                    continue;
                };
                let raw_path = strip_angle_brackets(raw_path);
                let path = match PathResolver::new(&shapes_store).resolve(&raw_path) {
                    Ok(p) => p,
                    // `evaluate_property_shape` already recorded the skip for
                    // this path; do not add a second entry for the same shape.
                    Err(_) => continue,
                };
                path_forms.insert(path.display(), path.rdf_json());
                let root_subquery = format!(
                    "SELECT DISTINCT ?root WHERE {{ {{ {focus_pattern} }} BIND(?focus AS ?root) }}"
                );
                let child_focus = format!(
                    "SELECT DISTINCT ?root ?focus WHERE {{ {{ {root_subquery} }} ?root {} ?focus . }}",
                    path.sparql()
                );
                let children = query_solutions_bound(
                    &shapes_store,
                    r#"
                    PREFIX sh: <http://www.w3.org/ns/shacl#>
                    SELECT DISTINCT ?prop ?child WHERE { ?prop sh:property ?child }
                    "#,
                    "prop",
                    &prop_node,
                )?;
                for child_row in &children {
                    let Some(child) = child_row.get("child") else {
                        continue;
                    };
                    validate_nested_core_property_shape(
                        graph,
                        scope,
                        &shapes_store,
                        &custom_parameter_iris,
                        &shape_iri,
                        child,
                        &child_focus,
                        1,
                        &mut vec![prop_term.clone()],
                        &mut violations,
                        &mut skipped,
                        &mut path_forms,
                    )?;
                }
            }
        }

        // 5. SPARQL-based constraints (sh:sparql).
        //
        // These were previously not read at all, which meant a shapes file built
        // entirely on sh:sparql returned conforms:true having evaluated nothing.
        // A validator that reports success on rules it never ran is worse than
        // one that refuses, so every constraint here is either executed or
        // recorded in skipped_constraints, and skipping suppresses `conforms`.
        //
        // A constraint can sit on a targeted shape or on a property shape the
        // targeted shape reaches through `sh:property`. The second kind has no
        // targets of its own, so a loop over targeted shapes never reached it,
        // and the run said `conforms: true` having evaluated nothing (#447). Each
        // run below is (shape carrying the constraints, targeted shape whose
        // focus nodes it checks); a nested property shape is checked over its
        // parent's focus nodes with its own `sh:path` standing for `$PATH`.
        let mut sparql_runs: Vec<(String, &String)> = Vec::new();
        for shape_term in &shape_order {
            sparql_runs.push((shape_term.clone(), shape_term));
            for nested in nested_sparql_property_shapes(&shapes_store, shape_term)? {
                sparql_runs.push((nested, shape_term));
            }
        }
        for (owner_term, shape_term) in &sparql_runs {
            let shape_targets: &[(String, String)] = targets_by_shape
                .get(*shape_term)
                .map(|t| t.as_slice())
                .unwrap_or(&[]);
            let this_pattern = union_target_pattern(shape_targets, "this");
            let shape_iri = owner_term.clone();
            let shape_node = match shape_iri.parse::<Term>() {
                Ok(t) => t,
                Err(e) => {
                    skipped.push(serde_json::json!({
                        "shape": strip_angle_brackets(&shape_iri),
                        "constraint": "sparql",
                        "reason": format!("shape term could not be read back as a term: {e}"),
                    }));
                    continue;
                }
            };

            let constraints = query_solutions_bound(
                &shapes_store,
                &format!(
                    r#"
                    PREFIX sh: <http://www.w3.org/ns/shacl#>
                    SELECT ?shape ?c ?select ?message ?severity ?deactivated WHERE {{
                        {} sh:sparql ?c .
                        ?c sh:select ?select .
                        OPTIONAL {{ ?c sh:message ?message }}
                        OPTIONAL {{ ?c sh:severity ?severity }}
                        OPTIONAL {{ ?c sh:deactivated ?deactivated }}
                    }}
                    "#,
                    "?shape"
                ),
                "shape",
                &shape_node,
            )?;

            // A predicate on the constraint node that this validator does not
            // implement has to reach `skipped_constraints` like any other, or
            // the module's stated invariant ("every constraint is either
            // executed or recorded") holds only for the places someone
            // remembered. There was no complement over `sh:SPARQLConstraint`
            // nodes at all, so any `sh:` predicate written there was invisible.
            for row in &query_solutions_bound(
                &shapes_store,
                &format!(
                    r#"
                    PREFIX sh: <http://www.w3.org/ns/shacl#>
                    PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
                    SELECT DISTINCT ?shape ?pred WHERE {{
                        {} sh:sparql ?c .
                        ?c ?pred ?o .
                        FILTER(STRSTARTS(STR(?pred), "http://www.w3.org/ns/shacl#") && ?pred NOT IN (
                            sh:select, sh:message, sh:severity, sh:deactivated, sh:prefixes
                        ))
                    }}
                    "#,
                    "?shape"
                ),
                "shape",
                &shape_node,
            )? {
                if let Some(pred) = row.get("pred") {
                    skipped.push(serde_json::json!({
                        "shape": strip_angle_brackets(&shape_iri),
                        "constraint": strip_angle_brackets(pred),
                        "reason": "predicate on a sh:sparql constraint node is not implemented; it was not evaluated",
                    }));
                }
            }
            if constraints.is_empty() {
                continue;
            }

            // Focus nodes for this shape, read back as terms. Blank nodes are
            // included. They used to be excluded because a blank node cannot
            // be named in a VALUES clause; there is no VALUES clause any more.
            let focus_rows = graph_sparql_select(
                graph,
                scope,
                &format!("SELECT ?this WHERE {{ {this_pattern} }}"),
            )?;
            let mut focus_terms: Vec<Term> = Vec::new();
            for row in &focus_rows {
                let Some(t) = row.get("this") else { continue };
                match t.parse::<Term>() {
                    Ok(term) => focus_terms.push(term),
                    Err(e) => skipped.push(serde_json::json!({
                        "shape": strip_angle_brackets(&shape_iri),
                        "constraint": "sparql",
                        "reason": format!("focus node {t} could not be read back as a term: {e}"),
                    })),
                }
            }
            // Store iteration order is not a contract; the report's is.
            focus_terms.sort_by_key(|t| t.to_string());
            focus_terms.dedup();
            if focus_terms.is_empty() {
                continue;
            }

            // SHACL 5.3.2 reads `sh:resultPath` top to bottom: the binding for
            // `?path` when that is an IRI, and otherwise, for a result produced
            // by a property shape, a property path equivalent to the shape's
            // own `sh:path`. That path is also what `$PATH` stands for in the
            // query text (SHACL-SPARQL 5.3), so it is resolved here once,
            // through the resolver every other path goes through. A path this
            // validator cannot translate must not be read as a direct edge or
            // as a clean pass, so such a shape's constraints are refused
            // rather than executed without the path they name.
            let mut shape_paths: Vec<String> = query_solutions_bound(
                &shapes_store,
                r#"
                PREFIX sh: <http://www.w3.org/ns/shacl#>
                SELECT ?shape ?path WHERE { ?shape sh:path ?path }
                "#,
                "shape",
                &shape_node,
            )?
            .iter()
            .filter_map(|row| row.get("path").cloned())
            .collect();
            shape_paths.sort();
            shape_paths.dedup();
            if shape_paths.len() > 1 {
                skipped.push(serde_json::json!({
                    "shape": strip_angle_brackets(&shape_iri),
                    "constraint": "sparql",
                    "reason": format!(
                        "the shape carries {} values for sh:path ({}); a well-formed property \
                         shape has at most one, so its sh:sparql constraints were not run",
                        shape_paths.len(),
                        shape_paths.join(", ")
                    ),
                }));
                continue;
            }
            let shape_path = match shape_paths.first() {
                None => None,
                Some(raw) => {
                    let raw = strip_angle_brackets(raw);
                    match PathResolver::new(&shapes_store).resolve(&raw) {
                        Ok(p) => {
                            path_forms.insert(p.display(), p.rdf_json());
                            Some(p)
                        }
                        Err(reason) => {
                            skipped.push(serde_json::json!({
                                "shape": strip_angle_brackets(&shape_iri),
                                "path": raw,
                                "constraint": "sparql",
                                "reason": format!(
                                    "unsupported property path: {reason}; the shape's sh:path \
                                     cannot be evaluated, so its sh:sparql constraints were not run"
                                ),
                            }));
                            continue;
                        }
                    }
                }
            };

            // SHACL 2.1.5: a result's severity is the `sh:severity` of the
            // shape that produced it, `sh:Violation` when it has none, and a
            // SPARQL-based constraint is no exception. Only `sh:severity` on
            // the constraint node was read, so a shape declared `sh:Warning`
            // reported its advisory query as a violation (#452). The shape
            // here is the one carrying `sh:sparql`, so a property shape
            // reached through `sh:property` reports its own severity.
            let mut shape_severities: Vec<String> = query_solutions_bound(
                &shapes_store,
                r#"
                PREFIX sh: <http://www.w3.org/ns/shacl#>
                SELECT ?shape ?severity WHERE { ?shape sh:severity ?severity }
                "#,
                "shape",
                &shape_node,
            )?
            .iter()
            .filter_map(|row| row.get("severity").cloned())
            .collect();
            shape_severities.sort();
            let shape_severity = shape_severities.into_iter().next();

            for constraint in &constraints {
                let select_raw = match constraint.get("select") {
                    Some(s) => strip_quotes(s),
                    None => continue,
                };
                // SHACL 5.3: "There are no validation results if the
                // SPARQL-based constraint has true as a value for the property
                // sh:deactivated." The predicate was honoured on node shapes
                // and on property shapes and ignored here, so a switched-off
                // constraint ran anyway and the report came back with a
                // confident `conforms: false` over conforming data. Read by
                // value, so any lexical spelling of true counts.
                if constraint
                    .get("deactivated")
                    .map(|d| strip_quotes(d).eq_ignore_ascii_case("true"))
                    .unwrap_or(false)
                {
                    continue;
                }
                let prefix_block = match sparql_prologue(&shapes_store, constraint.get("c"))? {
                    Prologue::Declarations(block) => block,
                    Prologue::Ambiguous(reason) => {
                        skipped.push(serde_json::json!({
                            "shape": strip_angle_brackets(&shape_iri),
                            "constraint": "sparql",
                            "reason": reason,
                        }));
                        continue;
                    }
                };
                let message = constraint
                    .get("message")
                    .map(|m| strip_quotes(m))
                    .unwrap_or_default();
                // `sh:severity` on the constraint node is not in SHACL, but it
                // was read before the shape's was, and it is the more specific
                // of the two, so it stays first.
                let severity_term =
                    constraint.get("severity").cloned().or_else(|| shape_severity.clone());
                let severity = severity_term
                    .as_deref()
                    .map(severity_name)
                    .unwrap_or_else(|| "Violation".to_string());

                // SHACL-SPARQL 5.3.1: `$this` is pre-bound to the focus node,
                // one evaluation per node, inside every group that a
                // `FILTER (NOT) EXISTS` reaches. An IRI focus node is
                // pre-bound with `VALUES ?this { <focus> }` at the start of
                // each group, which reaches nested groups and `BIND`;
                // `prebinding_violation` below refuses the constructs that a
                // VALUES join cannot reach (a sub-SELECT that uses `$this`,
                // MINUS, SERVICE, `VALUES` over `$this`, `AS ?this`) rather
                // than evaluating them with a different meaning — that refusal
                // is what keeps a subquery from turning "this node lacks" into
                // "every node lacks" (#132).
                //
                // A blank focus node cannot be written into a VALUES clause, so
                // it is substituted into the query instead
                // (`PreparedQuery::substitute_variable`). Both mechanisms run
                // on the same store and under the same query dataset, but they
                // do not reach the same places: substitution binds the outer
                // solution only, so a nested group that is evaluated on its own
                // (`{ FILTER(bound($this)) }`) sees `$this` unbound for a blank
                // focus and bound for an IRI one. That is #495, and until it is
                // fixed a blank focus can pass such a constraint.
                //
                // `$shapesGraph` and `$currentShape` are pre-bound in the same
                // groups, and the shapes triples are loaded into one named
                // graph of a temporary store beside the in-scope data, so a
                // `GRAPH $shapesGraph` block sees them. The temporary store is
                // built once per constraint and given the scope's dataset when
                // the query runs (see `GraphStore::sparql_select_scoped_on`).
                //
                // `$this` and `?this` name the same variable in SPARQL, so the
                // author's text runs as written, behind the prefixes the
                // shapes graph declares. An author prologue of its own is
                // legal after those: the grammar allows any number of
                // PREFIX and BASE declarations in any order.
                // SHACL-SPARQL 5.3: `$PATH` is substituted rather than
                // pre-bound, so the query the engine runs is the author's,
                // with the shape's path in the predicate position where
                // `$PATH` stood. Only a
                // property shape gets the substitution, because only a
                // property shape has an `sh:path` to substitute; a node
                // shape's query runs as written.
                // The shapes graph's prefixes are part of the text handed to
                // the parser, because the author's SELECT may name them.
                let select_full = format!("{prefix_block}{select_raw}");
                let query = match shape_path.as_ref() {
                    Some(p) => match substitute_path(&select_full, p) {
                        Ok(q) => q,
                        Err(reason) => {
                            skipped.push(serde_json::json!({
                                "shape": strip_angle_brackets(&shape_iri),
                                "constraint": "sparql",
                                "reason": reason,
                            }));
                            continue;
                        }
                    },
                    // A node shape has no path, so `$PATH` in its query has
                    // nothing to stand for, and left alone it is a variable
                    // that matches every predicate of the focus node (#448).
                    None if uses_path_predicate(&select_full) => {
                        skipped.push(serde_json::json!({
                            "shape": strip_angle_brackets(&shape_iri),
                            "constraint": "sparql",
                            "reason": "the query uses $PATH in a predicate position, and SHACL-SPARQL \
                                       5.3 substitutes the shape's sh:path there; this shape has no \
                                       sh:path, so the constraint was not run",
                        }));
                        continue;
                    }
                    None => select_full,
                };
                if let Some(construct) = prebinding_violation(&select_raw, &["this"]) {
                    skipped.push(serde_json::json!({
                        "shape": strip_angle_brackets(&shape_iri),
                        "constraint": "sparql",
                        "reason": format!(
                            "SHACL Appendix A forbids {construct} in a query that is pre-bound, so this \
                             constraint cannot be evaluated and the validator must refuse rather \
                             than substitute into it"
                        ),
                    }));
                    continue;
                }
                let uses_shapes_graph = mentions_variable(&query, "shapesGraph")
                    || mentions_variable(&query, "currentShape");
                let mut per_focus: Vec<(Term, Vec<HashMap<String, String>>)> = Vec::new();
                let mut eval_error: Option<anyhow::Error> = None;
                // A constraint that reads the shapes graph runs over one
                // temporary store for the whole constraint. It used to be
                // rebuilt per focus node, and a shape whose focus set
                // contained a blank node then sent EVERY focus down the
                // substitution path, where the shapes graph was never built at
                // all (review of PR #4, O4). The decision belongs to each
                // focus: a blank node cannot be written into VALUES, so only
                // it substitutes, and both paths keep the shapes graph.
                let shapes_temp = if uses_shapes_graph {
                    match shapes_dataset(graph, scope, &shapes_store) {
                        Ok(temp) => Some(temp),
                        Err(e) => {
                            eval_error = Some(e);
                            None
                        }
                    }
                } else {
                    None
                };
                if eval_error.is_none() {
                    for focus in &focus_terms {
                        let mut substitutions: Vec<(String, Term)> = Vec::new();
                        let mut bound = query.clone();
                        if matches!(focus, Term::BlankNode(_)) {
                            // VALUES cannot name a blank node, so only
                            // substitution carries one into the query. Skip it
                            // when the query never mentions the variable:
                            // `substitute_variable` refuses a variable that no
                            // pattern collects.
                            if mentions_variable(&bound, "this") {
                                substitutions.push(("this".to_string(), focus.clone()));
                            }
                        } else {
                            bound = inject_values_into_groups(&bound, "this", focus);
                        }
                        if uses_shapes_graph {
                            bound = inject_values_into_groups(
                                &bound,
                                "shapesGraph",
                                &Term::NamedNode(NamedNode::new(SHAPES_GRAPH_IRI)?),
                            );
                            bound = inject_values_into_groups(&bound, "currentShape", &shape_node);
                        }
                        let eval = if let Some(temp) = &shapes_temp {
                            if substitutions.is_empty() {
                                sparql_select_with_shapes(graph, scope, temp, &bound)
                            } else {
                                graph.sparql_select_scoped_on_bound(
                                    temp,
                                    &bound,
                                    &substitutions,
                                    scope,
                                    &[SHAPES_GRAPH_IRI],
                                )
                            }
                        } else if substitutions.is_empty() {
                            graph_sparql_select(graph, scope, &bound)
                        } else {
                            graph.sparql_select_scoped_bound(&bound, &substitutions, scope)
                        };
                        match eval {
                            Ok(rows) => per_focus.push((focus.clone(), rows)),
                            Err(e) => {
                                eval_error = Some(e);
                                break;
                            }
                        }
                    }
                }
                if let Some(e) = eval_error {
                    // Most often an undeclared prefix inside the author's
                    // SELECT. Report it; never let it read as conformance.
                    skipped.push(serde_json::json!({
                        "shape": strip_angle_brackets(&shape_iri),
                        "constraint": "sparql",
                        "reason": format!("sh:sparql constraint could not be executed: {}", e),
                    }));
                } else {
                    for (focus, rows) in per_focus {
                            let focus_str = focus.to_string();
                            for mut row in rows {
                                // 5.3.2: `$this` is pre-bound, so a
                                // `{$this}` placeholder in `sh:message` must
                                // expand whether or not the author's WHERE
                                // clause names the variable. The substitution
                                // path always filled this in; a VALUES join
                                // binds it only where the pattern mentions it,
                                // and a message that read `{$this}` used to
                                // stay literal whenever it did not.
                                row.insert("this".to_string(), focus_str.clone());
                                // 5.3.2 again, in the order the section gives
                                // for itself ("the first bound value will be
                                // used"). `sh:resultMessage` is the binding for
                                // `?message`, and a bound `?message` overrides
                                // sh:message.
                                let bound_message = row
                                    .get("message")
                                    .filter(|m| !strip_quotes(m).is_empty());
                                let msg =
                                    bound_message.map(|m| strip_quotes(m)).unwrap_or_else(|| {
                                        if message.is_empty() {
                                            "SPARQL constraint violated".to_string()
                                        } else {
                                            expand_message_template(&message, &row)
                                        }
                                    });
                                let rdf = RdfTerms::new(
                                    severity_term.clone(),
                                    bound_message.cloned().or_else(|| {
                                        constraint
                                            .get("message")
                                            .filter(|_| !message.is_empty())
                                            .map(|raw| message_literal_with_text(raw, &msg))
                                    }),
                                );
                                let mut v = serde_json::json!({
                                    "severity": severity,
                                    "focus_node": strip_angle_brackets(&focus_str),
                                    "constraint": "sparql",
                                    "message": msg,
                                });
                                // 5.3.2, the properties this engine carries
                                // beyond `?message`. `sh:resultPath` is the
                                // binding for `?path` when that is an IRI, and
                                // otherwise the shape's own path for a result
                                // produced by a property shape. `sh:value` is
                                // the binding for `?value`, and otherwise the
                                // value node: for a node shape the value node
                                // IS the focus node, while a property shape's
                                // value nodes are not named by a SELECT that
                                // does not bind `?value`, so nothing is
                                // invented for one. Left out, `sh:value` was
                                // absent on every pre-binding test the suite
                                // says must report the focus node as its own
                                // value node.
                                let bound_path = row
                                    .get("path")
                                    .filter(|p| p.starts_with('<') && p.ends_with('>'));
                                if let Some(p) = bound_path
                                    .map(|p| strip_angle_brackets(p))
                                    .or_else(|| shape_path.as_ref().map(ShaclPath::display))
                                {
                                    // `path` rather than `result_path` so the
                                    // RDF writer can find `path_form` and emit
                                    // a compound path as SHACL's blank-node
                                    // structure; `attribute` copies it to
                                    // `result_path`.
                                    v["path"] = serde_json::json!(p);
                                }
                                if let Some(val) = row.get("value") {
                                    v["value"] = serde_json::json!(strip_angle_brackets(val));
                                } else if shape_path.is_none() {
                                    v["value"] =
                                        serde_json::json!(strip_angle_brackets(&focus_str));
                                }
                                violations.push(attribute(&shape_iri, shape_term, &rdf, v));
                            }
                        }
                    }
            }
        }

        // 6. Custom SPARQL-based constraint components (SHACL-SPARQL 6).
        //
        // A shape uses a custom component by carrying values for the
        // component's parameters; the component's `sh:validator` (ASK) or
        // `sh:propertyValidator` (SELECT) is then run with `$this`, `$value`
        // and each parameter pre-bound. These were not read at all, so all
        // three `sparql/component` cases answered `conforms: true` having
        // evaluated nothing. `components` is read above, where the nested pass
        // also needs it.
        if !components.is_empty() {
            let mut component_runs: Vec<(String, String)> = Vec::new();
            for shape_term in &shape_order {
                component_runs.push((shape_term.clone(), shape_term.clone()));
                for property_shape in direct_property_shapes(&shapes_store, shape_term)? {
                    component_runs.push((property_shape, shape_term.clone()));
                }
            }
            for (owner_iri, target_iri) in component_runs {
                let shape_targets: &[(String, String)] = targets_by_shape
                    .get(&target_iri)
                    .map(|targets| targets.as_slice())
                    .unwrap_or(&[]);
                let focus_pattern = union_target_pattern(shape_targets, "this");
                let owner_node = match owner_iri.parse::<Term>() {
                    Ok(term) => term,
                    Err(e) => {
                        skipped.push(serde_json::json!({
                            "shape": strip_angle_brackets(&owner_iri),
                            "constraint": "custom",
                            "reason": format!("shape term could not be read back: {e}"),
                        }));
                        continue;
                    }
                };
                let paths = query_solutions_bound(
                    &shapes_store,
                    r#"
                    PREFIX sh: <http://www.w3.org/ns/shacl#>
                    SELECT ?shape ?path WHERE { ?shape sh:path ?path }
                    "#,
                    "shape",
                    &owner_node,
                )?;
                let mut raw_paths: Vec<String> = paths
                    .iter()
                    .filter_map(|row| row.get("path").cloned())
                    .collect();
                raw_paths.sort();
                raw_paths.dedup();
                let (is_property, path) = if raw_paths.is_empty() {
                    (false, None)
                } else if raw_paths.len() == 1 {
                    let raw = strip_angle_brackets(&raw_paths[0]);
                    match PathResolver::new(&shapes_store).resolve(&raw) {
                        Ok(path) => (true, Some(path)),
                        Err(reason) => {
                            let shape_label = strip_angle_brackets(&owner_iri);
                            // The main property-shape walk already recorded
                            // this shape as unevaluated for the same reason
                            // (see the comment on that path above), so a
                            // second copy here would report one shape twice.
                            let already_recorded = skipped.iter().any(|entry| {
                                entry.get("shape").and_then(|shape| shape.as_str())
                                    == Some(shape_label.as_str())
                                    && entry
                                        .get("reason")
                                        .and_then(|reason| reason.as_str())
                                        .is_some_and(|reason| {
                                            reason.starts_with("unsupported property path")
                                        })
                            });
                            if !already_recorded {
                                skipped.push(serde_json::json!({
                                    "shape": shape_label,
                                    "constraint": "custom",
                                    "reason": format!(
                                        "unsupported property path: {reason}; the shape's custom components were not run"
                                    ),
                                }));
                            }
                            continue;
                        }
                    }
                } else {
                    skipped.push(serde_json::json!({
                        "shape": strip_angle_brackets(&owner_iri),
                        "constraint": "custom",
                        "reason": format!(
                            "the shape carries {} values for sh:path; a well-formed property shape has at most one, so its custom components were not run",
                            raw_paths.len()
                        ),
                    }));
                    continue;
                };
                evaluate_custom_components_for_shape(
                    graph,
                    scope,
                    &shapes_store,
                    &owner_iri,
                    &target_iri,
                    &focus_pattern,
                    is_property,
                    path.as_ref(),
                    &components,
                    &mut violations,
                    &mut skipped,
                    &mut path_forms,
                )?;
            }
        }

        for v in &mut violations {
            if let Some(display) = v.get("path").and_then(|p| p.as_str())
                && let Some(form) = path_forms.get(display)
            {
                v[crate::shacl_report::RDF_TERMS_KEY]["path_form"] = form.clone();
            }
        }

        // A validator has three answers, not two. `true` means every constraint
        // ran and none failed, `false` means one failed, and null means the
        // question could not be answered. Every path that can select nothing
        // or execute nothing has to reach the third answer: a target that
        // selects nothing lands in `nothing_matched`, a target form that is
        // not implemented lands in `skipped`, and a constraint that cannot
        // execute lands in `skipped` whether it sits on a property shape or on
        // the node shape itself. A construct added later that is neither
        // evaluated nor routed to one of those is the false clean this module
        // exists to prevent; the reachability test in tests/shacl_test.rs is
        // where it should fail.
        //
        // A shapes graph that declared shapes we could not discover must not be
        // reported as a pass. `shapes.is_empty()` used to fall through to
        // `conforms: violations.is_empty()`, which is `true` for an empty run.
        let declared_any_shape = query_solutions(
            &shapes_store,
            r#"PREFIX sh: <http://www.w3.org/ns/shacl#>
               SELECT ?s WHERE { ?s a sh:NodeShape . }"#,
        )
        .map(|r| !r.is_empty())
        .unwrap_or(false);
        // Counted over targets, not over class-targeted shapes. While
        // `sh:targetClass` was the only form that selected anything, a shapes
        // graph declaring a NodeShape and yielding no class target had selected
        // nothing, and that is what this measured. It no longer follows: such a
        // graph may target by node, by subjects-of or by objects-of and select
        // plenty. Left on `shapes`, the guard suppressed the verdict of every
        // run whose targets were all explicit, however many nodes they checked.
        let nothing_matched = (!targets.is_empty() && focus_nodes_total == 0)
            || (targets.is_empty() && declared_any_shape);

        // Deliberately NOT deduplicated in the report, and this was measured
        // before it was decided. Validation itself is no longer per
        // declaration: the evaluation loop unions a shape's target
        // declarations into one focus pattern (`union_target_pattern` below)
        // and checks each focus node once, so `violation_count` does not
        // duplicate a result. `focus_nodes` is still the sum of the
        // per-declaration rows in `focus_nodes_by_target`, so it counts a node
        // selected by two declarations twice. Collapsing identical results
        // looked like the fix and is not: SHACL 5.3 emits one result per
        // SPARQL solution, so a
        // constraint returning several solutions for one focus node produces
        // several results that are identical wherever the extra solution binds
        // nothing this report carries. On the 39-shape corpus from issue #132
        // both engines return 249 results over 245 distinct (focus node,
        // shape) pairs, and deduplicating took this engine to 245 and broke an
        // exact agreement.
        //
        // That corpus once justified the stronger claim that "pyshacl emits
        // those too", and it does NOT hold in general. Measured on 17
        // September 2026 over the six triples in
        // tests/fixtures/shacl-sparql/: rdflib and this engine both return
        // FOUR solutions for the constraint query, and pySHACL 0.40.1 emits
        // TWO validation results from them while this engine emits four. The
        // collapsing is in pySHACL's SHACL layer rather than in its SPARQL
        // engine, so on identical solutions the two do not agree and this
        // engine is the one following SHACL 5.3. The decision below is
        // unchanged and one of its old reasons was wrong.
        // tests/shacl_sparql_multiplicity_test.rs pins it.
        //
        // `union_target_pattern` is the fix for the double-checked node, and it
        // lives in the evaluation loop rather than in the report. `focus_nodes`
        // keeps its documented per-declaration sum, because a wrong count there
        // is cheaper than a validator that drops results the specification says
        // to emit.
        let mut report = serde_json::json!({
            "violation_count": violations.len(),
            "violations": violations,
            "focus_nodes": focus_nodes_total,
            // The sum above, un-summed. See where it is built.
            "focus_nodes_by_target": focus_by_target,
            "unmatched_shapes": unmatched,
            // A verdict that does not say what it selected over cannot be
            // replayed or compared against the next one. This used to be the
            // bare string `all_graphs`, placed before temporal scoping arrived
            // so the key would not appear for the first time on the run where
            // it mattered. It now carries the manifest, and the run it
            // mattered on is here: two runs of the same shapes over the same
            // store CAN differ, and the report says which graphs each read.
            "scope": manifest.to_json(),
        });
        if manifest.graphs.as_ref().is_some_and(Vec::is_empty) {
            // A snapshot that selected no graph at all. Reporting `conforms:
            // true` here would be the same class of non-answer as a shapes
            // graph that targeted absent classes, and it reuses the same
            // three-valued verdict with its own reason: the data was not
            // examined and found clean, there was no data in scope to examine.
            report["conforms"] = serde_json::Value::Null;
            report["warning"] = serde_json::Value::String(
                "no graphs in scope at that instant, so nothing was validated and conformance is \
                 undetermined. See scope."
                    .to_string(),
            );
            if !skipped.is_empty() {
                report["skipped_constraints"] = serde_json::Value::Array(skipped);
            }
            return Ok(ShaclReport { report });
        }
        if nothing_matched && skipped.is_empty() {
            // Every shape targeted a class with no instances in the data, so
            // nothing was checked. Reporting `conforms: true` here would be the
            // same lie as reporting it for a constraint that never ran.
            report["conforms"] = serde_json::Value::Null;
            report["warning"] = serde_json::Value::String(format!(
                "no focus nodes matched: all {} target(s) selected nothing in the data, so conformance is undetermined. See unmatched_shapes.",
                targets.len()
            ));
        } else if skipped.is_empty() {
            report["conforms"] = serde_json::Value::Bool(violations.is_empty());
        } else {
            // Some constraints in this shapes graph were not evaluated, so no
            // conformance verdict can honestly be given. Null rather than true.
            report["conforms"] = serde_json::Value::Null;
            report["warning"] = serde_json::Value::String(format!(
                "{} constraint(s) were not evaluated, so conformance is undetermined. See skipped_constraints.",
                skipped.len()
            ));
            report["skipped_constraints"] = serde_json::Value::Array(skipped);
        }
        // A scope that was cut short is a WRONG set of graphs, not a short
        // one, so it overrides whatever verdict the branches above reached
        // rather than sitting quietly inside `scope`.
        if let Some(w) = &manifest.warning {
            report["warning"] = serde_json::Value::String(match report["warning"].as_str() {
                Some(existing) => format!("{w} {existing}"),
                None => w.clone(),
            });
        }

        Ok(ShaclReport { report })
    }

    /// Structural dry-run check on proposed SHACL shapes.
    ///
    /// Verifies that the shapes parse as Turtle and that every IRI they reference
    /// (`sh:targetClass`, `sh:path`, `sh:class`) actually exists in the loaded
    /// ontology, plus a lightweight XSD-prefix check on `sh:datatype`, and that
    /// every count and length bound (`sh:minCount`, `sh:maxCount`, the qualified
    /// pair, `sh:minLength`, `sh:maxLength`) is a non-negative `xsd:integer`
    /// literal (`kind: "ill_formed_literal"`, with the reason). Does NOT
    /// validate data against the shapes — that's `validate`. This is the primitive
    /// the orchestrating LLM needs to iterate on proposed SHACL before applying.
    ///
    /// Output is a JSON report with `ok` (true if no structural issues), `parses`,
    /// `shape_count`, and an `issues` array describing each missing reference.
    pub fn check_shapes(graph: &Arc<GraphStore>, shapes_ttl: &str) -> anyhow::Result<String> {
        // 1. Parse the proposed shapes into a temporary Oxigraph store.
        let shapes_store = Store::new()?;
        let reader = Cursor::new(shapes_ttl.as_bytes());
        let parser = RdfParser::from_format(RdfFormat::Turtle).for_reader(reader);
        for quad in parser {
            match quad {
                Ok(q) => shapes_store.insert(&q)?,
                Err(e) => {
                    return Ok(serde_json::json!({
                        "ok": false,
                        "parses": false,
                        "parse_error": format!("{}", e),
                        "issues": [],
                        "issue_count": 0,
                        "shape_count": 0,
                    })
                    .to_string());
                }
            };
        }

        // 2. Walk every NodeShape and collect its referenced IRIs (target_class +
        //    per-property path + optional class constraint + datatype).
        let shapes = query_solutions(
            &shapes_store,
            r#"
            PREFIX sh: <http://www.w3.org/ns/shacl#>
            SELECT ?shape ?targetClass WHERE {
                ?shape a sh:NodeShape ;
                       sh:targetClass ?targetClass .
            }
            "#,
        )?;

        let mut issues: Vec<serde_json::Value> = Vec::new();
        let mut shape_reports: Vec<serde_json::Value> = Vec::new();

        for shape in &shapes {
            let shape_iri = match shape.get("shape") {
                Some(s) => s.clone(),
                None => continue,
            };
            let Ok(shape_node) = shape_iri.parse::<Term>() else {
                continue;
            };
            let target_class = match shape.get("targetClass") {
                Some(tc) => strip_angle_brackets(tc),
                None => continue,
            };

            let target_class_exists = class_exists(graph, &target_class)?;
            if !target_class_exists {
                issues.push(serde_json::json!({
                    "shape": strip_angle_brackets(&shape_iri),
                    "kind": "missing_target_class",
                    "value": target_class,
                    "message": format!(
                        "sh:targetClass <{}> is not declared as owl:Class or rdfs:Class in the loaded ontology",
                        target_class
                    ),
                }));
            }

            let props = query_solutions_bound(
                &shapes_store,
                &format!(
                    r#"
                    PREFIX sh: <http://www.w3.org/ns/shacl#>
                    SELECT ?shape ?prop ?path ?class ?datatype WHERE {{
{}
                        ?prop sh:path ?path .
                        OPTIONAL {{ ?prop sh:class ?class }}
                        OPTIONAL {{ ?prop sh:datatype ?datatype }}
                    }}
                    "#,
                    PROPERTY_SHAPES_OF
                ),
                "shape",
                &shape_node,
            )?;

            let mut prop_reports: Vec<serde_json::Value> = Vec::new();
            for prop in &props {
                let path = match prop.get("path") {
                    Some(p) => strip_angle_brackets(p),
                    None => continue,
                };
                let path_exists = property_exists(graph, &path)?;
                if !path_exists {
                    issues.push(serde_json::json!({
                        "shape": strip_angle_brackets(&shape_iri),
                        "kind": "missing_path",
                        "value": path.clone(),
                        "message": format!(
                            "sh:path <{}> is not declared as a property (owl:ObjectProperty, owl:DatatypeProperty, or rdf:Property) in the loaded ontology",
                            path
                        ),
                    }));
                }

                let class_constraint = prop.get("class").map(|c| strip_angle_brackets(c));
                let class_exists_value = match &class_constraint {
                    Some(iri) => {
                        let exists = class_exists(graph, iri)?;
                        if !exists {
                            issues.push(serde_json::json!({
                                "shape": strip_angle_brackets(&shape_iri),
                                "kind": "missing_class_constraint",
                                "value": iri.clone(),
                                "message": format!(
                                    "sh:class <{}> is not declared as owl:Class or rdfs:Class in the loaded ontology",
                                    iri
                                ),
                            }));
                        }
                        Some(exists)
                    }
                    None => None,
                };

                let datatype = prop.get("datatype").map(|d| strip_angle_brackets(d));
                let datatype_ok = datatype.as_deref().map(is_recognised_xsd_datatype);
                if let (Some(dt), Some(false)) = (datatype.as_deref(), datatype_ok) {
                    let dt_owned: String = dt.to_owned();
                    issues.push(serde_json::json!({
                        "shape": strip_angle_brackets(&shape_iri),
                        "kind": "unrecognised_datatype",
                        "value": dt_owned,
                        "message": format!(
                            "sh:datatype <{}> does not look like an XSD datatype IRI (expected something starting with http://www.w3.org/2001/XMLSchema#)",
                            dt
                        ),
                    }));
                }

                prop_reports.push(serde_json::json!({
                    "path": path,
                    "path_exists": path_exists,
                    "class_constraint": class_constraint,
                    "class_constraint_exists": class_exists_value,
                    "datatype": datatype,
                    "datatype_recognised": datatype_ok,
                }));
            }

            shape_reports.push(serde_json::json!({
                "shape_iri": strip_angle_brackets(&shape_iri),
                "target_class": target_class,
                "target_class_exists": target_class_exists,
                "property_constraints": prop_reports,
            }));
        }

        // 3. Count and length literals, over every subject in the shapes graph
        //    rather than only the shapes walked above, because a malformed
        //    bound on a shape with no sh:targetClass is just as silent. The
        //    validator skips such a bound and nulls its verdict (#321); this is
        //    where the author learns which literal and why before running it.
        issues.extend(ill_formed_bounds(&shapes_store)?);

        let ok = issues.is_empty();
        Ok(serde_json::json!({
            "ok": ok,
            "parses": true,
            "shape_count": shape_reports.len(),
            "issue_count": issues.len(),
            "issues": issues,
            "shapes": shape_reports,
        })
        .to_string())
    }
}

/// Every count or length bound in a shapes graph that `count_literal`
/// rejects, as `check_shapes` issues. Also the verified path's pre-check: see
/// `shacl_verified::validate_verified`.
pub(crate) fn ill_formed_bounds(shapes_store: &Store) -> anyhow::Result<Vec<serde_json::Value>> {
    let rows = query_solutions(
        shapes_store,
        r#"
        PREFIX sh: <http://www.w3.org/ns/shacl#>
        SELECT ?s ?p ?o WHERE {
            ?s ?p ?o .
            FILTER(?p IN (sh:minCount, sh:maxCount, sh:qualifiedMinCount,
                          sh:qualifiedMaxCount, sh:minLength, sh:maxLength))
        }
        "#,
    )?;
    let mut issues = Vec::new();
    for row in &rows {
        let (Some(subject), Some(pred), Some(obj)) = (row.get("s"), row.get("p"), row.get("o")) else {
            continue;
        };
        if let Err(reason) = count_literal(obj) {
            let constraint = format!("sh:{}", short_sh(pred));
            issues.push(serde_json::json!({
                "shape": strip_angle_brackets(subject),
                "kind": "ill_formed_literal",
                "constraint": constraint,
                "value": obj.trim(),
                "message": format!("{constraint} {}: {reason}", obj.trim()),
            }));
        }
    }
    Ok(issues)
}

/// Run a SPARQL SELECT against a temporary shapes `Store` and return results
/// as a vec of maps (variable name -> string value).
/// Matches the property shapes of `?shape`: the ones hanging under
/// `sh:property`, and the shape ITSELF when it carries `sh:path`.
///
/// A shape can be its own property shape. `ex:R a sh:PropertyShape ;
/// sh:targetNode ex:a ; sh:path ex:name ; sh:minCount 1` is a complete, legal
/// shapes graph, and it is what the W3C suite's `core/path` tests are built
/// from. Every discovery query here looked only under `sh:property`, so such a
/// shape was selected as a target, contributed its focus node to the count, and
/// then had every one of its constraints dropped: `conforms: true`, no
/// violations, nothing in `skipped_constraints`, nothing in `unmatched_shapes`.
/// A false clean, and the module's own documentation had flagged it as the one
/// open case of exactly the failure this file exists to prevent. Twelve tests in
/// the W3C suite turn on it.
const PROPERTY_SHAPES_OF: &str = r#"
                        { ?shape sh:property ?prop . }
                        UNION
                        { ?shape sh:path ?_selfPath . BIND(?shape AS ?prop) }"#;

/// A SHACL property path resolved from the shapes graph into the two forms the
/// validator needs: the SPARQL 1.1 property path that the data queries execute,
/// and the display form a validation result reports as its `sh:resultPath`.
///
/// One tree, two renderers, because the two grammars group differently. In
/// SPARQL, `^`, `*`, `+` and `?` bind tighter than `/`, which binds tighter
/// than `|`, so a form correct at the top level stops meaning the same thing
/// as an operand. In the report, the W3C suite compares the path structurally,
/// and its canonical rendering always parenthesises a sequence, an alternative
/// and a repetition operand; a report that dropped those parentheses would
/// describe the right path and still fail the comparison. Encoding the tree
/// once and rendering twice keeps those two rules from drifting apart.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ShaclPath {
    Predicate(String),
    Inverse(Box<ShaclPath>),
    Sequence(Vec<ShaclPath>),
    Alternative(Vec<ShaclPath>),
    ZeroOrMore(Box<ShaclPath>),
    OneOrMore(Box<ShaclPath>),
    ZeroOrOne(Box<ShaclPath>),
}

impl ShaclPath {
    /// The SPARQL 1.1 property-path expression, IRIs in angle brackets.
    fn sparql(&self) -> String {
        match self {
            Self::Predicate(iri) => format!("<{iri}>"),
            Self::Inverse(inner) => match &**inner {
                // `^` takes a PathElt, so an operand that is itself a
                // compound path is parenthesised. Without this a double
                // inverse rendered as `^^<p>`, which is not legal SPARQL:
                // the two operators run together and the parser rejects the
                // query instead of validating the shape.
                Self::Predicate(_) => format!("^{}", inner.sparql()),
                _ => format!("^({})", inner.sparql()),
            },
            Self::Sequence(parts) => parts
                .iter()
                .map(|p| match p {
                    // `/` binds tighter than `|`, so an alternative used as a
                    // sequence step is the one member that needs parentheses.
                    Self::Alternative(_) => format!("({})", p.sparql()),
                    _ => p.sparql(),
                })
                .collect::<Vec<_>>()
                .join("/"),
            Self::Alternative(parts) => {
                parts.iter().map(Self::sparql).collect::<Vec<_>>().join("|")
            }
            Self::ZeroOrMore(inner) => format!("{}*", postfix_operand(inner)),
            Self::OneOrMore(inner) => format!("{}+", postfix_operand(inner)),
            Self::ZeroOrOne(inner) => format!("{}?", postfix_operand(inner)),
        }
    }

    /// The display form used in `path` and `sh:resultPath`, matching the
    /// canonical structural rendering the W3C harness compares against: a bare
    /// IRI for a predicate, `^PATH` for an inverse, and parentheses around a
    /// sequence, an alternative and every repetition operand.
    fn display(&self) -> String {
        match self {
            Self::Predicate(iri) => iri.clone(),
            Self::Inverse(inner) => format!("^{}", inner.display()),
            Self::Sequence(parts) => format!(
                "({})",
                parts
                    .iter()
                    .map(Self::display)
                    .collect::<Vec<_>>()
                    .join("/")
            ),
            Self::Alternative(parts) => format!(
                "({})",
                parts
                    .iter()
                    .map(Self::display)
                    .collect::<Vec<_>>()
                    .join("|")
            ),
            Self::ZeroOrMore(inner) => format!("({})*", inner.display()),
            Self::OneOrMore(inner) => format!("({})+", inner.display()),
            Self::ZeroOrOne(inner) => format!("({})?", inner.display()),
        }
    }

    /// The same tree as JSON, for the RDF report writer. The report has to
    /// write the path as SHACL's blank-node structure, not as the display
    /// string: a sequence is an `rdf:List`, a repetition is a blank node
    /// carrying one path-form predicate. The display form cannot be parsed
    /// back unambiguously because it strips the angle brackets that tell an
    /// IRI from the operators around it, so the tree travels beside it.
    fn rdf_json(&self) -> serde_json::Value {
        match self {
            Self::Predicate(iri) => serde_json::json!({ "predicate": iri }),
            Self::Inverse(inner) => serde_json::json!({ "inverse": inner.rdf_json() }),
            Self::Sequence(parts) => serde_json::json!({
                "sequence": parts.iter().map(Self::rdf_json).collect::<Vec<_>>()
            }),
            Self::Alternative(parts) => serde_json::json!({
                "alternative": parts.iter().map(Self::rdf_json).collect::<Vec<_>>()
            }),
            Self::ZeroOrMore(inner) => serde_json::json!({ "zeroOrMore": inner.rdf_json() }),
            Self::OneOrMore(inner) => serde_json::json!({ "oneOrMore": inner.rdf_json() }),
            Self::ZeroOrOne(inner) => serde_json::json!({ "zeroOrOne": inner.rdf_json() }),
        }
    }
}

/// The operand of a postfix `*`, `+` or `?`. `a/b*` is `a/(b*)` and `^a*` is
/// `^(a*)` in the SPARQL grammar, so only a plain predicate can go bare.
fn postfix_operand(inner: &ShaclPath) -> String {
    match inner {
        ShaclPath::Predicate(_) => inner.sparql(),
        _ => format!("({})", inner.sparql()),
    }
}

/// How deep a path may nest before it is refused rather than followed.
///
/// The SHACL grammar makes a path a finite tree, but the shapes graph need not
/// contain one: an `rdf:List` may point back at itself and a path node may name
/// itself as its own operand. The bound keeps a malformed shapes graph a
/// reported skip instead of a validator that never returns.
const PATH_DEPTH_LIMIT: usize = 64;

const RDF_NIL: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#nil";

/// Walks a SHACL path node in the shapes graph and builds its [`ShaclPath`].
///
/// Resolution is BY PREDICATE, not by node kind. A path expression is usually
/// a blank node, and reading only blank nodes as paths was itself a defect: a
/// named IRI carrying `sh:zeroOrMorePath` used to be read as a plain predicate
/// (#205), so the validator followed an edge named after the path node and
/// never the path. The one exception is deliberate: a node that is the head of
/// an `rdf:List` is a sequence path whatever else it carries, because that is
/// what the W3C `strange` cases write (a sequence node that also carries
/// `sh:inversePath`) and what the suite expects the sequence to mean.
struct PathResolver<'a> {
    store: &'a Store,
    /// Nodes on the branch currently being resolved. Pushed before a node's
    /// operand is resolved and popped after, so a node met twice here is a
    /// cycle and not a path that happens to reuse a predicate.
    branch: Vec<String>,
}

impl<'a> PathResolver<'a> {
    fn new(store: &'a Store) -> Self {
        Self {
            store,
            branch: Vec::new(),
        }
    }

    fn resolve(&mut self, term: &str) -> anyhow::Result<ShaclPath> {
        let node = strip_angle_brackets(term);
        if self.branch.len() >= PATH_DEPTH_LIMIT {
            anyhow::bail!("it nests deeper than {PATH_DEPTH_LIMIT} levels");
        }
        if self.branch.iter().any(|seen| seen == &node) {
            anyhow::bail!("path node <{node}> refers to itself");
        }
        self.branch.push(node.clone());
        let resolved = self.resolve_node(&node);
        self.branch.pop();
        resolved
    }

    fn resolve_node(&mut self, node: &str) -> anyhow::Result<ShaclPath> {
        let subject = path_term(node)?;
        let rows = query_solutions_bound(
            self.store,
            r#"
            PREFIX sh: <http://www.w3.org/ns/shacl#>
            PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
            SELECT ?node ?inverse ?alternative ?zeroOrMore ?oneOrMore ?zeroOrOne ?first WHERE {
                OPTIONAL { ?node sh:inversePath ?inverse }
                OPTIONAL { ?node sh:alternativePath ?alternative }
                OPTIONAL { ?node sh:zeroOrMorePath ?zeroOrMore }
                OPTIONAL { ?node sh:oneOrMorePath ?oneOrMore }
                OPTIONAL { ?node sh:zeroOrOnePath ?zeroOrOne }
                OPTIONAL { ?node rdf:first ?first }
            }
            "#,
            "node",
            &subject,
        )
        .map_err(|e| {
            anyhow::anyhow!("the shapes graph could not be read for path node <{node}>: {e}")
        })?;
        let row = rows.first().ok_or_else(|| {
            anyhow::anyhow!("path node <{node}> has no RDF term in the shapes graph")
        })?;

        // A node may carry more than one value for one form, and the query
        // returns one row per value. Looking only at the first row would pick
        // an operand at whatever order the store returned, validate against
        // half the declared path, and still report a clean verdict; the
        // duplicate form is refused before any operand is used, including
        // before a list head is allowed to win.
        let form_vars: [(&str, &str); 5] = [
            ("sh:inversePath", "inverse"),
            ("sh:alternativePath", "alternative"),
            ("sh:zeroOrMorePath", "zeroOrMore"),
            ("sh:oneOrMorePath", "oneOrMore"),
            ("sh:zeroOrOnePath", "zeroOrOne"),
        ];
        let mut forms: Vec<(&str, String)> = Vec::new();
        for (name, var) in form_vars {
            let mut values: Vec<String> = rows
                .iter()
                .filter_map(|row| row.get(var).cloned())
                .collect();
            values.sort();
            values.dedup();
            if values.len() > 1 {
                anyhow::bail!(
                    "path node <{node}> carries more than one {name} value ({})",
                    values.join(", ")
                );
            }
            if let Some(value) = values.into_iter().next() {
                forms.push((name, value));
            }
        }
        // A sequence path is an rdf:List on a blank node. An IRI path term
        // with no path-form predicate is a predicate path (SHACL 2.3.1.1),
        // so rdf:first/rdf:rest triples on it are not a path the shape
        // wrote; a named node carrying a form predicate is still
        // resolved by that predicate (#205). A blank list head wins over one
        // such predicate: `path-strange-001` and `-002` carry sh:inversePath
        // alongside rdf:first/rdf:rest and the suite expects the sequence.
        if node.starts_with("_:") && row.contains_key("first") {
            let head = path_term(node)?;
            return self.read_list(&head).map(ShaclPath::Sequence);
        }
        if forms.len() > 1 {
            let names: Vec<&str> = forms.iter().map(|(name, _)| *name).collect();
            anyhow::bail!(
                "path node <{node}> carries more than one path-form predicate ({})",
                names.join(", ")
            );
        }
        let Some((form, operand)) = forms.first() else {
            // A named IRI with no expression is a predicate path, which is
            // the direct-IRI case. A blank node with no expression names no
            // edge at all: `<_b0>` is not a legal SPARQL IRI, so refusing is
            // the only answer that does not invent a predicate.
            if node.starts_with("_:") {
                anyhow::bail!("path node <{node}> is a blank node with no path expression");
            }
            return Ok(ShaclPath::Predicate(node.to_string()));
        };
        let operand = strip_angle_brackets(operand);
        match *form {
            "sh:inversePath" => Ok(ShaclPath::Inverse(Box::new(self.resolve(&operand)?))),
            "sh:alternativePath" => {
                let head = path_term(&operand)?;
                self.read_list(&head).map(ShaclPath::Alternative)
            }
            "sh:zeroOrMorePath" => Ok(ShaclPath::ZeroOrMore(Box::new(self.resolve(&operand)?))),
            "sh:oneOrMorePath" => Ok(ShaclPath::OneOrMore(Box::new(self.resolve(&operand)?))),
            "sh:zeroOrOnePath" => Ok(ShaclPath::ZeroOrOne(Box::new(self.resolve(&operand)?))),
            form => Err(anyhow::anyhow!("internal error: unhandled path form {form}")),
        }
    }

    /// Reads a well-formed `rdf:List` of paths, resolving each member.
    ///
    /// The visited set is what turns a list whose `rdf:rest` reaches back into
    /// itself into a named refusal, instead of a walk that never reaches
    /// `rdf:nil`. A list with a missing `rdf:rest`, or one that does not end
    /// in `rdf:nil`, is refused for the same reason: half a sequence is not
    /// the sequence the shape wrote, and evaluating it would answer a
    /// different question.
    fn read_list(&mut self, head: &Term) -> anyhow::Result<Vec<ShaclPath>> {
        let mut items = Vec::new();
        let mut visited = HashSet::new();
        let mut current = head.clone();
        loop {
            let key = current.to_string();
            if !visited.insert(key.clone()) {
                anyhow::bail!(
                    "sequence path list at <{key}> is cyclic (rdf:rest reaches itself)"
                );
            }
            let rows = query_solutions_bound(
                self.store,
                r#"
                PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
                SELECT ?node ?first ?rest WHERE {
                    ?node rdf:first ?first .
                    ?node rdf:rest ?rest .
                }
                "#,
                "node",
                &current,
            )
            .map_err(|e| {
                anyhow::anyhow!("the shapes graph could not be read for list node <{key}>: {e}")
            })?;
            let row = match rows.as_slice() {
                [row] => row,
                [] => {
                    anyhow::bail!(
                        "sequence path list at <{key}> has no rdf:first and rdf:rest"
                    );
                }
                _ => {
                    anyhow::bail!(
                        "sequence path list at <{key}> has more than one rdf:first or rdf:rest"
                    );
                }
            };
            let first = row.get("first").ok_or_else(|| {
                anyhow::anyhow!("sequence path list at <{key}> has no rdf:first")
            })?;
            items.push(self.resolve(first)?);
            let rest = row.get("rest").ok_or_else(|| {
                anyhow::anyhow!("sequence path list at <{key}> has no rdf:rest")
            })?;
            let rest = strip_angle_brackets(rest);
            if rest == RDF_NIL {
                break;
            }
            current = path_term(&rest)?;
        }
        if items.is_empty() {
            anyhow::bail!("sequence path list is empty");
        }
        Ok(items)
    }
}

/// The RDF term naming a path or list node, so it can be bound to a variable
/// instead of spliced into a query: a blank-node label in query text is a
/// non-distinguished variable, which is the ambiguity [`query_solutions_bound`]
/// exists to avoid.
fn path_term(node: &str) -> anyhow::Result<Term> {
    let text = if node.starts_with("_:") {
        node.to_string()
    } else {
        format!("<{node}>")
    };
    text.parse::<Term>()
        .map_err(|e| anyhow::anyhow!("path node <{node}> is not a valid RDF term: {e}"))
}


/// Run a query against the shapes graph with `var` pre-bound to `term`.
///
/// The shape being examined used to be spliced into the query text. For an
/// IRI that is harmless; for a shape written `[] a sh:NodeShape` the printed
/// term is `_:label`, and a blank node label in a SPARQL query body is a
/// NON-DISTINGUISHED VARIABLE, not a reference to that node. `_:b0 sh:property
/// ?prop` therefore means "anything that has a property shape", so every blank
/// node shape in a file collected every property shape in that file and
/// applied all of them to its own targets. Two `[] a sh:NodeShape` blocks with
/// disjoint targets reported conforming data as non-conforming.
///
/// Substitution binds a term, and a blank node is a term. This is the same
/// mechanism `$this` pre-binding uses for focus nodes, applied to the other
/// place this validator was splicing terms into query text.
fn query_solutions_bound(
    store: &Store,
    query: &str,
    var: &str,
    term: &Term,
) -> anyhow::Result<Vec<HashMap<String, String>>> {
    let prepared = SparqlEvaluator::new()
        .parse_query(query)?
        .substitute_variable(Variable::new(var)?, term.clone());
    match prepared.on_store(store).execute()? {
        QueryResults::Solutions(solutions) => {
            let vars: Vec<String> = solutions
                .variables()
                .iter()
                .map(|v| v.as_str().to_string())
                .collect();
            let mut rows = Vec::new();
            for solution in solutions {
                let solution = solution?;
                let mut row = HashMap::new();
                for v in &vars {
                    if let Some(t) = solution.get(v.as_str()) {
                        row.insert(v.clone(), t.to_string());
                    }
                }
                rows.push(row);
            }
            Ok(rows)
        }
        _ => Ok(Vec::new()),
    }
}

fn query_solutions(
    store: &Store,
    query: &str,
) -> anyhow::Result<Vec<HashMap<String, String>>> {
    match SparqlEvaluator::new()
        .parse_query(query)?
        .on_store(store)
        .execute()?
    {
        QueryResults::Solutions(solutions) => {
            let vars: Vec<String> = solutions
                .variables()
                .iter()
                .map(|v| v.as_str().to_string())
                .collect();
            let mut rows = Vec::new();
            for solution in solutions {
                let solution = solution?;
                let mut row = HashMap::new();
                for var in &vars {
                    if let Some(term) = solution.get(var.as_str()) {
                        row.insert(var.clone(), term.to_string());
                    }
                }
                rows.push(row);
            }
            Ok(rows)
        }
        _ => Ok(Vec::new()),
    }
}

/// Run a SPARQL SELECT ?shape against the main `GraphStore` and return results
/// as a vec of maps, using the existing `sparql_select` JSON output.
///
/// Every data-side query in this module runs over the scope the run was given.
/// It used to run over the store's default graph alone, which made the verdict
/// depend on the serialisation the data arrived in: an ontology and its
/// instances loaded from Turtle validated, and the identical triples loaded
/// from TriG selected no focus nodes at all and came back as
/// `nothing_matched` with a null verdict. That is the right answer to a
/// question nobody asked, and it is why the defect never arrived as a bug
/// report.
///
/// Reading every graph is the only DEFAULT that cannot silently drop data, and
/// it is still the default. Narrowing to a temporal snapshot runs the opposite
/// risk — it can only remove focus nodes, so it can turn a `conforms: false`
/// into a `true` by dropping the data that failed — which is why it sits
/// behind an argument someone passes on purpose and never behind the
/// no-argument path. That argument has now landed (#108), and with it the
/// third case the other two left out: over a store that HAS versions, the
/// no-argument path is refused rather than answered, because reading every
/// version at once is not a safe default either, it is a verdict about a state
/// that held at no instant.
///
/// The graph-scope rule from #108 holds throughout: a declaration is read from
/// every graph because a declaration is context-free (`class_exists`,
/// `property_exists`), and instance data is scoped because it is not.
fn graph_sparql_select(
    graph: &Arc<GraphStore>,
    scope: &ReadScope,
    query: &str,
) -> anyhow::Result<Vec<HashMap<String, String>>> {
    let json_str = graph.sparql_select_scoped(query, scope)?;
    json_select_rows(&json_str)
}

/// The rows of a SELECT's JSON result, as string terms.
fn json_select_rows(json_str: &str) -> anyhow::Result<Vec<HashMap<String, String>>> {
    let parsed: serde_json::Value = serde_json::from_str(json_str)?;
    let mut rows = Vec::new();
    if let Some(results) = parsed["results"].as_array() {
        for result in results {
            if let Some(obj) = result.as_object() {
                let mut row = HashMap::new();
                for (key, val) in obj {
                    if let Some(s) = val.as_str() {
                        row.insert(key.clone(), s.to_string());
                    }
                }
                rows.push(row);
            }
        }
    }
    Ok(rows)
}

/// Build the temporary store a constraint that reads `$shapesGraph` runs on:
/// every quad the scope admits, plus the shapes graph as one named graph.
///
/// Built ONCE per constraint, not once per focus node. The dataset the scope
/// describes is not stored with the quads; it is applied when the query runs,
/// through [`GraphStore::sparql_select_scoped_on`]. The previous version copied
/// the quads and then evaluated with no query dataset at all, so an unguarded
/// pattern read only the copy's default graph and data held in a named graph
/// (a TriG or N-Quads source) became invisible: the constraint answered
/// `conforms: true` over data it had not read (review of PR #4, O2).
fn shapes_dataset(
    graph: &Arc<GraphStore>,
    scope: &ReadScope,
    shapes_store: &Store,
) -> anyhow::Result<Store> {
    let temp = Store::new()?;
    for quad in graph.scoped_quads(scope)? {
        temp.insert(&quad)?;
    }
    let shapes_graph = NamedNode::new(SHAPES_GRAPH_IRI)?;
    for quad in shapes_store.iter() {
        let quad = quad?;
        temp.insert(&Quad::new(
            quad.subject.clone(),
            quad.predicate.clone(),
            quad.object.clone(),
            GraphName::NamedNode(shapes_graph.clone()),
        ))?;
    }
    Ok(temp)
}

/// Run a SELECT that may read `$shapesGraph` over the temporary store, with
/// the scope's dataset plus the shapes graph as an available named graph.
///
/// The shapes graph is added to the AVAILABLE named graphs only, never to the
/// default graph: `GRAPH $shapesGraph` must resolve, and the shapes triples
/// must not leak into an unguarded data pattern.
fn sparql_select_with_shapes(
    graph: &Arc<GraphStore>,
    scope: &ReadScope,
    temp: &Store,
    query: &str,
) -> anyhow::Result<Vec<HashMap<String, String>>> {
    let json_str = graph.sparql_select_scoped_on(temp, query, scope, &[SHAPES_GRAPH_IRI])?;
    json_select_rows(&json_str)
}

/// Check whether `iri` is declared as `owl:Class` or `rdfs:Class` anywhere in
/// the store.
///
/// A declaration is a declaration wherever it lives. The bare pattern only
/// sees the default graph, so an ontology loaded from TriG or N-Quads, whose
/// declarations sit inside a `GRAPH` block, looked undeclared and every
/// shape that referenced it was reported as `missing_target_class` or
/// `missing_class_constraint`. The lookup therefore reads the union of the
/// default graph and every named graph, unconditionally: there is no scope
/// argument and no flag that narrows it back to the default graph.
fn class_exists(graph: &Arc<GraphStore>, iri: &str) -> anyhow::Result<bool> {
    // No scope argument, deliberately, and #108 did not add one: a class
    // declaration is context-free, so "is this IRI declared" has the same
    // answer at every instant, and narrowing it to a snapshot would report a
    // shape as referencing a missing class because the version that declared
    // it is out of scope.
    let query = format!(
        r#"SELECT ?x WHERE {{
            {{ <{iri}> a ?type }}
            UNION
            {{ GRAPH ?g {{ <{iri}> a ?type }} }}
            FILTER(?type = <http://www.w3.org/2002/07/owl#Class>
                || ?type = <http://www.w3.org/2000/01/rdf-schema#Class>)
        }} LIMIT 1"#
    );
    let results = graph_sparql_select(graph, &ReadScope::AllGraphs, &query)?;
    Ok(!results.is_empty())
}

/// Check whether `iri` is declared as an `owl:ObjectProperty`,
/// `owl:DatatypeProperty`, or `rdf:Property` anywhere in the store.
///
/// Same rule as `class_exists`: the union of the default graph and every
/// named graph, unconditionally, so a property declared inside a `GRAPH`
/// block is not reported as `missing_path`.
fn property_exists(graph: &Arc<GraphStore>, iri: &str) -> anyhow::Result<bool> {
    // Whole store, for the reason given on `class_exists`.
    let query = format!(
        r#"SELECT ?x WHERE {{
            {{ <{iri}> a ?type }}
            UNION
            {{ GRAPH ?g {{ <{iri}> a ?type }} }}
            FILTER(?type = <http://www.w3.org/2002/07/owl#ObjectProperty>
                || ?type = <http://www.w3.org/2002/07/owl#DatatypeProperty>
                || ?type = <http://www.w3.org/1999/02/22-rdf-syntax-ns#Property>)
        }} LIMIT 1"#
    );
    let results = graph_sparql_select(graph, &ReadScope::AllGraphs, &query)?;
    Ok(!results.is_empty())
}

/// Quick prefix check for XSD datatypes (the SHACL spec allows others,
/// but the overwhelming majority of real-world `sh:datatype` constraints are XSD).
fn is_recognised_xsd_datatype(iri: &str) -> bool {
    iri.starts_with("http://www.w3.org/2001/XMLSchema#")
}

/// Trim angle brackets from IRI strings like `<http://example.org/foo>`.
/// Count the distinct nodes a `sh:targetClass` shape applies to.
///
/// Used to tell "checked and clean" apart from "checked nothing": a shape whose
/// target class has no instances passes every constraint vacuously.
/// How deep `sh:node` is followed before the compiler gives up.
///
/// A shapes graph may reference itself, directly or around a cycle, and a
/// compiler that follows it has no natural stopping point. Bounding it and
/// reporting the bound is the only honest option: an unbounded compile does not
/// return, and a silent cutoff would produce a filter that checks less than the
/// shape says.
const MAX_NESTED_SHAPE_DEPTH: usize = 5;

/// Compile a node shape into a SPARQL boolean expression that is true when the
/// term bound to `var` conforms to it.
///
/// Returns `None` if any constraint in the shape, or in a shape it references,
/// cannot be compiled. That is deliberately all-or-nothing. A partially compiled
/// nested shape would answer for the constraints it understood and stay silent on
/// the rest, which reads to the caller as conformance with the whole shape: the
/// false clean this validator must not produce. The caller records the whole
/// `sh:node` as unevaluated instead.
///
/// The supported forms are the ones the HealthDCAT-AP shapes use, which is what
/// the health-dataset-catalogue vertical validates against: `sh:minCount` and
/// `sh:maxCount` of 0 or 1, `sh:class`, `sh:datatype`, `sh:nodeKind`,
/// `sh:hasValue`, and `sh:node` for the recursion. A count other than 0 or 1
/// needs an aggregate, which SPARQL will not evaluate inside a FILTER, so it is
/// not compiled rather than approximated.
fn compile_node_shape(
    shapes_store: &Store,
    shape_term: &str,
    var: &str,
    depth: usize,
) -> Option<String> {
    if depth > MAX_NESTED_SHAPE_DEPTH {
        return None;
    }
    let mut clauses: Vec<String> = Vec::new();

    // Constraints asserted on the shape node itself apply to the value node.
    let node_level = query_solutions(
        shapes_store,
        &format!(
            r#"
            PREFIX sh: <http://www.w3.org/ns/shacl#>
            SELECT ?pred ?obj WHERE {{
                {shape_term} ?pred ?obj .
                FILTER(?pred NOT IN (
                    sh:property, sh:name, sh:description, sh:message, sh:severity,
                    sh:order, sh:group, sh:targetClass, sh:targetNode,
                    sh:targetSubjectsOf, sh:targetObjectsOf,
                    <http://www.w3.org/1999/02/22-rdf-syntax-ns#type>,
                    <http://www.w3.org/2000/01/rdf-schema#label>,
                    <http://www.w3.org/2000/01/rdf-schema#comment>
                ))
            }}
            "#
        ),
    )
    .ok()?;
    for row in &node_level {
        let (Some(pred), Some(obj)) = (row.get("pred"), row.get("obj")) else {
            return None;
        };
        let pred = strip_angle_brackets(pred);
        let local = pred.rsplit('#').next().unwrap_or_default();
        match local {
            "class" => clauses.push(format!(
                "EXISTS {{ ?{var} <http://www.w3.org/1999/02/22-rdf-syntax-ns#type>/<http://www.w3.org/2000/01/rdf-schema#subClassOf>* <{}> }}",
                strip_angle_brackets(obj)
            )),
            "datatype" => clauses.push(datatype_conforms(&strip_angle_brackets(obj), var)),
            "nodeKind" => clauses.push(node_kind_test(&strip_angle_brackets(obj), var)?),
            _ => return None,
        }
    }

    // Property shapes. `?prop` is bound rather than spliced, for the same reason
    // it is elsewhere: a property shape is almost always a blank node, and a
    // blank-node label inside a query is a fresh variable, not a reference.
    let props = query_solutions(
        shapes_store,
        &format!(
            r#"
            PREFIX sh: <http://www.w3.org/ns/shacl#>
            SELECT ?prop ?path ?minCount ?maxCount ?class ?datatype ?nodeKind ?hasValue ?node ?other WHERE {{
                {shape_term} sh:property ?prop .
                ?prop sh:path ?path .
                OPTIONAL {{ ?prop sh:minCount ?minCount }}
                OPTIONAL {{ ?prop sh:maxCount ?maxCount }}
                OPTIONAL {{ ?prop sh:class ?class }}
                OPTIONAL {{ ?prop sh:datatype ?datatype }}
                OPTIONAL {{ ?prop sh:nodeKind ?nodeKind }}
                OPTIONAL {{ ?prop sh:hasValue ?hasValue }}
                OPTIONAL {{ ?prop sh:node ?node }}
                OPTIONAL {{
                    ?prop ?other ?_v .
                    FILTER(?other NOT IN (
                        sh:path, sh:minCount, sh:maxCount, sh:class, sh:datatype,
                        sh:nodeKind, sh:hasValue, sh:node,
                        sh:name, sh:description, sh:message, sh:severity,
                        sh:order, sh:group,
                        <http://www.w3.org/1999/02/22-rdf-syntax-ns#type>
                    ))
                }}
            }}
            "#
        ),
    )
    .ok()?;
    for (i, row) in props.iter().enumerate() {
        if row.get("other").is_some() {
            return None;
        }
        let path = strip_angle_brackets(row.get("path")?);
        // A blank-node path is a property-path expression, which this compiler
        // does not read. Not compiled rather than guessed at.
        if !row.get("path")?.trim().starts_with('<') {
            return None;
        }
        let inner = format!("{var}_{depth}_{i}");

        if let Some(min) = row.get("minCount") {
            match strip_quotes(min).parse::<u64>().ok()? {
                0 => {}
                1 => clauses.push(format!("EXISTS {{ ?{var} <{path}> ?{inner} }}")),
                _ => return None,
            }
        }
        if let Some(max) = row.get("maxCount") {
            match strip_quotes(max).parse::<u64>().ok()? {
                0 => clauses.push(format!("NOT EXISTS {{ ?{var} <{path}> ?{inner} }}")),
                1 => clauses.push(format!(
                    "NOT EXISTS {{ ?{var} <{path}> ?{inner}a . ?{var} <{path}> ?{inner}b . FILTER(?{inner}a != ?{inner}b) }}"
                )),
                _ => return None,
            }
        }
        if let Some(hv) = row.get("hasValue") {
            clauses.push(format!("EXISTS {{ ?{var} <{path}> {} }}", hv.trim()));
        }
        // The value-level constraints hold for EVERY value on the path, so each
        // is written as the absence of a counterexample.
        if let Some(c) = row.get("class") {
            clauses.push(format!(
                "NOT EXISTS {{ ?{var} <{path}> ?{inner} . FILTER NOT EXISTS {{ ?{inner} <http://www.w3.org/1999/02/22-rdf-syntax-ns#type>/<http://www.w3.org/2000/01/rdf-schema#subClassOf>* <{}> }} }}",
                strip_angle_brackets(c)
            ));
        }
        if let Some(dt) = row.get("datatype") {
            let dt = strip_angle_brackets(dt);
            clauses.push(format!(
                "NOT EXISTS {{ ?{var} <{path}> ?{inner} . FILTER(!{}) }}",
                datatype_conforms(&dt, &inner)
            ));
        }
        if let Some(nk) = row.get("nodeKind") {
            let test = node_kind_test(&strip_angle_brackets(nk), &inner)?;
            clauses.push(format!(
                "NOT EXISTS {{ ?{var} <{path}> ?{inner} . FILTER(!({test})) }}"
            ));
        }
        if let Some(node) = row.get("node") {
            let nested = compile_node_shape(shapes_store, node.trim(), &inner, depth + 1)?;
            clauses.push(format!(
                "NOT EXISTS {{ ?{var} <{path}> ?{inner} . FILTER(!({nested})) }}"
            ));
        }
    }

    if clauses.is_empty() {
        // Nothing to check. That is only meaningful if the shapes graph actually
        // declares this shape: an empty conjunction is `true`, so a reference to
        // a shape defined in some other file would otherwise be satisfied by
        // every value node, a false clean produced by absence rather than by a
        // wrong answer. The HealthDCAT-AP shapes reference three DCAT-AP shapes
        // that live elsewhere, so this is the ordinary case.
        let declared = query_solutions(
            shapes_store,
            &format!(
                r#"PREFIX sh: <http://www.w3.org/ns/shacl#>
                   ASK_SUBSTITUTE
                   SELECT ?p WHERE {{ {shape_term} a ?type . FILTER(?type IN (sh:NodeShape, sh:PropertyShape)) }}"#
            )
            .replace("ASK_SUBSTITUTE\n                   ", ""),
        )
        .ok()?;
        if declared.is_empty() {
            return None;
        }
        return Some("true".to_string());
    }
    Some(clauses.join(" && "))
}

/// The SPARQL test for one `sh:nodeKind` value, or None for a value this
/// compiler does not know, so an unfamiliar node kind is never treated as passing.
fn node_kind_test(node_kind: &str, var: &str) -> Option<String> {
    Some(match node_kind.rsplit('#').next().unwrap_or_default() {
        "IRI" => format!("isIRI(?{var})"),
        "Literal" => format!("isLiteral(?{var})"),
        "BlankNode" => format!("isBlank(?{var})"),
        "BlankNodeOrIRI" => format!("(isBlank(?{var}) || isIRI(?{var}))"),
        "BlankNodeOrLiteral" => format!("(isBlank(?{var}) || isLiteral(?{var}))"),
        "IRIOrLiteral" => format!("(isIRI(?{var}) || isLiteral(?{var}))"),
        _ => return None,
    })
}

/// The lexical tests `datatype_conforms` adds for the twelve XSD
/// integer-derived datatypes and `xsd:dateTimeStamp`, as regexes already
/// escaped for a SPARQL string literal. Empty for any other datatype.
///
/// Until the oxigraph pin carried the STR and DATATYPE ports (#343), these
/// thirteen were refused outright: the evaluator read `"5"^^xsd:int` as an
/// `xsd:integer` before `DATATYPE()` saw it, so no SPARQL test could tell a
/// conforming value from one of the base type. `DATATYPE()` now answers the
/// datatype as written, and that settles a value of the wrong datatype. It
/// does not settle an ill-typed one, because the evaluator parses every one
/// of the twelve as an unbounded `xsd:integer` and `xsd:dateTimeStamp` as an
/// `xsd:dateTime`: `"300"^^xsd:byte` is a number to it, and nothing checks the
/// range. W3C `core/property/datatype-ill-formed` is exactly that case. So the
/// lexical space is tested here, as `lexical_space_regex` tests the primitive
/// types.
///
/// For a bounded type the regex is the range itself, written digit by digit
/// by [`numerals_up_to`], so `"300"^^xsd:byte` fails it and
/// `"+0127"^^xsd:byte` passes. A regex has no width limit, so the 64-bit
/// bounds of `xsd:long` and `xsd:unsignedLong`, which do not fit the
/// evaluator's integers, are as exact as the 8-bit ones. `"-0"` is a lexical
/// form of zero and so lies in every non-negative type. An `xsd:dateTimeStamp`
/// is an `xsd:dateTime` whose timezone is required, so it takes the dateTime
/// test and one more.
fn derived_lexical_space_regexes(datatype: &str) -> Vec<String> {
    const XSD: &str = "http://www.w3.org/2001/XMLSchema#";
    let Some(local) = datatype.strip_prefix(XSD) else {
        return Vec::new();
    };
    // (the largest value, the magnitude of the smallest) of a bounded type.
    let bounded = |max: &str, min_magnitude: &str| {
        format!(
            "^([+]?0*({})|-0*({}))$",
            numerals_up_to(max),
            numerals_up_to(min_magnitude)
        )
    };
    let re = match local {
        "byte" => bounded("127", "128"),
        "short" => bounded("32767", "32768"),
        "int" => bounded("2147483647", "2147483648"),
        "long" => bounded("9223372036854775807", "9223372036854775808"),
        "unsignedByte" => bounded("255", "0"),
        "unsignedShort" => bounded("65535", "0"),
        "unsignedInt" => bounded("4294967295", "0"),
        "unsignedLong" => bounded("18446744073709551615", "0"),
        "nonNegativeInteger" => "^([+]?[0-9]+|-0+)$".to_string(),
        "positiveInteger" => "^[+]?0*[1-9][0-9]*$".to_string(),
        "nonPositiveInteger" => "^(-[0-9]+|[+]?0+)$".to_string(),
        "negativeInteger" => "^-0*[1-9][0-9]*$".to_string(),
        "dateTimeStamp" => {
            let mut tests: Vec<String> =
                lexical_space_regex(&format!("{XSD}dateTime")).into_iter().collect();
            tests.push("(Z|[+-][0-9]{2}:[0-9]{2})$".to_string());
            return tests;
        }
        _ => return Vec::new(),
    };
    vec![re]
}

/// A regex alternation matching exactly the decimal numerals from 0 to `max`,
/// with no leading zero except in `0` itself. `max` is a numeral of that form.
///
/// A shorter numeral is always smaller, so every length below `max`'s is
/// matched whole. A numeral of `max`'s length is smaller exactly when, at the
/// first digit where the two differ, its digit is the smaller one: one
/// alternative per position, the digits of `max` before it, a smaller digit
/// at it, and any digits after. `max` itself closes the list.
fn numerals_up_to(max: &str) -> String {
    let digits: Vec<u32> = max.chars().filter_map(|c| c.to_digit(10)).collect();
    let n = digits.len();
    let mut alternatives = Vec::new();
    if n > 1 {
        alternatives.push("[0-9]".to_string());
    }
    if n > 2 {
        alternatives.push(format!("[1-9][0-9]{{1,{}}}", n - 2));
    }
    for (i, &d) in digits.iter().enumerate() {
        let lowest = if i == 0 && n > 1 { 1 } else { 0 };
        if d > lowest {
            alternatives.push(format!(
                "{}[{lowest}-{}][0-9]{{{}}}",
                &max[..i],
                d - 1,
                n - i - 1
            ));
        }
    }
    alternatives.push(max.to_string());
    alternatives.join("|")
}

/// The SPARQL pattern selecting the focus nodes of one target, bound to `var`.
///
/// Note for anyone counting over the result: the class selector binds a focus
/// node ONCE PER PATH to the target class, so a node typed two ways under one
/// class is bound twice. Every count taken over this pattern must therefore
/// count DISTINCT value nodes. Counting rows instead inflated maxCount into 258
/// false violations on the investment-fund vertical, which loads a FIBO
/// alignment supplying the extra subclass paths, and would equally have hidden
/// a minCount breach.
///
/// One function, so the two passes that need focus nodes — property constraints
/// and `sh:sparql` constraints — cannot drift apart on what a target means. That
/// drift is not hypothetical: the two passes each had their own copy of the class
/// selector, and a fix to one would silently have left the other behind.
///
/// `sh:targetClass` selects SHACL instances: rdf:type followed by zero or more
/// rdfs:subClassOf steps. The other three forms are explicit, and `sh:targetNode`
/// uses VALUES rather than a triple pattern because it must select its node even
/// when that node appears in no triple.
fn target_pattern(kind: &str, value: &str, var: &str) -> String {
    match kind {
        "class" => format!(
            "?{var} <http://www.w3.org/1999/02/22-rdf-syntax-ns#type>/<http://www.w3.org/2000/01/rdf-schema#subClassOf>* <{value}>"
        ),
        "node" => format!("VALUES ?{var} {{ {value} }}"),
        "subjectsOf" => format!("?{var} {value} ?_target_object"),
        _ => format!("?_target_subject {value} ?{var}"),
    }
}

/// The union of a shape's target patterns, as one graph pattern binding the
/// focus variable.
///
/// SHACL 2.1.3 makes the focus nodes of a shape the union of the nodes its
/// target declarations select. A `UNION` of the declaration patterns is that
/// union with duplicates collapsed (the callers select DISTINCT), which is what
/// keeps a node selected by two declarations from being validated, and so
/// reported, twice.
///
/// Every `sh:targetNode` value goes into ONE `VALUES` block, and the other
/// declarations are combined as a BALANCED union. Written as `{ t1 } UNION
/// { t2 } UNION ...` the union parses left-deep, one level per declaration, and
/// evaluating it recursed that deep: a shape with 1,000 node targets overflowed
/// a 2 MiB stack, the size of a tokio worker's, and took `serve` down with
/// SIGABRT. Nesting now grows with the logarithm of the declarations that are
/// not node targets, and each of those branches is the same pattern as before.
/// `tests/shacl_target_union_scale_test.rs` pins it at 2,000 targets.
fn union_target_pattern(targets: &[(String, String)], var: &str) -> String {
    if targets.is_empty() {
        // Unreachable: a shape reaches the loops above only through a target
        // declaration. Spelled out rather than left as an empty pattern so a
        // future caller that does pass nothing selects nothing instead of
        // failing to parse.
        return "FILTER(false)".to_string();
    }
    let nodes: Vec<&str> = targets
        .iter()
        .filter(|(kind, _)| kind == "node")
        .map(|(_, value)| value.as_str())
        .collect();
    let mut branches: Vec<String> = Vec::new();
    if !nodes.is_empty() {
        branches.push(format!("VALUES ?{var} {{ {} }}", nodes.join(" ")));
    }
    branches.extend(
        targets
            .iter()
            .filter(|(kind, _)| kind != "node")
            .map(|(kind, value)| target_pattern(kind, value, var)),
    );
    balanced_union(&branches)
}

/// `{ a }` for one branch, `{ <left half> UNION <right half> }` for more, so a
/// union of n branches nests about log2(n) deep instead of n.
fn balanced_union(branches: &[String]) -> String {
    match branches {
        [] => "FILTER(false)".to_string(),
        [one] => format!("{{ {one} }}"),
        _ => {
            let (left, right) = branches.split_at(branches.len() / 2);
            format!("{{ {} UNION {} }}", balanced_union(left), balanced_union(right))
        }
    }
}

/// Count the focus nodes a target selects, given the SPARQL pattern that binds
/// `?focus`. Taking the pattern rather than a class is what lets all four target
/// forms share one counter, and keeps `focus_nodes` in the report meaning the
/// same thing whichever form selected them.
fn count_focus_nodes(
    graph: &Arc<GraphStore>,
    scope: &ReadScope,
    focus_pattern: &str,
) -> anyhow::Result<u64> {
    let query = format!(
        r#"SELECT (COUNT(DISTINCT ?focus) AS ?cnt) WHERE {{ {focus_pattern} }}"#
    );
    let rows = graph_sparql_select(graph, scope, &query)?;
    Ok(rows
        .first()
        .and_then(|row| row.get("cnt"))
        .map(|c| strip_quotes(c))
        .and_then(|c| c.parse::<u64>().ok())
        .unwrap_or(0))
}

/// The construct in `query` that SHACL forbids under pre-binding, if any.
///
/// SHACL Appendix A restricts what a `sh:sparql` SELECT may contain, because
/// pre-binding is substitution and substitution is not sound through every
/// SPARQL operator. A conforming processor must REPORT A FAILURE rather than
/// evaluate such a query. This validator substituted unconditionally, so it
/// ran them and returned a confident answer: the same false-clean class as
/// #132, in the same function, and invisible to any proof about this code
/// because the rule lives in the specification rather than in the program.
/// The W3C suite ships five tests (`unsupported-sparql-001` to `-005`) that
/// exist only to check a validator refuses.
///
/// The scan is lexical, and deliberately conservative: it skips string
/// literals, IRIs and comments so that a `MINUS` inside a message cannot
/// trigger it, and where it is unsure it refuses. Refusing is the safe
/// direction here, because a refusal is `conforms: null` with a reason, which
/// no consumer can read as a pass.
///
/// Every pre-bound variable is protected, not just `$this`. A custom
/// component's ASK validator on a node shape is pre-bound to `$this` AND
/// `$value`, and its parameters are pre-bound too, so `BIND (true AS ?value)`
/// is exactly as unsound as a `BIND` to `$this` and must be refused. The
/// reason names the variable it found, because "a forbidden construct" without
/// the name is unactionable.
fn prebinding_violation(query: &str, vars: &[&str]) -> Option<String> {
    // Blank out anything a keyword could hide inside, keeping the length so
    // that word boundaries still line up. Comments, strings and IRI
    // references are recognised by the same `data_token_end` the pre-binding
    // scanner uses. This copy used to take every `<` for the start of an IRI
    // and blank everything up to the next `>`, so after a comparison such as
    // `FILTER (?a < 18)` the rest of the query was invisible here: a MINUS,
    // a sub-SELECT or a `VALUES ?this` that follows was never refused and ran
    // with the VALUES-join meaning instead (review of the #493 stack).
    let mut scrubbed = String::with_capacity(query.len());
    let mut i = 0;
    while i < query.len() {
        if let Some(end) = data_token_end(query, i) {
            for d in query[i..end].chars() {
                scrubbed.push(if d == '\n' { '\n' } else { ' ' });
            }
            i = end;
            continue;
        }
        let c = query[i..].chars().next().expect("i is a char boundary");
        scrubbed.push(c);
        i += c.len_utf8();
    }
    let upper = scrubbed.to_ascii_uppercase();
    let has_word = |w: &str| -> bool {
        let mut from = 0;
        while let Some(i) = upper[from..].find(w) {
            let at = from + i;
            let before_ok = at == 0
                || !upper[..at]
                    .chars()
                    .next_back()
                    .map(|c| c.is_alphanumeric() || c == '_' || c == '?' || c == '$')
                    .unwrap_or(false);
            let after = upper[at + w.len()..].chars().next();
            let after_ok = after.map(|c| !c.is_alphanumeric() && c != '_').unwrap_or(true);
            if before_ok && after_ok {
                return true;
            }
            from = at + w.len();
        }
        false
    };
    if has_word("MINUS") {
        return Some("MINUS".to_string());
    }
    if has_word("SERVICE") {
        return Some("SERVICE".to_string());
    }
    // A VALUES clause or a BIND that touches one of the pre-bound variables.
    // A node-shape ASK validator is pre-bound to `$this` AND `$value`
    // (SHACL-SPARQL 5.2.1), so a `BIND (true AS ?value)` is exactly as
    // forbidden as one to `$this`; the scan names whichever variable it finds.
    let marks_for = |var: &str| [format!("?{var}"), format!("${var}")];
    if let Some(i) = upper.find("VALUES")
        && let Some((head, _)) = upper[i..].split_once('{')
        && let Some(var) = vars.iter().copied().find(|var| {
            marks_for(var)
                .iter()
                .any(|mark| head.contains(&mark.to_ascii_uppercase()))
        })
    {
        return Some(format!("VALUES over the pre-bound variable ?{var}"));
    }
    let mut from = 0;
    while let Some(i) = upper[from..].find(" AS ") {
        let at = from + i + 4;
        let rest = upper[at..].trim_start();
        if let Some(var) = vars.iter().copied().find(|var| {
            marks_for(var)
                .iter()
                .any(|mark| rest.starts_with(&mark.to_ascii_uppercase()))
        }) {
            return Some(format!("BIND or expression assigning to ?{var}"));
        }
        from = at;
    }
    // A sub-SELECT that does not project a pre-bound variable cannot receive
    // the substitution, so the outer binding silently does not reach it.
    if let Some(first) = upper.find("SELECT") {
        let mut from = first + 6;
        while let Some(i) = upper[from..].find("SELECT") {
            let at = from + i;
            let head = match upper[at..].find("WHERE") {
                Some(w) => &upper[at..at + w],
                None => &upper[at..],
            };
            // `SELECT *` used to be accepted here and must not be. A
            // subquery's `*` projects the variables that subquery BINDS, and
            // the pre-bound variable is bound outside it, so the substitution
            // does not reach inward and the inner reference is simply unbound.
            // The W3C suite settles it: `sparql/pre-binding/pre-binding-006`
            // is exactly `{ SELECT * WHERE { FILTER ($this = ...) } }` and its
            // expected result is `sht:Failure`, a refusal rather than a
            // verdict.
            //
            // Accepting it produced a FALSE CLEAN rather than a wrong count.
            // The query found no solution because `$this` was unbound, the run
            // reported `conforms: true` with an empty `skipped_constraints`,
            // and nothing in the report said a constraint had gone
            // unevaluated (#192).
            //
            // It checks the pre-bound variables in order because the other
            // constructs are not the only ones whose reach depends on the
            // substitution: a subquery that projects `?this` but not the
            // parameter `?lang` is just as unsound.
            if let Some(var) = vars.iter().copied().find(|var| {
                let marks = marks_for(var);
                !marks.iter().any(|mark| head.contains(&mark.to_ascii_uppercase()))
            }) {
                return Some(format!(
                    "a sub-SELECT that does not project the pre-bound variable ?{var}, and `SELECT *` does not project it because a subquery's `*` is what that subquery binds"
                ));
            }
            from = at + 6;
        }
    }
    None
}

/// Convert a SHACL property path into the SPARQL algebra's path expression.
///
/// The mapping is structural, not textual: the resolver has already decided
/// which path each node denotes, and rendering it back to a string only to
/// have another parser read it again would be a second, weaker reading of the
/// same thing. Sequence and alternative lists are left-folded in written
/// order, which preserves the association SPARQL gives those operators.
fn shacl_path_expression(path: &ShaclPath) -> PropertyPathExpression {
    fn fold(
        parts: &[ShaclPath],
        combine: fn(
            Box<PropertyPathExpression>,
            Box<PropertyPathExpression>,
        ) -> PropertyPathExpression,
    ) -> PropertyPathExpression {
        let mut iter = parts.iter();
        let first = iter
            .next()
            .expect("the path resolver rejects an empty sequence or alternative list");
        let mut acc = shacl_path_expression(first);
        for part in iter {
            acc = combine(Box::new(acc), Box::new(shacl_path_expression(part)));
        }
        acc
    }

    match path {
        ShaclPath::Predicate(iri) => {
            PropertyPathExpression::NamedNode(NamedNode::new_unchecked(iri.clone()))
        }
        ShaclPath::Inverse(inner) => {
            PropertyPathExpression::Reverse(Box::new(shacl_path_expression(inner)))
        }
        ShaclPath::Sequence(parts) => fold(parts, PropertyPathExpression::Sequence),
        ShaclPath::Alternative(parts) => fold(parts, PropertyPathExpression::Alternative),
        ShaclPath::ZeroOrMore(inner) => {
            PropertyPathExpression::ZeroOrMore(Box::new(shacl_path_expression(inner)))
        }
        ShaclPath::OneOrMore(inner) => {
            PropertyPathExpression::OneOrMore(Box::new(shacl_path_expression(inner)))
        }
        ShaclPath::ZeroOrOne(inner) => {
            PropertyPathExpression::ZeroOrOne(Box::new(shacl_path_expression(inner)))
        }
    }
}

/// Whether a triple pattern has the SHACL `PATH` variable as its predicate.
fn is_path_predicate(triple: &TriplePattern) -> bool {
    matches!(
        &triple.predicate,
        NamedNodePattern::Variable(variable) if variable.as_str() == "PATH"
    )
}

/// One triple of a basic graph pattern as a pattern on its own, with a
/// predicate-position `PATH` turned into the shape's property path.
fn pattern_for_triple(triple: TriplePattern, path: &PropertyPathExpression) -> GraphPattern {
    if is_path_predicate(&triple) {
        GraphPattern::Path {
            subject: triple.subject,
            path: path.clone(),
            object: triple.object,
        }
    } else {
        GraphPattern::Bgp {
            patterns: vec![triple],
        }
    }
}

/// Split a BGP that contains a `PATH` predicate into a left-folded join of
/// single-triple patterns. A BGP without one is left untouched, so the common
/// case keeps a basic graph pattern the optimizer can read as one unit.
fn split_bgp(patterns: Vec<TriplePattern>, path: &PropertyPathExpression) -> (GraphPattern, bool) {
    if !patterns.iter().any(is_path_predicate) {
        return (GraphPattern::Bgp { patterns }, false);
    }
    let mut triples = patterns.into_iter();
    let first = triples
        .next()
        .expect("a non-empty pattern list was checked by any()");
    let mut acc = pattern_for_triple(first, path);
    for triple in triples {
        acc = GraphPattern::Join {
            left: Box::new(acc),
            right: Box::new(pattern_for_triple(triple, path)),
        };
    }
    (acc, true)
}

/// Walk one graph pattern, replacing every predicate-position `PATH` variable
/// with the shape's path. Returns whether anything was replaced.
fn replace_in_pattern(
    pattern: GraphPattern,
    path: &PropertyPathExpression,
) -> (GraphPattern, bool) {
    match pattern {
        GraphPattern::Bgp { patterns } => split_bgp(patterns, path),
        // Already a concrete property path: no predicate variable to replace.
        GraphPattern::Path {
            subject,
            path: expression,
            object,
        } => (
            GraphPattern::Path {
                subject,
                path: expression,
                object,
            },
            false,
        ),
        GraphPattern::Join { left, right } => {
            let (left, left_changed) = replace_in_boxed_pattern(left, path);
            let (right, right_changed) = replace_in_boxed_pattern(right, path);
            (
                GraphPattern::Join { left, right },
                left_changed || right_changed,
            )
        }
        GraphPattern::LeftJoin {
            left,
            right,
            mut expression,
        } => {
            let (left, left_changed) = replace_in_boxed_pattern(left, path);
            let (right, right_changed) = replace_in_boxed_pattern(right, path);
            let expression_changed = expression
                .as_mut()
                .is_some_and(|expression| replace_in_expression(expression, path));
            (
                GraphPattern::LeftJoin {
                    left,
                    right,
                    expression,
                },
                left_changed || right_changed || expression_changed,
            )
        }
        // `Lateral` exists because Oxigraph enables spargebra's `sep-0006`
        // feature; walking it keeps every child pattern reachable.
        GraphPattern::Lateral { left, right } => {
            let (left, left_changed) = replace_in_boxed_pattern(left, path);
            let (right, right_changed) = replace_in_boxed_pattern(right, path);
            (
                GraphPattern::Lateral { left, right },
                left_changed || right_changed,
            )
        }
        GraphPattern::Filter { mut expr, inner } => {
            let expr_changed = replace_in_expression(&mut expr, path);
            let (inner, inner_changed) = replace_in_boxed_pattern(inner, path);
            (
                GraphPattern::Filter { expr, inner },
                expr_changed || inner_changed,
            )
        }
        GraphPattern::Union { left, right } => {
            let (left, left_changed) = replace_in_boxed_pattern(left, path);
            let (right, right_changed) = replace_in_boxed_pattern(right, path);
            (
                GraphPattern::Union { left, right },
                left_changed || right_changed,
            )
        }
        GraphPattern::Graph { name, inner } => {
            let (inner, changed) = replace_in_boxed_pattern(inner, path);
            (GraphPattern::Graph { name, inner }, changed)
        }
        GraphPattern::Extend {
            inner,
            variable,
            mut expression,
        } => {
            let expression_changed = replace_in_expression(&mut expression, path);
            let (inner, inner_changed) = replace_in_boxed_pattern(inner, path);
            (
                GraphPattern::Extend {
                    inner,
                    variable,
                    expression,
                },
                expression_changed || inner_changed,
            )
        }
        GraphPattern::Minus { left, right } => {
            let (left, left_changed) = replace_in_boxed_pattern(left, path);
            let (right, right_changed) = replace_in_boxed_pattern(right, path);
            (
                GraphPattern::Minus { left, right },
                left_changed || right_changed,
            )
        }
        GraphPattern::Values {
            variables,
            bindings,
        } => (
            GraphPattern::Values {
                variables,
                bindings,
            },
            false,
        ),
        GraphPattern::OrderBy {
            inner,
            mut expression,
        } => {
            let (inner, inner_changed) = replace_in_boxed_pattern(inner, path);
            let mut expression_changed = false;
            for order in &mut expression {
                expression_changed |= replace_in_order_expression(order, path);
            }
            (
                GraphPattern::OrderBy { inner, expression },
                inner_changed || expression_changed,
            )
        }
        GraphPattern::Project { inner, variables } => {
            let (inner, changed) = replace_in_boxed_pattern(inner, path);
            (GraphPattern::Project { inner, variables }, changed)
        }
        GraphPattern::Distinct { inner } => {
            let (inner, changed) = replace_in_boxed_pattern(inner, path);
            (GraphPattern::Distinct { inner }, changed)
        }
        GraphPattern::Reduced { inner } => {
            let (inner, changed) = replace_in_boxed_pattern(inner, path);
            (GraphPattern::Reduced { inner }, changed)
        }
        GraphPattern::Slice {
            inner,
            start,
            length,
        } => {
            let (inner, changed) = replace_in_boxed_pattern(inner, path);
            (
                GraphPattern::Slice {
                    inner,
                    start,
                    length,
                },
                changed,
            )
        }
        GraphPattern::Group {
            inner,
            variables,
            mut aggregates,
        } => {
            let (inner, inner_changed) = replace_in_boxed_pattern(inner, path);
            let mut aggregate_changed = false;
            for (_, aggregate) in &mut aggregates {
                aggregate_changed |= replace_in_aggregate(aggregate, path);
            }
            (
                GraphPattern::Group {
                    inner,
                    variables,
                    aggregates,
                },
                inner_changed || aggregate_changed,
            )
        }
        GraphPattern::Service {
            name,
            inner,
            silent,
        } => {
            let (inner, changed) = replace_in_boxed_pattern(inner, path);
            (
                GraphPattern::Service {
                    name,
                    inner,
                    silent,
                },
                changed,
            )
        }
    }
}

/// Boxed wrapper around [`replace_in_pattern`], for the variants that hold a
/// child pattern behind a `Box`. Taking and returning the box keeps the call
/// sites from re-boxing at every variant, which is the storage form the SPARQL
/// algebra itself uses.
#[allow(clippy::boxed_local)]
fn replace_in_boxed_pattern(
    pattern: Box<GraphPattern>,
    path: &PropertyPathExpression,
) -> (Box<GraphPattern>, bool) {
    let (pattern, changed) = replace_in_pattern(*pattern, path);
    (Box::new(pattern), changed)
}

/// In-place wrapper around [`replace_in_pattern`], for a pattern owned by a
/// `Query` or by an `EXISTS` expression.
fn replace_in_pattern_slot(pattern: &mut GraphPattern, path: &PropertyPathExpression) -> bool {
    let current = std::mem::replace(
        pattern,
        GraphPattern::Bgp {
            patterns: Vec::new(),
        },
    );
    let (replacement, changed) = replace_in_pattern(current, path);
    *pattern = replacement;
    changed
}

/// Walk one expression, replacing `PATH` inside any `EXISTS` subquery and in
/// every composite argument. Returns whether anything was replaced.
fn replace_in_expression(expression: &mut Expression, path: &PropertyPathExpression) -> bool {
    match expression {
        Expression::NamedNode(_)
        | Expression::Literal(_)
        | Expression::Variable(_)
        | Expression::Bound(_) => false,
        Expression::Or(left, right)
        | Expression::And(left, right)
        | Expression::Equal(left, right)
        | Expression::SameTerm(left, right)
        | Expression::Greater(left, right)
        | Expression::GreaterOrEqual(left, right)
        | Expression::Less(left, right)
        | Expression::LessOrEqual(left, right)
        | Expression::Add(left, right)
        | Expression::Subtract(left, right)
        | Expression::Multiply(left, right)
        | Expression::Divide(left, right) => {
            let left_changed = replace_in_expression(left, path);
            let right_changed = replace_in_expression(right, path);
            left_changed || right_changed
        }
        Expression::In(expression, items) => {
            let mut changed = replace_in_expression(expression, path);
            for item in items {
                changed |= replace_in_expression(item, path);
            }
            changed
        }
        Expression::UnaryPlus(inner) | Expression::UnaryMinus(inner) | Expression::Not(inner) => {
            replace_in_expression(inner, path)
        }
        Expression::Exists(pattern) => replace_in_pattern_slot(pattern, path),
        Expression::If(condition, then, otherwise) => {
            let condition_changed = replace_in_expression(condition, path);
            let then_changed = replace_in_expression(then, path);
            let otherwise_changed = replace_in_expression(otherwise, path);
            condition_changed || then_changed || otherwise_changed
        }
        Expression::Coalesce(items) => {
            let mut changed = false;
            for item in items {
                changed |= replace_in_expression(item, path);
            }
            changed
        }
        Expression::FunctionCall(_, arguments) => {
            let mut changed = false;
            for argument in arguments {
                changed |= replace_in_expression(argument, path);
            }
            changed
        }
    }
}

/// Walk one `ORDER BY` key. Returns whether anything was replaced.
fn replace_in_order_expression(
    expression: &mut OrderExpression,
    path: &PropertyPathExpression,
) -> bool {
    match expression {
        OrderExpression::Asc(expression) | OrderExpression::Desc(expression) => {
            replace_in_expression(expression, path)
        }
    }
}

/// Walk the expression of an aggregate. Returns whether anything was replaced.
fn replace_in_aggregate(
    aggregate: &mut AggregateExpression,
    path: &PropertyPathExpression,
) -> bool {
    match aggregate {
        AggregateExpression::CountSolutions { .. } => false,
        AggregateExpression::FunctionCall { expr, .. } => replace_in_expression(expr, path),
    }
}

/// Replace the variable `PATH` in a SHACL-SPARQL query with the shape's path.
///
/// SHACL-SPARQL 5.3: for a SPARQL-based constraint on a property shape, "prior
/// to execution substitute the variable PATH where it appears in the predicate
/// position of a triple pattern with a valid SPARQL surface syntax string of
/// the SHACL property path specified via sh:path at the property shape."
/// `$PATH` is the one SHACL variable that is SUBSTITUTED rather than
/// pre-bound (SHACL-SPARQL 5.3.1), so there is no term to bind it to and the
/// query is what changes.
///
/// Left as written, `$PATH` is an ordinary SPARQL variable and `$this $PATH
/// ?value` is a pattern whose predicate is a variable: it matches EVERY
/// predicate of the focus node. That is neither a refusal nor an empty result
/// but a fully bound wrong one, which is why the pre-binding checks cannot
/// catch it — nothing about the query is malformed.
///
/// The query is parsed with the `spargebra` parser this crate already depends
/// on, and the substitution is made on the syntax tree: every triple pattern
/// whose predicate is the variable `PATH` becomes a property-path pattern
/// carrying the shape's path. That is a structural decision, so no token can
/// be mistaken for another: `$PATH` inside a string literal, an IRI or a
/// comment is not a predicate position, and a `<` in a comparison is not the
/// opening of an IRIREF. The shapes graph's prefixes are prepended before the
/// parse because the author's SELECT may use them; when nothing is replaced
/// the input (prefixes included) is returned byte for byte, and the engine
/// runs the author's text as before.
///
/// When a substitution happens the query is serialised from the tree. IRIs are
/// absolute in that form and `$this` may come back as `?this`; SPARQL reads
/// both spellings as the same query, and comments are not part of the tree.
/// If the parser cannot read the query, the text is returned unchanged rather
/// than half-rewritten: an unparseable constraint is reported as skipped by the
/// caller instead of running with a predicate variable that matches every edge.
///
/// LIMITATION: `PATH` is substituted only where REC 5.3 requires it, in a
/// triple pattern's predicate position. A `PATH` variable used anywhere else
/// is left as an ordinary variable, and the inserted path is written from the
/// parsed tree rather than spliced into the author's formatting.
///
/// The serialiser does not write every tree back faithfully: it drops the
/// braces of a nested group on the left of a join, so the group's FILTER or
/// BIND lands in the outer group and the query changes meaning. Running that
/// text answered a different question than the author asked, and a FILTER
/// that moved could turn a violation into a clean result. So when `$PATH`
/// occurs, the query as parsed is serialised and parsed again first, and if
/// that does not give back the same tree the constraint is refused with the
/// reason, `Err`, instead of being run. `tests/shacl_path_roundtrip_guard_test.rs`
/// holds three queries refused this way, each with a control that writes the
/// path out and still runs.
fn substitute_path(query_text: &str, path: &ShaclPath) -> Result<String, String> {
    let Ok(mut query) = SparqlParser::new().parse_query(query_text) else {
        return Ok(query_text.to_string());
    };
    let as_written = query.clone();
    let path_expression = shacl_path_expression(path);
    let changed = match &mut query {
        Query::Select { pattern, .. }
        | Query::Ask { pattern, .. }
        | Query::Describe { pattern, .. } => replace_in_pattern_slot(pattern, &path_expression),
        Query::Construct { pattern, .. } => {
            // A CONSTRUCT template cannot carry a property path in the
            // predicate position, so only its WHERE clause can need this.
            replace_in_pattern_slot(pattern, &path_expression)
        }
    };
    if !changed {
        return Ok(query_text.to_string());
    }
    let round_trip = SparqlParser::new().parse_query(&as_written.to_string());
    if round_trip.as_ref().ok() != Some(&as_written) {
        return Err(
            "SHACL-SPARQL 5.3 substitutes $PATH into the query, and this query does not survive \
             being written back from its syntax tree (a nested group would change scope), so \
             running the substituted text would answer a different question; the constraint \
             is refused rather than evaluated"
                .to_string(),
        );
    }
    Ok(query.to_string())
}

/// Property shapes `shape` reaches through `sh:property` that carry an
/// `sh:sparql` constraint and are not deactivated. Their constraints run over
/// `shape`'s focus nodes (#447).
/// A parameter of a custom `sh:ConstraintComponent`.
struct CustomParameter {
    path: String,
    optional: bool,
}

/// One SPARQL validator on a custom constraint component. `sh:validator` runs
/// per focus node (ASK); `sh:propertyValidator` runs per value node (SELECT).
struct CustomValidator {
    term: String,
    ask: Option<String>,
    select: Option<String>,
    message: Option<String>,
    severity: Option<String>,
}

/// A custom `sh:ConstraintComponent` discovered in the shapes graph.
struct CustomComponent {
    iri: String,
    parameters: Vec<CustomParameter>,
    validators: Vec<CustomValidator>,
    property_validators: Vec<CustomValidator>,
}

/// Discover the custom constraint components in the shapes graph.
///
/// `rdf:type/rdfs:subClassOf*` is deliberate: the suite includes a component
/// declared through a user class that is itself a subclass of
/// `sh:ConstraintComponent`, and a component whose validator is declared
/// through a subclass of `sh:SPARQLAskValidator`.
fn custom_constraint_components(store: &Store) -> anyhow::Result<Vec<CustomComponent>> {
    let rows = query_solutions(
        store,
        r#"
        PREFIX sh: <http://www.w3.org/ns/shacl#>
        PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
        PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
        SELECT DISTINCT ?component WHERE {
            ?component rdf:type/rdfs:subClassOf* sh:ConstraintComponent .
            ?component sh:parameter ?parameter .
        }
        "#,
    )?;
    let mut components = Vec::new();
    let mut seen = HashSet::new();
    for row in rows {
        let Some(raw) = row.get("component") else {
            continue;
        };
        let iri = strip_angle_brackets(raw).to_string();
        if !seen.insert(iri.clone()) {
            continue;
        }
        let parameters = custom_parameters(store, &iri)?;
        if parameters.is_empty() {
            continue;
        }
        let validators = custom_validators(store, &iri, "sh:validator")?;
        let property_validators = custom_validators(store, &iri, "sh:propertyValidator")?;
        if validators.is_empty() && property_validators.is_empty() {
            continue;
        }
        components.push(CustomComponent {
            iri,
            parameters,
            validators,
            property_validators,
        });
    }
    Ok(components)
}

fn custom_parameters(store: &Store, component: &str) -> anyhow::Result<Vec<CustomParameter>> {
    let query = format!(
        r#"
        PREFIX sh: <http://www.w3.org/ns/shacl#>
        SELECT ?path ?optional WHERE {{
            <{component}> sh:parameter ?parameter .
            ?parameter sh:path ?path .
            OPTIONAL {{ ?parameter sh:optional ?optional }}
        }}
        "#
    );
    let mut out = Vec::new();
    for row in query_solutions(store, &query)? {
        let Some(path) = row.get("path") else {
            continue;
        };
        let path = strip_angle_brackets(path).to_string();
        let optional = row
            .get("optional")
            .is_some_and(|v| strip_quotes(v).eq_ignore_ascii_case("true"));
        out.push(CustomParameter { path, optional });
    }
    Ok(out)
}

fn custom_validators(
    store: &Store,
    component: &str,
    predicate: &str,
) -> anyhow::Result<Vec<CustomValidator>> {
    let query = format!(
        r#"
        PREFIX sh: <http://www.w3.org/ns/shacl#>
        SELECT ?validator ?ask ?select ?message ?severity WHERE {{
            <{component}> {predicate} ?validator .
            OPTIONAL {{ ?validator sh:ask ?ask }}
            OPTIONAL {{ ?validator sh:select ?select }}
            OPTIONAL {{ ?validator sh:message ?message }}
            OPTIONAL {{ ?validator sh:severity ?severity }}
        }}
        "#
    );
    let mut out = Vec::new();
    for row in query_solutions(store, &query)? {
        let Some(term) = row.get("validator") else {
            continue;
        };
        out.push(CustomValidator {
            term: term.clone(),
            ask: row.get("ask").map(|v| strip_quotes(v)),
            select: row.get("select").map(|v| strip_quotes(v)),
            message: row.get("message").map(|v| strip_quotes(v)),
            severity: row.get("severity").cloned(),
        });
    }
    Ok(out)
}

/// The SPARQL variable a parameter is pre-bound under: the local name of its
/// `sh:path` (SHACL-SPARQL 6.2.1). A path whose local name is not a legal
/// variable name makes the component uninterpretable rather than guessed.
fn parameter_variable(path: &str) -> Option<String> {
    let iri = strip_angle_brackets(path);
    let local = iri.rsplit(['#', '/']).next()?;
    let mut chars = local.chars();
    let first = chars.next()?;
    if !(first.is_ascii_alphabetic() || first == '_') {
        return None;
    }
    if !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    Some(local.to_string())
}

fn shape_parameter_values(
    store: &Store,
    shape: &Term,
    path: &str,
) -> anyhow::Result<Vec<Term>> {
    let iri = strip_angle_brackets(path);
    // Bind the owner as a term: a blank node written into the query text is a
    // variable, so it would collect parameter values from every blank node.
    let query = format!("SELECT ?shape ?value WHERE {{ ?shape <{iri}> ?value }}");
    let mut values: Vec<Term> = query_solutions_bound(store, &query, "shape", shape)?
        .into_iter()
        .filter_map(|row| row.get("value").and_then(|v| v.parse::<Term>().ok()))
        .collect();
    values.sort_by_key(|t| t.to_string());
    values.dedup();
    Ok(values)
}

/// Every binding of the component's parameters that applies to `shape`.
/// An absent optional parameter contributes no binding, which is what
/// `COALESCE(?optional, …)` expects. One component's parameter bindings: a
/// list of alternatives, each a list of `(variable, term)` pairs.
type ComponentBindings = Vec<Vec<(String, Term)>>;

/// What happened when a component's parameters were bound for one shape.
///
/// `NotApplicable` is deliberately not a skip. SHACL-SPARQL 6.1 instantiates a
/// component only when every mandatory parameter has a value, so a shape that
/// carries none of them does not use the component at all; the W3C
/// `sparql/component/optional-001` fixture depends on that, because its
/// `ex:IncompleteShape` carries only the optional parameter and must produce
/// no result. Every other answer that stops the bindings is a limit of this
/// validator and reaches `skipped_constraints` with its reason, so a
/// component that was not run cannot read as one that passed.
enum CustomBindingsOutcome {
    Bound(ComponentBindings),
    NotApplicable,
    Unbindable(String),
}

fn custom_component_bindings(
    store: &Store,
    shape: &Term,
    component: &CustomComponent,
) -> anyhow::Result<CustomBindingsOutcome> {
    let mut combinations: ComponentBindings = vec![Vec::new()];
    let mut any_mandatory_value = false;
    let mut missing_mandatory: Option<String> = None;
    for parameter in &component.parameters {
        let values = shape_parameter_values(store, shape, &parameter.path)?;
        if values.is_empty() {
            if parameter.optional {
                continue;
            }
            if missing_mandatory.is_none() {
                missing_mandatory = Some(strip_angle_brackets(&parameter.path).to_string());
            }
            continue;
        }
        if !parameter.optional {
            any_mandatory_value = true;
        }
        let Some(variable) = parameter_variable(&parameter.path) else {
            return Ok(CustomBindingsOutcome::Unbindable(format!(
                "the parameter {} has a sh:path whose local name is not a legal SPARQL variable name, so its value could not be pre-bound and the shape's custom component was not evaluated",
                strip_angle_brackets(&parameter.path)
            )));
        };
        let mut next = Vec::new();
        for combination in &combinations {
            for value in &values {
                let mut bound = combination.clone();
                bound.push((variable.clone(), value.clone()));
                next.push(bound);
            }
        }
        combinations = next;
    }
    if let Some(missing) = missing_mandatory {
        if any_mandatory_value {
            // The shape supplies some of the component's mandatory parameters
            // but not all of them: it looks like an attempt to use the
            // component, so the missing value is recorded rather than read as
            // "this component does not apply".
            return Ok(CustomBindingsOutcome::Unbindable(format!(
                "component {} requires a value for parameter {missing}, but the shape carries none; the shape's custom component was not evaluated",
                strip_angle_brackets(&component.iri)
            )));
        }
        return Ok(CustomBindingsOutcome::NotApplicable);
    }
    Ok(CustomBindingsOutcome::Bound(combinations))
}

/// Property shapes reached by one `sh:property` hop from `shape`. Custom
/// components on a directly reached property shape run over the targeted
/// shape's focus nodes; deeper chains are not supported here.
fn direct_property_shapes(store: &Store, shape: &str) -> anyhow::Result<Vec<String>> {
    let Ok(node) = shape.parse::<Term>() else {
        return Ok(Vec::new());
    };
    let mut out: Vec<String> = query_solutions_bound(
        store,
        r#"
        PREFIX sh: <http://www.w3.org/ns/shacl#>
        SELECT ?shape ?propertyShape ?deactivated WHERE {
            ?shape sh:property ?propertyShape .
            OPTIONAL { ?propertyShape sh:deactivated ?deactivated }
        }
        "#,
        "shape",
        &node,
    )?
    .into_iter()
    .filter(|row| {
        !row.get("deactivated")
            .is_some_and(|v| strip_quotes(v).eq_ignore_ascii_case("true"))
    })
    .filter_map(|row| row.get("propertyShape").cloned())
    .collect();
    out.sort();
    out.dedup();
    Ok(out)
}

/// Pre-bind variables with `VALUES` clauses instead of `substitute_variable`.
///
/// `substitute_variable` refuses a variable that is not in a SELECT
/// projection. A custom component's parameters are usually only mentioned in
/// the validator's FILTER (`$lang`), and an ASK has no projection at all, so
/// substitution cannot express SHACL-SPARQL's pre-binding here.
///
/// Each binding goes into EVERY group that mentions its variable, through the
/// same scanner the `sh:sparql` path uses. A single `VALUES` at the outer
/// group is not visible to a FILTER inside a nested group or a UNION branch,
/// which is evaluated over that group alone: a range check written as
/// `{ … FILTER (?value > $hi) } UNION { … FILTER (?value < $lo) }` saw both
/// parameters unbound, both filters failed, and the component answered
/// `conforms: true` over out-of-range values.
fn bind_custom_query(query: &str, bindings: &[(String, Term)]) -> String {
    let mut bound = query.to_string();
    for (variable, term) in bindings {
        bound = inject_values_into_groups(&bound, variable, term);
    }
    bound
}


/// Insert `VALUES ?variable { term }` at the start of every group that
/// mentions the variable.
///
/// A single outer `VALUES` is not visible inside a nested group whose `FILTER`
/// is evaluated on its own. SHACL pre-binding requires the variable to be bound
/// there too, which is what the `pre-binding-003` and `pre-binding-005` cases
/// check. The scanner skips comments, strings and IRI references, and does not
/// inject into a subquery's outer group.
fn inject_values_into_groups(query: &str, variable: &str, term: &Term) -> String {
    let values = format!("VALUES ?{variable} {{ {term} }} ");
    inject_group(query, variable, &values)
}

/// End byte index of a comment, string literal or IRI reference beginning at
/// `i`, or `None` when the character at `i` begins ordinary query text.
///
/// This is the one place that knows where a `{`, `}` or `<` is DATA rather than
/// syntax. The group scanner, the brace matcher and the variable detector all
/// read it, and each used to carry its own copy; the copies disagreed with the
/// grammar and with one another. All of them took every `<` for the start of an
/// IRI reference and scanned to the next `>`, so the comparison in
/// `FILTER (?o < 5)` — which has no `>` after it — swallowed the rest of the
/// group and `VALUES ?this` was never injected (review of PR #4, P1).
///
/// SPARQL's IRIREF grammar forbids whitespace, quotes and braces inside the
/// angle brackets, so a `<` followed by one of those, or by `=`, is an
/// operator; so is a `<` whose `>` does not arrive before the next such
/// character.
fn data_token_end(fragment: &str, i: usize) -> Option<usize> {
    match fragment[i..].chars().next()? {
        '#' => Some(
            fragment[i..]
                .find('\n')
                .map(|n| i + n + 1)
                .unwrap_or(fragment.len()),
        ),
        '\'' | '"' => Some(string_end(fragment, i)),
        '<' => iri_ref_end(fragment, i),
        _ => None,
    }
}

/// End byte index of the string literal starting at `i`.
///
/// Handles SPARQL's four quote forms; a long literal (three quotes) may contain
/// the quote character on its own. An unterminated literal ends at the end of
/// the fragment: the query will fail to parse anyway, and this scanner must
/// terminate.
fn string_end(fragment: &str, i: usize) -> usize {
    let quote = fragment[i..]
        .chars()
        .next()
        .expect("caller checked the quote");
    let q = quote.len_utf8();
    let after = &fragment[i + q..];
    let long = after.starts_with(quote) && after[q..].starts_with(quote);
    let mut j = if long { i + 3 * q } else { i + q };
    while j < fragment.len() {
        let c = fragment[j..].chars().next().expect("j is a char boundary");
        if c == '\\' {
            j += c.len_utf8();
            if let Some(c2) = fragment[j..].chars().next() {
                j += c2.len_utf8();
            }
        } else if long {
            let rest = &fragment[j..];
            if rest.starts_with(quote) {
                let tail = &rest[q..];
                if tail.starts_with(quote) && tail[q..].starts_with(quote) {
                    return j + 3 * q;
                }
            }
            j += c.len_utf8();
        } else if c == quote {
            return j + q;
        } else {
            j += c.len_utf8();
        }
    }
    fragment.len()
}

/// End byte index of the IRI reference starting at `i`, when `<` really does
/// begin one. See [`data_token_end`] for the grammar this implements.
fn iri_ref_end(fragment: &str, i: usize) -> Option<usize> {
    let mut j = i + '<'.len_utf8();
    let first = fragment[j..].chars().next()?;
    if first.is_whitespace() || first == '=' {
        return None;
    }
    while j < fragment.len() {
        let c = fragment[j..].chars().next()?;
        match c {
            '>' => return Some(j + 1),
            // IRIREF excludes `<>"{}|^` and backquote, control characters and
            // space; `'` is legal (`<http://ex.org/o'brien>`), so it must not
            // end the scan, or the quote is then read as the start of a string
            // that swallows the rest of the query.
            c if c.is_whitespace()
                || c.is_control()
                || matches!(c, '{' | '}' | '"' | '<' | '|' | '^' | '`') =>
            {
                return None;
            }
            _ => j += c.len_utf8(),
        }
    }
    None
}

fn inject_group(fragment: &str, variable: &str, values: &str) -> String {
    let mut out = String::with_capacity(fragment.len() + values.len() * 4);
    let mut i = 0;
    while i < fragment.len() {
        if let Some(end) = data_token_end(fragment, i) {
            out.push_str(&fragment[i..end]);
            i = end;
            continue;
        }
        let ch = fragment[i..].chars().next().expect("i is a char boundary");
        if ch != '{' {
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }
        let Some(end) = matching_brace(fragment, i) else {
            out.push('{');
            i += ch.len_utf8();
            continue;
        };
        let body = &fragment[i + 1..end];
        let inner = inject_group(body, variable, values);
        let trimmed = body.trim_start();
        let is_subquery = ["SELECT", "ASK", "CONSTRUCT", "DESCRIBE"]
            .iter()
            .any(|kw| {
                // `get`, not `[..]`: the body is the author's text, and a
                // group opening with a multi-byte character (`{ ?名前 … }`)
                // puts a keyword-length byte index inside that character.
                // Slicing there panicked and took the CLI down with exit 101;
                // under `serve` the tool call never answered.
                trimmed
                    .get(..kw.len())
                    .is_some_and(|head| head.eq_ignore_ascii_case(kw))
                    && trimmed[kw.len()..]
                        .chars()
                        .next()
                        .is_none_or(|c| c.is_whitespace() || c == '{')
            });
        let already = trimmed.starts_with(&format!("VALUES ?{variable}"))
            || trimmed.starts_with(&format!("VALUES ${variable}"));
        out.push('{');
        if mentions_variable(body, variable) && !is_subquery && !already {
            out.push_str(values);
        }
        out.push_str(&inner);
        out.push('}');
        i = end + 1;
    }
    out
}

fn matching_brace(fragment: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut i = open;
    while i < fragment.len() {
        if let Some(end) = data_token_end(fragment, i) {
            i = end;
            continue;
        }
        let c = fragment[i..].chars().next()?;
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += c.len_utf8();
    }
    None
}

/// Does `fragment` mention the SPARQL variable `variable`, in either spelling?
///
/// `$this` and `?this` are one variable (SPARQL 18.3), so pre-binding must
/// treat them alike. The old detector was `contains("$name")`, which read the
/// `?name` spelling as "not mentioned" — `GRAPH ?shapesGraph` then ran unbound,
/// returned no rows, and the constraint read clean — and also matched a name
/// inside strings, IRIs and comments. A variable name ends at a character that
/// cannot be part of one, so `?thisFoo` does not mention `this`.
fn mentions_variable(fragment: &str, variable: &str) -> bool {
    let mut i = 0;
    while i < fragment.len() {
        if let Some(end) = data_token_end(fragment, i) {
            i = end;
            continue;
        }
        let c = fragment[i..].chars().next().expect("i is a char boundary");
        if c != '$' && c != '?' {
            i += c.len_utf8();
            continue;
        }
        let start = i + c.len_utf8();
        let mut end = start;
        while end < fragment.len() {
            let next = fragment[end..]
                .chars()
                .next()
                .expect("end is a char boundary");
            if next.is_alphanumeric() || next == '_' {
                end += next.len_utf8();
            } else {
                break;
            }
        }
        if &fragment[start..end] == variable {
            return true;
        }
        i = end.max(start);
    }
    false
}

/// Evaluate the custom constraint components that apply to one shape.
#[allow(clippy::too_many_arguments)]
fn evaluate_custom_components_for_shape(
    graph: &Arc<GraphStore>,
    scope: &ReadScope,
    shapes_store: &Store,
    owner_iri: &str,
    target_iri: &str,
    focus_pattern: &str,
    is_property: bool,
    path: Option<&ShaclPath>,
    components: &[CustomComponent],
    violations: &mut Vec<serde_json::Value>,
    skipped: &mut Vec<serde_json::Value>,
    path_forms: &mut HashMap<String, serde_json::Value>,
) -> anyhow::Result<()> {
    let owner_node = match owner_iri.parse::<Term>() {
        Ok(term) => term,
        Err(e) => {
            skipped.push(serde_json::json!({
                "shape": strip_angle_brackets(owner_iri),
                "constraint": "custom",
                "reason": format!("shape term could not be read back: {e}"),
            }));
            return Ok(());
        }
    };

    // The focus nodes of a property shape's component are the targeted
    // shape's focus nodes; the query itself walks `$this $PATH ?value`.
    let focus_rows =
        graph_sparql_select(graph, scope, &format!("SELECT ?this WHERE {{ {focus_pattern} }}"))?;
    let mut focus_terms: Vec<Term> = focus_rows
        .iter()
        .filter_map(|row| row.get("this").and_then(|t| t.parse::<Term>().ok()))
        .collect();
    focus_terms.sort_by_key(|t| t.to_string());
    focus_terms.dedup();
    if focus_terms.is_empty() {
        return Ok(());
    }

    let shape_severity = query_solutions_bound(
        shapes_store,
        r#"
        PREFIX sh: <http://www.w3.org/ns/shacl#>
        SELECT ?shape ?severity WHERE { ?shape sh:severity ?severity }
        "#,
        "shape",
        &owner_node,
    )?
    .into_iter()
    .filter_map(|row| row.get("severity").cloned())
    .next();

    for component in components {
        let combinations = match custom_component_bindings(shapes_store, &owner_node, component)? {
            CustomBindingsOutcome::Bound(combinations) => combinations,
            CustomBindingsOutcome::NotApplicable => continue,
            CustomBindingsOutcome::Unbindable(reason) => {
                skipped.push(serde_json::json!({
                    "shape": strip_angle_brackets(owner_iri),
                    "constraint": "custom",
                    "reason": reason,
                }));
                continue;
            }
        };

        // Everything a validator receives as a pre-bound variable, not only
        // `$this`: Appendix A's restriction exists because pre-binding is
        // substitution, so a component's parameter is protected exactly like
        // the focus node. A node shape's ASK validator is pre-bound to
        // `$value` as well (SHACL-SPARQL 5.2.1).
        let mut prebound_vars: Vec<String> = vec!["this".to_string()];
        if !is_property {
            prebound_vars.push("value".to_string());
        }
        if let Some(first) = combinations.first() {
            for (variable, _) in first {
                if !prebound_vars.contains(variable) {
                    prebound_vars.push(variable.clone());
                }
            }
        }
        let prebound: Vec<&str> = prebound_vars.iter().map(String::as_str).collect();

        if is_property {
            let Some(path) = path else {
                skipped.push(serde_json::json!({
                    "shape": strip_angle_brackets(owner_iri),
                    "constraint": "custom",
                    "reason": "a property shape with a custom component has no usable sh:path",
                }));
                continue;
            };
            if component.property_validators.is_empty() {
                // A component may be used on a property shape through its
                // `sh:validator` ASK rather than an `sh:propertyValidator`
                // SELECT. That form is not implemented, and when the ASK is
                // itself malformed the reason should say which construct is
                // forbidden rather than only which form is missing: the W3C
                // `unsupported-sparql-006` fixture is exactly
                // `BIND (true AS ?value)` here.
                let mut reason = format!(
                    "component {} has no sh:propertyValidator; its sh:validator form on a property shape is not implemented",
                    strip_angle_brackets(&component.iri)
                );
                let mut ask_vars: Vec<&str> = prebound.clone();
                if !ask_vars.contains(&"value") {
                    // A property shape's `sh:validator` ASK is pre-bound to
                    // `$value` as well as `$this` (SHACL-SPARQL 5.2.1).
                    ask_vars.push("value");
                }
                for validator in &component.validators {
                    let Some(ask_raw) = validator.ask.as_deref() else {
                        continue;
                    };
                    if let Some(construct) = prebinding_violation(ask_raw, &ask_vars) {
                        reason.push_str(&format!(
                            "; SHACL Appendix A forbids {construct} in a query that is pre-bound, so this component cannot be evaluated"
                        ));
                        break;
                    }
                }
                skipped.push(serde_json::json!({
                    "shape": strip_angle_brackets(owner_iri),
                    "constraint": "custom",
                    "reason": reason,
                }));
                continue;
            }
            for validator in &component.property_validators {
                let Some(select_raw) = validator.select.as_deref() else {
                    skipped.push(serde_json::json!({
                        "shape": strip_angle_brackets(owner_iri),
                        "constraint": "custom",
                        "reason": format!(
                            "component {} has a sh:propertyValidator with no sh:select; partial SHACL-SPARQL validators are not implemented, so this component was not evaluated",
                            strip_angle_brackets(&component.iri)
                        ),
                    }));
                    continue;
                };
                let prefix = match sparql_prologue(shapes_store, Some(&validator.term))? {
                    Prologue::Declarations(block) => block,
                    Prologue::Ambiguous(reason) => {
                        skipped.push(serde_json::json!({
                            "shape": strip_angle_brackets(owner_iri),
                            "constraint": "custom",
                            "reason": reason,
                        }));
                        continue;
                    }
                };
                let select_full = format!("{prefix}{select_raw}");
                let query = match substitute_path(&select_full, path) {
                    Ok(query) => query,
                    Err(reason) => {
                        skipped.push(serde_json::json!({
                            "shape": strip_angle_brackets(owner_iri),
                            "constraint": "custom",
                            "reason": reason,
                        }));
                        continue;
                    }
                };
                if let Some(construct) = prebinding_violation(&query, &prebound) {
                    skipped.push(serde_json::json!({
                        "shape": strip_angle_brackets(owner_iri),
                        "constraint": "custom",
                        "reason": format!(
                            "SHACL Appendix A forbids {construct} in a query that is pre-bound, so this component cannot be evaluated"
                        ),
                    }));
                    continue;
                }
                path_forms.insert(path.display(), path.rdf_json());
                let severity_term = validator.severity.clone().or_else(|| shape_severity.clone());
                let severity = severity_term
                    .as_deref()
                    .map(severity_name)
                    .unwrap_or_else(|| "Violation".to_string());
                for focus in &focus_terms {
                    for combination in &combinations {
                        let mut bindings = combination.clone();
                        bindings.push(("this".to_string(), focus.clone()));
                        let bound_query = bind_custom_query(&query, &bindings);
                        let rows = match graph_sparql_select(graph, scope, &bound_query) {
                            Ok(rows) => rows,
                            Err(e) => {
                                skipped.push(serde_json::json!({
                                    "shape": strip_angle_brackets(owner_iri),
                                    "constraint": "custom",
                                    "reason": format!("custom component query could not be executed: {e}"),
                                }));
                                break;
                            }
                        };
                        for row in rows {
                            let Some(value) = row.get("value") else {
                                skipped.push(serde_json::json!({
                                    "shape": strip_angle_brackets(owner_iri),
                                    "constraint": "custom",
                                    "reason": "a sh:propertyValidator result did not bind ?value, so it was not reported",
                                }));
                                continue;
                            };
                            let mut message_row = row.clone();
                            for (variable, term) in &bindings {
                                message_row.insert(variable.clone(), term.to_string());
                            }
                            let message = validator
                                .message
                                .as_deref()
                                .map(|m| expand_message_template(m, &message_row))
                                .unwrap_or_else(|| "Custom constraint violated".to_string());
                            let violation = serde_json::json!({
                                "severity": severity,
                                "focus_node": strip_angle_brackets(&focus.to_string()),
                                "constraint": "custom",
                                "message": message,
                                "path": path.display(),
                                "value": strip_angle_brackets(value),
                            });
                            let rdf = RdfTerms::new(severity_term.clone(), None);
                            let mut violation =
                                attribute(owner_iri, target_iri, &rdf, violation);
                            violation["source_constraint_component"] =
                                serde_json::json!(strip_angle_brackets(&component.iri));
                            violations.push(violation);
                        }
                    }
                }
            }
        } else {
            if component.validators.is_empty() {
                skipped.push(serde_json::json!({
                    "shape": strip_angle_brackets(owner_iri),
                    "constraint": "custom",
                    "reason": format!(
                        "component {} has no sh:validator; its sh:propertyValidator form on a node shape is not implemented",
                        strip_angle_brackets(&component.iri)
                    ),
                }));
                continue;
            }
            for validator in &component.validators {
                let Some(ask_raw) = validator.ask.as_deref() else {
                    skipped.push(serde_json::json!({
                        "shape": strip_angle_brackets(owner_iri),
                        "constraint": "custom",
                        "reason": format!(
                            "component {} has a sh:validator with no sh:ask; partial SHACL-SPARQL validators are not implemented, so this component was not evaluated",
                            strip_angle_brackets(&component.iri)
                        ),
                    }));
                    continue;
                };
                let prefix = match sparql_prologue(shapes_store, Some(&validator.term))? {
                    Prologue::Declarations(block) => block,
                    Prologue::Ambiguous(reason) => {
                        skipped.push(serde_json::json!({
                            "shape": strip_angle_brackets(owner_iri),
                            "constraint": "custom",
                            "reason": reason,
                        }));
                        continue;
                    }
                };
                let ask_full = format!("{prefix}{ask_raw}");
                if uses_path_predicate(&ask_full) {
                    skipped.push(serde_json::json!({
                        "shape": strip_angle_brackets(owner_iri),
                        "constraint": "custom",
                        "reason": "the ASK validator uses $PATH, but a node shape has no path to substitute",
                    }));
                    continue;
                }
                if let Some(construct) = prebinding_violation(&ask_full, &prebound) {
                    skipped.push(serde_json::json!({
                        "shape": strip_angle_brackets(owner_iri),
                        "constraint": "custom",
                        "reason": format!(
                            "SHACL Appendix A forbids {construct} in a query that is pre-bound, so this component cannot be evaluated"
                        ),
                    }));
                    continue;
                }
                let severity_term = validator.severity.clone().or_else(|| shape_severity.clone());
                let severity = severity_term
                    .as_deref()
                    .map(severity_name)
                    .unwrap_or_else(|| "Violation".to_string());
                for focus in &focus_terms {
                    for combination in &combinations {
                        let mut bindings = combination.clone();
                        bindings.push(("this".to_string(), focus.clone()));
                        bindings.push(("value".to_string(), focus.clone()));
                        let bound_query = bind_custom_query(&ask_full, &bindings);
                        let conforms =
                            match graph.sparql_ask_scoped_bound(&bound_query, &[], scope) {
                                Ok(value) => value,
                                Err(e) => {
                                    skipped.push(serde_json::json!({
                                        "shape": strip_angle_brackets(owner_iri),
                                        "constraint": "custom",
                                        "reason": format!("custom component ASK could not be executed: {e}"),
                                    }));
                                    break;
                                }
                            };
                        if conforms {
                            continue;
                        }
                        let message = validator
                            .message
                            .as_deref()
                            .map(|m| {
                                let mut row = HashMap::new();
                                for (variable, term) in &bindings {
                                    row.insert(variable.clone(), term.to_string());
                                }
                                expand_message_template(m, &row)
                            })
                            .unwrap_or_else(|| "Custom constraint violated".to_string());
                        let violation = serde_json::json!({
                            "severity": severity,
                            "focus_node": strip_angle_brackets(&focus.to_string()),
                            "constraint": "custom",
                            "message": message,
                            "value": strip_angle_brackets(&focus.to_string()),
                        });
                        let rdf = RdfTerms::new(severity_term.clone(), None);
                        let mut violation = attribute(owner_iri, target_iri, &rdf, violation);
                        violation["source_constraint_component"] =
                            serde_json::json!(strip_angle_brackets(&component.iri));
                        violations.push(violation);
                    }
                }
            }
        }
    }
    Ok(())
}

fn nested_sparql_property_shapes(store: &Store, shape: &str) -> anyhow::Result<Vec<String>> {
    let Ok(node) = shape.parse::<Term>() else {
        return Ok(Vec::new());
    };
    let mut out: Vec<String> = query_solutions_bound(
        store,
        r#"
        PREFIX sh: <http://www.w3.org/ns/shacl#>
        SELECT DISTINCT ?shape ?ps ?deactivated WHERE {
            ?shape sh:property ?ps .
            ?ps sh:sparql ?c .
            OPTIONAL { ?ps sh:deactivated ?deactivated }
        }
        "#,
        "shape",
        &node,
    )?
    .into_iter()
    .filter(|row| {
        !row.get("deactivated")
            .is_some_and(|d| strip_quotes(d).eq_ignore_ascii_case("true"))
    })
    .filter_map(|row| row.get("ps").cloned())
    .collect();
    out.sort();
    out.dedup();
    Ok(out)
}

/// How deep a chain of nested `sh:property` shapes this pass follows before
/// recording a skip. A shapes graph may reference itself, and a pass that
/// follows it has no natural stopping point.
const MAX_NESTED_PROPERTY_DEPTH: usize = 8;

/// Evaluate the core constraints of property shapes reached through a chain of
/// `sh:property` from a targeted shape.
///
/// A property shape's `sh:property` constraint applies to every value node of
/// its path: those values become the focus nodes of the nested shape. The main
/// property loop only walks the property shapes a target reaches directly, so a
/// nested shape's constraints were neither evaluated nor recorded and the run
/// came back clean. That is the failure mode the module exists to prevent.
///
/// This pass evaluates `sh:class`. A nested shape carrying any other constraint
/// is recorded in `skipped_constraints` as a whole, so a partially understood
/// shape can never read as a pass. The focus and source shape reported are the
/// nested shape's, not the root's, which is what SHACL 4.6.3 requires.
/// One nested property shape in the chain above. `focus_pattern` binds `?root`
/// (the targeted shape's focus node) and `?focus` (this nested shape's focus
/// node), so a result can name the intermediate node while still keeping the
/// root that reached it.
#[allow(clippy::too_many_arguments)]
fn validate_nested_core_property_shape(
    graph: &Arc<GraphStore>,
    scope: &ReadScope,
    shapes_store: &Store,
    custom_parameter_iris: &HashSet<String>,
    root_shape_iri: &str,
    shape_term: &str,
    focus_pattern: &str,
    depth: usize,
    chain: &mut Vec<String>,
    violations: &mut Vec<serde_json::Value>,
    skipped: &mut Vec<serde_json::Value>,
    path_forms: &mut HashMap<String, serde_json::Value>,
) -> anyhow::Result<()> {
    // A shape that reaches itself through `sh:property` is a recursive shape,
    // whose meaning SHACL leaves to the implementation. Following it to the
    // depth cap reached the same skip, but only after evaluating every level,
    // and each level wraps the one above in another subquery over the
    // (root, focus) pairs: a self-referencing `ex:knows` shape over 1,000
    // people took 145 s in a release build to answer `conforms: null`.
    if chain.iter().any(|seen| seen == shape_term) {
        skipped.push(serde_json::json!({
            "shape": strip_angle_brackets(shape_term),
            "reason": "nested sh:property chain reaches this shape again (a recursive shape); recursive shapes are not evaluated",
        }));
        return Ok(());
    }
    if depth > MAX_NESTED_PROPERTY_DEPTH {
        skipped.push(serde_json::json!({
            "shape": strip_angle_brackets(shape_term),
            "reason": format!(
                "nested sh:property chain is deeper than {MAX_NESTED_PROPERTY_DEPTH}; it was not evaluated"
            ),
        }));
        return Ok(());
    }
    let shape_node = match shape_term.parse::<Term>() {
        Ok(t) => t,
        Err(e) => {
            skipped.push(serde_json::json!({
                "shape": strip_angle_brackets(shape_term),
                "reason": format!("nested shape term could not be read back: {e}"),
            }));
            return Ok(());
        }
    };

    // sh:deactivated is not implemented: the validator evaluates a deactivated
    // shape anyway, so the predicate must reach skipped rather than silently
    // switch the shape off. Reading it by value keeps "0"^^xsd:boolean false.
    let deactivated = query_solutions_bound(
        shapes_store,
        r#"
        PREFIX sh: <http://www.w3.org/ns/shacl#>
        SELECT ?shape ?v WHERE { ?shape sh:deactivated ?v }
        "#,
        "shape",
        &shape_node,
    )?;
    if deactivated
        .iter()
        .filter_map(|row| row.get("v"))
        .any(|v| strip_quotes(v).eq_ignore_ascii_case("true"))
    {
        skipped.push(serde_json::json!({
            "shape": strip_angle_brackets(shape_term),
            "constraint": "sh:deactivated",
            "reason": "the validator does not implement sh:deactivated; the shape was not evaluated",
        }));
        return Ok(());
    }

    // Every predicate on the nested shape is either one this pass
    // understands or one it records. A partially understood shape must not
    // answer for the whole shape: that is the false clean again, one level
    // down. The query used to read only the `sh:` namespace, which is why a
    // nested shape carrying a custom component's parameter (`ex:lang`) was
    // simply invisible: it was neither evaluated by the custom pass, which
    // walks one `sh:property` hop, nor recorded by this one, so the run came
    // back clean. A parameter IRI is now read from every namespace and
    // recorded; other non-`sh:` predicates are annotations and are ignored.
    let predicates = query_solutions_bound(
        shapes_store,
        r#"
        PREFIX sh: <http://www.w3.org/ns/shacl#>
        SELECT DISTINCT ?shape ?pred WHERE {
            ?shape ?pred ?o .
        }
        "#,
        "shape",
        &shape_node,
    )?;
    let allowed: HashSet<&str> = [
        "path",
        "class",
        "message",
        "severity",
        "name",
        "description",
        "order",
        "group",
        "deactivated",
        "property",
        "targetClass",
        "targetNode",
        "targetSubjectsOf",
        "targetObjectsOf",
    ]
    .into_iter()
    .collect();
    const SH_NAMESPACE: &str = "http://www.w3.org/ns/shacl#";
    let mut unsupported: Vec<String> = Vec::new();
    for row in &predicates {
        let Some(pred) = row.get("pred") else {
            continue;
        };
        let stripped = strip_angle_brackets(pred);
        if !stripped.starts_with(SH_NAMESPACE) {
            if custom_parameter_iris.contains(&stripped) {
                skipped.push(serde_json::json!({
                    "shape": strip_angle_brackets(shape_term),
                    "constraint": "custom",
                    "reason": format!(
                        "nested property shape carries parameter {stripped} of a custom constraint component; nested custom components are not evaluated on a nested sh:property chain, so this shape was not evaluated"
                    ),
                }));
            }
            continue;
        }
        let local = stripped
            .rsplit('#')
            .next()
            .unwrap_or_default()
            .to_string();
        if !allowed.contains(local.as_str()) {
            unsupported.push(local);
        }
    }
    if !unsupported.is_empty() {
        unsupported.sort();
        unsupported.dedup();
        for pred in unsupported {
            skipped.push(serde_json::json!({
                "shape": strip_angle_brackets(shape_term),
                "constraint": format!("sh:{pred}"),
                "reason": "constraint on a nested property shape is not implemented; the shape was not evaluated",
            }));
        }
        return Ok(());
    }

    // The nested shape's own sh:path. A chain step without exactly one path is
    // not a property shape, and guessing one would validate against the wrong
    // edge.
    let paths = query_solutions_bound(
        shapes_store,
        r#"
        PREFIX sh: <http://www.w3.org/ns/shacl#>
        SELECT ?shape ?path WHERE { ?shape sh:path ?path }
        "#,
        "shape",
        &shape_node,
    )?;
    let mut raw_paths: Vec<String> = paths
        .iter()
        .filter_map(|row| row.get("path").cloned())
        .collect();
    raw_paths.sort();
    raw_paths.dedup();
    if raw_paths.len() != 1 {
        skipped.push(serde_json::json!({
            "shape": strip_angle_brackets(shape_term),
            "constraint": "sh:path",
            "reason": format!(
                "a nested property shape must carry exactly one sh:path; this one carries {}",
                raw_paths.len()
            ),
        }));
        return Ok(());
    }
    let raw_path = strip_angle_brackets(&raw_paths[0]);
    let path = match PathResolver::new(shapes_store).resolve(&raw_path) {
        Ok(p) => p,
        Err(reason) => {
            skipped.push(serde_json::json!({
                "shape": strip_angle_brackets(shape_term),
                "path": raw_path,
                "reason": format!("unsupported property path: {reason}"),
            }));
            return Ok(());
        }
    };
    path_forms.insert(path.display(), path.rdf_json());

    let message = query_solutions_bound(
        shapes_store,
        r#"
        PREFIX sh: <http://www.w3.org/ns/shacl#>
        SELECT ?shape ?message ?severity WHERE {
            OPTIONAL { ?shape sh:message ?message }
            OPTIONAL { ?shape sh:severity ?severity }
        }
        "#,
        "shape",
        &shape_node,
    )?
    .first()
    .cloned()
    .unwrap_or_default();
    let classes = query_solutions_bound(
        shapes_store,
        r#"
        PREFIX sh: <http://www.w3.org/ns/shacl#>
        SELECT DISTINCT ?shape ?class WHERE { ?shape sh:class ?class }
        "#,
        "shape",
        &shape_node,
    )?;
    for class_row in &classes {
        let Some(class) = class_row.get("class") else {
            continue;
        };
        if !class.trim().starts_with('<') {
            skipped.push(serde_json::json!({
                "shape": strip_angle_brackets(shape_term),
                "constraint": "sh:class",
                "reason": format!("sh:class value {class} is not an IRI, so it was not evaluated"),
            }));
            continue;
        }
        let mut nested_prop = HashMap::new();
        nested_prop.insert("prop".to_string(), shape_term.to_string());
        nested_prop.insert("path".to_string(), raw_paths[0].clone());
        nested_prop.insert("class".to_string(), class.clone());
        if let Some(m) = message.get("message") {
            nested_prop.insert("message".to_string(), m.clone());
        }
        if let Some(s) = message.get("severity") {
            nested_prop.insert("severity".to_string(), s.clone());
        }
        let empty_not = HashMap::new();
        let empty_in = HashMap::new();
        let empty_or = HashMap::new();
        let mut ctx = PropertyEvalCtx {
            graph,
            scope,
            shapes_store,
            shape_iri: root_shape_iri.to_string(),
            focus_pattern,
            violations: &mut *violations,
            skipped: &mut *skipped,
            path_forms: &mut *path_forms,
            not_clauses: &empty_not,
            in_alternatives: &empty_in,
            or_alternatives: &empty_or,
            provenance_var: Some("root"),
        };
        evaluate_property_shape(&mut ctx, &nested_prop)?;
    }

    // The next link in the chain. Its focus nodes are this shape's value nodes.
    let children = query_solutions_bound(
        shapes_store,
        r#"
        PREFIX sh: <http://www.w3.org/ns/shacl#>
        SELECT DISTINCT ?shape ?child WHERE { ?shape sh:property ?child }
        "#,
        "shape",
        &shape_node,
    )?;
    chain.push(shape_term.to_string());
    for child_row in &children {
        let Some(child) = child_row.get("child") else {
            continue;
        };
        let child_pattern = format!(
            r#"SELECT DISTINCT ?root ?focus WHERE {{
                {{ SELECT DISTINCT ?root ?parentFocus WHERE {{
                    {{ {focus_pattern} }}
                    BIND(?focus AS ?parentFocus)
                }} }}
                ?parentFocus {} ?focus .
            }}"#,
            path.sparql()
        );
        validate_nested_core_property_shape(
            graph,
            scope,
            shapes_store,
            custom_parameter_iris,
            root_shape_iri,
            child,
            &child_pattern,
            depth + 1,
            chain,
            violations,
            skipped,
            path_forms,
        )?;
    }
    chain.pop();
    Ok(())
}

/// Whether the query puts the variable `PATH` in a predicate position, the one
/// place SHACL-SPARQL 5.3 substitutes the shape's path (#448). An unreadable
/// query answers false and is reported by the run that tries it.
fn uses_path_predicate(query_text: &str) -> bool {
    let Ok(mut query) = SparqlParser::new().parse_query(query_text) else {
        return false;
    };
    let probe = PropertyPathExpression::NamedNode(spargebra::term::NamedNode::new_unchecked(
        "urn:open-ontologies:path-probe",
    ));
    match &mut query {
        Query::Select { pattern, .. }
        | Query::Ask { pattern, .. }
        | Query::Describe { pattern, .. }
        | Query::Construct { pattern, .. } => replace_in_pattern_slot(pattern, &probe),
    }
}

/// Name the shape and the constraint component that produced a violation.
///
/// The W3C validation report vocabulary carries `sh:sourceShape` and
/// `sh:sourceConstraintComponent` on every result so that a consumer can tell
/// which rule fired. Without them a report written as one shape per rule, the
/// natural form of a findings table, could only be attributed by parsing an
/// identifier back out of `sh:message` (#131). `result_path` mirrors `path`
/// under the vocabulary's name wherever a path is known; the keys consumers
/// already read are left as they were.
///
/// `source_shape` is the shape that CARRIES the constraint, which for a
/// constraint under `sh:property` is the property shape and not the node shape
/// containing it. That distinction is the whole point of the field: two
/// property shapes on one path under one node shape are exactly the case #131
/// was filed about, and naming the node shape for both leaves them as
/// indistinguishable as they were before. pyshacl returns the property shape
/// here, and this now agrees with it. The enclosing node shape is still
/// reported, under `node_shape`, because it is what selected the focus node
/// and a consumer that wants to group by rule set needs it.
fn attribute(
    source_shape: &str,
    node_shape: &str,
    rdf: &RdfTerms,
    mut v: serde_json::Value,
) -> serde_json::Value {
    v[crate::shacl_report::RDF_TERMS_KEY] = serde_json::json!({
        "severity": rdf.severity,
        "message": rdf.message,
    });
    v["source_shape"] = serde_json::Value::String(strip_angle_brackets(source_shape));
    v["node_shape"] = serde_json::Value::String(strip_angle_brackets(node_shape));
    let constraint = v["constraint"].as_str().unwrap_or("").to_string();
    v["source_constraint_component"] =
        serde_json::Value::String(constraint_component(&constraint));
    if v.get("result_path").is_none()
        && let Some(path) = v.get("path").cloned()
    {
        v["result_path"] = path;
    }
    v
}

/// The shapes-graph terms a result was built from, in the N-Triples form the
/// store printed them, for the RDF report and for nothing else.
///
/// The JSON report keeps a reduced form of both and cannot be changed without
/// breaking its readers: `severity` is [`severity_name`], the local name for
/// SHACL's own severities and the full IRI for any other, and `message` is
/// the literal's lexical value. The message reduction is not reversible:
/// `core/misc/message-001` declares `"Test message"@en`, and the language tag
/// is gone. SHACL 3.6.2 makes `sh:resultSeverity` the shape's
/// `sh:severity` and `sh:resultMessage` a copy of its `sh:message`, so the
/// writer needs the terms as written (with SPARQL message templates expanded).
/// They travel inside each violation under
/// [`crate::shacl_report::RDF_TERMS_KEY`] and the JSON renderer removes them.
///
/// `message` is `None` whenever the result carries this engine's default text,
/// which is then written as a plain string. `severity` is `None` where SHACL's
/// default `sh:Violation` applies.
struct RdfTerms {
    severity: Option<String>,
    message: Option<String>,
}

impl RdfTerms {
    fn new(severity: Option<String>, message: Option<String>) -> Self {
        Self { severity, message }
    }
}

/// The `sh:*ConstraintComponent` IRI for the short constraint name a violation
/// carries in `constraint`. Every W3C core component is the parameter name with
/// its first letter capitalised, except SPARQL.
fn constraint_component(constraint: &str) -> String {
    let local = constraint.strip_prefix("sh:").unwrap_or(constraint);
    let name = if local.eq_ignore_ascii_case("sparql") {
        "SPARQL".to_string()
    } else {
        let mut chars = local.chars();
        match chars.next() {
            Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            None => String::new(),
        }
    };
    format!("http://www.w3.org/ns/shacl#{name}ConstraintComponent")
}

/// The SPARQL test that is TRUE exactly when `?var` conforms to
/// `sh:datatype <datatype>` (SHACL 4.1.2): it is a literal, its datatype is
/// `datatype`, and, for the datatypes whose lexical space is written down
/// below, its lexical form is inside that space. Every place the engine asks
/// "does this value have datatype D" splices this one expression, positively
/// for `sh:or`, `sh:qualifiedValueShape` and `sh:not` members and a nested
/// `sh:node`, negated for the constraint itself.
///
/// It is never a SPARQL type error, and that is the point (#333). The bare
/// `DATATYPE(?v) = <D>` it replaces is an error for an IRI or blank node, an
/// error inside `!(a || b)` stays an error, and FILTER drops a row whose test
/// errors. So an IRI value of a property under `sh:or` over datatypes matched
/// no alternative and was never reported; the same drop let an IRI pass a
/// property shape's `sh:datatype` and a nested `sh:node` datatype. Here
/// `isLiteral` comes first and `false && error` is `false`. And `DATATYPE()`
/// alone answers `xsd:boolean` for the ill-typed `"none"^^xsd:boolean`, which
/// is why every member test now carries the lexical check that only the
/// direct `sh:datatype` constraints had: W3C `core/property/or-datatypes-001`
/// reported one of its three violations.
fn datatype_conforms(datatype: &str, var: &str) -> String {
    let lexical: String = lexical_space_regex(datatype)
        .into_iter()
        .chain(derived_lexical_space_regexes(datatype))
        .map(|re| format!(" && REGEX(STR(?{var}), \"{re}\")"))
        .collect();
    format!("(isLiteral(?{var}) && DATATYPE(?{var}) = <{datatype}>{lexical})")
}

/// The XSD lexical space of `datatype` as a regex already escaped for a
/// SPARQL string literal, for the datatypes whose lexical space is written
/// down here. `None` for any other datatype, where an ill-typed literal cannot
/// be told from a well-typed one.
///
/// The patterns are the XSD lexical spaces, not the value spaces: `01` is a
/// valid integer lexical form and `1.` a valid decimal one. Backslashes are
/// doubled once for the SPARQL string literal they are spliced into.
///
/// For `xsd:date` and `xsd:dateTime` the pattern is the calendar, leap years
/// included, and a match is the whole verdict: no Rust pass follows it at any
/// site, so the regex must be exact in both directions. `CALENDAR_DATE` says
/// how, and why a regex can be exact here.
fn lexical_space_regex(datatype: &str) -> Option<String> {
    const XSD: &str = "http://www.w3.org/2001/XMLSchema#";
    let local = datatype.strip_prefix(XSD)?;
    let re = match local {
        "integer" => "^[+-]?[0-9]+$".to_string(),
        "decimal" => "^[+-]?([0-9]+(\\.[0-9]*)?|\\.[0-9]+)$".to_string(),
        "double" | "float" => {
            "^([+-]?([0-9]+(\\.[0-9]*)?|\\.[0-9]+)([eE][+-]?[0-9]+)?|[+-]?INF|NaN)$".to_string()
        }
        "boolean" => "^(true|false|1|0)$".to_string(),
        "date" => format!("^({CALENDAR_DECLINED}|{CALENDAR_DATE}{CALENDAR_TZ}?$)"),
        "dateTime" => format!(
            "^({CALENDAR_DECLINED}|{CALENDAR_DATE}T{CALENDAR_TIME}{CALENDAR_TZ}?$)"
        ),
        _ => return None,
    };
    // The regex goes inside a SPARQL string literal, where the only legal
    // escapes are \t \b \n \r \f \" \' and \\. Every one of these patterns
    // carries `\.` to mean a literal dot, and `\.` is not on that list, so
    // embedding it raw makes the whole query unparseable. The `pattern`
    // branch above has always doubled its backslashes for this reason; this
    // helper never did, and nothing caught it because the two datatypes whose
    // regex has no backslash at all, integer and boolean, are the ones the
    // tests reached. Measured: an induced shape over a sheet with a decimal
    // column produced `error at 4:198: expected ['t' | 'b' | 'n' | 'r' | 'f'
    // | '"' | '\'' | '\\']` and the validator returned Err, so a shapes graph
    // that named a decimal, double, float or dateTime could not be evaluated
    // at all.
    Some(re.replace('\\', "\\\\"))
}

/// The JSON `severity` of a declared `sh:severity` term: the local name for
/// an IRI in the SHACL namespace (`"Violation"`, `"Warning"`, `"Info"`, which
/// existing readers match on), and the full IRI for any other.
///
/// Every path used to take the text after the last `#` (#334). That is
/// reversible only if the reader knows the namespace, and the readers,
/// `tests/w3c_shacl_conformance_test.rs` and `tools/shacl_differential.py`,
/// read a bare name as `sh:`. So W3C `core/misc/severity-002`'s
/// `ex:MySeverity`, in a hash namespace, came back as `sh:MySeverity`, a
/// different severity, while one in a slash namespace survived whole by
/// accident of where the cut fell. Both readers already take a name
/// containing `:` as a full IRI, so they now read every severity exactly.
fn severity_name(raw: &str) -> String {
    let iri = strip_angle_brackets(raw);
    match iri.strip_prefix("http://www.w3.org/ns/shacl#") {
        Some(local) => local.to_string(),
        None => iri,
    }
}

/// **The calendar, as one regex, for `xsd:date` and `xsd:dateTime`.**
///
/// XSD 1.1 section 3.3.9 puts the day-of-month constraint IN the lexical space
/// of `xsd:date`, so `"2026-02-31"^^xsd:date` is ill formed and violates
/// `sh:datatype` (SHACL 4.1.2). That is engine defect E1 in decision 0018, and
/// this is its fix. The test lives HERE, inside the expression
/// `datatype_conforms` builds, and not in a Rust pass after the query, because
/// that expression is spliced at eight sites and six of them use it
/// positively: `sh:or` members, `sh:not`, `sh:qualifiedValueShape` and a nested
/// `sh:node`. A Rust judgement can only follow the two direct `sh:datatype`
/// queries, so a regex that under-approximated the calendar and relied on Rust
/// to finish the job would have rejected a valid 29 February at every positive
/// site. One expression, every site, which is what #333 was for.
///
/// It is a date whose day exists in that month in EVERY year, or 29 February
/// of a leap year. Thirty-one-day months (01 03 05 07 08 10 12) run to 31,
/// thirty-day months (04 06 09 11) to 30, and February to 28; that is the
/// first alternative and it does not look at the year beyond its spelling,
/// which is four digits, or more than four with no leading zero.
///
/// **The leap year is read off the last four digits, which is exact.** The rule
/// is the proleptic Gregorian one `parseDateBody` uses in `lean/Shacl/Term.lean`,
/// `(y mod 4 = 0 and y mod 100 != 0) or y mod 400 = 0`. Because 100 is a
/// multiple of 4, `y mod 4` is the last two digits mod 4, and `y mod 100 = 0`
/// exactly when those two digits are `00`. When they are, `y mod 400 = 0`
/// exactly when `y / 100` is a multiple of 4, which is read off the two digits
/// before them in the same way. Two digits form a multiple of four when the
/// tens digit is even and the units digit is 0, 4 or 8, or the tens digit is
/// odd and the units digit is 2 or 6: `([02468][048]|[13579][26])`, twenty-five
/// pairs from `00` to `96`. So a leap year is either a year ending in such a
/// pair other than `00` (2024, 1904, 12024), or a year ending in such a pair
/// followed by `00` (2000, 1600, 0400, 10000). 1900 ends in `1900`, `19` is not
/// a multiple of four, and `1900-02-29` is ill formed; 2000 ends in `2000`,
/// `20` is, and `2000-02-29` is not. The year is unbounded in length and the
/// regex never reads more than its last four digits, so nothing overflows.
///
/// **Negative years and the year `0000` are DECLINED, and a declined form
/// conforms.** Both are well formed XSD 1.1. `yearJudgeable` in the Lean
/// refuses to read either, because every day-number convention it relies on
/// agrees only on non-negative years, and this engine declines exactly the
/// forms `yearJudgeable` declines: a lexical form whose first character is `-`,
/// or whose leading run of digits is four or more zeros. Declining reports
/// nothing, which is what the engine did before E1 was fixed, and in a
/// two-valued expression it has to be one side or the other: a declined form
/// counts as having the datatype at every site, so `sh:not [ sh:datatype
/// xsd:date ]` reports `"-0044-03-15"^^xsd:date`. The boundary is the Lean's
/// and not a date grammar's, so it also covers a malformed form that happens
/// to start with `-`. Decision 0018 records this as the residual gap.
///
/// For `xsd:dateTime` the date is followed by `T` and a time. Hours run 00 to
/// 23, minutes and seconds 00 to 59, and a fraction needs at least one digit.
/// `24:00:00` is also in the lexical space and denotes midnight starting the
/// next day, so it admits no other non-zero field, fraction included. The
/// timezone is `Z` or a signed offset up to fourteen hours, with no minutes on
/// the fourteenth.
///
/// **The expression judges `STR()` of the value inside the query.** Under the
/// 0.5.9 pin `spareval` rolled an `xsd:dateTime` with a 24 hour and a non-zero
/// field over before any function saw it, so `"2026-01-01T24:00:01"` reached
/// this regex as `2026-01-02T00:00:01` and conformed. The pin on 0.5.13
/// carries the STR fix (#343), which returns the written form, so the regex
/// judges what was written and agrees with `oo-shacl`. Decision 0018 records
/// both stages, and
/// `the_store_and_the_query_engine_keep_the_twenty_four_hour_forms_as_written`
/// pins it. The 24-hour branch is in the regex because the lexical space has
/// it; `calendar_expression_tests` at the end of this file reaches it over
/// plain strings, which nothing rolls over.
const CALENDAR_DATE: &str = concat!(
    "(",
    // A day every year has, in any year this engine judges.
    "([0-9]{4}|[1-9][0-9]{4,})-(",
    "(0[13578]|1[02])-(0[1-9]|[12][0-9]|3[01])",
    "|(0[469]|11)-(0[1-9]|[12][0-9]|30)",
    "|02-(0[1-9]|1[0-9]|2[0-8])",
    ")",
    // 29 February of a leap year: a non-century year whose last two digits
    // are a multiple of four, or a century whose two digits before `00` are.
    "|(",
    "([0-9]{2}|[1-9][0-9]{2,})(0[48]|[2468][048]|[13579][26])",
    "|([1-9][0-9]*)?([02468][048]|[13579][26])00",
    ")-02-29",
    ")"
);

/// `hh:mm:ss` with an optional fraction, or `24:00:00` with an all-zero one.
const CALENDAR_TIME: &str = "(([01][0-9]|2[0-3]):[0-5][0-9]:[0-5][0-9](\\.[0-9]+)?|24:00:00(\\.0+)?)";

/// `Z`, or an offset up to fourteen hours with no minutes on the fourteenth.
const CALENDAR_TZ: &str = "(Z|[+-]((0[0-9]|1[0-3]):[0-5][0-9]|14:00))";

/// The forms `yearJudgeable` in `lean/Shacl/Term.lean` declines: a leading `-`,
/// or a leading run of four or more digits that are all zeros. The greedy
/// `0{4,}` followed by a non-digit or the end matches only when the WHOLE
/// leading digit run is zeros, so `00001-01-01` is not declined and is judged
/// (and is ill formed, being five digits with a leading zero).
const CALENDAR_DECLINED: &str = "(-|0{4,}([^0-9]|$))";

/// `<http://www.w3.org/ns/shacl#class>` -> `class`, for the node-level rows.
fn short_sh(pred: &str) -> String {
    strip_angle_brackets(pred).rsplit('#').next().unwrap_or_default().to_string()
}

fn strip_angle_brackets(s: &str) -> String {
    let s = s.trim();
    if s.starts_with('<') && s.ends_with('>') {
        s[1..s.len() - 1].to_string()
    } else {
        s.to_string()
    }
}

/// The lexical value of a term the store printed.
///
/// The store renders terms in N-Triples form, so a literal arrives quoted, with
/// its escapes still written as escapes and its datatype or language tag
/// appended. Recovering the value is the parser's job, not string surgery's.
///
/// The previous implementation searched the WHOLE string for `^^` and for `"@`
/// and truncated there, so any value that CONTAINED those two characters was
/// cut. A SHACL-SPARQL constraint comparing against a typed literal, which is
/// to say most date and numeric constraints anyone writes
/// (`FILTER(?d < "2025-01-01"^^xsd:date)`), was chopped mid-query, failed to
/// parse, and was recorded as a constraint that could not be executed with a
/// parse error that blamed the author. The verdict then came back `null` with
/// zero violations and exit 0, so the rule most likely to be written was the
/// rule most likely never to run. `sh:pattern` and `sh:message` were corrupted
/// by the same mechanism. Pinned by `tests/shacl_literal_value_test.rs`.
fn strip_quotes(s: &str) -> String {
    let s = s.trim();
    match s.parse::<Term>() {
        Ok(Term::Literal(lit)) => lit.value().to_string(),
        // An IRI or a blank node has no quoting to undo.
        Ok(_) => s.to_string(),
        // Not a term at all. Keep the old best-effort reading rather than
        // return the input untouched, because a caller that parsed a number
        // out of it still needs the quotes gone.
        Err(_) => unescape_literal(s.trim_matches('"')),
    }
}

/// SHACL 5.3.2: expand `{?name}` and `{$name}` in a fallback `sh:message`.
/// Literals use their lexical value; IRIs and blank nodes keep their RDF form.
/// Unbound names stay as written. Only the template is scanned, so braces in
/// an inserted value cannot trigger another substitution.
fn expand_message_template(template: &str, row: &HashMap<String, String>) -> String {
    let mut expanded = String::with_capacity(template.len());
    for part in template.split_inclusive('}') {
        if let Some((prefix, name)) = part.strip_suffix('}').and_then(|s| s.rsplit_once('{'))
            && let Some(name) = name.strip_prefix('?').or_else(|| name.strip_prefix('$'))
            && let Some(value) = row.get(name)
        {
            expanded.push_str(prefix);
            expanded.push_str(&strip_quotes(value));
        } else {
            expanded.push_str(part);
        }
    }
    expanded
}

/// Keep the RDF message's language tag or datatype when its text is expanded.
fn message_literal_with_text(raw: &str, text: &str) -> String {
    let Ok(Term::Literal(lit)) = raw.parse::<Term>() else {
        return raw.to_string();
    };
    let expanded = match lit.language() {
        Some(lang) => Literal::new_language_tagged_literal_unchecked(text, lang),
        None => Literal::new_typed_literal(text, lit.datatype().into_owned()),
    };
    expanded.to_string()
}

/// Read a cardinality bound (`sh:minCount`, `sh:maxCount` and the qualified
/// pair), or record it in `skipped` and return None.
///
/// "one", `1.0` and `-1` used to parse to a fallback (0, `u64::MAX`) or be
/// dropped without a trace, and each fallback is a bound no data can breach, so
/// the constraint disappeared and the shape passed vacuously (#321). The skip
/// entry uses the `sh:minLength` wording so a reader sees one rule, plus the
/// specific reason from `count_literal`.
fn count_bound(
    raw: &str,
    constraint: &str,
    shape_iri: &str,
    path: Option<&str>,
    skipped: &mut Vec<serde_json::Value>,
) -> Option<u64> {
    let detail = match count_literal(raw) {
        Ok(n) => return Some(n),
        Err(detail) => detail,
    };
    let mut entry = serde_json::json!({
        "shape": strip_angle_brackets(shape_iri),
        "constraint": format!("sh:{constraint}"),
        "value": raw.trim(),
        "reason": format!("bound is not a non-negative integer ({detail}); it was not evaluated"),
    });
    if let Some(path) = path {
        entry["path"] = serde_json::json!(path);
    }
    skipped.push(entry);
    None
}

/// The value of a count or length literal, or why it is ill-formed.
///
/// SHACL 4.2.1, 4.2.2, 4.4.1, 4.4.2 and 4.7.3 require these values to be
/// literals of datatype `xsd:integer`. The datatype is checked, not only the
/// lexical form, because a lexical parse alone reads `"1"^^xsd:decimal` as 1.
/// Until #335 the store made that common: Turtle `1.0` came back as
/// `"1"^^xsd:decimal`. The pinned store now keeps `"1.0"`, which no longer
/// parses, but the spelling `"1"^^xsd:decimal` is still a decimal and still
/// refused here (the verified evaluator's `readNat` in
/// `lean/Shacl/Compile.lean` reads only the lexical form and does evaluate it).
/// A negative value is refused rather than read by the letter of the spec, where
/// `sh:minCount -1` holds of everything and `sh:maxCount -1` of nothing: no
/// author means either, and `readNat` refuses it too. Shared by the validator
/// (`count_bound`) and `check_shapes`, so the dry run reports exactly what the
/// run would skip.
fn count_literal(raw: &str) -> Result<u64, String> {
    const XSD_INTEGER: &str = "http://www.w3.org/2001/XMLSchema#integer";
    let Ok(Term::Literal(lit)) = raw.trim().parse::<Term>() else {
        return Err("value is not a literal".to_string());
    };
    if lit.datatype().as_str() != XSD_INTEGER {
        return Err(format!(
            "value has datatype <{}>; SHACL requires xsd:integer",
            lit.datatype().as_str()
        ));
    }
    match lit.value().parse::<i128>() {
        Ok(n) if n < 0 => Err("value is negative; a count or length cannot be".to_string()),
        Ok(n) => u64::try_from(n).map_err(|_| "value is too large to evaluate".to_string()),
        Err(_) => Err("value is not a valid xsd:integer".to_string()),
    }
}

/// Undo the N-Triples escaping that Oxigraph applies when rendering a literal
/// through `Term::to_string()`.
///
/// This matters well beyond cosmetics. A multi-line `sh:select` string arrives
/// here carrying the two characters backslash and n where the author wrote a
/// newline, and a SPARQL parser rejects that outright. Before this was fixed,
/// every multi-line SPARQL constraint failed to parse.
fn unescape_literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('b') => out.push('\u{8}'),
            Some('f') => out.push('\u{c}'),
            Some('"') => out.push('"'),
            Some('\'') => out.push('\''),
            Some('\\') => out.push('\\'),
            Some('u') => {
                let hex: String = chars.by_ref().take(4).collect();
                match u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    Some(decoded) => out.push(decoded),
                    None => {
                        out.push_str("\\u");
                        out.push_str(&hex);
                    }
                }
            }
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// Build a SPARQL PREFIX block from any `sh:declare` blocks in the shapes graph.
///
/// What a resolved prefix prologue can be.
enum Prologue {
    /// PREFIX lines, sorted so that one shapes graph always yields one prologue.
    Declarations(String),
    /// One prefix bound to two namespaces in the set that applies here. Running
    /// the constraint would mean guessing which binding the author meant, and
    /// guessing wrong returns a clean report over data that violates the rule.
    Ambiguous(String),
}

/// The PREFIX prologue for one `sh:sparql` constraint.
///
/// SHACL 5.2.1 scopes a constraint's prefix declarations: they are the ones
/// reachable from its own `sh:prefixes` values, through `owl:imports*` and
/// `sh:declare`. This used to merge EVERY `sh:declare` in the shapes graph and
/// never read `sh:prefixes` at all, which is a false-clean generator. Two
/// declaration sets binding one prefix to different namespaces emitted two
/// `PREFIX p:` lines; SPARQL takes the last, the winner was decided by store
/// row order, and the constraint pointing at the loser matched nothing and
/// reported `conforms: true` with no `skipped_constraints` entry. Two shapes
/// files that are the same RDF graph could give opposite verdicts.
///
/// So: when the constraint says which declarations it wants, use exactly those.
/// When it does not, keep the permissive whole-graph merge, because shapes in
/// the wild rely on it, but refuse to guess when that merge is ambiguous. A
/// refusal is `conforms: null` and a recorded reason, which is the failure
/// direction this module exists to keep.
fn sparql_prologue(
    shapes_store: &Store,
    constraint_term: Option<&String>,
) -> anyhow::Result<Prologue> {
    let scoped = constraint_term.map(|c| {
        format!(
            r#"
            PREFIX sh: <http://www.w3.org/ns/shacl#>
            PREFIX owl: <http://www.w3.org/2002/07/owl#>
            SELECT DISTINCT ?prefix ?namespace WHERE {{
                {c} sh:prefixes ?ont .
                ?ont owl:imports* ?src .
                ?src sh:declare ?decl .
                ?decl sh:prefix ?prefix ; sh:namespace ?namespace .
            }}
            "#
        )
    });
    let mut rows = match &scoped {
        Some(q) => query_solutions(shapes_store, q)?,
        None => Vec::new(),
    };
    // No `sh:prefixes`, or one that resolves to nothing: fall back to the whole
    // shapes graph, which is what every shapes file written against this engine
    // so far has relied on.
    if rows.is_empty() {
        rows = query_solutions(
            shapes_store,
            r#"
            PREFIX sh: <http://www.w3.org/ns/shacl#>
            SELECT DISTINCT ?prefix ?namespace WHERE {
                ?decl sh:prefix ?prefix ; sh:namespace ?namespace .
            }
            "#,
        )?;
    }

    let mut bindings: std::collections::BTreeMap<String, std::collections::BTreeSet<String>> =
        std::collections::BTreeMap::new();
    for row in &rows {
        if let (Some(prefix), Some(namespace)) = (row.get("prefix"), row.get("namespace")) {
            bindings
                .entry(strip_quotes(prefix))
                .or_default()
                .insert(strip_angle_brackets(&strip_quotes(namespace)));
        }
    }
    if let Some((prefix, namespaces)) = bindings.iter().find(|(_, ns)| ns.len() > 1) {
        return Ok(Prologue::Ambiguous(format!(
            "prefix {}: is declared with {} different namespaces ({}) in the declarations that \
             apply to this constraint, so the query cannot be resolved without guessing. Point the \
             constraint at one declaration set with sh:prefixes.",
            prefix,
            namespaces.len(),
            namespaces.iter().cloned().collect::<Vec<_>>().join(", ")
        )));
    }
    let mut block = String::new();
    for (prefix, namespaces) in &bindings {
        for namespace in namespaces {
            block.push_str(&format!("PREFIX {prefix}: <{namespace}>\n"));
        }
    }
    Ok(Prologue::Declarations(block))
}

/// The calendar expression, measured against an oracle that is not a regex.
///
/// These run the regex `lexical_space_regex` returns through the SPARQL engine
/// that evaluates it at every splice site, over PLAIN string literals, so
/// nothing canonicalises a form before the regex sees it. Through a store that
/// is not true for `xsd:dateTime`: the query engine rolls a parseable 24-hour
/// form over to the next day before the regex sees it, which is why the
/// integration tests cannot reach the accepting side of that branch and these
/// can.
///
/// The oracle builds every form from its parts and knows the answer from the
/// parts: the leap rule is the arithmetic one over the whole year as an
/// integer, and that arithmetic is itself checked against `chrono` wherever
/// `chrono` can represent the year. The decline is `yearJudgeable` from
/// `lean/Shacl/Term.lean`, restated over the year component.
#[cfg(test)]
mod calendar_expression_tests {
    use super::{lexical_space_regex, query_solutions, strip_quotes};
    use chrono::NaiveDate;
    use oxigraph::store::Store;
    use std::collections::BTreeSet;

    const XSD_DATE: &str = "http://www.w3.org/2001/XMLSchema#date";
    const XSD_DATE_TIME: &str = "http://www.w3.org/2001/XMLSchema#dateTime";

    /// How the oracle reads a year component.
    #[derive(Clone, Copy)]
    enum Year {
        /// Spelled as XSD 1.1 allows, non-negative and not all zeros.
        Judged(u128),
        /// Negative, or four or more zeros: `yearJudgeable` says no.
        Declined,
        /// Not a year spelling at all, so the form is ill formed.
        Ill,
    }

    fn year(spelling: &str) -> Year {
        if spelling.starts_with('-') {
            return Year::Declined;
        }
        let digits = spelling.chars().take_while(|c| c.is_ascii_digit()).count();
        if digits >= 4 && spelling[..digits].chars().all(|c| c == '0') {
            return Year::Declined;
        }
        if digits != spelling.len() || digits < 4 || (digits > 4 && spelling.starts_with('0')) {
            return Year::Ill;
        }
        Year::Judged(spelling.parse().expect("at most 38 digits in these fixtures"))
    }

    fn is_leap(y: u128) -> bool {
        (y.is_multiple_of(4) && !y.is_multiple_of(100)) || y.is_multiple_of(400)
    }

    fn days_in_month(y: u128, m: u32) -> u32 {
        let arithmetic = match m {
            2 if is_leap(y) => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            1..=12 => 31,
            _ => 0,
        };
        // The arithmetic is the oracle; chrono is the oracle's oracle, wherever
        // it can hold the year.
        if (1..=12).contains(&m)
            && let Ok(y32) = i32::try_from(y)
            && let Some(first) = NaiveDate::from_ymd_opt(y32, m, 1)
        {
            let next = if m == 12 {
                NaiveDate::from_ymd_opt(y32 + 1, 1, 1)
            } else {
                NaiveDate::from_ymd_opt(y32, m + 1, 1)
            };
            if let Some(next) = next {
                let by_chrono = (next - first).num_days() as u32;
                assert_eq!(arithmetic, by_chrono, "{y}-{m:02}: arithmetic and chrono disagree");
            }
        }
        arithmetic
    }

    /// Year spellings around every boundary the leap rule has, plus the
    /// spellings the year rule rejects and the ones it declines.
    fn year_spellings() -> Vec<String> {
        let mut out = Vec::new();
        for range in [
            1u128..=4,
            96..=104,
            396..=404,
            1596..=1604,
            1896..=1904,
            1996..=2004,
            2020..=2028,
            2096..=2104,
            2396..=2404,
            9996..=10004,
            12020..=12028,
            99996..=100004,
        ] {
            for y in range {
                out.push(format!("{y:04}"));
            }
        }
        // A year far past anything a fixed-width integer in the engine could
        // hold, around a multiple of 400.
        let big = 10u128.pow(30);
        for d in [0u128, 1, 4, 100, 200, 400] {
            out.push((big + d).to_string());
        }
        // Rejected spellings: too short, a leading zero on five digits, a sign.
        for s in ["202", "024", "02024", "00400", "+2024"] {
            out.push(s.to_string());
        }
        // Declined: 0000 in two lengths and negative years either side of the
        // century rule.
        for s in ["0000", "00000", "-0001", "-0004", "-0100", "-0400", "-12024"] {
            out.push(s.to_string());
        }
        out
    }

    /// `(form, in the lexical space)` for every year, every month 00 to 13 and
    /// every day 00 to 32.
    fn date_grid() -> Vec<(String, bool)> {
        let mut out = Vec::new();
        for y in year_spellings() {
            for m in 0u32..=13 {
                for d in 0u32..=32 {
                    let ok = match year(&y) {
                        Year::Declined => true,
                        Year::Ill => false,
                        Year::Judged(n) => (1..=12).contains(&m) && d >= 1 && d <= days_in_month(n, m),
                    };
                    out.push((format!("{y}-{m:02}-{d:02}"), ok));
                }
            }
        }
        out
    }

    const TIMEZONES: &[(&str, bool)] = &[
        ("", true),
        ("Z", true),
        ("+00:00", true),
        ("-00:00", true),
        ("+13:59", true),
        ("+14:00", true),
        ("-14:00", true),
        ("+14:01", false),
        ("+14:59", false),
        ("+15:00", false),
        ("+01:60", false),
        ("+1:00", false),
        ("+0100", false),
        ("z", false),
        (" Z", false),
        ("Z ", false),
    ];

    /// Which of `forms` the regex for `datatype` accepts, evaluated by the
    /// SPARQL engine every splice site uses.
    fn accepted(datatype: &str, forms: &[String]) -> BTreeSet<String> {
        let re = lexical_space_regex(datatype).expect("a calendar datatype has a lexical regex");
        let store = Store::new().unwrap();
        let mut out = BTreeSet::new();
        for chunk in forms.chunks(4000) {
            let values: String = chunk.iter().map(|f| format!("\"{f}\" ")).collect();
            let query = format!(
                "SELECT ?s WHERE {{ VALUES ?s {{ {values} }} FILTER(REGEX(?s, \"{re}\")) }}"
            );
            for row in query_solutions(&store, &query).expect("the calendar regex compiles and runs") {
                out.insert(strip_quotes(&row["s"]));
            }
        }
        out
    }

    fn check(datatype: &str, table: &[(String, bool)]) -> usize {
        let forms: Vec<String> = table.iter().map(|(f, _)| f.clone()).collect();
        let got = accepted(datatype, &forms);
        let mut wrong = Vec::new();
        for (form, ok) in table {
            if got.contains(form) != *ok {
                wrong.push(format!("{form} (oracle says {})", if *ok { "in" } else { "out" }));
            }
        }
        assert!(
            wrong.is_empty(),
            "{} of {} forms judged differently from the oracle for <{datatype}>, first 20: {:?}",
            wrong.len(),
            table.len(),
            &wrong[..wrong.len().min(20)]
        );
        // Both directions are populated, or this measured nothing.
        let inside = table.iter().filter(|(_, ok)| *ok).count();
        assert!(inside > 0 && inside < table.len(), "{datatype}: one-sided table");
        table.len()
    }

    #[test]
    fn the_date_expression_agrees_with_the_calendar_on_every_day_of_every_boundary_year() {
        let mut table = date_grid();
        // Timezones over the days the century rule turns on.
        for date in ["2024-02-29", "2023-02-29", "1900-02-29", "2000-02-29", "2026-12-31"] {
            let date_ok = table.iter().find(|(f, _)| f == date).unwrap().1;
            for (tz, tz_ok) in TIMEZONES {
                table.push((format!("{date}{tz}"), date_ok && *tz_ok));
            }
        }
        // Spellings the grid does not generate.
        for (form, ok) in [
            ("2024-2-29", false),
            ("2024-02-9", false),
            ("2024-02-29T00:00:00", false),
            ("", false),
            ("2024", false),
            // Declined on its first character, as `yearJudgeable` declines it,
            // though it is not a date at all. Decision 0018 records this as
            // part of the residual gap; it is here so that narrowing the
            // decline is a visible change and not a silent one.
            ("-garbage", true),
        ] {
            table.push((form.to_string(), ok));
        }
        let n = check(XSD_DATE, &table);
        assert!(n > 50_000, "the grid shrank to {n}");
    }

    #[test]
    fn the_date_time_expression_agrees_with_the_calendar_and_the_clock() {
        let mut table = Vec::new();
        // The date portion, over the century boundaries, at a valid time.
        for (date, ok) in date_grid() {
            // The grid writes `{year}-mm-dd`, so the year is all but the last six.
            let y = &date[..date.len() - 6];
            if ["1900", "2000", "2023", "2024", "2100", "0400", "12024", "0000", "-0004", "02024"]
                .contains(&y)
            {
                table.push((format!("{date}T12:00:00"), ok));
            }
        }
        // The clock, over every hour and the edges of every other field,
        // on a leap day and on a day that does not exist.
        for (date, date_ok) in [("2024-02-29", true), ("2023-02-29", false), ("-0001-02-30", true)] {
            for h in 0u32..=25 {
                for mi in [0u32, 30, 59, 60] {
                    for s in [0u32, 59, 60] {
                        for frac in ["", ".", ".0", ".000", ".5", ".05"] {
                            for (tz, tz_ok) in [
                                ("", true),
                                ("Z", true),
                                ("+14:00", true),
                                ("+14:01", false),
                                ("-05:00", true),
                                ("+15:00", false),
                            ] {
                                let frac_ok = frac != ".";
                                let all_zero = frac.chars().all(|c| c == '.' || c == '0');
                                let clock_ok = frac_ok
                                    && ((h <= 23 && mi <= 59 && s <= 59)
                                        || (h == 24 && mi == 0 && s == 0 && all_zero));
                                let declined = date.starts_with('-');
                                table.push((
                                    format!("{date}T{h:02}:{mi:02}:{s:02}{frac}{tz}"),
                                    declined || (date_ok && clock_ok && tz_ok),
                                ));
                            }
                        }
                    }
                }
            }
        }
        for (form, ok) in [
            ("2024-02-29", false),
            ("2024-02-29T1:00:00", false),
            ("2024-02-29 12:00:00", false),
            ("2024-02-29t12:00:00", false),
        ] {
            table.push((form.to_string(), ok));
        }
        let n = check(XSD_DATE_TIME, &table);
        assert!(n > 20_000, "the grid shrank to {n}");
    }
}
