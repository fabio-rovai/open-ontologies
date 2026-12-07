// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! A web page cannot drive a `serve-http` that has no token.
//!
//! Binding to 127.0.0.1 keeps other machines out, not other web pages: a page
//! open in the operator's browser can send requests to a loopback port. The
//! router used to answer every origin with `Access-Control-Allow-Origin: *`,
//! so any site the operator visited could read the graphs, rewrite them and
//! make `/api/save` write a file anywhere the operator can write. `/api` also
//! skipped the Host check `/mcp` gets from rmcp, so a DNS-rebinding page
//! reached it under its own name.
//!
//! Each request below is one a browser would send for such a page. Without a
//! token, only the Studio's own origins pass; with a token, any origin may
//! present it, and none may skip it.

mod common;

use common::HttpServer;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::process::Command;
use std::time::Duration;

const EVIL: &str = "http://evil.example";
const MARKER: &str = "OO-ORIGIN-MARKER";

fn start(dir: &tempfile::TempDir, token: Option<&str>) -> HttpServer {
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "[storage]\nmode = 'memory'\n").unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_open-ontologies"));
    cmd.arg("--data-dir").arg(dir.path());
    cmd.env_remove("OPEN_ONTOLOGIES_TOKEN")
        .env_remove("OPEN_ONTOLOGIES_HTTP_ALLOWED_HOSTS")
        .env_remove("GOVERNANCE_WEBHOOK")
        .env("OPEN_ONTOLOGIES_STORAGE_MODE", "memory")
        .env("NO_PROXY", "127.0.0.1,localhost")
        .env("no_proxy", "127.0.0.1,localhost")
        .env("RUST_LOG", "warn")
        .arg("serve-http")
        .arg("--config")
        .arg(&config);
    if let Some(t) = token {
        cmd.arg("--token").arg(t);
    }
    common::spawn_serve_http(cmd)
}

struct Reply {
    status: u16,
    head: String,
    body: String,
}

impl Reply {
    fn header(&self, name: &str) -> Option<String> {
        self.head.lines().find_map(|l| {
            let (k, v) = l.split_once(':')?;
            k.trim().eq_ignore_ascii_case(name).then(|| v.trim().to_string())
        })
    }
}

