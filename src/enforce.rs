// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

use crate::graph::GraphStore;
use crate::state::StateDb;
use std::sync::Arc;

/// The rule packs this file defines. Any other name is a pack only once a
/// custom rule is stored under it (#456): an unknown name used to run zero
/// rules and report `compliance: 1.0`, a perfect score for checking nothing.
pub const BUILTIN_PACKS: &[&str] = &["generic", "boro", "value_partition", "hierarchy", "ies4"];

const RDFS_SUBCLASS: &str = "http://www.w3.org/2000/01/rdf-schema#subClassOf";
const OWL_EQUIVALENT_CLASS: &str = "http://www.w3.org/2002/07/owl#equivalentClass";

/// Design pattern enforcement with built-in and custom rule packs.
pub struct Enforcer {
    db: StateDb,
    graph: Arc<GraphStore>,
}

impl Enforcer {
    pub fn new(db: StateDb, graph: Arc<GraphStore>) -> Self {
        Self { db, graph }
    }

    /// Run enforcement for a rule pack. Built-in packs: "generic", "boro", "value_partition",
    /// "hierarchy", "ies4". Custom rules stored in SQLite are also checked for the given
    /// pack name.
    pub fn enforce(&self, rule_pack: &str) -> anyhow::Result<String> {
        self.enforce_with_feedback(rule_pack, None)
    }

    /// Run enforcement with optional feedback-based suppression.
    pub fn enforce_with_feedback(&self, rule_pack: &str, feedback_db: Option<&StateDb>) -> anyhow::Result<String> {
        if !BUILTIN_PACKS.contains(&rule_pack) && self.custom_rule_count(rule_pack) == 0 {
            anyhow::bail!(
                "unknown rule pack '{rule_pack}'. Built-in packs: {}. A custom pack exists once \
                 a rule is stored under its name.",
                BUILTIN_PACKS.join(", ")
            );
        }
        let mut violations = Vec::new();
        let mut total_rules = 0u32;
        let mut passed_rules = 0u32;

        match rule_pack {
            "generic" => self.run_generic_rules(&mut violations, &mut total_rules, &mut passed_rules),
            "boro" => self.run_boro_rules(&mut violations, &mut total_rules, &mut passed_rules),
            "value_partition" => self.run_value_partition_rules(&mut violations, &mut total_rules, &mut passed_rules),
            "hierarchy" => self.run_hierarchy_rules(&mut violations, &mut total_rules, &mut passed_rules),
            "ies4" => self.run_ies4_rules(&mut violations, &mut total_rules, &mut passed_rules),
            _ => {}
        }

        // Also run custom rules for this pack
        self.run_custom_rules(rule_pack, &mut violations, &mut total_rules, &mut passed_rules);

        let (filtered_violations, suppressed) =
            crate::feedback::apply_feedback(feedback_db, "enforce", "rule", violations);

        let compliance = if total_rules > 0 {
            passed_rules as f64 / total_rules as f64
        } else {
            1.0
        };

        let result = serde_json::json!({
            "rule_pack": rule_pack,
            "violations": filtered_violations,
            "total_rules": total_rules,
            "passed_rules": passed_rules,
            "compliance": compliance,
            "suppressed_count": suppressed.len(),
            "suppressed": suppressed,
        });

        Ok(result.to_string())
    }

    /// Add a custom SPARQL rule to the database.
    pub fn add_custom_rule(&self, id: &str, rule_pack: &str, query: &str, severity: &str, message: &str) {
        let conn = self.db.conn();
        let _ = conn.execute(
            "INSERT OR REPLACE INTO enforce_rules (id, rule_pack, query, severity, message, enabled) \
             VALUES (?1, ?2, ?3, ?4, ?5, 1)",
            rusqlite::params![id, rule_pack, query, severity, message],
        );
    }

    fn run_generic_rules(&self, violations: &mut Vec<serde_json::Value>, total: &mut u32, passed: &mut u32) {
        // Rule: orphan classes (no subclass parent, not used as domain/range)
        self.check_orphan_classes(violations, total, passed);
        // Rule: missing domain
        self.check_missing_domain(violations, total, passed);
        // Rule: missing range
        self.check_missing_range(violations, total, passed);
        // Rule: missing label
        self.check_missing_label(violations, total, passed);
        // Rule: competing modelling patterns (issue #94)
        self.check_competing_patterns(violations, total, passed);
        // Structural faults, at error severity so the gate fails on them (#456).
        self.check_subclass_cycles(violations, total, passed);
        self.check_undeclared_superclasses(violations, total, passed);
    }

