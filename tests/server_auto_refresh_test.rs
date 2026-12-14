// SPDX-License-Identifier: MIT

use open_ontologies::config::CacheConfig;
use open_ontologies::graph::GraphStore;
use open_ontologies::server::OpenOntologiesServer;
use open_ontologies::state::StateDb;
use rmcp::ServiceExt;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream};

const ORIGINAL: &str = "<urn:Book> a <http://www.w3.org/2002/07/owl#Class> .\n";
const CHANGED: &str = "<urn:NewBookEdition> a <http://www.w3.org/2002/07/owl#Class> .\n";

async fn send(client: &mut BufReader<DuplexStream>, message: Value) {
    client
        .write_all(format!("{message}\n").as_bytes())
        .await
        .unwrap();
    client.flush().await.unwrap();
}

async fn call(client: &mut BufReader<DuplexStream>, id: u32, name: &str, args: Value) -> Value {
    send(
        client,
        json!({
            "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": {"name": name, "arguments": args},
        }),
    )
    .await;
    loop {
        let mut line = String::new();
        let size = tokio::time::timeout(Duration::from_secs(10), client.read_line(&mut line))
            .await
            .expect("MCP response timeout")
            .unwrap();
        assert!(size > 0, "MCP output closed");
        let response: Value = serde_json::from_str(&line).unwrap();
        if response["id"] == id {
            assert!(response.get("error").is_none(), "{response}");
            let report: Value =
                serde_json::from_str(response["result"]["content"][0]["text"].as_str().unwrap())
                    .unwrap();
            assert!(report.get("error").is_none(), "{report}");
            return report;
        }
    }
}

#[tokio::test]
async fn file_loads_inherit_and_can_override_the_server_refresh_default() {
    for (server_default, per_load, expected) in [
        (true, None, "<urn:NewBookEdition>"),
        (true, Some(false), "<urn:Book>"),
        (false, Some(true), "<urn:NewBookEdition>"),
        (false, None, "<urn:Book>"),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let server = OpenOntologiesServer::new_with_repo_options(
            StateDb::open(&tmp.path().join("state.db")).unwrap(),
            Arc::new(GraphStore::new()),
            None,
            Default::default(),
            CacheConfig {
                dir: tmp.path().join("cache").to_string_lossy().into_owned(),
                auto_refresh: server_default,
                ..Default::default()
            },
            Default::default(),
            vec![tmp.path().canonicalize().unwrap()],
        );
        let (client, pipe) = tokio::io::duplex(64 * 1024);
        let mut client = BufReader::new(client);
        send(
            &mut client,
            json!({
                "jsonrpc": "2.0", "id": 1, "method": "initialize",
                "params": {"protocolVersion": "2025-06-18", "capabilities": {},
                    "clientInfo": {"name": "auto-refresh-test", "version": "1"}},
            }),
        )
        .await;
        send(
            &mut client,
            json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        )
        .await;
        let service = server.serve(pipe).await.unwrap();

        let path = tmp.path().join("books.ttl");
        for (index, (tool, mut args)) in [
            ("onto_load", json!({"path": path})),
            ("onto_repo_load", json!({"name": "books"})),
        ]
        .into_iter()
        .enumerate()
        {
            std::fs::write(&path, ORIGINAL).unwrap();
            if let Some(setting) = per_load {
                args["auto_refresh"] = json!(setting);
            }
            let id = 2 + 2 * index as u32;
            let loaded = call(&mut client, id, tool, args).await;
            assert_eq!(loaded["ok"], true, "{loaded}");
            std::fs::write(&path, CHANGED).unwrap();
            let report = call(&mut client, id + 1, "onto_query", json!({
                "query": "SELECT ?class WHERE { ?class a <http://www.w3.org/2002/07/owl#Class> }"
            })).await;
            assert_eq!(report["results"], json!([{"class": expected}]), "{tool}");
        }
        service.cancel().await.unwrap();
    }
}
