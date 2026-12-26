// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! `open-ontologies read` and `open-ontologies conflicts` end to end, against
//! an OpenAI-compatible endpoint stubbed inside the test.
//!
//! The stub answers each chunk with the facts [`documents_corpus::facts_for`]
//! finds in the passage, so what the command reports is what the gates and
//! the store make of a known set of facts: the planted contradiction exactly,
//! the made-up quote and the missing value dropped, the CSV skipped.

mod common;
mod documents_corpus;
mod documents_heldout;

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use documents_corpus::{CHUNKS, DOCUMENTS, KEPT, MINUTES_SENTENCE, PLANTED, RELEASE_QUOTE, corpus};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Answer every chunk.
    Answer,
    /// Refuse any request that asks for `response_format`, as some servers do.
    RefuseResponseFormat,
    /// Answer the first request for each passage with text that is not JSON.
    GarbleFirst,
    /// Fail every request.
    Fail,
}

/// How a settling request opens, which tells it from an extraction.
const SETTLING: &str = "You are given the predicates and names read from a set of documents.";

struct Stub {
    addr: SocketAddr,
    /// The extraction requests.
    requests: Arc<Mutex<Vec<Value>>>,
    /// The settling requests, kept apart from the extractions.
    settles: Arc<Mutex<Vec<Value>>>,
}

impl Stub {
    async fn start(mode: Mode) -> Self {
        Self::with(
            mode,
            documents_corpus::facts_for,
            r#"{"relations": [], "entities": []}"#,
        )
        .await
    }

    /// A stub that reads each passage with `extractor` and answers a
    /// settling request with `reply`.
    async fn with(mode: Mode, extractor: fn(&str) -> Vec<Value>, reply: &str) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let requests: Arc<Mutex<Vec<Value>>> = Arc::default();
        let settles: Arc<Mutex<Vec<Value>>> = Arc::default();
        let (seen, settled) = (requests.clone(), settles.clone());
        let reply = Arc::new(reply.to_string());
        tokio::spawn(async move {
            loop {
                let Ok((socket, _)) = listener.accept().await else {
                    return;
                };
                let (seen, settled, reply) = (seen.clone(), settled.clone(), reply.clone());
                tokio::spawn(
                    async move { serve(socket, mode, extractor, seen, settled, reply).await },
                );
            }
        });
        Self {
            addr,
            requests,
            settles,
        }
    }

    fn base_url(&self) -> String {
        format!("http://{}/v1", self.addr)
    }

    fn requests(&self) -> Vec<Value> {
        self.requests.lock().unwrap().clone()
    }

    fn settles(&self) -> Vec<Value> {
        self.settles.lock().unwrap().clone()
    }
}

fn completion(content: &str) -> String {
    json!({"choices": [{"index": 0, "finish_reason": "stop", "message": {"role": "assistant", "reasoning_content": "Reading the passage.", "content": content}}]})
        .to_string()
}