    fn custom_rule_count(&self, rule_pack: &str) -> u64 {
        self.db
            .conn()
            .query_row(
                "SELECT COUNT(*) FROM enforce_rules WHERE rule_pack = ?1",
                rusqlite::params![rule_pack],
                |r| r.get::<_, i64>(0),
            )
            .map(|n| n.max(0) as u64)
            .unwrap_or(0)
    }

    /// A class that is a proper subclass of itself through `rdfs:subClassOf`
    /// (OOPS! pitfall P06, rated critical). Every class on the cycle is made
    /// equivalent to the others, which is almost never what was meant.
    ///
    /// The store is read as it stands, inferences included, because the CLI and
    /// `batch` reason into the default graph and an asserted triple cannot be
    /// told from an inferred one there. So the check tolerates what reasoning
    /// adds: OWL-RL turns `owl:equivalentClass` into mutual `rdfs:subClassOf`
    /// (scm-eqc1, then rdfs11 along a chain), and that is not a cycle. Classes
    /// joined by `owl:equivalentClass`, transitively, are merged into one node
    /// first; a cycle is a strongly connected set of two or more merged nodes.
    /// A cycle that only an equivalence explains disappears, and a cycle that
    /// goes beyond one does not.
    fn check_subclass_cycles(&self, violations: &mut Vec<serde_json::Value>, total: &mut u32, passed: &mut u32) {
        use std::collections::{BTreeMap, BTreeSet};
        *total += 1;
        let edges = self.query_pairs(&format!(
            "SELECT DISTINCT ?a ?b WHERE {{ ?a <{RDFS_SUBCLASS}> ?b . FILTER(isIRI(?a) && isIRI(?b) && ?a != ?b) }}"
        ));
        if edges.is_empty() {
            *passed += 1;
            return;
        }
        let equivalences = self.query_pairs(&format!(
            "SELECT DISTINCT ?a ?b WHERE {{ ?a <{OWL_EQUIVALENT_CLASS}> ?b . FILTER(isIRI(?a) && isIRI(?b)) }}"
        ));

        // Union-find over the equivalences, on names, deterministic.
        let mut parent: BTreeMap<String, String> = BTreeMap::new();
        fn find(parent: &mut BTreeMap<String, String>, x: &str) -> String {
            let mut root = x.to_string();
            while let Some(p) = parent.get(&root).filter(|p| **p != root) {
                root = p.clone();
            }
            let mut cur = x.to_string();
            while cur != root {
                let next = parent.get(&cur).cloned().unwrap_or_else(|| root.clone());
                parent.insert(cur, root.clone());
                cur = next;
            }
            root
        }
        for (a, b) in &equivalences {
            let (ra, rb) = (find(&mut parent, a), find(&mut parent, b));
            if ra != rb {
                let (lo, hi) = if ra < rb { (ra, rb) } else { (rb, ra) };
                parent.insert(hi, lo);
            }
        }

        // The subclass graph over merged nodes.
        let mut members: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut succ: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (a, b) in &edges {
            let (ra, rb) = (find(&mut parent, a), find(&mut parent, b));
            members.entry(ra.clone()).or_default().insert(a.clone());
            members.entry(rb.clone()).or_default().insert(b.clone());
            if ra != rb {
                succ.entry(ra.clone()).or_default().insert(rb.clone());
            }
            succ.entry(rb).or_default();
        }

        // Tarjan, iterative, over a deterministic node order.
        let nodes: Vec<String> = succ.keys().cloned().collect();
        let idx: BTreeMap<&str, usize> = nodes.iter().enumerate().map(|(i, n)| (n.as_str(), i)).collect();
        let adj: Vec<Vec<usize>> = nodes
            .iter()
            .map(|n| succ[n].iter().map(|m| idx[m.as_str()]).collect())
            .collect();
        let n = nodes.len();
        let (mut index, mut low, mut on_stack) = (vec![usize::MAX; n], vec![0usize; n], vec![false; n]);
        let (mut stack, mut next_index, mut sccs) = (Vec::new(), 0usize, Vec::<Vec<usize>>::new());
        for start in 0..n {
            if index[start] != usize::MAX {
                continue;
            }
            let mut work: Vec<(usize, usize)> = vec![(start, 0)];
            while let Some(&mut (v, ref mut i)) = work.last_mut() {
                if *i == 0 && index[v] == usize::MAX {
                    index[v] = next_index;
                    low[v] = next_index;
                    next_index += 1;
                    stack.push(v);
                    on_stack[v] = true;
                }
                if let Some(&w) = adj[v].get(*i) {
                    *i += 1;
                    if index[w] == usize::MAX {
                        work.push((w, 0));
                    } else if on_stack[w] {
                        low[v] = low[v].min(index[w]);
                    }
                    continue;
                }
                work.pop();
                if let Some(&(u, _)) = work.last() {
                    low[u] = low[u].min(low[v]);
                }
                if low[v] == index[v] {
                    let mut scc = Vec::new();
                    while let Some(w) = stack.pop() {
                        on_stack[w] = false;
                        scc.push(w);
                        if w == v {
                            break;
                        }
                    }
                    if scc.len() > 1 {
                        sccs.push(scc);
                    }
                }
            }
        }

        if sccs.is_empty() {
            *passed += 1;
            return;
        }
        for scc in sccs {
            let classes: BTreeSet<String> = scc
                .iter()
                .flat_map(|&i| members.get(&nodes[i]).cloned().unwrap_or_default())
                .collect();
            for class in &classes {
                let others: Vec<String> =
                    classes.iter().filter(|c| *c != class).map(|c| format!("<{c}>")).collect();
                violations.push(serde_json::json!({
                    "rule": "subclass_cycle",
                    "severity": "error",
                    "entity": class,
                    "cycle": classes.iter().collect::<Vec<_>>(),
                    "message": format!(
                        "Class is in an rdfs:subClassOf cycle with {}. A cycle makes every class on it \
                         equivalent (OOPS! P06). If equivalence is meant, state owl:equivalentClass.",
                        others.join(", ")
                    ),
                }));
            }
        }
    }

