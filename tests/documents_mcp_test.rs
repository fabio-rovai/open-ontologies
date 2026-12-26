// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The MCP path: the agent calling the server is the extractor. It reads the
//! documents with `onto_documents_read`, sends back what it extracted with
//! `onto_documents_add`, and asks `onto_documents_report` what came of it.
//! Run over stdio against the real binary, with this test as the agent.

mod common;
mod documents_corpus;
mod documents_heldout;

use std::process::Stdio;
use std::sync::Arc;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use documents_corpus::{CHUNKS, DOCUMENTS, KEPT, PLANTED, corpus, facts_for};

struct Mcp {
    _child: tokio::process::Child,
    stdin: tokio::process::ChildStdin,
    stdout: tokio::io::Lines<BufReader<tokio::process::ChildStdout>>,
    next_id: u64,
    instructions: String,
}

impl Mcp {
    async fn start(directory: &std::path::Path) -> Self {
        let (child, stdin, stdout) = {
            let _gate = common::exec_gate();
            std::fs::create_dir_all(directory).unwrap();
            let config = directory.join("config.toml");
            std::fs::write(
                &config,
                format!(
                    "[cache]\ndir = {}\n",
                    json!(directory.join("cache").to_string_lossy())
                ),
            )
            .unwrap();
            let mut child = tokio::process::Command::new(env!("CARGO_BIN_EXE_open-ontologies"))
                .args(["--no-connect", "--data-dir"])
                .arg(directory)
                .args(["serve", "--config"])
                .arg(config)
                .env_remove("OPEN_ONTOLOGIES_STORAGE_MODE")
                .env_remove("OPEN_ONTOLOGIES_TOOL_PROFILE")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::inherit())
                .kill_on_drop(true)
                .spawn()
                .unwrap();
            let stdin = child.stdin.take().unwrap();
            let stdout = BufReader::new(child.stdout.take().unwrap()).lines();
            (child, stdin, stdout)
        };
        let mut session = Self {
            _child: child,
            stdin,
            stdout,
            next_id: 1,
            instructions: String::new(),
        };
        let init = session
            .request(
                "initialize",
                json!({"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "documents-test", "version": "1"}}),
            )
            .await;
        session.instructions = init["instructions"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        session
            .write(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))
            .await;
        session
    }

    async fn write(&mut self, message: Value) {
        self.stdin
            .write_all(message.to_string().as_bytes())
            .await
            .unwrap();
        self.stdin.write_all(b"\n").await.unwrap();
        self.stdin.flush().await.unwrap();
    }

    async fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        self.write(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))
            .await;
        loop {
            let line =
                tokio::time::timeout(std::time::Duration::from_secs(60), self.stdout.next_line())
                    .await
                    .expect("MCP response timeout")
                    .unwrap()
                    .expect("MCP output closed");
            let response: Value = serde_json::from_str(&line).unwrap();
            if response["id"] == id {
                assert!(response.get("error").is_none(), "{response}");
                return response["result"].clone();
            }
        }
    }

    /// A tool's JSON, errors included.
    async fn call(&mut self, name: &str, arguments: Value) -> Value {
        let result = self
            .request("tools/call", json!({"name": name, "arguments": arguments}))
            .await;
        serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap()
    }

    /// A tool's JSON, which must not be an error.
    async fn ok(&mut self, name: &str, arguments: Value) -> Value {
        let v = self.call(name, arguments).await;
        assert!(v.get("error").is_none(), "{name}: {v}");
        v
    }
}

