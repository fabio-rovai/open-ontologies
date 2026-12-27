// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Which unsatisfiable classes to fix first: root and derived, under the
//! owl-dl tableau.
//!
//! An ontology with one bad axiom can have dozens of unsatisfiable classes,
//! because every subclass of an empty class is empty. Listing them all
//! sends an engineer through dozens of explanations that are the same
//! explanation with one more subclass axiom on the end. This sorts them.
//!
//! The order of work:
//!
//! 1. Decide the whole ontology's consistency. An inconsistent ontology
//!    makes every class unsatisfiable and the split below meaningless, so
//!    its justifications are returned instead and nothing else is done.
//! 2. Decide each named class (`owl:Nothing` and `owl:Thing` aside).
//! 3. For each unsatisfiable class, search its justifications with
//!    [`crate::justify_dl::search`] under the caller's bounds.
//! 4. Sort them with [`depends_on`].
//!
//! THE DEFINITION. A class C is DERIVED when there is another unsatisfiable
//! class D such that C has at least one justification found and EVERY
//! justification found for C is a STRICT superset of some justification
//! found for D. `depends_on` lists every such D. A ROOT is an unsatisfiable
//! class that is not derived.
//!
//! Kalyanpur's 2006 thesis (University of Maryland, "Debugging and Repair of
//! OWL Ontologies", Definitions 10 and 11) is where the split comes from, and
//! this is not exactly his. His Definition 10 calls a class derived when
//! SOME justification of it contains one of another class's, and Definition
//! 11 calls it purely derived when EVERY one does; both use `⊇`. Two classes
//! with the same justification would then each be derived from the other
//! and neither would be a root, which is a list with nothing to fix first.
//! The relation here is Definition 11 with strict containment, and it cannot
//! form a cycle: going round one would give a justification strictly
//! smaller than itself. So whenever a class is unsatisfiable and has a
//! justification, at least one root exists, and a property test holds the
//! code to that.

use crate::graph::GraphStore;
use crate::justify_dl::{self, Answer, DlJustifyOptions, DlTarget, Outcome, Prepared, Renderer};
use crate::projection_entailment::Spelled;
use crate::tableaux::{DlReasoner, Verdict};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

const RDFS_LABEL: &str = "<http://www.w3.org/2000/01/rdf-schema#label>";
const OWL_THING: &str = "<http://www.w3.org/2002/07/owl#Thing>";
const OWL_NOTHING: &str = "<http://www.w3.org/2002/07/owl#Nothing>";

/// Whole-run time bound by default, in seconds.
pub const DEFAULT_MAX_SECONDS: u64 = 120;

/// The bounds of one diagnosis.
#[derive(Clone, Debug)]
pub struct DiagnoseOptions {
    /// Per class: stop after this many justifications.
    pub max_justifications: usize,
    /// Per class: stop after this many tableau runs.
    pub max_oracle_calls: usize,
    /// Per class: stop the search after this many seconds.
    pub max_seconds_per_class: Option<u64>,
    /// The whole run. A class not reached in time is listed as not searched.
    pub max_seconds: Option<u64>,
    /// Search over the laconic split of each axiom.
    pub laconic: bool,
    /// The prefixes IRIs are shortened with. Empty: derived from the graph.
    pub prefixes: Vec<(String, String)>,
}

impl Default for DiagnoseOptions {
    fn default() -> Self {
        Self {
            max_justifications: 8,
            max_oracle_calls: justify_dl::DEFAULT_MAX_ORACLE_CALLS,
            max_seconds_per_class: Some(justify_dl::DEFAULT_MAX_SECONDS),
            max_seconds: Some(DEFAULT_MAX_SECONDS),
            laconic: false,
            prefixes: Vec::new(),
        }
    }
}

pub const DEFINITION: &str = "A class C is DERIVED when there is another unsatisfiable class D such \
     that C has at least one justification found and every justification found for C is a strict \
     superset of some justification found for D; depends_on lists every such D. A ROOT is an \
     unsatisfiable class that is not derived. The relation is acyclic, because going round a cycle \
     would give a justification strictly smaller than itself, so at least one root exists whenever an \
     unsatisfiable class has a justification.";

pub const SOURCE: &str = "The split into root and derived classes is from Kalyanpur's 2006 thesis \
     (University of Maryland, Debugging and Repair of OWL Ontologies, Definitions 10 and 11). It is not \
     exactly his: Definition 10 calls a class derived when SOME justification of it contains one of \
     another class's, and Definition 11 calls it purely derived when EVERY one does, both with non-strict \
     containment, under which two classes with the same justification are each derived from the other \
     and neither is a root. This is Definition 11 with strict containment.";

