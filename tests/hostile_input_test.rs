// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Input written to break the engine is answered or refused, and nothing else
//! happens: the process survives, no violation or axiom goes missing without a
//! word, and the operator's settings hold on every route.
//!
//! A stack overflow aborts the process, so those inputs go to the binary.

mod common;

use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;

const PREFIXES: &str = "@prefix : <http://x/> . @prefix owl: <http://www.w3.org/2002/07/owl#> . \
    @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> . @prefix sh: <http://www.w3.org/ns/shacl#> . \
    @prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n";

fn oo(dir: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_open-ontologies"));
    cmd.arg("--data-dir").arg(dir.join("data")).current_dir(dir);
    for var in ["OPEN_ONTOLOGIES_TOKEN", "OPEN_ONTOLOGIES_STORAGE_MODE", "GOVERNANCE_WEBHOOK"] {
        cmd.env_remove(var);
    }
    cmd.env("NO_PROXY", "127.0.0.1").env("no_proxy", "127.0.0.1").env("RUST_LOG", "warn");
    cmd
}

/// Run a local batch and return each command's result. A process that died has
/// no exit code.
fn batch(dir: &Path, commands: &[(&str, &[&str])]) -> Vec<Value> {
    let commands: Vec<Value> =
        commands.iter().map(|(command, args)| json!({"command": command, "args": args})).collect();
    std::fs::write(dir.join("batch.json"), json!(commands).to_string()).unwrap();
    let out = oo(dir).args(["--no-connect", "batch", "batch.json"]).output().unwrap();
    assert!(out.status.code().is_some(), "died: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap()["result"].clone())
        .collect()
}

/// Blank class nodes `_:n0` to `_:n{n}`, each written by `link` from the next.
fn chain(n: usize, link: impl Fn(usize) -> String) -> String {
    let links: String = (0..n).map(|i| format!("_:n{i} a owl:Class ; {} .\n", link(i + 1))).collect();
    format!("{PREFIXES}:A a owl:Class ; rdfs:subClassOf _:n0 . {links}_:n{n} a owl:Class ; owl:oneOf (:i) .")
}

#[test]
fn a_class_expression_that_is_not_a_finite_tree_is_reported_by_every_reader() {
    let cases = [
        format!("{PREFIXES}:A a owl:Class ; rdfs:subClassOf _:c . _:c a owl:Class ; owl:complementOf _:c ."),
        chain(5000, |i| format!("owl:complementOf _:n{i}")),
        chain(40, |i| format!("owl:intersectionOf (_:n{i} _:n{i})")),
    ];
    for ttl in cases {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.ttl"), ttl).unwrap();
        let results = batch(
            dir.path(),
            &[("load", &["a.ttl"]), ("reason", &["--profile", "owl-dl"]), ("fol", &["--out", "fol"])],
        );
        assert_eq!(results[1]["complete"], false, "{}", results[1]);
        let notes = results[1]["constructs_not_modelled"].to_string();
        assert!(notes.contains("contains itself"), "{notes}");
        assert!(results[2].to_string().contains("contains itself"), "{}", results[2]);
        let out = oo(dir.path()).args(["--no-connect", "convert", "a.ttl", "--to", "ofn"]).output().unwrap();
        assert!(out.status.code().is_some(), "convert died: {}", String::from_utf8_lossy(&out.stderr));
    }
}

#[test]
fn an_expression_of_ordinary_depth_is_still_read() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.ttl"), chain(100, |i| format!("owl:complementOf _:n{i}"))).unwrap();
    let results = batch(dir.path(), &[("load", &["a.ttl"]), ("reason", &["--profile", "owl-dl"])]);
    assert_eq!(results[1]["constructs_not_modelled"], json!([]), "{}", results[1]);
}

#[test]
fn a_query_deeper_than_the_stack_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let nested = format!("ASK {{ ?s ?p ?o FILTER({}1{}) }}", "(".repeat(5000), ")".repeat(5000));
    let long = format!("ASK {{ ?s ?p ?o FILTER({}) }}", vec!["?s = 1"; 5000].join(" || "));
    let allowed = format!("ASK {{ FILTER({} > 1) }}", vec!["1"; 990].join(" + "));
    let results = batch(dir.path(), &[("query", &[&nested]), ("query", &[&long]), ("query", &[&allowed])]);
    assert!(results[0]["error"].as_str().unwrap().contains("nested"), "{}", results[0]);
    assert!(results[1]["error"].as_str().unwrap().contains("chains"), "{}", results[1]);
    assert_eq!(results[2]["result"], true, "{}", results[2]);
}

