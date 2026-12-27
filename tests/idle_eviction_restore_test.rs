// SPDX-License-Identifier: MIT

//! After the idle evictor clears the store, every tool call must restore it
//! first, not only the few tools that call `ensure_loaded` themselves.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

struct Session {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    next_id: u64,
}

impl Session {
    fn start(dir: &std::path::Path) -> Self {
        // The compile cache and the eviction snapshot stay inside the test's
        // own directory. The default is the user's home cache, which every
        // test here would share, so one test's snapshot could break another's.
        let config = dir.join("config.toml");
        std::fs::write(
            &config,
            format!(
                "[cache]\ndir = '{}'\nidle_ttl_secs = 1\nevictor_interval_secs = 1\n",
                dir.join("cache").display()
            ),
        )
        .unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_open-ontologies"))
            .args(["--no-connect", "--data-dir"])
            .arg(dir)
            .arg("serve")
            .arg("--config")
            .arg(&config)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        let mut s = Session {
            child,
            stdin,
            stdout,
            next_id: 0,
        };
        s.rpc(
            "initialize",
            serde_json::json!({"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"1"}}),
        );
        writeln!(
            s.stdin,
            r#"{{"jsonrpc":"2.0","method":"notifications/initialized"}}"#
        )
        .unwrap();
        s
    }

    fn rpc(&mut self, method: &str, params: serde_json::Value) -> serde_json::Value {
        self.next_id += 1;
        let msg =
            serde_json::json!({"jsonrpc":"2.0","id":self.next_id,"method":method,"params":params});
        writeln!(self.stdin, "{msg}").unwrap();
        self.stdin.flush().unwrap();
        loop {
            let mut line = String::new();
            assert!(
                self.stdout.read_line(&mut line).unwrap() > 0,
                "server closed stdout"
            );
            let v: serde_json::Value = serde_json::from_str(&line).unwrap();
            if v["id"] == self.next_id {
                return v;
            }
        }
    }

    fn call(&mut self, name: &str, args: serde_json::Value) -> String {
        let r = self.rpc(
            "tools/call",
            serde_json::json!({"name": name, "arguments": args}),
        );
        r["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .to_string()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn count(s: &mut Session) -> String {
    let out = s.call(
        "onto_query",
        serde_json::json!({"query": "SELECT (COUNT(*) AS ?n) WHERE { ?s ?p ?o }"}),
    );
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    v["results"][0]["n"]
        .as_str()
        .unwrap()
        .split('"')
        .nth(1)
        .unwrap()
        .to_string()
}

#[test]
fn inline_load_after_eviction_keeps_restored_store_and_new_triple() {
    let dir = tempfile::tempdir().unwrap();
    let ttl = dir.path().join("tiny.ttl");
    std::fs::write(
        &ttl,
        "@prefix : <http://example.org/evict#> .\n@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n:Espresso rdfs:subClassOf :Coffee .\n:Coffee rdfs:subClassOf :Drink .\n:cup a :Espresso .\n",
    )
    .unwrap();
    let mut s = Session::start(dir.path());
    s.call(
        "onto_load",
        serde_json::json!({"path": ttl.to_str().unwrap()}),
    );
    assert_eq!(count(&mut s), "3");
    std::thread::sleep(std::time::Duration::from_secs(4));
    s.call(
        "onto_load",
        serde_json::json!({"turtle": "@prefix : <http://example.org/evict#> . :tea a :Drink ."}),
    );
    assert_eq!(
        count(&mut s),
        "4",
        "inline triple written after eviction was lost"
    );
}

/// The whole JSON-RPC response of a tool call, after checking it is a tool
/// result. A failure the tool reports is a result with `isError`, never a
/// protocol error that drops the text the client needs.
fn tool(s: &mut Session, name: &str, args: serde_json::Value) -> serde_json::Value {
    let r = s.rpc(
        "tools/call",
        serde_json::json!({"name": name, "arguments": args}),
    );
    assert!(
        r.get("error").is_none(),
        "{name} answered with a protocol error, not a tool result: {r}"
    );
    r
}

fn text(r: &serde_json::Value) -> &str {
    r["result"]["content"][0]["text"].as_str().unwrap()
}

/// Load the three-triple file, wait until the idle evictor has cleared it and
/// return the path of the eviction snapshot it wrote.
fn load_and_idle(s: &mut Session, dir: &std::path::Path) -> std::path::PathBuf {
    let ttl = dir.join("tiny.ttl");
    std::fs::write(
        &ttl,
        "@prefix : <http://example.org/evict#> .\n@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n:Espresso rdfs:subClassOf :Coffee .\n:Coffee rdfs:subClassOf :Drink .\n:cup a :Espresso .\n",
    )
    .unwrap();
    s.call("onto_load", serde_json::json!({"path": ttl.to_str().unwrap()}));
    std::thread::sleep(std::time::Duration::from_secs(4));
    std::fs::read_dir(dir.join("cache"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.to_string_lossy().ends_with(".evicted"))
        .expect("the evictor wrote no snapshot")
}

#[test]
fn cache_status_reports_an_eviction_instead_of_undoing_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Session::start(dir.path());
    load_and_idle(&mut s, dir.path());

    let status: serde_json::Value =
        serde_json::from_str(text(&tool(&mut s, "onto_cache_status", serde_json::json!({}))))
            .unwrap();
    assert_eq!(status["active"]["evicted"], true, "{status}");
    assert_eq!(status["active"]["in_memory_triples"], 0, "{status}");
    let list: serde_json::Value =
        serde_json::from_str(text(&tool(&mut s, "onto_cache_list", serde_json::json!({}))))
            .unwrap();
    assert_eq!(list["entries"][0]["in_memory"], false, "{list}");

    // A tool that reads the store still restores it.
    assert_eq!(count(&mut s), "3");
    let status: serde_json::Value =
        serde_json::from_str(text(&tool(&mut s, "onto_cache_status", serde_json::json!({}))))
            .unwrap();
    assert_eq!(status["active"]["evicted"], false, "{status}");
}

/// After a restore that cannot succeed, a tool that reads the store reports
/// it as a tool error naming the way out, and `recovery` still runs.
fn a_broken_snapshot_leaves_a_way_out(recovery: &str, args: serde_json::Value, after: &str) {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Session::start(dir.path());
    let snapshot = load_and_idle(&mut s, dir.path());
    std::fs::write(&snapshot, "this is not N-Quads <\n").unwrap();

    let r = tool(
        &mut s,
        "onto_query",
        serde_json::json!({"query": "SELECT * WHERE { ?s ?p ?o }"}),
    );
    assert_eq!(r["result"]["isError"], true, "{r}");
    assert!(text(&r).contains(recovery), "the error does not name {recovery}: {r}");

    let r = tool(&mut s, recovery, args);
    assert_ne!(r["result"]["isError"], true, "{recovery} was blocked: {r}");
    assert_eq!(count(&mut s), after, "store after {recovery}");
}

#[test]
fn a_broken_snapshot_does_not_block_clear() {
    a_broken_snapshot_leaves_a_way_out("onto_clear", serde_json::json!({}), "0");
}

#[test]
fn a_broken_snapshot_does_not_block_unload() {
    a_broken_snapshot_leaves_a_way_out("onto_unload", serde_json::json!({}), "0");
}

#[test]
fn a_broken_snapshot_does_not_block_cache_remove() {
    a_broken_snapshot_leaves_a_way_out("onto_cache_remove", serde_json::json!({"name": "tiny"}), "0");
}

#[test]
fn a_broken_snapshot_does_not_block_recompile() {
    a_broken_snapshot_leaves_a_way_out("onto_recompile", serde_json::json!({}), "3");
}