/// What the agent sends back for the chunks it was handed.
fn extracted(chunks: &[Value]) -> Value {
    Value::Array(
        chunks
            .iter()
            .map(|c| json!({"chunk_id": c["chunk_id"], "facts": facts_for(c["text"].as_str().unwrap())}))
            .collect(),
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn read_add_report_round_trip_finds_the_planted_contradiction() {
    let tmp = tempfile::tempdir().unwrap();
    let mut mcp = Mcp::start(tmp.path()).await;

    // The instructions say what to call first.
    assert!(
        mcp.instructions.contains("To read documents (.txt, .md, .html, .docx, .pdf) into a graph, call onto_documents_read first."),
        "{}",
        mcp.instructions
    );
    assert!(
        mcp.instructions.contains(
            "For an ontology file, call onto_load first, then onto_validate or onto_reason."
        ),
        "{}",
        mcp.instructions
    );
    let listed = mcp.request("tools/list", json!({})).await;
    let names: Vec<&str> = listed["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    for t in [
        "onto_documents_read",
        "onto_documents_add",
        "onto_documents_report",
    ] {
        assert!(names.contains(&t), "{t} is not advertised");
    }

    let read = mcp
        .ok(
            "onto_documents_read",
            json!({"paths": [corpus().to_string_lossy()]}),
        )
        .await;
    assert_eq!(read["documents"].as_array().unwrap().len(), DOCUMENTS);
    assert_eq!(read["skipped"].as_array().unwrap().len(), 1);
    let chunks = read["chunks"].as_array().unwrap().clone();
    assert_eq!(chunks.len(), CHUNKS);
    assert_eq!(read["remaining"], 0);
    assert!(read.get("cursor").is_none());
    assert_eq!(
        read["summary"],
        format!(
            "Read {DOCUMENTS} documents in {CHUNKS} chunks. Skipped 1 file, listed under skipped. Here are {CHUNKS} chunks to extract."
        )
    );
    assert!(
        read["instructions"]
            .as_str()
            .unwrap()
            .contains("\"quote\" is the sentence the fact comes from")
    );
    assert_eq!(read["fact_schema"]["required"][0], "facts");
    assert!(
        read["next_step"]
            .as_str()
            .unwrap()
            .contains("onto_documents_add")
    );
    let pdf_page_2 = chunks
        .iter()
        .find(|c| c["text"].as_str().unwrap().starts_with("Mara Ellison"))
        .unwrap();
    assert_eq!(pdf_page_2["page"], 2);

    // Handed out, nothing added yet: the report lists every chunk as pending.
    let before = mcp.ok("onto_documents_report", json!({})).await;
    assert_eq!(before["pending_chunks"].as_array().unwrap().len(), CHUNKS);
    assert!(
        before["summary"]
            .as_str()
            .unwrap()
            .contains("6 chunks handed out have no facts added yet.")
    );

    let added = mcp
        .ok("onto_documents_add", json!({"chunks": extracted(&chunks)}))
        .await;
    assert_eq!(added["accepted"].as_array().unwrap().len(), KEPT);
    assert_eq!(added["rejected"].as_array().unwrap().len(), 2);
    assert!(added["refused"].as_array().unwrap().is_empty());
    assert_eq!(
        added["summary"],
        format!(
            "Added {CHUNKS} chunks. Kept {KEPT} facts, each with the sentence it came from. Dropped 1 whose quote is not in the document and 1 whose value is not in the quote."
        )
    );

    let report = mcp.ok("onto_documents_report", json!({})).await;
    assert_eq!(
        report["summary"],
        format!(
            "Read {DOCUMENTS} documents in {CHUNKS} chunks. Kept {KEPT} facts, each with the sentence it came from. Dropped 1 whose quote is not in the document and 1 whose value is not in the quote. {PLANTED}"
        )
    );
    assert_eq!(report["conflicts"].as_array().unwrap().len(), 1);
    assert!(report["pending_chunks"].as_array().unwrap().is_empty());

    // The facts are plain triples in the default graph, so onto_query sees
    // them; the sources are not there.
    let q = mcp
        .ok("onto_query", json!({"query": "SELECT ?o WHERE { <http://example.org/data/brindlewick-instruments-ltd> <http://example.org/data/terms#chiefExecutive> ?o }"}))
        .await;
    assert_eq!(q["results"].as_array().unwrap().len(), 2, "{q}");
    let q = mcp
        .ok("onto_query", json!({"query": "SELECT ?n WHERE { ?n <https://open-ontologies.org/provenance#quote> ?q }"}))
        .await;
    assert!(q["results"].as_array().unwrap().is_empty(), "{q}");

    // A document read again unchanged is not handed out again.
    let again = mcp
        .ok(
            "onto_documents_read",
            json!({"paths": [corpus().to_string_lossy()]}),
        )
        .await;
    assert!(again["chunks"].as_array().unwrap().is_empty());
    assert!(
        again["summary"]
            .as_str()
            .unwrap()
            .contains("5 were already read and unchanged.")
    );
    assert!(again.get("instructions").is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_chunk_id_whose_file_changed_is_refused_as_stale() {
    let tmp = tempfile::tempdir().unwrap();
    let mut mcp = Mcp::start(&tmp.path().join("server")).await;
    let docs = tmp.path().join("docs");
    std::fs::create_dir_all(&docs).unwrap();
    let release = docs.join("press-release.md");
    std::fs::copy(corpus().join("press-release.md"), &release).unwrap();

    let read = mcp
        .ok(
            "onto_documents_read",
            json!({"paths": [release.to_string_lossy()]}),
        )
        .await;
    let chunks = read["chunks"].as_array().unwrap().clone();
    assert_eq!(chunks.len(), 1);

    // The file changes after its chunks were handed out.
    let text = std::fs::read_to_string(&release).unwrap();
    std::fs::write(&release, text.replace("Tobias Renn", "Tobias Rennick")).unwrap();
    let added = mcp
        .ok("onto_documents_add", json!({"chunks": extracted(&chunks)}))
        .await;
    assert!(added["accepted"].as_array().unwrap().is_empty());
    let refused = added["refused"].as_array().unwrap();
    assert_eq!(refused.len(), 1);
    let reason = refused[0]["reason"].as_str().unwrap();
    assert!(reason.starts_with("stale chunk id: "), "{reason}");
    assert!(
        reason.contains("has changed since this chunk was handed out"),
        "{reason}"
    );
    assert!(
        added["summary"]
            .as_str()
            .unwrap()
            .ends_with("Refused 1 chunk, listed under refused.")
    );

    // Read again, the old id is still refused, now because a newer reading
    // replaced it; the new id is accepted.
    let reread = mcp
        .ok(
            "onto_documents_read",
            json!({"paths": [release.to_string_lossy()]}),
        )
        .await;
    assert_eq!(
        reread["documents"][0]["status"],
        "read again, it had changed"
    );
    let added = mcp
        .ok("onto_documents_add", json!({"chunks": extracted(&chunks)}))
        .await;
    let reason = added["refused"][0]["reason"].as_str().unwrap();
    assert!(
        reason.contains("has been read again since this chunk was handed out"),
        "{reason}"
    );
    let fresh = reread["chunks"].as_array().unwrap().clone();
    let added = mcp
        .ok("onto_documents_add", json!({"chunks": [{"chunk_id": fresh[0]["chunk_id"], "facts": [{
            "subject": "Brindlewick Instruments Ltd", "subject_type": "Company", "predicate": "chief executive",
            "object": "Tobias Rennick", "object_kind": "entity", "object_type": "Person", "single_valued": true,
            "quote": "Brindlewick Instruments Ltd today named Tobias Rennick as its chief executive."}]}]}))
        .await;
    assert_eq!(added["accepted"].as_array().unwrap().len(), 1, "{added}");

    // Ids that name nothing are refused with their reason, and the call goes on.
    let added = mcp
        .ok(
            "onto_documents_add",
            json!({"chunks": [
                {"chunk_id": "not-an-id", "facts": []},
                {"chunk_id": "0123456789abcdef:0", "facts": []},
                {"chunk_id": fresh[0]["chunk_id"], "facts": "no JSON here"},
            ]}),
        )
        .await;
    let reasons: Vec<&str> = added["refused"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["reason"].as_str().unwrap())
        .collect();
    assert_eq!(reasons.len(), 3, "{reasons:?}");
    assert!(reasons[2].contains("JSON"), "{reasons:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_large_set_comes_in_parts_with_a_cursor() {
    let tmp = tempfile::tempdir().unwrap();
    let mut mcp = Mcp::start(&tmp.path().join("server")).await;
    let docs = tmp.path().join("docs");
    std::fs::create_dir_all(&docs).unwrap();
    let paragraph = |i: usize| {
        format!(
            "Paragraph {i}. {}",
            "Fenwold Logistics Ltd moved another load of components to Brindlewick Instruments Ltd. ".repeat(40)
        )
    };
    let text: Vec<String> = (0..30).map(paragraph).collect();
    std::fs::write(docs.join("ledger.txt"), text.join("\n\n")).unwrap();
    let total = text.join("\n\n").chars().count();
    assert!(total > 2 * open_ontologies::documents::tools::BUDGET_CHARS);

    let paths = json!([docs.to_string_lossy()]);
    let mut seen = Vec::new();
    let mut cursor: Option<Value> = None;
    let mut pages = 0;
    loop {
        let mut args = json!({"paths": paths});
        if let Some(c) = &cursor {
            args["cursor"] = c.clone();
        }
        let page = mcp.ok("onto_documents_read", args).await;
        pages += 1;
        let chunks = page["chunks"].as_array().unwrap();
        let size: usize = chunks
            .iter()
            .map(|c| c["text"].as_str().unwrap().chars().count())
            .sum();
        assert!(
            size <= open_ontologies::documents::tools::BUDGET_CHARS,
            "{size}"
        );
        seen.extend(
            chunks
                .iter()
                .map(|c| c["chunk_id"].as_str().unwrap().to_string()),
        );
        match page.get("cursor") {
            Some(c) => {
                assert!(page["remaining"].as_u64().unwrap() > 0);
                assert!(page["summary"].as_str().unwrap().contains("this cursor"));
                cursor = Some(c.clone());
            }
            None => {
                assert_eq!(page["remaining"], 0);
                break;
            }
        }
        assert!(pages < 10, "the cursor does not advance");
    }
    assert!(pages >= 3, "{pages} pages");
    let unique: std::collections::BTreeSet<&String> = seen.iter().collect();
    assert_eq!(unique.len(), seen.len(), "a chunk was handed out twice");
    let first = &seen[0];
    let prefix = first.split(':').next().unwrap();
    let expected: Vec<String> = (0..seen.len()).map(|i| format!("{prefix}:{i}")).collect();
    assert_eq!(seen, expected);

    let bad = mcp
        .call(
            "onto_documents_read",
            json!({"paths": paths, "cursor": "0000000000000000:7"}),
        )
        .await;
    assert!(
        bad["error"]
            .as_str()
            .unwrap()
            .contains("call onto_documents_read again without a cursor")
    );
}

#[test]
fn the_instructions_name_only_the_tools_the_profile_serves() {
    use open_ontologies::config::{CacheConfig, EmbeddingsConfig};
    use open_ontologies::toolfilter::ToolFilter;
    use rmcp::ServerHandler;
    let tmp = tempfile::tempdir().unwrap();
    let info = |filter: ToolFilter| {
        let db = open_ontologies::state::StateDb::open(&tmp.path().join("s.db")).unwrap();
        let cache = CacheConfig {
            dir: tmp.path().join("cache").to_string_lossy().into_owned(),
            ..Default::default()
        };
        open_ontologies::server::OpenOntologiesServer::new_with_registry_options(
            db,
            Arc::new(open_ontologies::graph::GraphStore::new()),
            None,
            EmbeddingsConfig::default(),
            cache,
            filter,
        )
        .get_info()
        .instructions
        .unwrap()
    };
    let data = info(ToolFilter::with_profile("data").unwrap());
    assert!(data.contains("call onto_documents_read first"), "{data}");
    assert!(
        data.contains("call onto_load first, then onto_validate."),
        "{data}"
    );
    let alignment = info(ToolFilter::with_profile("alignment").unwrap());
    assert!(!alignment.contains("onto_documents_read"), "{alignment}");
    assert!(
        alignment.contains("call onto_load first, then onto_validate."),
        "{alignment}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_agent_is_shown_the_terms_in_use_and_names_differing_by_a_legal_form_are_one_entity() {
    use documents_heldout::{CHUNKS, DOCUMENTS, KEPT, PLANTED, heldout};
    let tmp = tempfile::tempdir().unwrap();
    let mut mcp = Mcp::start(&tmp.path().join("server")).await;
    let docs = tmp.path().join("docs");
    std::fs::create_dir_all(&docs).unwrap();
    for e in std::fs::read_dir(heldout()).unwrap() {
        let e = e.unwrap();
        std::fs::copy(e.path(), docs.join(e.file_name())).unwrap();
    }
    let paths = json!([docs.to_string_lossy()]);

    let read = mcp.ok("onto_documents_read", json!({"paths": paths})).await;
    let instructions = read["instructions"].as_str().unwrap();
    assert!(
        instructions.contains("terms_in_use lists the predicates and names already in the store. When a fact means the same as one of them, write it with that term exactly as listed"),
        "{instructions}"
    );
    assert!(
        instructions.contains("not as a verb phrase and not from the other side"),
        "{instructions}"
    );
    assert_eq!(
        read["terms_in_use"],
        json!({"predicates": [], "entities": []})
    );
    let chunks = read["chunks"].as_array().unwrap().clone();
    assert_eq!(chunks.len(), CHUNKS);
    let sent = Value::Array(
        chunks
            .iter()
            .map(|c| json!({"chunk_id": c["chunk_id"], "facts": documents_heldout::facts_for(c["text"].as_str().unwrap())}))
            .collect(),
    );
    let added = mcp.ok("onto_documents_add", json!({"chunks": sent})).await;
    assert_eq!(added["accepted"].as_array().unwrap().len(), KEPT, "{added}");

    // No settling call is made: only the legal-form rule brings names
    // together, so the two contradictions that rest on it are found.
    let report = mcp.ok("onto_documents_report", json!({})).await;
    assert_eq!(
        report["summary"],
        format!(
            "Treated 4 names as 2 entities, listed below. Read {DOCUMENTS} documents in {CHUNKS} chunks. Kept {KEPT} facts, each with the sentence it came from. Dropped none. Found 2 contradictions: {}; {}.",
            PLANTED[2], PLANTED[3]
        )
    );
    let settled: Vec<(&str, &str, &str)> = report["settled"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            (
                m["term"].as_str().unwrap(),
                m["canonical"].as_str().unwrap(),
                m["basis"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        settled,
        [
            ("Pellingham Freight", "Pellingham Freight LLP", "legal form"),
            (
                "Quenby Agritech Ltd",
                "Quenby Agritech Limited",
                "legal form"
            ),
        ]
    );
    assert!(report.get("settling").is_none());
    // The report lists the predicates in use, most used first, with counts.
    let predicates = report["predicates"].as_array().unwrap();
    let counts: Vec<(&str, u64)> = predicates
        .iter()
        .map(|p| {
            (
                p["predicate"].as_str().unwrap(),
                p["facts"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(counts.iter().map(|c| c.1).sum::<u64>(), KEPT as u64);
    assert!(counts.windows(2).all(|w| w[0].1 >= w[1].1), "{counts:?}");
    assert!(counts.contains(&("headquarters", 1)), "{counts:?}");
    assert!(counts.contains(&("head office", 1)), "{counts:?}");
    assert!(counts.contains(&("founded in", 3)), "{counts:?}");
    let founded = predicates
        .iter()
        .find(|p| p["predicate"] == "founded in")
        .unwrap();
    assert_eq!(founded["object_kind"], "value");

    // A document read again after a change comes with the store's terms.
    let press = docs.join("quenby-press.txt");
    let text = std::fs::read_to_string(&press).unwrap();
    std::fs::write(&press, format!("{text}\n")).unwrap();
    let again = mcp.ok("onto_documents_read", json!({"paths": paths})).await;
    assert_eq!(again["chunks"].as_array().unwrap().len(), 1);
    let terms = &again["terms_in_use"];
    let listed: Vec<&str> = terms["predicates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["predicate"].as_str().unwrap())
        .collect();
    assert!(
        listed.contains(&"head office") && listed.contains(&"founded in"),
        "{terms}"
    );
    let quenby = terms["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == "Quenby Agritech Limited")
        .unwrap_or_else(|| panic!("{terms}"));
    assert_eq!(quenby["types"], json!(["Company"]));
    assert!(
        !terms["entities"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["name"] == "Quenby Agritech Ltd"),
        "one entity is listed once, under its canonical name: {terms}"
    );
}
