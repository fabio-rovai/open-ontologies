// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Small graphs with a key, a property chain, or both, for the tests of #529.
//!
//! Every term is an IRI, the RDF lists included, so a graph rebuilt from some
//! of these triples spells every term the way the original did and two
//! closures can be compared as sets of strings.

#![allow(dead_code)]

use proptest::prelude::*;
use std::collections::BTreeSet;
use std::sync::Arc;

use open_ontologies::graph::GraphStore;
use open_ontologies::reason::Reasoner;

pub type Spelled = (String, String, String);

pub const RDF_TYPE: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>";
pub const RDF_FIRST: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#first>";
pub const RDF_REST: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#rest>";
pub const RDF_NIL: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#nil>";
pub const SUBCLASS: &str = "<http://www.w3.org/2000/01/rdf-schema#subClassOf>";
pub const SUBPROP: &str = "<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>";
pub const SAME_AS: &str = "<http://www.w3.org/2002/07/owl#sameAs>";
pub const HAS_KEY: &str = "<http://www.w3.org/2002/07/owl#hasKey>";
pub const CHAIN: &str = "<http://www.w3.org/2002/07/owl#propertyChainAxiom>";

pub fn ex(local: &str) -> String {
    format!("<http://example.org/{local}>")
}

pub fn t(s: &str, p: &str, o: &str) -> Spelled {
    (s.to_string(), p.to_string(), o.to_string())
}

/// An RDF list of `members` with IRI cells `<name>0`, `<name>1`, ...
pub fn list(name: &str, members: &[String]) -> (String, Vec<Spelled>) {
    let cell = |i: usize| ex(&format!("{name}{i}"));
    let mut out = Vec::new();
    for (i, m) in members.iter().enumerate() {
        out.push(t(&cell(i), RDF_FIRST, m));
        let rest = if i + 1 == members.len() {
            RDF_NIL.to_string()
        } else {
            cell(i + 1)
        };
        out.push(t(&cell(i), RDF_REST, &rest));
    }
    (cell(0), out)
}

pub fn ntriples(triples: &[Spelled]) -> String {
    triples
        .iter()
        .map(|(s, p, o)| format!("{s} {p} {o} .\n"))
        .collect()
}

pub fn store(triples: &[Spelled]) -> Arc<GraphStore> {
    let g = Arc::new(GraphStore::new());
    g.load_ntriples(&ntriples(triples))
        .expect("the triples load");
    g
}

/// What a fresh run concludes from `triples` and nothing else: the oracle a
/// withdrawal is compared with.
pub fn closure_of(triples: &[Spelled], profile: &str) -> BTreeSet<Spelled> {
    let g = store(triples);
    Reasoner::run(&g, profile, true).expect("a fresh run completes");
    g.all_triples()
        .expect("the store reads back")
        .into_iter()
        .collect()
}

/// A graph built from the choices a strategy makes.
#[derive(Clone, Debug)]
pub struct Choices {
    /// How many properties the key has, 0 for no key.
    pub key_len: usize,
    /// Which property stands at each position: 0 `:k0`, 1 `:k1`, 2 `owl:sameAs`.
    pub key_members: Vec<usize>,
    /// Per individual: bits 0-1 the typing (0 none, 1 and 3 `:C`, 2 `:D`
    /// under `:C`), bits 2-3 its values at the first position, bits 4-5 at
    /// the second.
    pub individuals: Vec<u8>,
    /// `:x2` states its first-position values through `:q`, a sub-property.
    pub through_sub_property: bool,
    /// How many links the chain has, 0 for no chain.
    pub chain_len: usize,
    /// Which property is each link: 0 `:r`, 1 `:s`, 2 `:t`, the chain's own.
    pub chain_members: Vec<usize>,
    /// `:r` edges then `:s` edges over four nodes.
    pub edges: Vec<bool>,
}