    /// A superclass the store never declares as a class. The class
    /// declaration is how a reader, and an OWL 2 DL tool, tells a class from a
    /// typo or from a term of an ontology that was never loaded.
    fn check_undeclared_superclasses(&self, violations: &mut Vec<serde_json::Value>, total: &mut u32, passed: &mut u32) {
        *total += 1;
        let query = format!(
            "SELECT DISTINCT ?b ?a WHERE {{ \
               ?a <{RDFS_SUBCLASS}> ?b . FILTER(isIRI(?b) && ?a != ?b) \
               FILTER(?b NOT IN (<http://www.w3.org/2002/07/owl#Thing>, \
                                 <http://www.w3.org/2000/01/rdf-schema#Resource>)) \
               FILTER NOT EXISTS {{ ?b a <http://www.w3.org/2002/07/owl#Class> }} \
               FILTER NOT EXISTS {{ ?b a <http://www.w3.org/2000/01/rdf-schema#Class> }} \
             }} ORDER BY ?b ?a"
        );
        let mut by_super: std::collections::BTreeMap<String, Vec<String>> = Default::default();
        for (b, a) in self.query_pairs(&query) {
            by_super.entry(b).or_default().push(a);
        }
        if by_super.is_empty() {
            *passed += 1;
            return;
        }
        for (b, subs) in by_super {
            let named: Vec<String> = subs.iter().take(3).map(|s| format!("<{s}>")).collect();
            let more = subs.len().saturating_sub(3);
            violations.push(serde_json::json!({
                "rule": "undeclared_superclass",
                "severity": "error",
                "entity": b,
                "message": format!(
                    "Used as the superclass of {}{} and never declared as owl:Class or rdfs:Class. \
                     Declare it, or load the ontology that does.",
                    named.join(", "),
                    if more > 0 { format!(" and {more} more") } else { String::new() }
                ),
            }));
        }
    }