pub const BASIS_MEANS: &str = "complete: the decision rests on lists that are complete. A DERIVED class \
     is complete when its own list is complete and each set in it was verified minimal, because more \
     justifications of D can only keep C derived. A ROOT is complete when every other unsatisfiable \
     class's list is complete, no named class was left undecided, every unsatisfiable class was \
     searched, and it has a justification of its own, because a justification of another class not \
     found could make it derived. Otherwise partial.";

/// For each class, the classes it depends on, from the justifications found
/// for each: `lists[c]` is class `c`'s, each set a set of candidate ids.
/// `c` depends on `d` when `c` has a justification and every one of them is a
/// strict superset of one of `d`'s.
pub(crate) fn depends_on(lists: &[Vec<BTreeSet<usize>>]) -> Vec<Vec<usize>> {
    (0..lists.len())
        .map(|c| {
            if lists[c].is_empty() {
                return Vec::new();
            }
            (0..lists.len())
                .filter(|&d| {
                    d != c
                        && lists[c]
                            .iter()
                            .all(|j| lists[d].iter().any(|k| k.len() < j.len() && k.is_subset(j)))
                })
                .collect()
        })
        .collect()
}

/// What became of one unsatisfiable class.
struct Class {
    iri: String,
    label: Option<String>,
    /// `None`: the run's time ran out before this class was reached.
    outcome: Option<Outcome>,
}

impl Class {
    fn sets(&self) -> Vec<BTreeSet<usize>> {
        self.outcome
            .as_ref()
            .map(|o| o.justifications.iter().map(|j| j.set.clone()).collect())
            .unwrap_or_default()
    }

    fn complete(&self) -> bool {
        self.outcome.as_ref().is_some_and(|o| o.complete)
    }

    fn settled(&self) -> bool {
        self.outcome.as_ref().is_some_and(|o| o.settled())
    }
}

/// The lexical form of the first `rdfs:label` of each IRI, preferring a
/// label with no language tag or `@en`.
fn labels(triples: &[Spelled]) -> BTreeMap<String, String> {
    let mut best: BTreeMap<String, (u8, String)> = BTreeMap::new();
    for (s, p, o) in triples {
        if p != RDFS_LABEL {
            continue;
        }
        let Ok(oxigraph::model::Term::Literal(lit)) = o.parse::<oxigraph::model::Term>() else {
            continue;
        };
        let rank = match lit.language() {
            None => 0,
            Some(l)
                if l.eq_ignore_ascii_case("en") || l.to_ascii_lowercase().starts_with("en-") =>
            {
                1
            }
            Some(_) => 2,
        };
        let value = lit.value().to_string();
        match best.get(s) {
            Some((r, v)) if (*r, v.as_str()) <= (rank, value.as_str()) => {}
            _ => {
                best.insert(s.clone(), (rank, value));
            }
        }
    }
    best.into_iter().map(|(k, (_, v))| (k, v)).collect()
}

