// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! One HTML file a person can open to see what is wrong with an ontology.
//!
//! The page is a rendering of [`crate::dl_diagnose::diagnose`] and says
//! nothing the diagnosis does not: the consistency verdict and the counts,
//! each root class with its justifications, each derived class with the
//! classes it depends on, the classes the tableau could not decide, and what
//! the tableau does not model. It is one self-contained file. The CSS is
//! inline, there is no script, and nothing is fetched, so it opens the same
//! from a mail attachment, a CI artefact or a laptop with no network.
//!
//! Every string that comes from the ontology goes through [`escape`],
//! because a label is text the ontology's author wrote and a page that
//! pasted it in raw would run whatever it held.

use crate::dl_diagnose::{self, DiagnoseOptions};
use crate::graph::GraphStore;
use serde_json::Value;
use std::fmt::Write as _;
use std::sync::Arc;

/// A justification with more axioms than this, or a class with more
/// justifications than this, is folded into a `<details>` element.
const FOLD_AT: usize = 4;

const STYLE: &str = "
body{font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Helvetica,Arial,sans-serif;
  margin:0 auto;max-width:62rem;padding:1.5rem;color:#111;background:#fff;line-height:1.45}
h1{font-size:1.6rem;margin:0 0 .25rem}
h2{font-size:1.2rem;margin:2rem 0 .5rem;border-bottom:2px solid #111;padding-bottom:.2rem}
h3{font-size:1rem;margin:1.25rem 0 .35rem}
.meta{color:#444;font-size:.9rem;margin:0 0 1rem}
table{border-collapse:collapse;margin:.5rem 0;width:100%}
th,td{border:1px solid #999;padding:.3rem .5rem;text-align:left;vertical-align:top;font-size:.92rem}
th{background:#eee}
code,.ax{font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;font-size:.85rem}
.ax{display:block;white-space:pre-wrap;word-break:break-word;margin:.1rem 0}
.box{border:1px solid #111;padding:.6rem .8rem;margin:.6rem 0}
.verdict{font-size:1.1rem;font-weight:600}
.tag{display:inline-block;border:1px solid #111;padding:0 .35rem;font-size:.75rem;margin-left:.4rem;
  text-transform:uppercase;letter-spacing:.03em}
.partial{background:#ffe9a8}
.bad{background:#f6c6c6}
.ok{background:#d4ecd4}
ol.just{margin:.3rem 0 .3rem 1.2rem;padding:0}
ol.just>li{margin:.35rem 0}
details>summary{cursor:pointer;font-size:.92rem}
.note{color:#333;font-size:.88rem}
footer{margin-top:2.5rem;color:#555;font-size:.8rem;border-top:1px solid #999;padding-top:.5rem}
@media print{details{display:block}details>summary{display:none}}
";

/// `s` with the five characters that mean something in HTML replaced.
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

fn text(v: &Value) -> String {
    match v {
        Value::String(s) => escape(s),
        Value::Null => String::new(),
        other => escape(&other.to_string()),
    }
}

/// `text`, with its first letter capitalised, for a note that is a sentence
/// in the page and a clause in the JSON.
fn sentence(v: &Value) -> String {
    let t = text(v);
    let mut c = t.chars();
    match c.next() {
        Some(first) => first.to_uppercase().collect::<String>() + c.as_str(),
        None => t,
    }
}

/// The page for a diagnosis. `source` names what was diagnosed (a file
/// name), `generated` is the date line.
pub fn render(v: &Value, source: &str, generated: &str) -> String {
    let mut h = String::new();
    let status = v["status"].as_str().unwrap_or("unknown");
    let _ = write!(
        h,
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>Ontology diagnosis: {}</title>\n<style>{STYLE}</style>\n</head>\n<body>\n",
        escape(source)
    );
    let _ = write!(
        h,
        "<h1>Ontology diagnosis</h1>\n<p class=\"meta\"><code>{}</code></p>\n",
        escape(source)
    );

    // ── The verdict and the counts ────────────────────────────────────────
    let (verdict, class) = match status {
        "consistent" => ("Consistent: the ontology has a model", "ok"),
        "inconsistent" => ("Inconsistent: the ontology has no model", "bad"),
        "consistency_undecided" => ("Not decided: the tableau ran out of a budget", "partial"),
        _ => ("Unknown status", "partial"),
    };
    let _ = writeln!(
        h,
        "<div class=\"box {class}\"><span class=\"verdict\">{}</span></div>",
        escape(verdict)
    );
    h.push_str("<table>\n");
    let mut row = |k: &str, val: String| {
        let _ = writeln!(h, "<tr><th>{}</th><td>{val}</td></tr>", escape(k));
    };
    row("Logical axioms", text(&v["total_axioms"]));
    row(
        "Declarations, annotations and header (never blamed)",
        text(&v["kept_axioms"]),
    );
    if status == "consistent" {
        row("Named classes", text(&v["named_classes"]));
        row("Unsatisfiable classes", text(&v["unsatisfiable_count"]));
        row("Root classes", text(&v["root_count"]));
        row("Derived classes", text(&v["derived_count"]));
        let und = v["undetermined"].as_array().map(Vec::len).unwrap_or(0);
        row("Classes not decided", und.to_string());
    }
    if v["laconic"] == true {
        row("Axioms split (laconic)", "yes".to_string());
    }
    row(
        "Seconds",
        format!("{:.2}", v["seconds"].as_f64().unwrap_or(0.0)),
    );
    h.push_str("</table>\n");

    match status {
        "inconsistent" => {
            let inc = &v["inconsistency"];
            h.push_str("<h2>Why the ontology has no model</h2>\n");
            let _ = writeln!(
                h,
                "<p class=\"note\">{}.</p>",
                sentence(&v["note"]).trim_end_matches('.')
            );
            justifications(&mut h, inc);
            list_state(&mut h, inc);
        }
        "consistency_undecided" => {
            let _ = writeln!(
                h,
                "<p>{}. Budget: <code>{}</code>.</p>",
                sentence(&v["note"]).trim_end_matches('.'),
                text(&v["undecided_by"])
            );
        }
        _ => {
            roots(&mut h, v);
            derived(&mut h, v);
            undecided(&mut h, v);
        }
    }

    // ── What the tableau does not model ───────────────────────────────────
    h.push_str("<h2>What the tableau does not model</h2>\n");
    let unmodelled = v["constructs_not_modelled"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    if unmodelled.is_empty() {
        h.push_str("<p>Every construct in this ontology was read by the tableau.</p>\n");
    } else {
        h.push_str(
            "<p>These constructs were read without the part the tableau does not model, so the answers \
             above hold for a weaker reading of the axioms that use them.</p>\n<table>\n\
             <tr><th>Construct</th><th>Occurrences</th></tr>\n",
        );
        for u in &unmodelled {
            let _ = writeln!(
                h,
                "<tr><td>{}</td><td>{}</td></tr>",
                text(&u["construct"]),
                text(&u["occurrences"])
            );
        }
        h.push_str("</table>\n");
    }
    let _ = writeln!(
        h,
        "<p class=\"note\">{}.</p>",
        sentence(&v["means"]).trim_end_matches('.')
    );

    // ── How to read it ────────────────────────────────────────────────────
    if status == "consistent" {
        h.push_str("<h2>How to read this</h2>\n");
        let _ = writeln!(h, "<p class=\"note\">{}</p>", text(&v["definition"]));
        let _ = writeln!(
            h,
            "<p class=\"note\">Basis, {}</p>",
            text(&v["basis_means"])
        );
        let _ = writeln!(h, "<p class=\"note\">{}</p>", text(&v["source"]));
    }

    let _ = write!(
        h,
        "<footer>Generated by open-ontologies {} on {}. Profile owl-dl. Bounds per class: {} \
         justifications, {} tableau runs.</footer>\n</body>\n</html>\n",
        text(&v["engine_version"]),
        escape(generated),
        text(&v["bounds"]["max_justifications_per_class"]),
        text(&v["bounds"]["max_oracle_calls_per_class"]),
    );
    h
}

fn class_heading(c: &Value) -> String {
    let iri = text(&c["class"]);
    match c["label"].as_str() {
        Some(l) => format!("{} <code>{iri}</code>", escape(l)),
        None => format!("<code>{iri}</code>"),
    }
}

fn basis_tag(c: &Value) -> &'static str {
    if c["basis"] == "partial" {
        "<span class=\"tag partial\">partial</span>"
    } else {
        ""
    }
}

fn axiom(h: &mut String, a: &Value) {
    let shown = match a["ofn"].as_str() {
        Some(o) => escape(o),
        None => a["triples"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|t| {
                t.as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(escape)
                    .collect::<Vec<_>>()
                    .join(" ")
                    + " ."
            })
            .collect::<Vec<_>>()
            .join("\n"),
    };
    let piece = crate::justify_dl::piece_of(a);
    if piece.is_empty() {
        let _ = writeln!(h, "<span class=\"ax\">{shown}</span>");
    } else {
        let _ = writeln!(
            h,
            "<span class=\"ax\">{shown}<span class=\"note\">{}</span></span>",
            escape(&piece)
        );
    }
}

fn one_justification(h: &mut String, j: &Value) {
    let axioms = j["axioms"].as_array().cloned().unwrap_or_default();
    let minimal = match j["minimality"].as_str() {
        Some("undecided") => " <span class=\"tag partial\">minimality undecided</span>",
        Some(m) if m.starts_with("FAILED") => " <span class=\"tag bad\">not minimal</span>",
        _ => "",
    };
    if axioms.len() > FOLD_AT {
        let _ = writeln!(
            h,
            "<details><summary>{} axioms{minimal}</summary>",
            axioms.len()
        );
        for a in &axioms {
            axiom(h, a);
        }
        h.push_str("</details>\n");
    } else {
        if !minimal.is_empty() {
            let _ = writeln!(h, "<div>{}</div>", minimal.trim_start());
        }
        for a in &axioms {
            axiom(h, a);
        }
    }
}

fn justifications(h: &mut String, c: &Value) {
    let js = c["justifications"].as_array().cloned().unwrap_or_default();
    if js.is_empty() {
        h.push_str("<p class=\"note\">No justification was found within the bounds.</p>\n");
        return;
    }
    let mut body = String::from("<ol class=\"just\">\n");
    for j in &js {
        body.push_str("<li>");
        one_justification(&mut body, j);
        body.push_str("</li>\n");
    }
    body.push_str("</ol>\n");
    if js.len() > FOLD_AT {
        let _ = write!(
            h,
            "<details><summary>{} justifications</summary>\n{body}</details>\n",
            js.len()
        );
    } else {
        h.push_str(&body);
    }
}

fn list_state(h: &mut String, c: &Value) {
    if c["complete"] != true {
        let why = match c["truncated_by"]
            .as_str()
            .or(c["truncation"]["bound"].as_str())
        {
            Some(b) => format!("the search stopped at <code>{}</code>", escape(b)),
            None => "at least one tableau run was not decided".to_string(),
        };
        let _ = writeln!(
            h,
            "<p class=\"note\"><span class=\"tag partial\">list not complete</span> {why}; there may be \
             justifications this list does not contain.</p>"
        );
    }
}

fn roots(h: &mut String, v: &Value) {
    let roots = v["roots"].as_array().cloned().unwrap_or_default();
    let _ = writeln!(h, "<h2>Root classes ({})</h2>", roots.len());
    if roots.is_empty() {
        h.push_str("<p>No class is unsatisfiable.</p>\n");
        return;
    }
    h.push_str(
        "<p class=\"note\">Fix these first. Each justification is a minimal set of axioms that makes \
         the class empty; removing or weakening one axiom from every justification repairs the class.</p>\n",
    );
    for r in &roots {
        let _ = writeln!(
            h,
            "<h3>{}<span class=\"tag bad\">root</span>{}</h3>",
            class_heading(r),
            basis_tag(r)
        );
        justifications(h, r);
        list_state(h, r);
    }
}

fn derived(h: &mut String, v: &Value) {
    let derived = v["derived"].as_array().cloned().unwrap_or_default();
    let _ = writeln!(h, "<h2>Derived classes ({})</h2>", derived.len());
    if derived.is_empty() {
        h.push_str("<p>No class is derived from another.</p>\n");
        return;
    }
    h.push_str(
        "<p class=\"note\">Each of these is empty because of the classes it depends on, plus more \
         axioms. Fixing those may fix these.</p>\n<table>\n\
         <tr><th>Class</th><th>Depends on</th><th>Justifications</th><th>Basis</th></tr>\n",
    );
    for d in &derived {
        let on: Vec<String> = d["depends_on"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|x| format!("<code>{}</code>", text(x)))
            .collect();
        let mut js = String::new();
        justifications(&mut js, d);
        let _ = writeln!(
            h,
            "<tr><td>{}</td><td>{}</td><td><details><summary>{}</summary>{js}</details></td><td>{}</td></tr>",
            class_heading(d),
            on.join("<br>"),
            text(&d["justification_count"]),
            text(&d["basis"])
        );
    }
    h.push_str("</table>\n");
}

fn undecided(h: &mut String, v: &Value) {
    let und = v["undetermined"].as_array().cloned().unwrap_or_default();
    let not = v["not_searched"].as_array().cloned().unwrap_or_default();
    if und.is_empty() && not.is_empty() {
        return;
    }
    h.push_str("<h2>Not decided</h2>\n<table>\n<tr><th>Class</th><th>Why</th></tr>\n");
    for u in &und {
        let _ = writeln!(
            h,
            "<tr><td>{}</td><td>satisfiability not decided: <code>{}</code></td></tr>",
            class_heading(u),
            text(&u["undecided_by"])
        );
    }
    for u in &not {
        let _ = writeln!(
            h,
            "<tr><td>{}</td><td>unsatisfiable, not searched before <code>max_seconds</code></td></tr>",
            class_heading(u)
        );
    }
    h.push_str("</table>\n");
}

/// Diagnose `graph` and write the page to `out`. Returns the diagnosis.
pub fn write(
    graph: &Arc<GraphStore>,
    opts: &DiagnoseOptions,
    source: &str,
    out: &std::path::Path,
) -> anyhow::Result<Value> {
    let v = dl_diagnose::diagnose(graph, opts)?;
    let generated = chrono::Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
    let html = render(&v, source, &generated);
    std::fs::write(out, html.as_bytes())
        .map_err(|e| anyhow::anyhow!("could not write {}: {e}", out.display()))?;
    Ok(v)
}

/// What `report` returns once the page is written.
pub fn summary(v: &Value, out: &str) -> Value {
    serde_json::json!({
        "path": out,
        "status": v["status"],
        "named_classes": v["named_classes"],
        "unsatisfiable_count": v["unsatisfiable_count"],
        "root_count": v["root_count"],
        "derived_count": v["derived_count"],
        "self_contained": "inline CSS, no script, nothing fetched",
    })
}

/// The human rendering of [`summary`], for the CLI on a terminal.
pub fn render_human(v: &Value) -> String {
    let path = v["path"].as_str().unwrap_or("?");
    match v["status"].as_str() {
        Some("consistent") => format!(
            "Wrote {path}: consistent, {} unsatisfiable ({} root, {} derived).\n",
            v["unsatisfiable_count"], v["root_count"], v["derived_count"]
        ),
        Some(s) => format!("Wrote {path}: {s}.\n"),
        None => format!("Wrote {path}.\n"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(path: &str) -> Arc<GraphStore> {
        let g = GraphStore::new();
        g.load_file(&format!(
            "{}/tests/fixtures/dl-justify/{path}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        Arc::new(g)
    }

    fn page(fixture: &str) -> String {
        let v = dl_diagnose::diagnose(
            &store(fixture),
            &DiagnoseOptions {
                max_seconds: None,
                max_seconds_per_class: None,
                ..Default::default()
            },
        )
        .unwrap();
        render(&v, fixture, "2026-12-27 12:00 UTC")
    }

    fn assert_self_contained(h: &str) {
        let lower = h.to_lowercase();
        assert!(!lower.contains("<script"), "a script element");
        assert!(!lower.contains("<link"), "a link element");
        assert!(!lower.contains("src="), "a src attribute");
        assert!(!lower.contains("http-equiv"), "a meta refresh");
        assert!(!lower.contains("@import"), "a CSS import");
        assert!(!lower.contains("url("), "a CSS url");
    }

    #[test]
    fn a_label_that_is_a_script_is_shown_and_never_run() {
        let h = page("script-label.ttl");
        assert_self_contained(&h);
        assert!(h.contains("&lt;script&gt;alert(1)&lt;/script&gt;"), "{h}");
        assert!(h.starts_with("<!DOCTYPE html>"));
    }

    #[test]
    fn the_page_holds_the_verdict_the_roots_and_the_derived_classes() {
        let h = page("root-two-derived.ttl");
        assert_self_contained(&h);
        assert!(h.contains("Consistent: the ontology has a model"));
        assert!(h.contains("Root classes (1)"));
        assert!(h.contains("Derived classes (2)"));
        assert!(h.contains("DisjointClasses(:B :C)"), "{h}");
        assert!(h.contains("Generated by open-ontologies"));
        assert!(h.contains("2026-12-27 12:00 UTC"));
        assert!(h.contains("What the tableau does not model"));
    }

    #[test]
    fn an_inconsistent_ontology_shows_its_justifications() {
        let h = page("inconsistent-abox.ttl");
        assert_self_contained(&h);
        assert!(h.contains("Inconsistent: the ontology has no model"));
        assert!(h.contains("FunctionalObjectProperty(:hasMother)"), "{h}");
    }

    #[test]
    fn every_string_from_the_diagnosis_is_escaped() {
        let v = serde_json::json!({
            "status": "consistent",
            "total_axioms": 1, "kept_axioms": 0, "named_classes": 1, "unsatisfiable_count": 1,
            "root_count": 1, "derived_count": 1, "seconds": 0.0, "engine_version": "<v>",
            "roots": [{"class": "<a\"b>", "label": "'x'&<y>", "basis": "complete",
                       "justifications": [{"axioms": [{"ofn": "SubClassOf(<i> <j>)"}], "minimality": "undecided"}]}],
            "derived": [{"class": "<d>", "label": null, "depends_on": ["<a\"b>"], "justification_count": 1,
                         "basis": "<b>", "justifications": [{"axioms": [{"ofn": null,
                           "triples": [["<s>", "<p>", "\"<o>\""]]}]}]}],
            "undetermined": [{"class": "<u>", "undecided_by": "<why>"}],
            "constructs_not_modelled": [{"construct": "<c>", "occurrences": 1}],
            "means": "<m>", "definition": "<def>", "basis_means": "<bm>", "source": "<src>",
            "bounds": {"max_justifications_per_class": 1, "max_oracle_calls_per_class": 1},
        });
        let h = render(&v, "<file>", "<date>");
        assert_self_contained(&h);
        // The page's own markup aside, no `<` from the data survives.
        for raw in [
            "<a\"b>", "<y>", "<i>", "<o>", "<why>", "<c>", "<m>", "<def>", "<file>", "<date>",
            "<v>", "<src>",
        ] {
            assert!(!h.contains(raw), "{raw} was not escaped");
        }
        assert!(h.contains("&#39;x&#39;&amp;&lt;y&gt;"));
    }
}