    /// Two-variable SELECT over the union of graphs, as `query_iris` reads one.
    fn query_pairs(&self, query: &str) -> Vec<(String, String)> {
        let Ok(json) = self.graph.sparql_select_union(query) else {
            return Vec::new();
        };
        let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&json) else {
            return Vec::new();
        };
        let vars: Vec<&str> = parsed["variables"]
            .as_array()
            .map(|v| v.iter().filter_map(|x| x.as_str()).collect())
            .unwrap_or_default();
        let (Some(x), Some(y)) = (vars.first().copied(), vars.get(1).copied()) else {
            return Vec::new();
        };
        let x = x.trim_start_matches('?');
        let y = y.trim_start_matches('?');
        let clean = |s: &str| s.trim_matches(|c| c == '<' || c == '>').to_string();
        parsed["results"]
            .as_array()
            .map(|rows| {
                rows.iter()
                    .filter_map(|r| Some((clean(r[x].as_str()?), clean(r[y].as_str()?))))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// A subclass partition and an attribute class for the same notion can
    /// coexist after a merge of independently authored vocabularies:
    /// `:AdherentX`/`:SuspensionX` under `:X` with disjointness, AND a
    /// competing `:XType`. Both parse and lint clean, but an extractor
    /// constrained to the merged vocabulary reliably picks the attribute
    /// class, the one form disjointness cannot reach, so contradiction
    /// detection is silently disabled. Status/State suffixes are exempt:
    /// a status is a property of a thing over time, not a kind of thing.
    fn check_competing_patterns(&self, violations: &mut Vec<serde_json::Value>, total: &mut u32, passed: &mut u32) {
        *total += 1;
        const KIND_SUFFIXES: [&str; 5] = ["Type", "Kind", "Category", "Mode", "Variant"];

        // Parents with two or more subclasses of which at least one pair is
        // declared disjoint: a real partition, not merely a hierarchy.
        let query = "SELECT DISTINCT ?parent WHERE {             ?a <http://www.w3.org/2000/01/rdf-schema#subClassOf> ?parent .             ?b <http://www.w3.org/2000/01/rdf-schema#subClassOf> ?parent .             FILTER(?a != ?b)             { ?a <http://www.w3.org/2002/07/owl#disjointWith> ?b } UNION             { ?b <http://www.w3.org/2002/07/owl#disjointWith> ?a }         }";
        let parents = self.query_iris(query, "parent");

        let class_query = "SELECT DISTINCT ?c WHERE {             { ?c a <http://www.w3.org/2002/07/owl#Class> } UNION             { ?c <http://www.w3.org/2000/01/rdf-schema#subClassOf> ?x }         }";
        let classes: std::collections::HashSet<String> =
            self.query_iris(class_query, "c").into_iter().collect();

        let mut found = false;
        for parent in parents {
            for suffix in KIND_SUFFIXES {
                let candidate = format!("{parent}{suffix}");
                if classes.contains(&candidate) {
                    found = true;
                    violations.push(serde_json::json!({
                        "rule": "competing_modelling_pattern",
                        "severity": "warning",
                        "entity": candidate,
                        "message": format!(
                            "Attribute class competes with the disjoint subclass partition under <{parent}>:                              extraction will use the attribute class, which disjointness cannot reach,                              silently disabling contradiction detection. Keep the partition; drop or                              merge the attribute class."),
                    }));
                }
            }
        }
        if !found {
            *passed += 1;
        }
    }

    fn check_orphan_classes(&self, violations: &mut Vec<serde_json::Value>, total: &mut u32, passed: &mut u32) {
        *total += 1;
        let query = "SELECT DISTINCT ?c WHERE { \
            ?c a <http://www.w3.org/2002/07/owl#Class> . \
            FILTER(isIRI(?c)) \
            FILTER NOT EXISTS { ?c <http://www.w3.org/2000/01/rdf-schema#subClassOf> ?parent } \
            FILTER NOT EXISTS { ?child <http://www.w3.org/2000/01/rdf-schema#subClassOf> ?c } \
            FILTER NOT EXISTS { ?p <http://www.w3.org/2000/01/rdf-schema#domain> ?c } \
            FILTER NOT EXISTS { ?p <http://www.w3.org/2000/01/rdf-schema#range> ?c } \
            FILTER NOT EXISTS { ?c <http://www.w3.org/2002/07/owl#equivalentClass> ?eq } \
            FILTER NOT EXISTS { ?eq2 <http://www.w3.org/2002/07/owl#equivalentClass> ?c } \
            FILTER NOT EXISTS { ?c <http://www.w3.org/2002/07/owl#disjointWith> ?dj } \
        }";

        let orphans = self.query_iris(query, "c");
        if orphans.is_empty() {
            *passed += 1;
        } else {
            for orphan in orphans {
                violations.push(serde_json::json!({
                    "rule": "orphan_class",
                    "severity": "warning",
                    "entity": orphan,
                    "message": "Class has no parent, children, or property references",
                }));
            }
        }
    }

    fn check_missing_domain(&self, violations: &mut Vec<serde_json::Value>, total: &mut u32, passed: &mut u32) {
        *total += 1;
        let query = "SELECT DISTINCT ?p WHERE { \
            { ?p a <http://www.w3.org/2002/07/owl#ObjectProperty> } UNION \
            { ?p a <http://www.w3.org/2002/07/owl#DatatypeProperty> } \
            FILTER(isIRI(?p)) \
            FILTER NOT EXISTS { ?p <http://www.w3.org/2000/01/rdf-schema#domain> ?d } \
        }";

        let props = self.query_iris(query, "p");
        if props.is_empty() {
            *passed += 1;
        } else {
            for prop in props {
                violations.push(serde_json::json!({
                    "rule": "missing_domain",
                    "severity": "warning",
                    "entity": prop,
                    "message": "Property has no rdfs:domain",
                }));
            }
        }
    }

    fn check_missing_range(&self, violations: &mut Vec<serde_json::Value>, total: &mut u32, passed: &mut u32) {
        *total += 1;
        let query = "SELECT DISTINCT ?p WHERE { \
            { ?p a <http://www.w3.org/2002/07/owl#ObjectProperty> } UNION \
            { ?p a <http://www.w3.org/2002/07/owl#DatatypeProperty> } \
            FILTER(isIRI(?p)) \
            FILTER NOT EXISTS { ?p <http://www.w3.org/2000/01/rdf-schema#range> ?r } \
        }";

        let props = self.query_iris(query, "p");
        if props.is_empty() {
            *passed += 1;
        } else {
            for prop in props {
                violations.push(serde_json::json!({
                    "rule": "missing_range",
                    "severity": "warning",
                    "entity": prop,
                    "message": "Property has no rdfs:range",
                }));
            }
        }
    }

    fn check_missing_label(&self, violations: &mut Vec<serde_json::Value>, total: &mut u32, passed: &mut u32) {
        *total += 1;
        let query = "SELECT DISTINCT ?c WHERE { \
            ?c a <http://www.w3.org/2002/07/owl#Class> . \
            FILTER(isIRI(?c)) \
            FILTER NOT EXISTS { ?c <http://www.w3.org/2000/01/rdf-schema#label> ?l } \
        }";

        let classes = self.query_iris(query, "c");
        if classes.is_empty() {
            *passed += 1;
        } else {
            for cls in classes {
                violations.push(serde_json::json!({
                    "rule": "missing_label",
                    "severity": "info",
                    "entity": cls,
                    "message": "Class has no rdfs:label",
                }));
            }
        }
    }

    /// IES4 design-pattern enforcement (Information Exchange Standard, the UK
    /// cross-sector ontology framework custodied by DBT since March 2025;
    /// canonical home `IES-Org/ont-ies`). Three rules that go beyond the
    /// existing BORO pack:
    ///
    /// 1. **4D identity uniqueness** — a class cannot be both `ies:Particular`
    ///    and `ies:ClassOfEntity` (the type-vs-token distinction is
    ///    foundational to IES's 4D mereology).
    /// 2. **State has subject** — a class subclassing `ies:State` should
    ///    declare or appear with `ies:isStateOf` linking it to an entity
    ///    (the state pattern is meaningless without its bearer).
    /// 3. **Event has participant pattern** — a class subclassing `ies:Event`
    ///    should appear as range of some property implementing the
    ///    participant pattern (`ies:isParticipantIn`, `ies:involves`, etc.),
    ///    OR have at least one declared subclass-of-Event participant
    ///    (events without participants are incomplete IES4 model).
    ///
    /// Academic grounding: FOUST 7 paper "Comparing IES and BORO"
    /// (CEUR Vol-4176, JOWO 2024). Closes #24.
    fn run_ies4_rules(&self, violations: &mut Vec<serde_json::Value>, total: &mut u32, passed: &mut u32) {
        const IES_NS: &str = "http://ies.data.gov.uk/ontology/ies4#";

        // Rule 1: 4D identity uniqueness — class is BOTH Particular and ClassOfEntity.
        *total += 1;
        let q = format!(
            "SELECT DISTINCT ?c WHERE {{ \
                ?c <http://www.w3.org/2000/01/rdf-schema#subClassOf> <{ies}Particular> . \
                ?c <http://www.w3.org/2000/01/rdf-schema#subClassOf> <{ies}ClassOfEntity> . \
            }}",
            ies = IES_NS
        );
        let overlap = self.query_iris(&q, "c");
        if overlap.is_empty() {
            *passed += 1;
        } else {
            for cls in overlap {
                violations.push(serde_json::json!({
                    "rule": "ies4_particular_class_overlap",
                    "severity": "error",
                    "entity": cls,
                    "message": "IES4 4D principle violation: class is subclass of both ies:Particular and ies:ClassOfEntity (type-vs-token clash)",
                }));
            }
        }

        // Rule 2: State has subject — class subclasses ies:State but no
        // ies:isStateOf usage anywhere targets it as state-side.
        *total += 1;
        let q = format!(
            "SELECT DISTINCT ?state WHERE {{ \
                ?state <http://www.w3.org/2000/01/rdf-schema#subClassOf> <{ies}State> . \
                FILTER NOT EXISTS {{ \
                    {{ ?state <http://www.w3.org/2000/01/rdf-schema#subClassOf> ?r . \
                       ?r <http://www.w3.org/2002/07/owl#onProperty> <{ies}isStateOf> . }} \
                    UNION \
                    {{ ?indiv a ?state . ?indiv <{ies}isStateOf> ?bearer . }} \
                }} \
            }}",
            ies = IES_NS
        );
        let states = self.query_iris(&q, "state");
        if states.is_empty() {
            *passed += 1;
        } else {
            for s in states {
                violations.push(serde_json::json!({
                    "rule": "ies4_state_without_subject",
                    "severity": "warning",
                    "entity": s,
                    "message": "IES4 State subclass has no ies:isStateOf restriction or instance-level usage — the state pattern requires a bearer (Entity it is a state of)",
                }));
            }
        }

        // Rule 3: Event has participant pattern — class subclasses ies:Event
        // but no restriction or instance-level usage links a participant via
        // ies:isParticipantIn / ies:involvesParticipant.
        *total += 1;
        let q = format!(
            "SELECT DISTINCT ?ev WHERE {{ \
                ?ev <http://www.w3.org/2000/01/rdf-schema#subClassOf> <{ies}Event> . \
                FILTER NOT EXISTS {{ \
                    {{ ?ev <http://www.w3.org/2000/01/rdf-schema#subClassOf> ?r . \
                       ?r <http://www.w3.org/2002/07/owl#onProperty> ?prop . \
                       FILTER(?prop IN (<{ies}isParticipantIn>, <{ies}involvesParticipant>, <{ies}hasParticipant>)) }} \
                    UNION \
                    {{ ?indiv a ?ev . \
                       {{ ?indiv <{ies}isParticipantIn> ?_ }} UNION \
                       {{ ?_ <{ies}involvesParticipant> ?indiv }} UNION \
                       {{ ?_ <{ies}hasParticipant> ?indiv }} }} \
                }} \
            }}",
            ies = IES_NS
        );
        let events = self.query_iris(&q, "ev");
        if events.is_empty() {
            *passed += 1;
        } else {
            for e in events {
                violations.push(serde_json::json!({
                    "rule": "ies4_event_without_participant",
                    "severity": "warning",
                    "entity": e,
                    "message": "IES4 Event subclass has no participant restriction or instance — events require participants to be meaningful in the 4D model",
                }));
            }
        }
    }

    fn run_boro_rules(&self, violations: &mut Vec<serde_json::Value>, total: &mut u32, passed: &mut u32) {
        // BORO rule: entities that subclass ies:Entity must have a corresponding State class
        *total += 1;
        let query = "SELECT DISTINCT ?entity WHERE { \
            ?entity <http://www.w3.org/2000/01/rdf-schema#subClassOf> <http://ies.data.gov.uk/ontology/ies4#Entity> . \
            FILTER NOT EXISTS { \
                ?state <http://www.w3.org/2000/01/rdf-schema#subClassOf> <http://ies.data.gov.uk/ontology/ies4#State> . \
                ?state <http://www.w3.org/2000/01/rdf-schema#subClassOf> ?entity . \
            } \
        }";

        let entities = self.query_iris(query, "entity");
        if entities.is_empty() {
            *passed += 1;
        } else {
            for entity in entities {
                violations.push(serde_json::json!({
                    "rule": "missing_state_class",
                    "severity": "error",
                    "entity": entity,
                    "message": "BORO: Entity subclass has no corresponding State class",
                }));
            }
        }
    }

    fn run_value_partition_rules(&self, violations: &mut Vec<serde_json::Value>, total: &mut u32, passed: &mut u32) {
        // Find classes that have multiple subclasses (partition candidates)
        let parent_query = "SELECT DISTINCT ?parent WHERE { \
            ?child1 <http://www.w3.org/2000/01/rdf-schema#subClassOf> ?parent . \
            ?child2 <http://www.w3.org/2000/01/rdf-schema#subClassOf> ?parent . \
            FILTER(?child1 != ?child2) \
            FILTER NOT EXISTS { ?parent <http://www.w3.org/2000/01/rdf-schema#subClassOf> ?grandparent } \
        }";

        let parents = self.query_iris(parent_query, "parent");

        for parent in &parents {
            // Get children of this parent
            let children_query = format!(
                "SELECT DISTINCT ?child WHERE {{ ?child <http://www.w3.org/2000/01/rdf-schema#subClassOf> <{}> }}",
                parent
            );
            let children = self.query_iris(&children_query, "child");

            if children.len() < 2 {
                continue;
            }

            // Check if children are pairwise disjoint
            *total += 1;
            let mut all_disjoint = true;
            for i in 0..children.len() {
                for j in (i + 1)..children.len() {
                    let disjoint_query = format!(
                        "ASK {{ <{}> <http://www.w3.org/2002/07/owl#disjointWith> <{}> }}",
                        children[i], children[j]
                    );
                    if let Ok(result) = self.graph.sparql_select_union(&disjoint_query)
                        && !result.contains("true") {
                            all_disjoint = false;
                            break;
                        }
                }
                if !all_disjoint {
                    break;
                }
            }

            if all_disjoint {
                *passed += 1;
            } else {
                violations.push(serde_json::json!({
                    "rule": "partition_not_disjoint",
                    "severity": "warning",
                    "entity": parent,
                    "message": format!("Value partition: children of {} are not pairwise disjoint", parent),
                }));
            }
        }
    }

    fn run_hierarchy_rules(&self, violations: &mut Vec<serde_json::Value>, total: &mut u32, passed: &mut u32) {
        // Rule 1: Flat hierarchy — classes with too many direct children (>5)
        // These are candidates for intermediate grouping classes.
        *total += 1;
        let flat_query = "SELECT ?parent (COUNT(DISTINCT ?child) AS ?count) WHERE { \
            ?child <http://www.w3.org/2000/01/rdf-schema#subClassOf> ?parent . \
            ?child a ?type . \
            FILTER(?type IN (<http://www.w3.org/2002/07/owl#Class>, <http://www.w3.org/2000/01/rdf-schema#Class>)) \
        } GROUP BY ?parent HAVING (COUNT(DISTINCT ?child) > 5) ORDER BY DESC(?count)";

        let flat_parents = self.query_flat_hierarchy(flat_query);
        if flat_parents.is_empty() {
            *passed += 1;
        } else {
            for (parent, count, children) in &flat_parents {
                violations.push(serde_json::json!({
                    "rule": "flat_hierarchy",
                    "severity": "info",
                    "entity": parent,
                    "message": format!(
                        "Flat hierarchy: {} has {} direct children. Consider adding intermediate grouping classes to deepen the subClassOf chain and improve RDFS inference. Children: {}",
                        parent, count, children.join(", ")
                    ),
                    "children_count": count,
                    "children": children,
                }));
            }
        }

        // Rule 2: Shallow max depth — hierarchy should be at least 3 levels deep
        *total += 1;
        let depth_query = "SELECT (MAX(?depth) AS ?max_depth) WHERE { \
            SELECT ?class (COUNT(?ancestor) AS ?depth) WHERE { \
                ?class <http://www.w3.org/2000/01/rdf-schema#subClassOf>+ ?ancestor . \
            } GROUP BY ?class \
        }";

        if let Ok(json) = self.graph.sparql_select_union(depth_query)
            && let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&json)
            && let Some(results) = parsed["results"].as_array()
            && let Some(first) = results.first()
            && let Some(depth_str) = first["max_depth"].as_str()
        {
            let depth: f64 = depth_str
                .split('"')
                .nth(1)
                .unwrap_or(depth_str)
                .parse()
                .unwrap_or(0.0);
            if depth >= 3.0 {
                *passed += 1;
            } else {
                violations.push(serde_json::json!({
                    "rule": "shallow_hierarchy",
                    "severity": "warning",
                    "entity": "graph",
                    "message": format!(
                        "Shallow hierarchy: max depth is {:.0}. Ontologies with deeper hierarchies produce richer RDFS inference. Consider adding intermediate grouping classes.",
                        depth
                    ),
                    "max_depth": depth,
                }));
            }
        } else {
            *passed += 1; // Can't determine depth — don't penalize
        }

        // Rule 3: Low average depth — average should be above 2.0
        *total += 1;
        let avg_query = "SELECT (AVG(?depth) AS ?avg_depth) WHERE { \
            SELECT ?class (COUNT(?ancestor) AS ?depth) WHERE { \
                ?class <http://www.w3.org/2000/01/rdf-schema#subClassOf>+ ?ancestor . \
            } GROUP BY ?class \
        }";

        if let Ok(json) = self.graph.sparql_select_union(avg_query)
            && let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&json)
            && let Some(results) = parsed["results"].as_array()
            && let Some(first) = results.first()
            && let Some(avg_str) = first["avg_depth"].as_str()
        {
            let avg: f64 = avg_str
                .split('"')
                .nth(1)
                .unwrap_or(avg_str)
                .parse()
                .unwrap_or(0.0);
            if avg >= 2.0 {
                *passed += 1;
            } else {
                violations.push(serde_json::json!({
                    "rule": "low_avg_depth",
                    "severity": "info",
                    "entity": "graph",
                    "message": format!(
                        "Low average hierarchy depth: {:.2}. An average above 2.0 indicates well-structured intermediate groupings that produce richer RDFS inference.",
                        avg
                    ),
                    "avg_depth": avg,
                }));
            }
        } else {
            *passed += 1;
        }

        // Rule 4: RDFS inference potential — estimate inferred triples vs raw
        *total += 1;
        let raw_query = "SELECT (COUNT(*) AS ?count) WHERE { ?s ?p ?o }";
        let subclass_query = "SELECT (COUNT(*) AS ?count) WHERE { \
            ?s <http://www.w3.org/2000/01/rdf-schema#subClassOf> ?o \
        }";

        let raw_count = self.query_count(raw_query);
        let subclass_count = self.query_count(subclass_query);

        if raw_count > 0 {
            let ratio = subclass_count as f64 / raw_count as f64;
            if ratio >= 0.05 {
                // At least 5% of triples are subClassOf — good hierarchy density
                *passed += 1;
            } else {
                violations.push(serde_json::json!({
                    "rule": "low_hierarchy_density",
                    "severity": "info",
                    "entity": "graph",
                    "message": format!(
                        "Low hierarchy density: only {:.1}% of triples are rdfs:subClassOf ({} of {}). Dense hierarchies drive richer RDFS inference.",
                        ratio * 100.0, subclass_count, raw_count
                    ),
                    "subclass_count": subclass_count,
                    "total_triples": raw_count,
                    "density_pct": ratio * 100.0,
                }));
            }
        } else {
            *passed += 1;
        }
    }