/// Diagnose the ontology in `graph`.
pub fn diagnose(graph: &Arc<GraphStore>, opts: &DiagnoseOptions) -> anyhow::Result<Value> {
    let started = Instant::now();
    let deadline = opts
        .max_seconds
        .filter(|s| *s > 0)
        .map(|s| started + Duration::from_secs(s));
    let prep = Prepared::from_store(graph, opts.laconic, &opts.prefixes)?;
    let unmodelled = DlReasoner::from_graph(graph)?.constructs_not_modelled(graph);
    let class_opts = |remaining: Option<u64>| DlJustifyOptions {
        max_justifications: opts.max_justifications.max(1),
        max_oracle_calls: opts.max_oracle_calls.max(1),
        max_seconds: match (opts.max_seconds_per_class.filter(|s| *s > 0), remaining) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        },
        laconic: opts.laconic,
        use_module: true,
        prefixes: prep.prefixes.clone(),
    };
    let mut out = json!({
        "profile_used": "owl-dl",
        "means": justify_dl::ENGINE_CAVEAT,
        "total_axioms": prep.sources.len(),
        "kept_axioms": prep.kept_axioms,
        "candidates": prep.candidates.len(),
        "laconic": opts.laconic,
        "definition": DEFINITION,
        "source": SOURCE,
        "basis_means": BASIS_MEANS,
        "bounds": {
            "max_justifications_per_class": opts.max_justifications.max(1),
            "max_oracle_calls_per_class": opts.max_oracle_calls.max(1),
            "max_seconds_per_class": opts.max_seconds_per_class.filter(|s| *s > 0),
            "max_seconds": opts.max_seconds.filter(|s| *s > 0),
        },
        "constructs_not_modelled": unmodelled
            .iter()
            .map(|(k, n)| json!({"construct": k, "occurrences": n}))
            .collect::<Vec<_>>(),
        "engine_version": env!("CARGO_PKG_VERSION"),
        "prefixes": justify_dl::prefixes_json(&prep.prefixes),
    });

    // 1. Consistency.
    let remaining = |deadline: Option<Instant>| {
        deadline.map(|d| d.saturating_duration_since(Instant::now()).as_secs().max(1))
    };
    let all: BTreeSet<usize> = (0..prep.candidates.len()).collect();
    let reasoner = DlReasoner::from_triples(prep.graph_of(&all, &[]))?;
    let (verdict, why) = reasoner.decide_ontology_consistency_why(deadline);
    match verdict {
        Verdict::Unsatisfiable => {
            let target = DlTarget::Inconsistency;
            let copts = class_opts(remaining(deadline));
            let found = justify_dl::search(&prep, &target, &copts, None)?;
            out["status"] = json!("inconsistent");
            out["consistency"] = json!("inconsistent");
            out["note"] = json!(
                "the ontology has no model, so every class is unsatisfiable and sorting them says \
                 nothing. The justifications of the inconsistency are under `inconsistency`; fix those first"
            );
            out["inconsistency"] = justify_dl::report(&prep, &target, &found, &copts, &unmodelled);
            out["seconds"] = json!(started.elapsed().as_secs_f64());
            return Ok(out);
        }
        Verdict::Unknown => {
            out["status"] = json!("consistency_undecided");
            out["consistency"] = json!("undecided");
            out["undecided_by"] = json!(why.unwrap_or("node_or_depth_cap"));
            out["note"] = json!(
                "the tableau ran out of a budget before it decided whether the ontology has a model. If \
                 it has none every class is unsatisfiable, so no class is sorted until that is known"
            );
            out["seconds"] = json!(started.elapsed().as_secs_f64());
            return Ok(out);
        }
        Verdict::Satisfiable => {}
    }
    out["status"] = json!("consistent");
    out["consistency"] = json!("consistent");

    // 2. Each named class.
    let names: Vec<String> = reasoner
        .named_class_names()
        .into_iter()
        .filter(|n| n.starts_with('<') && n != OWL_THING && n != OWL_NOTHING)
        .collect();
    let mut unsat: Vec<String> = Vec::new();
    let mut undetermined: Vec<(String, &'static str)> = Vec::new();
    for n in &names {
        let Some(c) = reasoner.class_concept(n) else {
            continue;
        };
        match reasoner.decide_concept_why(&c, deadline) {
            (Verdict::Unsatisfiable, _) => unsat.push(n.clone()),
            (Verdict::Unknown, why) => {
                undetermined.push((n.clone(), why.unwrap_or("node_or_depth_cap")))
            }
            (Verdict::Satisfiable, _) => {}
        }
    }

    // 3. Each unsatisfiable class's justifications.
    let label_of = labels(&prep.kept);
    let mut classes: Vec<Class> = Vec::new();
    for iri in unsat {
        let outcome = if deadline.is_some_and(|d| Instant::now() >= d) {
            None
        } else {
            let target = DlTarget::Unsatisfiable(iri.clone());
            let copts = class_opts(remaining(deadline));
            Some(justify_dl::search(
                &prep,
                &target,
                &copts,
                Some(Answer::NotEntailed),
            )?)
        };
        classes.push(Class {
            label: label_of.get(&iri).cloned(),
            iri,
            outcome,
        });
    }

    // 4. Root or derived.
    let lists: Vec<Vec<BTreeSet<usize>>> = classes.iter().map(Class::sets).collect();
    let deps = depends_on(&lists);
    let every_searched = classes.iter().all(|c| c.outcome.is_some());
    let mut renderer = Renderer::new(&prep);
    let mut roots = Vec::new();
    let mut derived = Vec::new();
    let mut not_searched = Vec::new();
    for (i, c) in classes.iter().enumerate() {
        let Some(o) = &c.outcome else {
            not_searched.push(json!({"class": c.iri, "label": c.label}));
            continue;
        };
        let mut v = json!({
            "class": c.iri,
            "label": c.label,
            "status": o.status,
            "justification_count": o.justifications.len(),
            "justifications": o.justifications.iter().map(|j| renderer.justification(j)).collect::<Vec<_>>(),
            "complete": o.complete,
            "truncated_by": o.truncated_by,
            "undecided_calls": o.undecided_calls,
            "withheld_sufficiency_undecided": o.withheld,
            "oracle_calls": o.oracle_calls,
            "module_axioms": o.module_axioms,
        });
        if deps[i].is_empty() {
            let others_complete = classes
                .iter()
                .enumerate()
                .all(|(k, d)| k == i || d.complete());
            let complete = others_complete
                && every_searched
                && undetermined.is_empty()
                && !o.justifications.is_empty();
            v["role"] = json!("root");
            v["basis"] = json!(if complete { "complete" } else { "partial" });
            roots.push(v);
        } else {
            v["role"] = json!("derived");
            v["depends_on"] = json!(
                deps[i]
                    .iter()
                    .map(|&d| classes[d].iri.clone())
                    .collect::<Vec<_>>()
            );
            v["basis"] = json!(if c.settled() { "complete" } else { "partial" });
            derived.push(v);
        }
    }
    out["named_classes"] = json!(names.len());
    out["unsatisfiable_count"] = json!(classes.len());
    out["root_count"] = json!(roots.len());
    out["derived_count"] = json!(derived.len());
    out["roots"] = json!(roots);
    out["derived"] = json!(derived);
    out["undetermined"] = json!(
        undetermined
            .iter()
            .map(|(n, why)| json!({"class": n, "label": label_of.get(n), "undecided_by": why}))
            .collect::<Vec<_>>()
    );
    out["not_searched"] = json!(not_searched);
    if !not_searched.is_empty() {
        out["not_searched_means"] = json!(
            "max_seconds ran out before these unsatisfiable classes were searched. They are unsatisfiable, \
             and are neither roots nor derived here; every root is then partial"
        );
    }
    out["seconds"] = json!(started.elapsed().as_secs_f64());
    Ok(out)
}

