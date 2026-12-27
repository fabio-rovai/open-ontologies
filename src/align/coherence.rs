// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Coherence repair for `align`.
//!
//! A row that `align` writes is a bridge: once `A owl:equivalentClass B` is in
//! the store, everything under A falls under B and the other way round. A set
//! of bridges can make an entity of either ontology fall under two classes the
//! ontologies declare disjoint, and the merged ontology then has an
//! unsatisfiable class or is inconsistent, although each bridge on its own
//! looked right.
//!
//! This module reads the named hierarchy of both ontologies (subclass,
//! equivalence, intersection members, a disjoint union's members, the types of
//! individuals) and their disjointness axioms, finds every entity that reaches
//! two disjoint classes only by crossing bridges, and holds the weakest bridge
//! on those paths back for review until no such entity is left. The search is
//! propositional, as in LogMap's repair (Jiménez-Ruiz and Cuenca Grau, ISWC
//! 2011): each conflict it reports is entailed, and a conflict that needs more
//! than the named hierarchy to see is not found.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use crate::graph::GraphStore;

const PREFIXES: &str = "PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
PREFIX owl: <http://www.w3.org/2002/07/owl#>
";

/// Whether a row's relation makes it a bridge, and if so whether it runs both
/// ways. `skos:exactMatch` is read as the equivalence the row proposes.
fn bridge_runs_both_ways(relation: &str) -> Option<bool> {
    match relation {
        "owl:equivalentClass" | "skos:exactMatch" | "owl:sameAs" => Some(true),
        "rdfs:subClassOf" => Some(false),
        _ => None,
    }
}

/// Run a two-variable SELECT over every graph of `store`.
fn select_pairs(store: &GraphStore, body: &str) -> anyhow::Result<Vec<(String, String)>> {
    let json = store.sparql_select_union(&format!("{PREFIXES}SELECT ?a ?b WHERE {{ {body} }}"))?;
    let value: serde_json::Value = serde_json::from_str(&json)?;
    let strip = |t: &str| t.trim_matches(|c| c == '<' || c == '>').to_string();
    Ok(value["results"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .filter_map(|row| Some((strip(row["a"].as_str()?), strip(row["b"].as_str()?))))
                .collect()
        })
        .unwrap_or_default())
}

/// The classes one ontology declares pairwise disjoint, one set per axiom.
fn read_disjoint(store: &GraphStore) -> anyhow::Result<Vec<BTreeSet<String>>> {
    let mut groups: Vec<BTreeSet<String>> = select_pairs(
        store,
        "?a owl:disjointWith ?b . FILTER(isIRI(?a) && isIRI(?b))",
    )?
    .into_iter()
    .map(|(a, b)| BTreeSet::from([a, b]))
    .collect();
    for body in [
        "?a a owl:AllDisjointClasses ; owl:members/rdf:rest*/rdf:first ?b . FILTER(isIRI(?b))",
        "?a owl:disjointUnionOf/rdf:rest*/rdf:first ?b . FILTER(isIRI(?b))",
    ] {
        let mut by_axiom: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (axiom, member) in select_pairs(store, body)? {
            by_axiom.entry(axiom).or_default().insert(member);
        }
        groups.extend(by_axiom.into_values());
    }
    groups.retain(|g| g.len() > 1);
    Ok(groups)
}