    fn query_flat_hierarchy(&self, query: &str) -> Vec<(String, u64, Vec<String>)> {
        let mut results = Vec::new();
        if let Ok(json) = self.graph.sparql_select_union(query)
            && let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&json)
            && let Some(rows) = parsed["results"].as_array()
        {
            for row in rows {
                let parent = row["parent"]
                    .as_str()
                    .unwrap_or("")
                    .trim_matches(|c| c == '<' || c == '>')
                    .to_string();
                let count: u64 = row["count"]
                    .as_str()
                    .unwrap_or("0")
                    .split('"')
                    .nth(1)
                    .unwrap_or("0")
                    .parse()
                    .unwrap_or(0);

                // Get the children names
                let children_query = format!(
                    "SELECT ?child WHERE {{ ?child <http://www.w3.org/2000/01/rdf-schema#subClassOf> <{}> }}",
                    parent
                );
                let children = self.query_iris(&children_query, "child");
                let short_children: Vec<String> = children
                    .iter()
                    .map(|c| c.rsplit_once('#').or(c.rsplit_once('/')).map(|(_, n)| n.to_string()).unwrap_or(c.clone()))
                    .collect();

                results.push((parent, count, short_children));
            }
        }
        results
    }

    fn query_count(&self, query: &str) -> u64 {
        if let Ok(json) = self.graph.sparql_select_union(query)
            && let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&json)
            && let Some(results) = parsed["results"].as_array()
            && let Some(first) = results.first()
            && let Some(count_str) = first["count"].as_str()
        {
            count_str
                .split('"')
                .nth(1)
                .unwrap_or(count_str)
                .parse()
                .unwrap_or(0)
        } else {
            0
        }
    }

    fn run_custom_rules(&self, rule_pack: &str, violations: &mut Vec<serde_json::Value>, total: &mut u32, passed: &mut u32) {
        let conn = self.db.conn();
        let mut stmt = conn
            .prepare("SELECT id, query, severity, message FROM enforce_rules WHERE rule_pack = ?1 AND enabled = 1")
            .unwrap();

        let rules: Vec<(String, String, String, String)> = stmt
            .query_map(rusqlite::params![rule_pack], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?.unwrap_or_default(),
                ))
            })
            .unwrap()
            .filter_map(|r| r.ok())
            .collect();

        for (id, query, severity, message) in rules {
            *total += 1;
            if let Ok(result) = self.graph.sparql_select(&query) {
                // ASK query: true = violation
                if result.contains("\"result\":true") || result.contains("\"result\": true") {
                    violations.push(serde_json::json!({
                        "rule": id,
                        "severity": severity,
                        "entity": "graph",
                        "message": message,
                    }));
                } else {
                    *passed += 1;
                }
            }
        }
    }

    fn query_iris(&self, query: &str, var: &str) -> Vec<String> {
        if let Ok(json) = self.graph.sparql_select_union(query)
            && let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&json)
                && let Some(results) = parsed["results"].as_array() {
                    return results
                        .iter()
                        .filter_map(|r| {
                            r[var].as_str().map(|s| s.trim_matches(|c| c == '<' || c == '>').to_string())
                        })
                        .collect();
                }
        Vec::new()
    }
}