#[test]
fn an_update_deeper_than_the_stack_is_refused() {
    let store = open_ontologies::graph::GraphStore::new();
    let update = format!("DELETE {{ ?s ?p ?o }} WHERE {{ ?s ?p ?o FILTER({}1{}) }}", "(".repeat(200), ")".repeat(200));
    assert!(store.sparql_update(&update).unwrap_err().to_string().contains("nested"));
}

#[test]
fn a_pattern_that_does_not_compile_is_never_a_pass() {
    let shapes = |shape: &str| format!("{PREFIXES}:S a sh:NodeShape ; sh:targetClass :A ; {shape} .");
    let store = std::sync::Arc::new(open_ontologies::graph::GraphStore::new());
    store.load_turtle(&format!("{PREFIXES}:a a :A ; :p \"zzz\" . :b a :A ; :p [] ."), None).unwrap();
    let conforms = |shape: &str| {
        let report = open_ontologies::shacl::ShaclValidator::validate(&store, &shapes(shape)).unwrap();
        serde_json::from_str::<Value>(&report).unwrap()
    };
    for shape in [
        r#"sh:property [ sh:path :p ; sh:pattern "(" ]"#,
        r#"sh:property [ sh:path :p ; sh:pattern "(?=q)" ]"#,
        r#"sh:pattern "(""#,
        r#"sh:property [ sh:path :p ; sh:not [ sh:pattern "(" ] ]"#,
    ] {
        let report = conforms(shape);
        assert_eq!(report["conforms"], Value::Null, "{shape}: {report}");
    }
    // `:b` has a blank node, which matches no pattern (SHACL 4.4.3).
    let report = conforms(r#"sh:property [ sh:path :p ; sh:pattern "z" ]"#);
    assert_eq!(report["conforms"], false, "{report}");
    assert_eq!(report["violation_count"], 1, "{report}");
}

#[test]
fn a_cardinality_too_large_to_read_leaves_the_answer_open() {
    for (bound, consistent) in [("4294967295", json!(false)), ("4294967296", Value::Null)] {
        let dir = tempfile::tempdir().unwrap();
        let card = |kind: &str, n: &str| {
            format!("[ a owl:Restriction ; owl:onProperty :p ; owl:{kind}Cardinality \"{n}\"^^xsd:nonNegativeInteger ]")
        };
        std::fs::write(
            dir.path().join("a.ttl"),
            format!(
                "{PREFIXES}:p a owl:ObjectProperty . :a a owl:NamedIndividual , :A . :A a owl:Class ; rdfs:subClassOf {} , {} .",
                card("min", bound),
                card("max", "5")
            ),
        )
        .unwrap();
        let results = batch(dir.path(), &[("load", &["a.ttl"]), ("reason", &["--profile", "owl-dl"])]);
        assert_eq!(results[1]["consistent"], consistent, "{bound}: {}", results[1]);
        assert_eq!(results[1]["complete"], !consistent.is_null(), "{bound}: {}", results[1]);
    }
}

#[test]
fn entities_that_expand_without_limit_are_refused() {
    let mut xml = String::from("<!DOCTYPE r [<!ENTITY e0 \"0123456789\">");
    for i in 1..6 {
        xml += &format!("<!ENTITY e{i} \"{}\">", format!("&e{};", i - 1).repeat(10));
    }
    xml += "]><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" xmlns:x=\"http://x/\">\
            <rdf:Description rdf:about=\"http://x/a\"><x:p>&e5;</x:p></rdf:Description></rdf:RDF>";
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.rdf"), &xml).unwrap();
    let results = batch(dir.path(), &[("load", &["a.rdf"]), ("validate", &["a.rdf"]), ("stats", &[])]);
    assert!(results[0]["error"].as_str().unwrap_or_default().contains("entity"), "{}", results[0]);
    assert!(results[1].to_string().contains("entity"), "{}", results[1]);
    assert_eq!(results[2]["triples"], 0, "{}", results[2]);
}

/// The status and JSON body of one `/api` request.
fn api(addr: std::net::SocketAddr, path: &str, body: &Value) -> (u16, Value) {
    use std::io::{Read, Write};
    let body = body.to_string();
    let mut stream = std::net::TcpStream::connect(addr).unwrap();
    stream.set_read_timeout(Some(std::time::Duration::from_secs(60))).unwrap();
    write!(
        stream,
        "POST /api{path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    let (head, payload) = response.split_once("\r\n\r\n").unwrap();
    (head.split_whitespace().nth(1).unwrap().parse().unwrap(), serde_json::from_str(payload).unwrap_or_default())
}

#[test]
fn the_tool_filter_holds_on_the_rest_api() {
    let dir = tempfile::tempdir().unwrap();
    let start = |filter: &[&str]| {
        std::fs::write(dir.path().join("config.toml"), "[storage]\nmode = 'memory'\n").unwrap();
        let mut cmd = oo(dir.path());
        cmd.args(["serve-http", "--config", "config.toml"]).args(filter);
        common::spawn_serve_http(cmd)
    };
    let update = json!({"query": "INSERT DATA { <urn:a> <urn:b> <urn:c> }"});
    let query = json!({"query": "SELECT * { ?s ?p ?o }"});

    let server = start(&["--tools-allow", "onto_query,onto_stats"]);
    let save = json!({"path": dir.path().join("out.ttl")});
    for (path, body) in [("/update", &update), ("/save", &save), ("/load", &save), ("/load-turtle", &json!({"turtle": ""}))] {
        assert_eq!(api(server.addr, path, body).0, 403, "{path}");
    }
    assert!(!dir.path().join("out.ttl").exists());
    let (status, results) = api(server.addr, "/batch", &json!([{"command": "clear"}, {"command": "matcert"}, {"command": "stats"}]));
    assert_eq!(status, 200);
    assert!(results[0]["result"]["error"].as_str().unwrap().contains("filter"), "{results}");
    assert!(results[1]["result"]["error"].as_str().unwrap().contains("filter"), "{results}");
    assert_eq!(results[2]["result"]["triples"], 0, "{results}");
    assert_eq!(api(server.addr, "/query", &query).0, 200);
    drop(server);

    let server = start(&[]);
    assert_eq!(api(server.addr, "/update", &update), (200, json!({"ok": true, "affected": 1})));
}

#[cfg(unix)]
#[test]
fn the_daemon_keeps_its_token_to_its_owner() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("data")).unwrap();
    // A file an earlier version left readable is replaced and not reused.
    let info = dir.path().join("data/daemon.json");
    std::fs::write(&info, "{}").unwrap();
    std::fs::set_permissions(&info, PermissionsExt::from_mode(0o644)).unwrap();
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port().to_string();
    let token = "a-token-only-the-owner-may-see";
    let started = oo(dir.path()).args(["daemon", "start", "--port", &port, "--token", token]).output().unwrap();
    let written: Value = serde_json::from_str(&std::fs::read_to_string(&info).unwrap()).unwrap();
    let mode = std::fs::metadata(&info).unwrap().permissions().mode() & 0o777;
    let pid = written["pid"].to_string();
    let listed = Command::new("ps").args(["-o", "args=", "-p", &pid]).output().unwrap();
    let stats = oo(dir.path()).arg("stats").output().unwrap();
    oo(dir.path()).args(["daemon", "stop"]).output().unwrap();

    assert!(started.status.success(), "{}", String::from_utf8_lossy(&started.stderr));
    assert_eq!(mode, 0o600, "mode {mode:o}");
    let listed = String::from_utf8_lossy(&listed.stdout);
    assert!(listed.contains("serve-http") && !listed.contains(token), "{listed}");
    assert!(String::from_utf8_lossy(&stats.stdout).contains("\"triples\""), "the token still reaches the daemon");
}