/// One HTTP/1.1 request over a plain socket. `headers` are extra header lines.
fn send(addr: SocketAddr, method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> Reply {
    let mut stream = TcpStream::connect(addr).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
    let mut req = format!("{method} {path} HTTP/1.1\r\n");
    if !headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("host")) {
        req.push_str("Host: 127.0.0.1\r\n");
    }
    for (k, v) in headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    req.push_str(&format!("Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()));
    stream.write_all(req.as_bytes()).unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    let (head, body) = response.split_once("\r\n\r\n").expect("an HTTP response");
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .expect("a status code");
    Reply { status, head: head.to_string(), body: body.to_string() }
}

fn json() -> (&'static str, &'static str) {
    ("Content-Type", "application/json")
}

fn insert_marker() -> String {
    serde_json::json!({ "query": format!("INSERT DATA {{ <http://x/s> <http://x/p> \"{MARKER}\" }}") })
        .to_string()
}

fn select_all() -> String {
    serde_json::json!({ "query": "SELECT ?o WHERE { ?s ?p ?o }" }).to_string()
}

#[test]
fn without_a_token_another_site_can_neither_read_nor_write_nor_save() {
    let dir = tempfile::tempdir().unwrap();
    let server = start(&dir, None);
    let addr = server.addr;
    let target = dir.path().join("written_by_a_web_page.ttl");

    // The preflight a browser sends before a JSON POST gets no grant.
    let pre = send(
        addr,
        "OPTIONS",
        "/api/update",
        &[
            ("Origin", EVIL),
            ("Access-Control-Request-Method", "POST"),
            ("Access-Control-Request-Headers", "content-type"),
        ],
        "",
    );
    assert_eq!(
        pre.header("access-control-allow-origin"),
        None,
        "the preflight for {EVIL} was granted:\n{}",
        pre.head
    );

    // And a request that skipped the preflight is refused before it runs.
    for (path, body) in [
        ("/api/update", insert_marker()),
        ("/api/query", select_all()),
        ("/api/stats", String::new()),
        (
            "/api/save",
            serde_json::json!({ "path": target.to_str().unwrap(), "format": "turtle" }).to_string(),
        ),
    ] {
        let method = if path == "/api/stats" { "GET" } else { "POST" };
        let r = send(addr, method, path, &[("Origin", EVIL), json()], &body);
        assert_eq!(r.status, 403, "{method} {path} from {EVIL} answered {}: {}", r.status, r.body);
        assert_eq!(r.header("access-control-allow-origin"), None, "{path} granted {EVIL}");
    }

    // text/plain is a "simple" request: a browser sends it with no preflight,
    // so only the Origin refusal stops the batch from running.
    let batch = format!("save {}\n", target.display());
    let r = send(addr, "POST", "/api/batch", &[("Origin", EVIL), ("Content-Type", "text/plain")], &batch);
    assert_eq!(r.status, 403, "a no-preflight batch from {EVIL} answered {}: {}", r.status, r.body);

    // /mcp is behind the same check.
    let r = send(addr, "POST", "/mcp", &[("Origin", EVIL), json()], "{}");
    assert_eq!(r.status, 403, "/mcp from {EVIL} answered {}", r.status);

    assert!(!target.exists(), "a refused request still wrote {}", target.display());
    let r = send(addr, "POST", "/api/query", &[json()], &select_all());
    assert_eq!(r.status, 200, "a client with no Origin header is refused: {}", r.body);
    assert!(!r.body.contains(MARKER), "a refused update still changed the graph: {}", r.body);
}

#[test]
fn without_a_token_a_rebinding_host_is_refused_on_api() {
    let dir = tempfile::tempdir().unwrap();
    let server = start(&dir, None);
    let r = send(server.addr, "POST", "/api/query", &[("Host", "evil.example"), json()], &select_all());
    assert_eq!(r.status, 403, "/api answered a foreign Host with {}: {}", r.status, r.body);
    let r = send(server.addr, "POST", "/api/query", &[("Host", "localhost:8080"), json()], &select_all());
    assert_eq!(r.status, 200, "/api refused a loopback Host: {}", r.body);
}

#[test]
fn without_a_token_the_studio_and_plain_clients_still_work() {
    let dir = tempfile::tempdir().unwrap();
    let server = start(&dir, None);
    let addr = server.addr;
    for origin in ["tauri://localhost", "http://tauri.localhost", "http://localhost:1420"] {
        let pre = send(
            addr,
            "OPTIONS",
            "/api/update",
            &[
                ("Origin", origin),
                ("Access-Control-Request-Method", "POST"),
                ("Access-Control-Request-Headers", "content-type"),
            ],
            "",
        );
        let grant = pre.header("access-control-allow-origin");
        assert!(
            grant.as_deref() == Some(origin) || grant.as_deref() == Some("*"),
            "the Studio origin {origin} lost its grant:\n{}",
            pre.head
        );
        let r = send(addr, "POST", "/api/update", &[("Origin", origin), json()], &insert_marker());
        assert_eq!(r.status, 200, "the Studio origin {origin} was refused: {}", r.body);
    }
    // CLI and MCP clients send no Origin at all.
    let r = send(addr, "POST", "/api/query", &[json()], &select_all());
    assert_eq!(r.status, 200);
    assert!(r.body.contains(MARKER), "{}", r.body);
}

#[test]
fn with_a_token_any_origin_may_present_it_and_none_may_skip_it() {
    let dir = tempfile::tempdir().unwrap();
    let server = start(&dir, Some("s3cret"));
    let addr = server.addr;
    let r = send(addr, "POST", "/api/query", &[("Origin", EVIL), json()], &select_all());
    assert_eq!(r.status, 401, "a request with no token was let in: {}", r.body);
    let r = send(
        addr,
        "POST",
        "/api/query",
        &[("Origin", EVIL), ("Authorization", "Bearer s3cret"), json()],
        &select_all(),
    );
    assert_eq!(r.status, 200, "the token holder was refused: {}", r.body);
    assert!(
        r.header("access-control-allow-origin").is_some(),
        "a browser client holding the token (the Obsidian plugin) can no longer read the reply"
    );
}
