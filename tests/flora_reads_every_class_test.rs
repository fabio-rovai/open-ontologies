// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! `onto_align_flora` compares every class of both ontologies.
//!
//! The class list used to end in `LIMIT 5000` with no order, so on a larger
//! ontology the alignment compared an arbitrary 5,000 classes, reported 5,000
//! as the class count, and never said that the rest were left out.

use open_ontologies::flora_pipeline::{align_with_flora, list_classes};
use open_ontologies::graph::GraphStore;
use std::sync::Arc;

const CLASSES: usize = 6_000;

fn many_classes() -> Arc<GraphStore> {
    let mut ttl = String::from("@prefix owl: <http://www.w3.org/2002/07/owl#> .\n");
    for i in 0..CLASSES {
        ttl.push_str(&format!("<http://a/Class{i}> a owl:Class .\n"));
    }
    let g = Arc::new(GraphStore::new());
    g.load_turtle(&ttl, None).unwrap();
    g
}

#[test]
fn every_class_is_listed_past_five_thousand() {
    let g = many_classes();
    assert_eq!(list_classes(&g).len(), CLASSES);
}

fn one_class() -> Arc<GraphStore> {
    let g = Arc::new(GraphStore::new());
    g.load_turtle(
        "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n<http://b/Class5999> a owl:Class .\n",
        None,
    )
    .unwrap();
    g
}

#[test]
fn the_alignment_counts_every_class_of_either_side() {
    let many = many_classes();
    let one = one_class();
    let forward = align_with_flora(&many, &one, 0.4, 0.65);
    let backward = align_with_flora(&one, &many, 0.4, 0.65);
    assert_eq!(
        (forward.source_class_count, backward.target_class_count),
        (CLASSES, CLASSES)
    );
}