async fn serve(
    mut socket: tokio::net::TcpStream,
    mode: Mode,
    extractor: fn(&str) -> Vec<Value>,
    seen: Arc<Mutex<Vec<Value>>>,
    settled: Arc<Mutex<Vec<Value>>>,
    settle_reply: Arc<String>,
) {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    let header_end = loop {
        let n = socket.read(&mut chunk).await.unwrap_or(0);
        if n == 0 {
            return;
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
    };
    let head = String::from_utf8_lossy(&buf[..header_end]).to_lowercase();
    let length: usize = head
        .lines()
        .find_map(|l| l.strip_prefix("content-length:"))
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(0);
    while buf.len() < header_end + length {
        let n = socket.read(&mut chunk).await.unwrap_or(0);
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    let request: Value = serde_json::from_slice(&buf[header_end..]).unwrap_or(Value::Null);
    let path_ok = head.starts_with("post /v1/chat/completions ");
    let settling = request["messages"][0]["content"]
        .as_str()
        .is_some_and(|c| c.starts_with(SETTLING));
    if settling && path_ok && mode != Mode::Fail {
        settled.lock().unwrap().push(request.clone());
        let body = completion(&settle_reply);
        let reply = format!(
            "HTTP/1.1 200 X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = socket.write_all(reply.as_bytes()).await;
        let _ = socket.shutdown().await;
        return;
    }
    let earlier = {
        let mut all = seen.lock().unwrap();
        all.push(request.clone());
        let passage = &request["messages"][1]["content"];
        all.iter()
            .filter(|r| &r["messages"][1]["content"] == passage)
            .count()
            - 1
    };
    let (status, body) = if !path_ok {
        (404, json!({"error": "not found"}).to_string())
    } else if mode == Mode::Fail {
        (
            500,
            json!({"error": {"message": "the stub is down"}}).to_string(),
        )
    } else if mode == Mode::RefuseResponseFormat && request.get("response_format").is_some() {
        (
            400,
            json!({"error": {"message": "response_format is not supported"}}).to_string(),
        )
    } else {
        let passage = request["messages"][1]["content"]
            .as_str()
            .unwrap_or_default();
        let content = if mode == Mode::GarbleFirst && earlier == 0 {
            "Here are the facts I found, as a list.".to_string()
        } else {
            format!("```json\n{}\n```", json!({"facts": extractor(passage)}))
        };
        (200, completion(&content))
    };
    let reply = format!(
        "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = socket.write_all(reply.as_bytes()).await;
    let _ = socket.shutdown().await;
}

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

impl Run {
    fn json(&self) -> Value {
        serde_json::from_str(self.stdout.trim())
            .unwrap_or_else(|e| panic!("not JSON ({e}): {}\nstderr: {}", self.stdout, self.stderr))
    }
}

/// Run the binary with no model settings and no storage mode in its
/// environment, so the test sees what a newcomer sees.
async fn oo(data_dir: &Path, args: &[&str]) -> Run {
    let mut cmd = tokio::process::Command::new(env!("CARGO_BIN_EXE_open-ontologies"));
    cmd.arg("--no-connect")
        .arg("--data-dir")
        .arg(data_dir)
        .args(args);
    for var in [
        "ONTO_LLM_BASE_URL",
        "ONTO_LLM_MODEL",
        "ONTO_LLM_API_KEY",
        "OPENAI_API_KEY",
        "OPEN_ONTOLOGIES_STORAGE_MODE",
    ] {
        cmd.env_remove(var);
    }
    let child = {
        let _gate = common::exec_gate();
        cmd.stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap()
    };
    let out = tokio::time::timeout(
        std::time::Duration::from_secs(120),
        child.wait_with_output(),
    )
    .await
    .expect("the command did not finish")
    .unwrap();
    Run {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

async fn read(data_dir: &Path, stub: &Stub, docs: &Path, extra: &[&str]) -> Run {
    let base = stub.base_url();
    let docs = docs.to_string_lossy().into_owned();
    let mut args = vec![
        "read",
        docs.as_str(),
        "--base-url",
        base.as_str(),
        "--model",
        "stub-model",
        "--jobs",
        "2",
    ];
    args.extend_from_slice(extra);
    oo(data_dir, &args).await
}

fn copy_corpus(to: &Path) -> PathBuf {
    let dir = to.join("docs");
    std::fs::create_dir_all(&dir).unwrap();
    for e in std::fs::read_dir(corpus()).unwrap() {
        let e = e.unwrap();
        std::fs::copy(e.path(), dir.join(e.file_name())).unwrap();
    }
    dir
}

#[tokio::test(flavor = "multi_thread")]
async fn read_reports_the_planted_contradiction_with_both_quotes_and_nothing_else() {
    let stub = Stub::start(Mode::Answer).await;
    let tmp = tempfile::tempdir().unwrap();
    let run = read(&tmp.path().join("data"), &stub, &corpus(), &[]).await;
    assert_eq!(run.code, 0, "{}\n{}", run.stdout, run.stderr);
    let report = run.json();
    let summary = report["summary"].as_str().unwrap();
    assert_eq!(
        summary,
        format!(
            "Read {DOCUMENTS} documents in {CHUNKS} chunks. Kept {KEPT} facts, each with the sentence it came from. Dropped 1 whose quote is not in the document and 1 whose value is not in the quote. Skipped 1 file, listed below. {PLANTED}"
        )
    );
    let conflicts = report["conflicts"].as_array().unwrap();
    assert_eq!(conflicts.len(), 1, "{conflicts:?}");
    let c = &conflicts[0];
    assert_eq!(c["subject"], "Brindlewick Instruments Ltd");
    assert_eq!(c["predicate"], "chief executive");
    assert_eq!(c["basis"], "single_valued from the extractor");
    let values: Vec<(&str, &str, &str)> = c["values"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| {
            (
                v["value"].as_str().unwrap(),
                Path::new(v["document"].as_str().unwrap())
                    .file_name()
                    .unwrap()
                    .to_str()
                    .unwrap(),
                v["quote"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        values,
        vec![
            ("Mara Ellison", "board-minutes.pdf", MINUTES_SENTENCE),
            ("Tobias Renn", "press-release.md", RELEASE_QUOTE),
        ]
    );
    assert_eq!(c["values"][0]["page"], 2);
    assert!(c["values"][1].get("page").is_none());

    let reasons: Vec<&str> = report["rejected"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["reason"].as_str().unwrap())
        .collect();
    assert_eq!(reasons.len(), 2, "{reasons:?}");
    assert!(
        reasons
            .iter()
            .any(|r| r.starts_with("the quote is not in the document")),
        "{reasons:?}"
    );
    assert!(
        reasons
            .iter()
            .any(|r| r.starts_with("the value is not in the quote")),
        "{reasons:?}"
    );
    let skipped = report["skipped"].as_array().unwrap();
    assert_eq!(skipped.len(), 1);
    assert!(
        skipped[0]["path"]
            .as_str()
            .unwrap()
            .ends_with("inventory.csv")
    );

    // One request per chunk, each as the design asks: temperature 0, a JSON
    // reply asked for, the model named, the prompt naming no one.
    let requests = stub.requests();
    assert_eq!(requests.len(), CHUNKS);
    for r in &requests {
        assert_eq!(r["model"], "stub-model");
        assert_eq!(r["temperature"], 0);
        assert_eq!(r["response_format"]["type"], "json_object");
        assert!(r["max_tokens"].as_u64().unwrap() >= 4096);
        assert_eq!(r["messages"][0]["role"], "system");
        assert!(
            r["messages"][1]["content"]
                .as_str()
                .unwrap()
                .starts_with("Passage from ")
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn read_then_conflicts_as_two_processes_finds_the_contradiction_with_no_settings() {
    let stub = Stub::start(Mode::Answer).await;
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("fresh");
    let first = read(&data, &stub, &corpus(), &[]).await;
    assert_eq!(first.code, 0, "{}\n{}", first.stdout, first.stderr);
    assert!(
        data.join("triplestore").is_dir(),
        "read must use the persistent store"
    );

    let run = oo(&data, &["conflicts"]).await;
    assert_eq!(run.code, 0, "{}\n{}", run.stdout, run.stderr);
    let v = run.json();
    assert_eq!(
        v["summary"].as_str().unwrap(),
        format!("{DOCUMENTS} documents read in the store. {PLANTED}")
    );
    assert_eq!(v["conflicts"].as_array().unwrap().len(), 1);
    assert_eq!(v["conflicts"][0]["values"][0]["quote"], MINUTES_SENTENCE);
    assert_eq!(v["conflicts"][0]["values"][1]["quote"], RELEASE_QUOTE);

    // A second read finds every document unchanged and asks the endpoint
    // nothing.
    let asked = stub.requests().len();
    let again = read(&data, &stub, &corpus(), &[]).await;
    assert_eq!(again.code, 0, "{}", again.stderr);
    assert_eq!(
        stub.requests().len(),
        asked,
        "an unchanged document was sent again"
    );
    let s = again.json()["summary"].as_str().unwrap().to_string();
    assert!(s.contains("5 were already read and unchanged."), "{s}");
    assert!(s.contains(&format!("Kept {KEPT} facts")), "{s}");
    assert!(s.ends_with(PLANTED), "{s}");

    // `conflicts` on a store nothing was read into says so.
    let empty = oo(&tmp.path().join("empty"), &["conflicts"]).await;
    assert_eq!(empty.code, 0);
    assert!(
        empty.json()["summary"]
            .as_str()
            .unwrap()
            .starts_with("No documents have been read")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn human_output_opens_with_the_summary_and_lists_both_sources() {
    let stub = Stub::start(Mode::Answer).await;
    let tmp = tempfile::tempdir().unwrap();
    let run = read(&tmp.path().join("data"), &stub, &corpus(), &["--human"]).await;
    assert_eq!(run.code, 0, "{}", run.stderr);
    let first = run.stdout.lines().next().unwrap();
    assert!(
        first.starts_with("Read 5 documents in 6 chunks."),
        "{first}"
    );
    assert!(first.ends_with(PLANTED), "{first}");
    assert!(run.stdout.contains("\nContradictions\n"), "{}", run.stdout);
    assert!(run.stdout.contains(&format!("\"{MINUTES_SENTENCE}\"")));
    assert!(run.stdout.contains(&format!("\"{RELEASE_QUOTE}\"")));
    assert!(run.stdout.contains("board-minutes.pdf, page 2"));
    assert!(run.stdout.contains("\nDropped facts\n"));
    assert!(run.stdout.contains("\nSkipped\n"));
    // --pretty is JSON whatever else is given.
    let pretty = oo(&tmp.path().join("data"), &["conflicts", "--pretty"]).await;
    let v: Value = serde_json::from_str(&pretty.stdout).unwrap();
    assert!(v["summary"].as_str().unwrap().ends_with(PLANTED));
}

#[tokio::test(flavor = "multi_thread")]
async fn with_no_model_set_read_says_what_to_set_and_reads_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    let docs = corpus();
    let run = oo(&data, &["read", docs.to_str().unwrap()]).await;
    assert_eq!(run.code, 1);
    let v = run.json();
    assert_eq!(
        v["summary"],
        "read needs a model to extract the facts, and no endpoint and no model are set."
    );
    let text = v["error"].as_str().unwrap();
    for needed in [
        "--base-url",
        "ONTO_LLM_BASE_URL",
        "--model",
        "ONTO_LLM_MODEL",
        "ONTO_LLM_API_KEY",
        "--api-key-env",
        "OPENAI_API_KEY",
        "http://localhost:11434/v1",
        "onto_documents_read",
    ] {
        assert!(
            text.contains(needed),
            "{needed} is missing from the error: {text}"
        );
    }
    assert!(
        !data.join("triplestore").exists(),
        "nothing should be opened before the settings are known"
    );

    // As text, the same message goes to stderr.
    let human = oo(&data, &["read", docs.to_str().unwrap(), "--human"]).await;
    assert_eq!(human.code, 1);
    assert!(human.stdout.is_empty());
    assert!(
        human.stderr.starts_with("read needs a model"),
        "{}",
        human.stderr
    );

    // A model with no endpoint names what is missing.
    let half = oo(&data, &["read", docs.to_str().unwrap(), "--model", "m"]).await;
    assert_eq!(
        half.json()["summary"],
        "read needs a model to extract the facts, and the model is set (m) but no endpoint is."
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn out_writes_the_facts_alone_as_turtle_and_the_sources_too_as_trig() {
    let stub = Stub::start(Mode::Answer).await;
    let tmp = tempfile::tempdir().unwrap();
    let ttl = tmp.path().join("graph.ttl");
    let trig = tmp.path().join("graph.trig");
    let data = tmp.path().join("data");
    let run = read(&data, &stub, &corpus(), &["--out", ttl.to_str().unwrap()]).await;
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(run.json()["out"], ttl.to_string_lossy().as_ref());
    let run = read(&data, &stub, &corpus(), &["--out", trig.to_str().unwrap()]).await;
    assert_eq!(run.code, 0, "{}", run.stderr);

    let chief = "http://example.org/data/terms#chiefExecutive";
    let facts = open_ontologies::graph::GraphStore::new();
    facts
        .load_turtle(&std::fs::read_to_string(&ttl).unwrap(), None)
        .unwrap();
    let n = |g: &open_ontologies::graph::GraphStore, q: &str| -> usize {
        let v: Value = serde_json::from_str(&g.sparql_select_union(q).unwrap()).unwrap();
        v["results"].as_array().map(|r| r.len()).unwrap_or(0)
    };
    assert_eq!(
        n(&facts, &format!("SELECT ?s ?o WHERE {{ ?s <{chief}> ?o }}")),
        4
    );
    assert_eq!(
        n(
            &facts,
            "SELECT ?n WHERE { ?n <https://open-ontologies.org/provenance#quote> ?q }"
        ),
        0,
        "the Turtle file must hold the facts alone"
    );
    assert_eq!(
        n(
            &facts,
            "SELECT ?n WHERE { ?n <http://www.w3.org/1999/02/22-rdf-syntax-ns#subject> ?s }"
        ),
        0
    );

    let both = open_ontologies::graph::GraphStore::new();
    both.load_content(
        &std::fs::read_to_string(&trig).unwrap(),
        oxigraph::io::RdfFormat::TriG,
    )
    .unwrap();
    assert_eq!(
        n(&both, &format!("SELECT ?s ?o WHERE {{ ?s <{chief}> ?o }}")),
        4
    );
    assert_eq!(
        n(
            &both,
            "SELECT ?n WHERE { GRAPH <https://open-ontologies.org/graph/sources> { ?n a <https://open-ontologies.org/provenance#FactSource> } }"
        ),
        KEPT
    );

    let bad = read(
        &data,
        &stub,
        &corpus(),
        &["--out", tmp.path().join("graph.json").to_str().unwrap()],
    )
    .await;
    assert_eq!(bad.code, 1);
    assert!(bad.json()["error"].as_str().unwrap().contains(".ttl"));
}

const ONTOLOGY: &str = r#"
@prefix ex: <http://example.org/onto#> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
ex:Company a owl:Class ; rdfs:label "Company" .
ex:Person a owl:Class ; rdfs:label "Person" .
ex:chiefExecutive a owl:ObjectProperty , owl:FunctionalProperty ; rdfs:label "chief executive" ;
    rdfs:domain ex:Company ; rdfs:range ex:Person .
ex:foundedIn a owl:DatatypeProperty ; rdfs:label "founded in" ; rdfs:domain ex:Company .
"#;

#[tokio::test(flavor = "multi_thread")]
async fn ontology_loads_first_so_the_prompt_lists_its_terms_and_the_gate_applies() {
    let stub = Stub::start(Mode::Answer).await;
    let tmp = tempfile::tempdir().unwrap();
    let onto = tmp.path().join("onto.ttl");
    std::fs::write(&onto, ONTOLOGY).unwrap();
    let run = read(
        &tmp.path().join("data"),
        &stub,
        &corpus(),
        &["--ontology", onto.to_str().unwrap()],
    )
    .await;
    assert_eq!(run.code, 0, "{}", run.stderr);
    let report = run.json();

    let prompt = stub.requests()[0]["messages"][0]["content"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        prompt.contains("Use only the terms of this ontology."),
        "{prompt}"
    );
    assert!(
        prompt.contains("- chief executive <http://example.org/onto#chiefExecutive>"),
        "{prompt}"
    );
    assert!(
        prompt.contains("- Company <http://example.org/onto#Company>"),
        "{prompt}"
    );

    // Only facts in the ontology's terms are kept: the chief executives and
    // the founding years whose subjects are companies, with persons as
    // objects. "based in", "makes", "supplies lenses to", and the rest are
    // not its terms, and neither is the class Place.
    let summary = report["summary"].as_str().unwrap();
    assert!(
        summary.contains("that use a term not in the ontology"),
        "{summary}"
    );
    assert_eq!(report["kept"], 7, "{summary}");
    let c = &report["conflicts"][0];
    assert_eq!(
        report["conflicts"].as_array().unwrap().len(),
        1,
        "{summary}"
    );
    assert_eq!(c["predicate"], "chief executive");
    assert_eq!(c["basis"], "owl:FunctionalProperty in the ontology");
    assert!(
        report["checks"]["owl_dl"].get("consistent").is_some(),
        "{}",
        report["checks"]
    );
    assert_eq!(report["ontology"], onto.to_string_lossy().as_ref());
}

#[tokio::test(flavor = "multi_thread")]
async fn an_endpoint_that_refuses_response_format_is_asked_again_without_it() {
    let stub = Stub::start(Mode::RefuseResponseFormat).await;
    let tmp = tempfile::tempdir().unwrap();
    let base = stub.base_url();
    let docs = corpus();
    let run = oo(
        &tmp.path().join("data"),
        &[
            "read",
            docs.to_str().unwrap(),
            "--base-url",
            &base,
            "--model",
            "stub-model",
            "--jobs",
            "1",
        ],
    )
    .await;
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(run.json()["summary"].as_str().unwrap().ends_with(PLANTED));
    let requests = stub.requests();
    let with: usize = requests
        .iter()
        .filter(|r| r.get("response_format").is_some())
        .count();
    // The first chunk is refused once; after that nobody asks for it again.
    assert_eq!(with, 1, "response_format was sent {with} times");
    assert_eq!(requests.len(), CHUNKS + 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_reply_that_is_not_json_is_fed_back_once_and_the_second_is_read() {
    let stub = Stub::start(Mode::GarbleFirst).await;
    let tmp = tempfile::tempdir().unwrap();
    let run = read(&tmp.path().join("data"), &stub, &corpus(), &[]).await;
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(run.json()["summary"].as_str().unwrap().ends_with(PLANTED));
    let requests = stub.requests();
    assert_eq!(requests.len(), 2 * CHUNKS);
    let retry = requests
        .iter()
        .find(|r| r["messages"].as_array().unwrap().len() == 4)
        .unwrap();
    assert_eq!(retry["messages"][2]["role"], "assistant");
    let feedback = retry["messages"][3]["content"].as_str().unwrap();
    assert!(
        feedback.starts_with("That reply could not be read: the reply holds no JSON object."),
        "{feedback}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn chunks_the_endpoint_failed_on_are_listed_and_read_next_time() {
    let down = Stub::start(Mode::Fail).await;
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    let run = read(&data, &down, &corpus(), &[]).await;
    assert_eq!(run.code, 0, "{}", run.stderr);
    let report = run.json();
    assert_eq!(report["failed_chunks"].as_array().unwrap().len(), CHUNKS);
    assert!(
        report["failed_chunks"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("500")
    );
    let s = report["summary"].as_str().unwrap();
    assert!(s.contains("Kept no facts."), "{s}");
    assert!(
        s.contains(&format!(
            "The extractor failed on {CHUNKS} chunks, listed below."
        )),
        "{s}"
    );

    let up = Stub::start(Mode::Answer).await;
    let run = read(&data, &up, &corpus(), &[]).await;
    assert_eq!(
        up.requests().len(),
        CHUNKS,
        "each failed chunk is sent again"
    );
    let report = run.json();
    assert!(report["failed_chunks"].as_array().unwrap().is_empty());
    assert!(report["summary"].as_str().unwrap().ends_with(PLANTED));
}

#[tokio::test(flavor = "multi_thread")]
async fn reading_a_changed_document_again_replaces_its_facts_and_keeps_what_another_supports() {
    let stub = Stub::start(Mode::Answer).await;
    let tmp = tempfile::tempdir().unwrap();
    let docs = copy_corpus(tmp.path());
    let data = tmp.path().join("data");
    let run = read(&data, &stub, &docs, &[]).await;
    assert!(run.json()["summary"].as_str().unwrap().ends_with(PLANTED));

    // The press release is corrected: no new chief executive any more.
    let release = docs.join("press-release.md");
    let text = std::fs::read_to_string(&release).unwrap();
    std::fs::write(
        &release,
        text.replace(
            "Brindlewick Instruments Ltd today named Tobias Renn as its chief executive. ",
            "",
        ),
    )
    .unwrap();
    let asked = stub.requests().len();
    let run = read(&data, &stub, &docs, &[]).await;
    assert_eq!(
        stub.requests().len(),
        asked + 1,
        "only the changed document is sent"
    );
    let report = run.json();
    let s = report["summary"].as_str().unwrap();
    assert!(s.contains("4 were already read and unchanged."), "{s}");
    assert!(s.ends_with("Found no contradictions."), "{s}");
    // The new chief executive went, and the made-up quote that came with that
    // sentence; "founded in 2012", which the minutes also state, stays.
    assert_eq!(report["kept"], KEPT - 1, "{s}");
    assert_eq!(report["dropped"], 1, "{s}");
    let status = report["documents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["path"].as_str().unwrap().ends_with("press-release.md"))
        .unwrap()["status"]
        .clone();
    assert_eq!(status, "read again, it had changed");
    let conflicts = oo(&data, &["conflicts"]).await.json();
    assert!(conflicts["conflicts"].as_array().unwrap().is_empty());
    let ttl = tmp.path().join("g.ttl");
    read(&data, &stub, &docs, &["--out", ttl.to_str().unwrap()]).await;
    let g = open_ontologies::graph::GraphStore::new();
    g.load_turtle(&std::fs::read_to_string(&ttl).unwrap(), None)
        .unwrap();
    let rows = |q: &str| -> usize {
        let v: Value = serde_json::from_str(&g.sparql_select(q).unwrap()).unwrap();
        v["results"].as_array().unwrap().len()
    };
    let brindlewick = "<http://example.org/data/brindlewick-instruments-ltd>";
    assert_eq!(
        rows(&format!(
            "SELECT ?o WHERE {{ {brindlewick} <http://example.org/data/terms#foundedIn> \"2012\" }}"
        )),
        1,
        "the founding year two documents state must survive one of them changing"
    );
    assert_eq!(
        rows(&format!(
            "SELECT ?o WHERE {{ {brindlewick} <http://example.org/data/terms#chiefExecutive> ?o }}"
        )),
        1,
        "a fact only the old version stated must go"
    );
}

/// The summary of a reading that settled the held-out corpus's terms.
fn heldout_summary(lead: &str, contradictions: &str) -> String {
    format!(
        "{lead}Read {} documents in {} chunks. Kept {} facts, each with the sentence it came from. Dropped none. {contradictions}",
        documents_heldout::DOCUMENTS,
        documents_heldout::CHUNKS,
        documents_heldout::KEPT,
    )
}

fn names_of(v: &Value, key: &str) -> Vec<String> {
    v[key]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            format!(
                "{} | {}",
                c["subject"].as_str().unwrap(),
                c["predicate"].as_str().unwrap()
            )
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn settling_the_heldout_corpus_finds_the_four_planted_contradictions_and_nothing_else() {
    use documents_heldout::{PLANTED, SETTLE_REPLY, heldout};
    let stub = Stub::with(Mode::Answer, documents_heldout::facts_for, SETTLE_REPLY).await;
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    let run = read(&data, &stub, &heldout(), &[]).await;
    assert_eq!(run.code, 0, "{}\n{}", run.stdout, run.stderr);
    let report = run.json();
    assert_eq!(
        report["summary"].as_str().unwrap(),
        heldout_summary(
            "Treated 8 wordings as 4 relations and 4 names as 2 entities, listed below. ",
            &format!(
                "Found 4 contradictions: {}; {}; {}; and 1 more.",
                PLANTED[0], PLANTED[1], PLANTED[2]
            )
        )
    );
    let conflicts = report["conflicts"].as_array().unwrap();
    assert_eq!(
        names_of(&report, "conflicts"),
        [
            "Harrowfield Ceramics Limited | headquarters",
            "Ostlery Marine Systems plc | chair",
            "Pellingham Freight LLP | managing partner",
            "Quenby Agritech Limited | founded in",
        ]
    );
    // Each names the merge it rests on.
    let rests = |i: usize| -> Vec<(String, bool, String)> {
        conflicts[i]["rests_on"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| {
                (
                    m["term"].as_str().unwrap().to_string(),
                    m["inverse"].as_bool().unwrap(),
                    m["basis"].as_str().unwrap().to_string(),
                )
            })
            .collect()
    };
    assert_eq!(
        rests(0),
        [(
            "head office".to_string(),
            false,
            "proposed by the extractor".to_string()
        )]
    );
    assert_eq!(
        rests(1),
        [(
            "chairs board of".to_string(),
            true,
            "proposed by the extractor".to_string()
        )]
    );
    assert_eq!(
        rests(2),
        [(
            "Pellingham Freight".to_string(),
            false,
            "legal form".to_string()
        )]
    );
    assert_eq!(
        rests(3),
        [(
            "Quenby Agritech Ltd".to_string(),
            false,
            "legal form".to_string()
        )]
    );
    // The inverse is reported the right way round, with its own sentence.
    let chair = &conflicts[1]["values"];
    assert_eq!(chair[1]["value"], "Ysolde Marr");
    assert_eq!(
        chair[1]["quote"],
        "Ysolde Marr chairs the board of Ostlery Marine Systems plc."
    );
    // Every merge is listed with the facts that rest on it.
    let settled: Vec<(String, String, u64)> = report["settled"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            (
                m["term"].as_str().unwrap().to_string(),
                m["canonical"].as_str().unwrap().to_string(),
                m["facts"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        settled,
        [
            (
                "Pellingham Freight".into(),
                "Pellingham Freight LLP".into(),
                2
            ),
            (
                "Quenby Agritech Ltd".into(),
                "Quenby Agritech Limited".into(),
                3
            ),
            ("chairs board of".into(), "chair".into(), 1),
            ("chief engineer of".into(), "chief engineer".into(), 1),
            ("established in".into(), "founded in".into(), 1),
            ("head office".into(), "headquarters".into(), 1),
        ]
    );
    assert_eq!(report["settling"]["requests"], 1);
    assert_eq!(report["settling"]["relation_groups"], 4);
    assert!(report["settling"]["refused"].as_array().unwrap().is_empty());
    // One settling request, after the extractions, with each new predicate,
    // an example and its quote, and each new name with its types.
    assert_eq!(stub.requests().len(), documents_heldout::CHUNKS);
    let settles = stub.settles();
    assert_eq!(settles.len(), 1);
    let message = settles[0]["messages"][1]["content"].as_str().unwrap();
    assert!(
        message.contains("- \"head office\" (object: entity). Harrowfield Ceramics Limited | head office | Tarnby. From: \"The head office of Harrowfield Ceramics Limited is in Tarnby.\""),
        "{message}"
    );
    assert!(
        message.contains(
            "- \"Quenby Agritech Limited\" (Company), also written \"Quenby Agritech Ltd\""
        ),
        "{message}"
    );
    assert_eq!(settles[0]["temperature"], 0);

    // An unchanged corpus read again asks nothing, settling included.
    let again = read(&data, &stub, &heldout(), &[]).await;
    assert_eq!(again.code, 0, "{}", again.stderr);
    assert_eq!(stub.requests().len(), documents_heldout::CHUNKS);
    assert_eq!(stub.settles().len(), 1);
    assert!(again.json().get("settling").is_none());

    // As text, the merges are listed and each contradiction says what it
    // rests on.
    let human = read(&tmp.path().join("human"), &stub, &heldout(), &["--human"]).await;
    let text = human.stdout;
    assert!(
        text.starts_with("Treated 8 wordings as 4 relations"),
        "{text}"
    );
    assert!(
        text.contains("\n    rests on \"chairs board of\" as the inverse of \"chair\" (relation, proposed by the extractor)\n"),
        "{text}"
    );
    assert!(
        text.contains("\nTreated as the same\n  \"Pellingham Freight\" as \"Pellingham Freight LLP\" (entity, legal form), 2 facts\n"),
        "{text}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn without_settling_only_names_that_differ_by_a_legal_form_are_brought_together() {
    use documents_heldout::{PLANTED, SETTLE_REPLY, heldout};
    let stub = Stub::with(Mode::Answer, documents_heldout::facts_for, SETTLE_REPLY).await;
    let tmp = tempfile::tempdir().unwrap();
    let run = read(
        &tmp.path().join("data"),
        &stub,
        &heldout(),
        &["--no-settle"],
    )
    .await;
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(
        stub.settles().is_empty(),
        "--no-settle sends no settling request"
    );
    let report = run.json();
    assert_eq!(
        report["summary"].as_str().unwrap(),
        heldout_summary(
            "Treated 4 names as 2 entities, listed below. ",
            &format!("Found 2 contradictions: {}; {}.", PLANTED[2], PLANTED[3])
        )
    );
    assert_eq!(report["settling"], json!({"off": true}));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_settling_reply_that_cannot_be_read_settles_nothing_and_the_reading_goes_on() {
    use documents_heldout::{PLANTED, heldout};
    let stub = Stub::with(
        Mode::Answer,
        documents_heldout::facts_for,
        "They all look different to me.",
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let run = read(&tmp.path().join("data"), &stub, &heldout(), &[]).await;
    assert_eq!(run.code, 0, "{}", run.stderr);
    let report = run.json();
    assert_eq!(
        report["summary"].as_str().unwrap(),
        heldout_summary(
            "Treated 4 names as 2 entities, listed below. ",
            &format!(
                "Some terms were not settled: the reply holds no JSON object. Found 2 contradictions: {}; {}.",
                PLANTED[2], PLANTED[3]
            )
        )
    );
    assert_eq!(
        report["settling"]["not_settled"],
        json!(["the reply holds no JSON object"])
    );
    assert_eq!(report["kept"], documents_heldout::KEPT);
}

#[tokio::test(flavor = "multi_thread")]
async fn groups_the_gate_refuses_are_listed_and_a_false_merge_is_not_made() {
    use documents_heldout::{PLANTED, heldout};
    let reply = r#"{"relations": [
        {"canonical": "headquarters", "members": ["headquarters", "founded in"]},
        {"canonical": "chair", "members": ["chair", "boss"]},
        {"canonical": "head office", "members": ["chief engineer", {"term": "chief engineer of", "inverse": true}]},
        {"canonical": "headquarters", "members": ["headquarters", "head office"]}
    ], "entities": []}"#;
    let stub = Stub::with(Mode::Answer, documents_heldout::facts_for, reply).await;
    let tmp = tempfile::tempdir().unwrap();
    let run = read(&tmp.path().join("data"), &stub, &heldout(), &[]).await;
    assert_eq!(run.code, 0, "{}", run.stderr);
    let report = run.json();
    let reasons: Vec<&str> = report["settling"]["refused"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["reason"].as_str().unwrap())
        .collect();
    assert_eq!(
        reasons,
        [
            "a predicate whose object is an entity and one whose object is a value are not one relation",
            "\"boss\" is not one of the terms sent",
            "the canonical term is not one of the group's members",
        ]
    );
    assert_eq!(
        report["summary"].as_str().unwrap(),
        heldout_summary(
            "Treated 2 wordings as the same relation and 4 names as 2 entities, listed below. Refused 3 groups of terms the extractor proposed, listed below. ",
            &format!(
                "Found 3 contradictions: {}; {}; {}.",
                PLANTED[0], PLANTED[2], PLANTED[3]
            )
        )
    );
    // No fact went under a predicate of the other kind.
    let predicates: Vec<&str> = report["predicates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["predicate"].as_str().unwrap())
        .collect();
    assert!(predicates.contains(&"founded in"), "{predicates:?}");
    assert!(predicates.contains(&"headquarters"), "{predicates:?}");
    assert!(!predicates.contains(&"head office"), "{predicates:?}");
    let human = oo(&tmp.path().join("data"), &["conflicts", "--human"]).await;
    assert!(
        human.stdout.contains("Found 3 contradictions"),
        "{}",
        human.stdout
    );
    let text = read(&tmp.path().join("text"), &stub, &heldout(), &["--human"])
        .await
        .stdout;
    assert!(
        text.contains("\nGroups of terms refused\n  relation \"headquarters\": a predicate whose object is an entity and one whose object is a value are not one relation\n  relation \"chair\": \"boss\" is not one of the terms sent\n"),
        "{text}"
    );
}

const HELDOUT_ONTOLOGY: &str = r#"@prefix ex: <http://example.org/onto#> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
ex:Company a owl:Class ; rdfs:label "Company" .
ex:Person a owl:Class ; rdfs:label "Person" .
ex:chair a owl:ObjectProperty, owl:FunctionalProperty ; rdfs:label "chair" .
ex:managingPartner a owl:ObjectProperty, owl:FunctionalProperty ; rdfs:label "managing partner" .
"#;

#[tokio::test(flavor = "multi_thread")]
async fn with_an_ontology_only_names_are_settled() {
    use documents_heldout::{PLANTED, heldout};
    let reply = r#"{"relations": [{"canonical": "chair", "members": ["chair", {"term": "chairs board of", "inverse": true}]}], "entities": []}"#;
    let stub = Stub::with(Mode::Answer, documents_heldout::facts_for, reply).await;
    let tmp = tempfile::tempdir().unwrap();
    let onto = tmp.path().join("firms.ttl");
    std::fs::write(&onto, HELDOUT_ONTOLOGY).unwrap();
    let run = read(
        &tmp.path().join("data"),
        &stub,
        &heldout(),
        &["--ontology", onto.to_str().unwrap()],
    )
    .await;
    assert_eq!(run.code, 0, "{}", run.stderr);
    let report = run.json();
    let summary = report["summary"].as_str().unwrap();
    assert!(
        summary.starts_with("Treated 2 names as the same entity, listed below. Refused 1 group of terms the extractor proposed, listed below. Read 5 documents in 6 chunks. Kept 3 facts"),
        "{summary}"
    );
    assert!(
        summary.ends_with(&format!("Found 1 contradiction: {}.", PLANTED[2])),
        "{summary}"
    );
    assert_eq!(
        report["settling"]["refused"][0]["reason"],
        "an ontology is loaded, so its predicates are not settled"
    );
    assert_eq!(
        report["conflicts"][0]["basis"],
        "owl:FunctionalProperty in the ontology"
    );
    let settles = stub.settles();
    assert_eq!(settles.len(), 1);
    let message = settles[0]["messages"][1]["content"].as_str().unwrap();
    assert!(
        message.starts_with("The predicates are fixed by an ontology"),
        "{message}"
    );
    assert!(!message.contains("Predicates read now"), "{message}");
    assert!(
        message.contains(
            "- \"Pellingham Freight LLP\" (Company), also written \"Pellingham Freight\""
        ),
        "{message}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_chunk_sent_later_is_shown_the_terms_the_earlier_ones_used() {
    let stub = Stub::start(Mode::Answer).await;
    let tmp = tempfile::tempdir().unwrap();
    let docs = copy_corpus(tmp.path());
    let data = tmp.path().join("data");
    let base = stub.base_url();
    let docs_arg = docs.to_string_lossy().into_owned();
    let run = oo(
        &data,
        &[
            "read",
            docs_arg.as_str(),
            "--base-url",
            base.as_str(),
            "--model",
            "stub-model",
            "--jobs",
            "1",
        ],
    )
    .await;
    assert_eq!(run.code, 0, "{}", run.stderr);
    let prompts: Vec<String> = stub
        .requests()
        .iter()
        .map(|r| r["messages"][0]["content"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(prompts.len(), CHUNKS);
    for p in &prompts {
        assert!(
            p.contains("not as a verb phrase and not from the other side"),
            "every prompt carries the rule on predicates"
        );
    }
    let without: Vec<&String> = prompts
        .iter()
        .filter(|p| !p.contains("Terms already in use."))
        .collect();
    assert_eq!(
        without.len(),
        1,
        "only the first chunk has no terms to reuse"
    );
    let last = prompts
        .iter()
        .find(|p| p.contains("Terms already in use."))
        .unwrap();
    assert!(last.contains("\nPredicates:\n- \""), "{last}");
    assert!(last.contains("\nNames:\n- \""), "{last}");

    // Read again after a change, the one chunk sent is shown the store's terms.
    let release = docs.join("press-release.md");
    let text = std::fs::read_to_string(&release).unwrap();
    std::fs::write(
        &release,
        text.replace("laboratory balances", "laboratory scales"),
    )
    .unwrap();
    let asked = stub.requests().len();
    let again = read(&data, &stub, &docs, &[]).await;
    assert_eq!(again.code, 0, "{}", again.stderr);
    let requests = stub.requests();
    assert_eq!(requests.len(), asked + 1);
    let prompt = requests[asked]["messages"][0]["content"].as_str().unwrap();
    assert!(
        prompt.contains("- \"chief executive\" (object_kind entity)"),
        "{prompt}"
    );
    assert!(
        prompt.contains("- \"Brindlewick Instruments Ltd\" (Company)"),
        "{prompt}"
    );
}
