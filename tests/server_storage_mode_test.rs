// SPDX-License-Identifier: MIT

mod common;

use std::io::Write;
use std::process::{Command, Stdio};

const MCP_HANDSHAKE: &str = concat!(
    r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"storage-mode-test","version":"1"}}}"#,
    "\n",
    r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
    "\n"
);

fn server_command(dir: &tempfile::TempDir, transport: &str, mode: Option<&str>) -> Command {
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "[storage]\nmode = 'memory'\n").unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_open-ontologies"));
    command
        .args(["--no-connect", "--data-dir"])
        .arg(dir.path())
        .env("OPEN_ONTOLOGIES_STORAGE_MODE", "persistent")
        .arg(transport)
        .arg("--config")
        .arg(config);
    if let Some(mode) = mode {
        command.args(["--storage-mode", mode]);
    }
    command
}

#[test]
fn stdio_honors_storage_flag_before_environment() {
    for (mode, persistent) in [(Some("memory"), false), (None, true)] {
        let dir = tempfile::tempdir().unwrap();
        let mut child = server_command(&dir, "serve", mode)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(MCP_HANDSHAKE.as_bytes())
            .unwrap();
        let result = child.wait_with_output().unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(dir.path().join("triplestore").exists(), persistent);
    }
}

#[test]
fn http_honors_storage_flag_before_environment() {
    for (mode, persistent) in [(Some("memory"), false), (None, true)] {
        let dir = tempfile::tempdir().unwrap();
        let _server = common::spawn_serve_http(server_command(&dir, "serve-http", mode));
        assert_eq!(dir.path().join("triplestore").exists(), persistent);
    }
}