pub fn build(c: &Choices) -> Vec<Spelled> {
    let mut out: Vec<Spelled> = Vec::new();
    if c.key_len > 0 {
        let member = |i: usize| match c.key_members[i] {
            0 => ex("k0"),
            1 => ex("k1"),
            _ => SAME_AS.to_string(),
        };
        let members: Vec<String> = (0..c.key_len).map(member).collect();
        let (head, cells) = list("key", &members);
        out.push(t(&ex("C"), HAS_KEY, &head));
        out.extend(cells);
        out.push(t(&ex("D"), SUBCLASS, &ex("C")));
        if c.through_sub_property {
            out.push(t(&ex("q"), SUBPROP, &members[0]));
        }
        for (i, bits) in c.individuals.iter().enumerate() {
            let x = ex(&format!("x{i}"));
            match bits & 3 {
                0 => {}
                2 => out.push(t(&x, RDF_TYPE, &ex("D"))),
                _ => out.push(t(&x, RDF_TYPE, &ex("C"))),
            }
            for (k, m) in members.iter().enumerate() {
                for v in 0..2 {
                    if bits >> (2 + 2 * k + v) & 1 == 1 {
                        let p = if k == 0 && i == 2 && c.through_sub_property {
                            ex("q")
                        } else {
                            m.clone()
                        };
                        out.push(t(&x, &p, &ex(&format!("v{v}"))));
                    }
                }
            }
        }
    }
    if c.chain_len > 0 {
        let member = |i: usize| ex(["r", "s", "t"][c.chain_members[i]]);
        let members: Vec<String> = (0..c.chain_len).map(member).collect();
        let (head, cells) = list("chain", &members);
        out.push(t(&ex("t"), CHAIN, &head));
        out.extend(cells);
        for (e, on) in c.edges.iter().enumerate() {
            if *on {
                let p = if e < 16 { "r" } else { "s" };
                let (a, b) = ((e % 16) / 4, e % 4);
                out.push(t(&ex(&format!("a{a}")), &ex(p), &ex(&format!("a{b}"))));
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

pub fn choices() -> impl Strategy<Value = Choices> {
    (
        0usize..3,
        prop::collection::vec(prop_oneof![4 => 0usize..2, 1 => Just(2usize)], 2),
        prop::collection::vec(any::<u8>(), 3),
        any::<bool>(),
        0usize..4,
        prop::collection::vec(prop_oneof![3 => 0usize..2, 1 => Just(2usize)], 3),
        prop::collection::vec(prop::bool::weighted(0.4), 32),
    )
        .prop_map(
            |(
                key_len,
                key_members,
                individuals,
                through_sub_property,
                chain_len,
                chain_members,
                edges,
            )| {
                Choices {
                    key_len,
                    key_members,
                    individuals,
                    through_sub_property,
                    chain_len,
                    chain_members,
                    edges,
                }
            },
        )
        .prop_filter("a graph with a key or a chain", |c| {
            c.key_len > 0 || c.chain_len > 0
        })
}

/// Positions into the asserted triples to withdraw, one after another. Taken
/// modulo the number of triples, so every one names an asserted triple; the
/// withdrawals therefore reach the axiom, the list cells, the schema axioms,
/// the typings, the key values and the single edges alike.
pub fn withdrawals() -> impl Strategy<Value = Vec<usize>> {
    prop::collection::vec(0usize..10_000, 1..6)
}

/// Two members of a class with a key of six properties, and `shared` values in
/// common at each: `shared` to the sixth instances of `:x owl:sameAs :y`.
pub fn wide_key(shared: usize) -> Vec<Spelled> {
    let members: Vec<String> = (0..6).map(|p| ex(&format!("p{p}"))).collect();
    let (head, cells) = list("key", &members);
    let mut out = vec![t(&ex("C"), HAS_KEY, &head)];
    out.extend(cells);
    out.push(t(&ex("x"), RDF_TYPE, &ex("C")));
    out.push(t(&ex("y"), RDF_TYPE, &ex("C")));
    for (p, m) in members.iter().enumerate() {
        for v in 0..shared {
            let value = ex(&format!("v{p}_{v}"));
            out.push(t(&ex("x"), m, &value));
            out.push(t(&ex("y"), m, &value));
        }
    }
    out
}

/// A chain of six links from `:a` to `:z` through five layers of `width`
/// nodes, every node joined to every node of the next layer: `width` to the
/// fifth paths, all of them concluding `:a :t :z`.
pub fn wide_chain(width: usize) -> Vec<Spelled> {
    let members: Vec<String> = (0..6).map(|_| ex("r")).collect();
    let (head, cells) = list("chain", &members);
    let mut out = vec![t(&ex("t"), CHAIN, &head)];
    out.extend(cells);
    for j in 0..width {
        out.push(t(&ex("a"), &ex("r"), &ex(&format!("m1_{j}"))));
        out.push(t(&ex(&format!("m5_{j}")), &ex("r"), &ex("z")));
    }
    for layer in 1..5 {
        for i in 0..width {
            for j in 0..width {
                out.push(t(
                    &ex(&format!("m{layer}_{i}")),
                    &ex("r"),
                    &ex(&format!("m{}_{j}", layer + 1)),
                ));
            }
        }
    }
    out
}