/// Every `(a, b)` such that one ontology states that `a` falls under `b`.
/// The rdf:type of an IRI that is also a class is left out: under punning
/// the individual's types say nothing about the class.
fn read_under(store: &GraphStore) -> anyhow::Result<Vec<(String, String)>> {
    let mut under = select_pairs(
        store,
        "{ ?a rdfs:subClassOf ?b }
         UNION { ?a owl:equivalentClass ?b }
         UNION { ?b owl:equivalentClass ?a }
         UNION { ?a rdfs:subClassOf|owl:equivalentClass ?x .
                 ?x owl:intersectionOf/rdf:rest*/rdf:first ?b . FILTER(isBlank(?x)) }
         UNION { ?b owl:disjointUnionOf/rdf:rest*/rdf:first ?a }
         FILTER(isIRI(?a) && isIRI(?b) && ?a != ?b)",
    )?;
    under.extend(select_pairs(
        store,
        "?a a ?b .
         FILTER(isIRI(?a) && isIRI(?b))
         FILTER(!STRSTARTS(STR(?b), \"http://www.w3.org/2002/07/owl#\")
             && !STRSTARTS(STR(?b), \"http://www.w3.org/2000/01/rdf-schema#\")
             && !STRSTARTS(STR(?b), \"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"))
         FILTER NOT EXISTS { ?a a owl:Class }",
    )?);
    Ok(under)
}

/// A row that would be written, as an edge between its two entities.
struct Bridge {
    row: usize,
    source: String,
    target: String,
    confidence: f64,
    both_ways: bool,
}

/// One entity that reaches two disjoint classes, and the bridges it crosses.
struct Conflict {
    entity: usize,
    disjoint: (usize, usize),
    bridges: BTreeSet<usize>,
}

/// The bridges crossed on the way from the search's start to `node`.
fn bridges_to(parent: &[(usize, Option<usize>)], start: usize, mut node: usize) -> BTreeSet<usize> {
    let mut out = BTreeSet::new();
    while node != start {
        let (prev, bridge) = parent[node];
        if let Some(b) = bridge {
            out.insert(b);
        }
        node = prev;
    }
    out
}

/// Hold for review every row that would be written and, with the others,
/// makes an entity fall under two classes declared disjoint. A held row
/// carries `coherence_conflict`, naming that entity, the two classes and the
/// other rows on the way. Returns how many rows were held.
pub(super) fn repair(
    candidates: &mut [serde_json::Value],
    source: &GraphStore,
    target: &GraphStore,
) -> anyhow::Result<usize> {
    let bridges: Vec<Bridge> = candidates
        .iter()
        .enumerate()
        .filter(|(_, c)| c["requires_review"] == false && c["entity_kind"] != "property")
        .filter_map(|(row, c)| {
            Some(Bridge {
                row,
                source: c["source_iri"].as_str()?.to_string(),
                target: c["target_iri"].as_str()?.to_string(),
                confidence: c["confidence"].as_f64().unwrap_or(0.0),
                both_ways: bridge_runs_both_ways(c["relation"].as_str()?)?,
            })
        })
        .collect();
    if bridges.is_empty() {
        return Ok(0);
    }
    let same_store = std::ptr::eq(source, target);
    let mut disjoint = read_disjoint(source)?;
    if !same_store {
        disjoint.extend(read_disjoint(target)?);
    }
    // Nothing is declared disjoint, so nothing can conflict.
    if disjoint.is_empty() {
        return Ok(0);
    }
    let mut under = read_under(source)?;
    if !same_store {
        under.extend(read_under(target)?);
    }

    // Number the entities in IRI order, so the search and its tie-breaks are
    // the same on every run.
    let mut names: BTreeSet<String> = BTreeSet::new();
    for (a, b) in &under {
        names.insert(a.clone());
        names.insert(b.clone());
    }
    for g in &disjoint {
        names.extend(g.iter().cloned());
    }
    for b in &bridges {
        names.insert(b.source.clone());
        names.insert(b.target.clone());
    }
    let names: Vec<String> = names.into_iter().collect();
    let id: HashMap<&str, usize> = names
        .iter()
        .enumerate()
        .map(|(i, n)| (n.as_str(), i))
        .collect();
    let n = names.len();

    let mut up: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut down: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (a, b) in &under {
        up[id[a.as_str()]].push(id[b.as_str()]);
        down[id[b.as_str()]].push(id[a.as_str()]);
    }
    for list in up.iter_mut().chain(down.iter_mut()) {
        list.sort_unstable();
        list.dedup();
    }
    let mut groups_of: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (g, members) in disjoint.iter().enumerate() {
        for m in members {
            groups_of[id[m.as_str()]].push(g);
        }
    }

    let ends: Vec<(usize, usize, bool)> = bridges
        .iter()
        .map(|b| (id[b.source.as_str()], id[b.target.as_str()], b.both_ways))
        .collect();

    // Only an entity that reaches the start of a bridge can gain a conflict
    // through one.
    let mut reaches_bridge = vec![false; n];
    let mut stack: Vec<usize> = Vec::new();
    for &(s, t, both) in &ends {
        stack.push(s);
        if both {
            stack.push(t);
        }
    }
    while let Some(u) = stack.pop() {
        if !reaches_bridge[u] {
            reaches_bridge[u] = true;
            stack.extend(down[u].iter().copied().filter(|&v| !reaches_bridge[v]));
        }
    }
    let starts: Vec<usize> = (0..n).filter(|&u| reaches_bridge[u]).collect();

    let mut live = vec![true; bridges.len()];
    let mut held = 0;
    let mut dist = vec![u32::MAX; n];
    let mut parent: Vec<(usize, Option<usize>)> = vec![(usize::MAX, None); n];
    let mut touched: Vec<usize> = Vec::new();
    loop {
        let mut across: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
        for (b, &(s, t, both)) in ends.iter().enumerate() {
            if live[b] {
                across[s].push((t, b));
                if both {
                    across[t].push((s, b));
                }
            }
        }
        let mut conflicts: Vec<Conflict> = Vec::new();
        for &x in &starts {
            // 0-1 search: a step down the hierarchy costs 0, a bridge costs 1,
            // so dist is the fewest bridges on the way to each entity.
            for &u in &touched {
                dist[u] = u32::MAX;
            }
            touched.clear();
            dist[x] = 0;
            parent[x] = (x, None);
            touched.push(x);
            let mut queue = VecDeque::from([x]);
            while let Some(u) = queue.pop_front() {
                let d = dist[u];
                for &v in &up[u] {
                    if d < dist[v] {
                        if dist[v] == u32::MAX {
                            touched.push(v);
                        }
                        dist[v] = d;
                        parent[v] = (u, None);
                        queue.push_front(v);
                    }
                }
                for &(v, b) in &across[u] {
                    if d + 1 < dist[v] {
                        if dist[v] == u32::MAX {
                            touched.push(v);
                        }
                        dist[v] = d + 1;
                        parent[v] = (u, Some(b));
                        queue.push_back(v);
                    }
                }
            }
            // The two nearest members of each disjoint set that x reaches.
            let mut nearest: BTreeMap<usize, Vec<(u32, usize)>> = BTreeMap::new();
            for &a in &touched {
                for &g in &groups_of[a] {
                    let list = nearest.entry(g).or_default();
                    list.push((dist[a], a));
                    list.sort_unstable();
                    list.truncate(2);
                }
            }
            let best = nearest
                .values()
                .filter(|l| l.len() == 2)
                .map(|l| (l[0].0 + l[1].0, l[0].1.min(l[1].1), l[0].1.max(l[1].1)))
                .min();
            // Cost 0: the ontologies conflict here without any bridge, and
            // holding a row back cannot change that.
            if let Some((cost, a, b)) = best
                && cost > 0
            {
                let mut bridges = bridges_to(&parent, x, a);
                bridges.extend(bridges_to(&parent, x, b));
                conflicts.push(Conflict {
                    entity: x,
                    disjoint: (a, b),
                    bridges,
                });
            }
        }
        if conflicts.is_empty() {
            return Ok(held);
        }
        // Hold back the bridge with the least confidence per conflict it is
        // in, ties broken by IRI.
        let mut count: BTreeMap<usize, usize> = BTreeMap::new();
        for c in &conflicts {
            for &b in &c.bridges {
                *count.entry(b).or_default() += 1;
            }
        }
        let weight = |b: usize| bridges[b].confidence / count[&b] as f64;
        let worst = *count
            .keys()
            .min_by(|&&x, &&y| {
                weight(x).total_cmp(&weight(y)).then_with(|| {
                    (&bridges[x].source, &bridges[x].target)
                        .cmp(&(&bridges[y].source, &bridges[y].target))
                })
            })
            .expect("a conflict crosses at least one bridge");
        let witness = conflicts
            .iter()
            .find(|c| c.bridges.contains(&worst))
            .expect("worst is in a conflict");
        let others: Vec<serde_json::Value> = witness
            .bridges
            .iter()
            .filter(|&&b| b != worst)
            .map(|&b| serde_json::json!({"source_iri": bridges[b].source, "target_iri": bridges[b].target}))
            .collect();
        let row = &mut candidates[bridges[worst].row];
        row["requires_review"] = serde_json::json!(true);
        row["coherence_conflict"] = serde_json::json!({
            "entity": names[witness.entity],
            "falls_under": [names[witness.disjoint.0], names[witness.disjoint.1]],
            "with": others,
        });
        live[worst] = false;
        held += 1;
    }
}
