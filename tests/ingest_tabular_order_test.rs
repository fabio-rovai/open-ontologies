// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

use std::collections::HashMap;
use std::sync::Arc;

use arrow::array::{ArrayRef, Int64Array, RecordBatch, StringArray};
use arrow::datatypes::{DataType, Field, Schema};
use open_ontologies::induce::induce;
use open_ontologies::ingest::DataIngester;
use parquet::arrow::ArrowWriter;

fn assert_first_column_is_identifier(path: &str) {
    let rows = DataIngester::parse_file(path).unwrap();
    let headers = DataIngester::headers_in_order(path, &rows);
    assert_eq!(headers, ["record_id", "amount", "date"]);
    let inferred = induce(&rows, &headers, "Orders", "https://example.org/orders/");
    assert_eq!(inferred.id_column, "record_id");
    assert!(!inferred.id_synthesised);
    assert_eq!(inferred.mapping.id_field, "record_id");
}

#[test]
fn xlsx_first_column_remains_the_identifier_candidate() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/ingest/header-order.xlsx");
    assert_first_column_is_identifier(path.to_str().unwrap());
}

#[test]
fn parquet_schema_order_remains_the_identifier_candidate() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("orders.parquet");
    let schema = Arc::new(Schema::new(vec![
        Field::new("record_id", DataType::Utf8, false),
        Field::new("amount", DataType::Int64, false),
        Field::new("date", DataType::Utf8, false),
    ]));
    let columns: Vec<ArrayRef> = vec![
        Arc::new(StringArray::from(vec!["order-b", "order-a"])),
        Arc::new(Int64Array::from(vec![100, 200])),
        Arc::new(StringArray::from(vec!["2026-10-06", "2026-10-07"])),
    ];
    let batch = RecordBatch::try_new(schema.clone(), columns).unwrap();
    let mut writer =
        ArrowWriter::try_new(std::fs::File::create(&path).unwrap(), schema, None).unwrap();
    writer.write(&batch).unwrap();
    writer.close().unwrap();
    assert_first_column_is_identifier(path.to_str().unwrap());
}

#[test]
fn csv_order_and_sorted_fallback_and_extra_keys_are_preserved() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("orders.csv");
    std::fs::write(
        &path,
        "record_id,amount,date\norder-b,100,2026-10-06\norder-a,200,2026-10-07\n",
    )
    .unwrap();
    assert_first_column_is_identifier(path.to_str().unwrap());
    let mut rows = DataIngester::parse_file(path.to_str().unwrap()).unwrap();
    rows.push(HashMap::from([("extra".into(), "value".into())]));
    assert_eq!(
        DataIngester::headers_in_order(path.to_str().unwrap(), &rows),
        ["record_id", "amount", "date", "extra"]
    );
    assert_eq!(
        DataIngester::headers_in_order("unavailable.json", &rows),
        ["amount", "date", "extra", "record_id"]
    );
}

const STAFF: &str = "id,name,active\ne1,Ana,true\ne2,Bob,true\ne3,Chloe,false\n";

