// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! `induce` keeps the letters of a sheet name and a header that are not ASCII.
//! It dropped them, so Korean headers became `column`, `column_` and so on, and
//! every Korean file name became the class `Row`. Two unrelated sheets loaded
//! into one store were merged into one class with shared properties.

use open_ontologies::graph::GraphStore;
use open_ontologies::induce::{Induced, induce};
use open_ontologies::ingest::DataIngester;
use open_ontologies::shacl::ShaclValidator;

const BASE: &str = "http://example.org/";

fn sheet(stem: &str, headers: &[&str], csv_rows: &str) -> (Induced, String) {
    let rows = DataIngester::parse_csv(&format!("{}\n{csv_rows}", headers.join(","))).unwrap();
    let headers: Vec<String> = headers.iter().map(|h| h.to_string()).collect();
    let induced = induce(&rows, &headers, stem, BASE);
    let instances = induced.instance_ntriples(&rows);
    (induced, instances)
}

fn properties(induced: &Induced) -> Vec<&str> {
    induced.columns.iter().map(|c| c.property.as_str()).collect()
}

#[test]
fn two_korean_sheets_stay_two_classes_in_one_store() {
    let (customers, customer_rows) = sheet("고객", &["고객번호", "이름", "나이"], "c1,민수,31\nc2,지영,28\n");
    let (orders, order_rows) = sheet("주문", &["주문번호", "상품", "수량"], "o1,책,2\no2,펜,5\n");
    assert_eq!((customers.class.as_str(), orders.class.as_str()), ("고객", "주문"));
    assert_eq!(properties(&customers), ["이름", "나이"]);
    assert_eq!(properties(&orders), ["상품", "수량"]);

    let store = std::sync::Arc::new(GraphStore::new());
    for (induced, rows) in [(&customers, &customer_rows), (&orders, &order_rows)] {
        store.load_turtle(&induced.ontology_ttl, None).expect("the ontology parses");
        store.load_ntriples(rows).expect("the rows parse");
    }
    for induced in [&customers, &orders] {
        let found = store
            .sparql_select(&format!("SELECT ?x WHERE {{ ?x a <{}> }}", induced.class_iri))
            .unwrap();
        let found: serde_json::Value = serde_json::from_str(&found).unwrap();
        assert_eq!(found["results"].as_array().unwrap().len(), 2, "{}: {found}", induced.class);
        // The rows satisfy their own shape, which finds them by these names.
        let report = ShaclValidator::validate(&store, &induced.shapes_ttl).unwrap();
        let report: serde_json::Value = serde_json::from_str(&report).unwrap();
        assert_eq!(report["conforms"], true, "{}: {report}", induced.class);
    }
}

/// What Turtle does not allow in a prefixed name still separates words, and
/// what it allows only after the first character is not put first.
#[test]
fn every_induced_name_is_one_turtle_accepts() {
    let (induced, rows) = sheet(
        "größe-liste",
        &["id", "straße", "unit price", "면적(m²)", "हिन्दी", "pre\u{301}nom", "\u{301}x", "2024년", "²", "이름1", "이름2"],
        "a,1,2,3,4,5,6,7,8,9,10\n",
    );
    assert_eq!(induced.class, "GrößeListe");
    assert_eq!(
        properties(&induced),
        ["straße", "unitPrice", "면적M", "हिन्दी", "pre\u{301}nom", "x", "c2024년", "column", "이름"]
    );
    let store = GraphStore::new();
    store.load_turtle(&induced.ontology_ttl, None).expect("the ontology parses");
    store.load_turtle(&induced.shapes_ttl, None).expect("the shapes parse");
    store.load_ntriples(&rows).expect("the rows parse");
}