/// The human rendering of a diagnosis, for the CLI on a terminal.
pub fn render_human(v: &Value) -> String {
    let mut s = String::new();
    let status = v["status"].as_str().unwrap_or("?");
    s.push_str(&format!(
        "owl-dl diagnosis: {status} ({} axioms, {} kept)\n",
        v["total_axioms"], v["kept_axioms"]
    ));
    match status {
        "inconsistent" => {
            let inc = &v["inconsistency"];
            s.push_str(&format!(
                "The ontology has no model. {} justification(s) of the inconsistency{}:\n",
                inc["justification_count"],
                if inc["complete"] == true {
                    ""
                } else {
                    " (list not complete)"
                }
            ));
            for (n, j) in inc["justifications"]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
            {
                s.push_str(&format!("  {}.\n", n + 1));
                for a in j["axioms"].as_array().into_iter().flatten() {
                    s.push_str(&format!("     {}\n", axiom_text(a)));
                }
            }
        }
        "consistency_undecided" => {
            s.push_str(&format!(
                "Consistency was not decided: {} stopped the tableau.\n",
                v["undecided_by"].as_str().unwrap_or("a budget")
            ));
        }
        _ => {
            s.push_str(&format!(
                "{} named classes, {} unsatisfiable: {} root, {} derived.\n",
                v["named_classes"], v["unsatisfiable_count"], v["root_count"], v["derived_count"]
            ));
            for r in v["roots"].as_array().into_iter().flatten() {
                s.push_str(&format!("\nROOT {}{}\n", class_text(r), basis_text(r)));
                for (n, j) in r["justifications"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .enumerate()
                {
                    s.push_str(&format!("  {}.\n", n + 1));
                    for a in j["axioms"].as_array().into_iter().flatten() {
                        s.push_str(&format!("     {}\n", axiom_text(a)));
                    }
                }
            }
            for d in v["derived"].as_array().into_iter().flatten() {
                let on: Vec<&str> = d["depends_on"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect();
                s.push_str(&format!(
                    "\nDERIVED {}{} depends on {}\n",
                    class_text(d),
                    basis_text(d),
                    on.join(", ")
                ));
            }
            for u in v["undetermined"].as_array().into_iter().flatten() {
                s.push_str(&format!(
                    "\nUNDECIDED {} ({})\n",
                    class_text(u),
                    u["undecided_by"].as_str().unwrap_or("a budget")
                ));
            }
            for u in v["not_searched"].as_array().into_iter().flatten() {
                s.push_str(&format!("\nNOT SEARCHED {} (max_seconds)\n", class_text(u)));
            }
        }
    }
    let unmodelled = v["constructs_not_modelled"]
        .as_array()
        .map(Vec::len)
        .unwrap_or(0);
    if unmodelled > 0 {
        s.push_str(&format!(
            "\n{unmodelled} construct(s) the tableau does not model were read without them; see constructs_not_modelled.\n"
        ));
    }
    s
}

fn class_text(c: &Value) -> String {
    let iri = c["class"].as_str().unwrap_or("?");
    match c["label"].as_str() {
        Some(l) => format!("{iri} \"{l}\""),
        None => iri.to_string(),
    }
}

fn basis_text(c: &Value) -> &'static str {
    if c["basis"] == "partial" {
        " [partial]"
    } else {
        ""
    }
}

fn axiom_text(a: &Value) -> String {
    let piece = justify_dl::piece_of(a);
    match a["ofn"].as_str() {
        Some(o) => format!("{o}{piece}"),
        None => {
            a["triples"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|t| {
                    t.as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .collect::<Vec<_>>()
                .join(" . ")
                + &piece
        }
    }
}

// ───────────────────────────────────────────────────────────────────────────
// The CLI and batch entry point
// ───────────────────────────────────────────────────────────────────────────

/// The flags the three file commands take, and whether each takes a value.
const FLAGS: &[(&str, bool)] = &[
    ("--max-justifications", true),
    ("--max-oracle-calls", true),
    ("--max-seconds", true),
    ("--max-seconds-per-class", true),
    ("--laconic", false),
    ("--out", true),
    ("--triple", true),
    ("--class", true),
    ("--inconsistency", false),
    ("--profile", true),
    ("--certificate-dir", true),
];

/// The commands' arguments, read strictly: an unknown flag, a flag with no
/// value, a value that is not a number where one is wanted, or a second
/// positional argument is an error, never dropped.
struct Args {
    path: String,
    values: BTreeMap<&'static str, String>,
    switches: BTreeSet<&'static str>,
}

impl Args {
    fn parse(command: &str, args: &[String], allowed: &[&str]) -> Result<Args, String> {
        let mut path = None;
        let mut values = BTreeMap::new();
        let mut switches = BTreeSet::new();
        let mut i = 0;
        while i < args.len() {
            let a = args[i].as_str();
            if let Some(&(flag, takes)) = FLAGS.iter().find(|(f, _)| *f == a) {
                if !allowed.contains(&flag) {
                    return Err(format!("{command} does not take {flag}"));
                }
                if takes {
                    let Some(v) = args.get(i + 1) else {
                        return Err(format!("{flag} needs a value"));
                    };
                    values.insert(flag, v.clone());
                    i += 2;
                } else {
                    switches.insert(flag);
                    i += 1;
                }
                continue;
            }
            if a.starts_with("--") {
                return Err(format!("{command} does not take {a}"));
            }
            if path.replace(a.to_string()).is_some() {
                return Err(format!(
                    "{command} takes one file, and was given a second: {a}"
                ));
            }
            i += 1;
        }
        let Some(path) = path else {
            return Err(format!("{command} requires a file"));
        };
        Ok(Args {
            path,
            values,
            switches,
        })
    }

    fn number<T: std::str::FromStr>(&self, flag: &str) -> Result<Option<T>, String> {
        match self.values.get(flag) {
            None => Ok(None),
            Some(v) => v
                .parse::<T>()
                .map(Some)
                .map_err(|_| format!("{flag} takes a whole number, got '{v}'")),
        }
    }

    fn diagnose_options(&self, prefixes: Vec<(String, String)>) -> Result<DiagnoseOptions, String> {
        let d = DiagnoseOptions::default();
        Ok(DiagnoseOptions {
            max_justifications: self
                .number("--max-justifications")?
                .unwrap_or(d.max_justifications)
                .max(1),
            max_oracle_calls: self
                .number("--max-oracle-calls")?
                .unwrap_or(d.max_oracle_calls)
                .max(1),
            max_seconds_per_class: self
                .number("--max-seconds-per-class")?
                .or(d.max_seconds_per_class),
            max_seconds: self.number("--max-seconds")?.or(d.max_seconds),
            laconic: self.switches.contains("--laconic"),
            prefixes,
        })
    }
}

/// A document's namespace prefixes, in the order it declared them.
pub type Prefixes = Vec<(String, String)>;

/// A document read alone into a store of its own, with the prefixes it
/// declared, so the functional-syntax rendering uses the document's names.
pub fn read_document(path: &str) -> anyhow::Result<(Arc<GraphStore>, Prefixes)> {
    let g = GraphStore::new();
    g.load_file(path)?;
    let prefixes = GraphStore::read_file_with_prefixes(path)
        .map(|(_, p)| p)
        .unwrap_or_default();
    Ok((Arc::new(g), prefixes))
}

const DIAGNOSE_FLAGS: &[&str] = &[
    "--max-justifications",
    "--max-oracle-calls",
    "--max-seconds",
    "--max-seconds-per-class",
    "--laconic",
];

/// `diagnose`, `report` and `justify` over a file, as the CLI and `batch`
/// run them: the file is read alone, in a store of its own. The answer is the
/// JSON result, or `{"error": ...}`.
pub fn run_command(command: &str, args: &[String]) -> Value {
    match run(command, args) {
        Ok(v) => v,
        Err(e) => json!({"error": e}),
    }
}

fn run(command: &str, args: &[String]) -> Result<Value, String> {
    match command {
        "diagnose" => {
            let a = Args::parse(command, args, DIAGNOSE_FLAGS)?;
            let (graph, prefixes) = read_document(&a.path).map_err(|e| e.to_string())?;
            let mut v =
                diagnose(&graph, &a.diagnose_options(prefixes)?).map_err(|e| e.to_string())?;
            v["file"] = json!(a.path);
            Ok(v)
        }
        "report" => {
            let mut allowed = DIAGNOSE_FLAGS.to_vec();
            allowed.push("--out");
            let a = Args::parse(command, args, &allowed)?;
            let Some(out) = a.values.get("--out").cloned() else {
                return Err("report requires --out, the HTML file to write".to_string());
            };
            let (graph, prefixes) = read_document(&a.path).map_err(|e| e.to_string())?;
            let opts = a.diagnose_options(prefixes)?;
            let source = std::path::Path::new(&a.path)
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_else(|| a.path.clone());
            let v = crate::dl_report::write(&graph, &opts, &source, std::path::Path::new(&out))
                .map_err(|e| e.to_string())?;
            Ok(crate::dl_report::summary(&v, &out))
        }
        "justify" => {
            let a = Args::parse(
                command,
                args,
                &[
                    "--triple",
                    "--class",
                    "--inconsistency",
                    "--profile",
                    "--laconic",
                    "--max-justifications",
                    "--max-oracle-calls",
                    "--max-seconds",
                    "--certificate-dir",
                ],
            )?;
            let class = a.values.get("--class").map(|c| {
                let bare = c.trim_start_matches('<').trim_end_matches('>');
                format!("<{bare}> <http://www.w3.org/2000/01/rdf-schema#subClassOf> {OWL_NOTHING}")
            });
            let triple = match (a.values.get("--triple"), class) {
                (Some(_), Some(_)) => return Err("give --triple or --class, not both".to_string()),
                (Some(t), None) => Some(t.clone()),
                (None, c) => c,
            };
            let (graph, prefixes) = read_document(&a.path).map_err(|e| e.to_string())?;
            let d = crate::justify::JustifyOptions::default();
            let opts = crate::justify::JustifyOptions {
                profile: a.values.get("--profile").cloned().unwrap_or(d.profile),
                max_justifications: a
                    .number("--max-justifications")?
                    .unwrap_or(d.max_justifications)
                    .max(1),
                max_oracle_calls: a
                    .number("--max-oracle-calls")?
                    .unwrap_or(d.max_oracle_calls)
                    .max(1),
                certificate_dir: a
                    .values
                    .get("--certificate-dir")
                    .map(std::path::PathBuf::from),
                laconic: a.switches.contains("--laconic"),
                max_seconds: a.number("--max-seconds")?,
                prefixes,
            };
            let mut v = crate::justify::justify(
                &graph,
                triple.as_deref(),
                a.switches.contains("--inconsistency"),
                None,
                &opts,
            )
            .map_err(|e| e.to_string())?;
            v["file"] = json!(a.path);
            Ok(v)
        }
        other => Err(format!("not a diagnosis command: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn store(ttl: &str) -> Arc<GraphStore> {
        let g = GraphStore::new();
        g.load_turtle(ttl, None).expect("the fixture must parse");
        Arc::new(g)
    }

    fn fixture(name: &str) -> String {
        std::fs::read_to_string(format!(
            "{}/tests/fixtures/dl-justify/{name}.ttl",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap()
    }

    fn class_names(v: &Value, key: &str) -> BTreeSet<String> {
        v[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["class"].as_str().unwrap().to_string())
            .collect()
    }

    fn opts() -> DiagnoseOptions {
        DiagnoseOptions {
            max_seconds: None,
            max_seconds_per_class: None,
            ..Default::default()
        }
    }

    #[test]
    fn one_root_and_the_two_classes_it_explains() {
        let v = diagnose(&store(&fixture("root-two-derived")), &opts()).unwrap();
        let ns = "http://example.org/rtd#";
        let n = |x: &str| format!("<{ns}{x}>");
        assert_eq!(v["status"], "consistent");
        assert_eq!(class_names(&v, "roots"), BTreeSet::from([n("A")]));
        assert_eq!(class_names(&v, "derived"), BTreeSet::from([n("D"), n("E")]));
        for d in v["derived"].as_array().unwrap() {
            assert_eq!(d["depends_on"], json!([n("A")]), "{d:#}");
            assert_eq!(d["basis"], "complete");
        }
        assert_eq!(v["roots"][0]["basis"], "complete");
        assert_eq!(v["roots"][0]["label"], "A");
        // F is a subclass of B and is satisfiable.
        assert_eq!(v["unsatisfiable_count"], 3);
    }

    #[test]
    fn two_independent_roots_are_both_roots() {
        let v = diagnose(&store(&fixture("two-roots")), &opts()).unwrap();
        let ns = "http://example.org/tr#";
        assert_eq!(
            class_names(&v, "roots"),
            BTreeSet::from([format!("<{ns}A>"), format!("<{ns}P>")])
        );
        assert!(class_names(&v, "derived").is_empty());
    }

    #[test]
    fn an_inconsistent_ontology_is_explained_and_not_sorted() {
        let v = diagnose(&store(&fixture("inconsistent-abox")), &opts()).unwrap();
        assert_eq!(v["status"], "inconsistent");
        assert_eq!(v["inconsistency"]["justification_count"], 2);
        assert_eq!(v["inconsistency"]["complete"], true);
        assert!(v.get("roots").is_none());
    }

    #[test]
    fn a_class_that_could_be_derived_from_an_unsearched_class_is_partial() {
        // A is a root and B ⊑ A is derived. With a list of A's truncated to
        // nothing (one oracle call per class) neither decision is complete.
        let v = diagnose(
            &store(&fixture("root-two-derived")),
            &DiagnoseOptions {
                max_oracle_calls: 1,
                ..opts()
            },
        )
        .unwrap();
        for key in ["roots", "derived"] {
            for c in v[key].as_array().unwrap() {
                assert_eq!(c["basis"], "partial", "{c:#}");
            }
        }
    }

    #[test]
    fn the_same_justification_for_two_classes_makes_two_roots_and_no_cycle() {
        // A ≡ B and A ⊑ ⊥ (via C and its complement): one justification
        // each, the same set apart from the equivalence direction.
        let lists = vec![vec![BTreeSet::from([0, 1])], vec![BTreeSet::from([0, 1])]];
        assert_eq!(depends_on(&lists), vec![Vec::<usize>::new(), Vec::new()]);
        let lists = vec![
            vec![BTreeSet::from([0, 1])],
            vec![BTreeSet::from([0, 1, 2])],
        ];
        assert_eq!(depends_on(&lists), vec![vec![], vec![0]]);
        // Only when EVERY justification of the class contains one of D's.
        let lists = vec![
            vec![BTreeSet::from([0, 1])],
            vec![BTreeSet::from([0, 1, 2]), BTreeSet::from([3, 4])],
        ];
        assert_eq!(depends_on(&lists), vec![Vec::<usize>::new(), Vec::new()]);
    }

    fn has_cycle(deps: &[Vec<usize>]) -> bool {
        // Kahn's algorithm: a cycle leaves nodes with an unmet dependency.
        let n = deps.len();
        let mut pending: Vec<usize> = deps.iter().map(Vec::len).collect();
        let mut done = vec![false; n];
        while let Some(i) = (0..n).find(|&i| !done[i] && pending[i] == 0) {
            done[i] = true;
            for (c, d) in deps.iter().enumerate() {
                if d.contains(&i) {
                    pending[c] -= 1;
                }
            }
        }
        done.iter().any(|d| !d)
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(512))]
        /// Over any lists of sets, the relation has no cycle and some class
        /// with a justification is not derived.
        #[test]
        fn depends_on_is_acyclic_and_leaves_a_root(
            lists in prop::collection::vec(
                prop::collection::vec(prop::collection::btree_set(0usize..6, 0..5), 0..4),
                1..7,
            )
        ) {
            let deps = depends_on(&lists);
            prop_assert!(!has_cycle(&deps), "{lists:?} {deps:?}");
            if lists.iter().any(|l| !l.is_empty()) {
                prop_assert!(
                    (0..lists.len()).any(|c| !lists[c].is_empty() && deps[c].is_empty()),
                    "{lists:?} {deps:?}"
                );
            }
        }
    }

    /// A small random TBox over five classes: subclass edges, disjointness,
    /// intersections and existentials, which is enough to make classes
    /// unsatisfiable in several ways at once.
    fn ontology(axioms: &[(u8, u8, u8, u8)]) -> String {
        let c = |i: u8| format!(":C{}", i % 5);
        let mut s = String::from(
            "@prefix : <http://example.org/gen#> .\n\
             @prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
             @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n",
        );
        for i in 0..5 {
            s.push_str(&format!(":C{i} a owl:Class .\n"));
        }
        s.push_str(":r a owl:ObjectProperty .\n");
        for &(kind, a, b, d) in axioms {
            let line = match kind % 5 {
                0 | 1 => format!("{} rdfs:subClassOf {} .\n", c(a), c(b)),
                2 => format!("{} owl:disjointWith {} .\n", c(a), c(b)),
                3 => format!(
                    "{} rdfs:subClassOf [ owl:intersectionOf ( {} {} ) ] .\n",
                    c(a),
                    c(b),
                    c(d)
                ),
                _ => format!(
                    "{} rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom {} ] .\n",
                    c(a),
                    c(b)
                ),
            };
            s.push_str(&line);
        }
        s
    }

    /// On 160 generated ontologies the diagnosis is acyclic, has a root
    /// whenever a class is unsatisfiable, and names only unsatisfiable
    /// classes as dependencies. The generator is a fixed sequence, and the
    /// counts at the end show the sweep reached the cases that matter.
    #[test]
    fn generated_ontologies_have_roots_and_no_cycle() {
        let mut state: u64 = 0x005e_ed0f_d1a6;
        let mut next = || {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 33) as u8
        };
        let (mut with_unsat, mut with_derived, mut with_two_roots, mut inconsistent) = (0, 0, 0, 0);
        for _ in 0..160 {
            let n = 3 + next() as usize % 6;
            let axioms: Vec<(u8, u8, u8, u8)> =
                (0..n).map(|_| (next(), next(), next(), next())).collect();
            let ttl = ontology(&axioms);
            let v = diagnose(&store(&ttl), &opts()).unwrap();
            if v["status"] == "inconsistent" {
                inconsistent += 1;
                continue;
            }
            assert_eq!(v["status"], "consistent", "{ttl}");
            let roots = class_names(&v, "roots");
            let derived = class_names(&v, "derived");
            let unsat: BTreeSet<String> = roots.union(&derived).cloned().collect();
            assert_eq!(
                unsat.len() as u64,
                v["unsatisfiable_count"].as_u64().unwrap(),
                "{ttl}"
            );
            if !unsat.is_empty() {
                with_unsat += 1;
                assert!(!roots.is_empty(), "{ttl}\n{v:#}");
            }
            if !derived.is_empty() {
                with_derived += 1;
            }
            if roots.len() >= 2 {
                with_two_roots += 1;
            }
            let index: BTreeMap<String, usize> = unsat
                .iter()
                .cloned()
                .enumerate()
                .map(|(i, c)| (c, i))
                .collect();
            let mut deps = vec![Vec::new(); unsat.len()];
            for d in v["derived"].as_array().unwrap() {
                let me = index[d["class"].as_str().unwrap()];
                for on in d["depends_on"].as_array().unwrap() {
                    let on = on.as_str().unwrap();
                    assert!(index.contains_key(on), "{on} is not unsatisfiable\n{ttl}");
                    deps[me].push(index[on]);
                }
            }
            assert!(!has_cycle(&deps), "{ttl}");
        }
        assert!(
            with_unsat >= 40,
            "only {with_unsat} had an unsatisfiable class"
        );
        assert!(
            with_derived >= 15,
            "only {with_derived} had a derived class"
        );
        assert!(with_two_roots >= 5, "only {with_two_roots} had two roots");
        eprintln!(
            "unsat {with_unsat}, derived {with_derived}, two roots {with_two_roots}, inconsistent {inconsistent}"
        );
    }
}