#[cfg(unix)]
#[tokio::test]
async fn a_socket_client_cannot_change_the_graph() {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    let store = std::sync::Arc::new(open_ontologies::graph::GraphStore::new());
    store.load_turtle("<http://x/a> <http://x/p> <http://x/b> , \"it's \\\"quoted\\\"\" .", None).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s").to_string_lossy().to_string();
    let (served, graph) = (path.clone(), store.clone());
    tokio::spawn(async move { open_ontologies::socket::serve(&served, graph).await });
    while !Path::new(&path).exists() {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    let (reader, mut writer) = tokio::net::UnixStream::connect(&path).await.unwrap().into_split();
    let mut lines = BufReader::new(reader).lines();
    let mut ask = async |action: &str, o: &str| {
        let request = json!({"action": action, "triples": [{"s": "http://x/a", "p": "http://x/p", "o": o}]});
        writer.write_all(format!("{request}\n").as_bytes()).await.unwrap();
        serde_json::from_str::<Value>(&lines.next_line().await.unwrap().unwrap()).unwrap()
    };
    let before = store.serialize("nquads").unwrap();
    for o in ["http://x/b", "http://x/new", "x\" } ; DROP ALL ; INSERT DATA { <urn:a> <urn:b> \"c"] {
        assert_eq!(ask("check_consistency", o).await["consistent"], true, "{o}");
        assert_eq!(store.serialize("nquads").unwrap(), before, "{o}");
    }
    assert_eq!(ask("ground", "it's \"quoted\"").await["results"][0]["evidence_count"], 1);
    assert_eq!(ask("ground", "http://x/b> . ?s ?p <http://x/b").await["results"][0]["evidence_count"], 0);
}
