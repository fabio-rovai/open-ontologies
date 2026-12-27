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
        let config = dir.join("config.toml");
        std::fs::write(
            &config,
            "[cache]\nidle_ttl_secs = 1\nevictor_interval_secs = 1\n",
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