/// Runs the CLI over one persistent store and returns the JSON it prints.
fn cli(state: &std::path::Path, args: &[&str]) -> serde_json::Value {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_open-ontologies"))
        .env("OPEN_ONTOLOGIES_STORAGE_MODE", "persistent")
        .args(["--no-connect", "--data-dir"])
        .arg(state)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn a_generated_mapping_takes_the_first_column_as_the_identifier() {
    let tmp = tempfile::tempdir().unwrap();
    let staff = tmp.path().join("staff.csv");
    std::fs::write(&staff, STAFF).unwrap();
    // The extension says JSON, so only `--format` tells how to read the header.
    let renamed = tmp.path().join("staff.json");
    std::fs::write(&renamed, STAFF).unwrap();
    let (staff, renamed) = (staff.to_str().unwrap(), renamed.to_str().unwrap());

    let map = cli(&tmp.path().join("map"), &["map", staff]);
    assert_eq!(map["suggested_mapping"]["id_field"], "id");
    assert_eq!(
        map["data_fields"],
        serde_json::json!(["id", "name", "active"])
    );

    let batch = tmp.path().join("batch.json");
    std::fs::write(
        &batch,
        serde_json::json!([{"command": "ingest", "args": [staff]}]).to_string(),
    )
    .unwrap();
    let runs: [(&str, Vec<&str>); 4] = [
        ("ingest", vec!["ingest", staff]),
        ("format", vec!["ingest", renamed, "--format", "csv"]),
        ("extend", vec!["extend", staff]),
        ("batch", vec!["batch", batch.to_str().unwrap()]),
    ];
    for (name, args) in runs {
        let state = tmp.path().join(name);
        cli(&state, &args);
        let query = "SELECT ?s WHERE { ?s a <http://example.org/data/Thing> } ORDER BY ?s";
        let people: Vec<String> = cli(&state, &["query", query])["results"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["s"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(
            people,
            ["e1", "e2", "e3"].map(|id| format!("<http://example.org/data/{id}>")),
            "{name}"
        );
    }
}

/// Each row's cells, read back from the store as `column=value`, without the subjects.
fn rows_in_store(state: &std::path::Path) -> Vec<Vec<String>> {
    let query = "SELECT ?s ?p ?o WHERE { ?s a <http://example.org/data/Thing> ; ?p ?o . FILTER(isLiteral(?o)) }";
    let mut rows = std::collections::BTreeMap::<String, Vec<String>>::new();
    for cell in cli(state, &["query", query])["results"].as_array().unwrap() {
        let column = cell["p"].as_str().unwrap().rsplit('#').next().unwrap().trim_end_matches('>');
        let value = cell["o"].as_str().unwrap().split('"').nth(1).unwrap();
        rows.entry(cell["s"].as_str().unwrap().to_string())
            .or_default()
            .push(format!("{column}={value}"));
    }
    let mut rows: Vec<Vec<String>> = rows.into_values().collect();
    rows.iter_mut().for_each(|cells| cells.sort());
    rows.sort();
    rows
}

#[test]
fn rows_that_share_their_first_cell_stay_apart_without_a_mapping() {
    let tmp = tempfile::tempdir().unwrap();
    let floods = tmp.path().join("floods.csv");
    std::fs::write(&floods, "event,year,deaths\nFlood,1931,3700000\nFlood,1959,2000000\n").unwrap();
    let floods = floods.to_str().unwrap();
    let batch = tmp.path().join("batch.json");
    std::fs::write(
        &batch,
        serde_json::json!([{"command": "ingest", "args": [floods]}]).to_string(),
    )
    .unwrap();
    let saved = tmp.path().join("mapping.json");
    let saved = saved.to_str().unwrap();
    cli(&tmp.path().join("map"), &["map", floods, "--save", saved]);

    let expected = [
        ["deaths=2000000", "event=Flood", "year=1959"],
        ["deaths=3700000", "event=Flood", "year=1931"],
    ];
    let runs: [(&str, Vec<&str>); 4] = [
        ("ingest", vec!["ingest", floods]),
        ("extend", vec!["extend", floods]),
        ("batch", vec!["batch", batch.to_str().unwrap()]),
        ("saved mapping", vec!["ingest", floods, "--mapping", saved]),
    ];
    for (name, args) in runs {
        let state = tmp.path().join(name);
        cli(&state, &args);
        assert_eq!(rows_in_store(&state), expected, "{name}");
        if name != "saved mapping" {
            // The generated IDs do not change, so a second load adds nothing.
            cli(&state, &args);
            assert_eq!(rows_in_store(&state), expected, "{name} again");
        }
    }
}

#[test]
fn a_json_file_uses_its_id_when_the_first_name_in_the_alphabet_repeats() {
    let tmp = tempfile::tempdir().unwrap();
    let staff = tmp.path().join("staff.json");
    std::fs::write(
        &staff,
        r#"[{"id":"e1","active":true},{"id":"e2","active":true},{"id":"e3","active":false}]"#,
    )
    .unwrap();
    let map = cli(&tmp.path().join("map"), &["map", staff.to_str().unwrap()]);
    assert_eq!(map["suggested_mapping"]["id_field"], "id");
}
