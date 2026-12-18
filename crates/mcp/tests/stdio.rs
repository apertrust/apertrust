// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <http://www.gnu.org/licenses/>.

//! The binary over stdio, as an MCP client launches it, each run on a user data folder of
//! the test's own: refused without `--headless` and on a folder another run holds; and,
//! with a GPU adapter (a software one counts), one `tools/list` and one `tools/call`.

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use apertrust_base::folders::instance::{LOCK, Lock, try_lock};
use serde_json::{Value, json};

fn mcp(user_data: &std::path::Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_apertrust-mcp"));
    command
        .arg("--user-data-dir")
        .arg(user_data)
        .env_remove("APERTRUST_USER_DATA_DIR")
        .env_remove("APERTRUST_CACHE_DIR");
    command
}

/// Without `--headless` it says so and exits with a usage error, 2.
#[test]
fn without_headless_it_says_so() {
    let folder = tempfile::tempdir().unwrap();
    let out = mcp(folder.path()).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("--headless"), "{stderr}");
    assert!(out.stdout.is_empty());
}

/// A run on a folder whose lock another holds is refused, naming the folder.
#[test]
fn a_folder_held_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let canonical = std::fs::canonicalize(folder.path()).unwrap();
    let Lock::Taken(_held) = try_lock(&canonical.join(LOCK)) else {
        panic!("the lock taken");
    };
    let out = mcp(folder.path()).arg("--headless").output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains(&canonical.display().to_string()),
        "{stderr}"
    );
    assert!(out.stdout.is_empty());
}

/// The client's side: one JSON-RPC message a line each way.
struct Client {
    child: std::process::Child,
    lines: std::io::Lines<BufReader<std::process::ChildStdout>>,
}

impl Client {
    fn send(&mut self, message: &Value) {
        let stdin = self.child.stdin.as_mut().unwrap();
        writeln!(stdin, "{message}").unwrap();
        stdin.flush().unwrap();
    }

    /// The answer to the request `id`, or none where the binary ended first.
    fn answer(&mut self, id: u64) -> Option<Value> {
        for line in self.lines.by_ref() {
            let message: Value = serde_json::from_str(&line.unwrap()).expect("stdout is JSON-RPC");
            if message["id"] == id {
                return Some(message);
            }
        }
        None
    }
}

/// `initialize`, then `tools/list` at view lists the four reading MCP tools, and
/// `tools/call` of `open_photo` on a file that is no raw is an error result in words; the
/// rest of stdout is JSON-RPC alone.
#[test]
fn tools_list_and_a_tools_call_over_stdio() {
    // The session needs a GPU adapter; a software one counts.
    let options = apertrust_engine::gpu::GpuOptions::default();
    if pollster::block_on(apertrust_engine::gpu::GpuContext::new(&options)).is_err() {
        eprintln!("no GPU adapter: a session needs one");
        return;
    }
    let folder = tempfile::tempdir().unwrap();
    let not_raw = folder.path().join("notes.CR2");
    std::fs::write(&not_raw, b"not a raw").unwrap();
    let mut child = mcp(&folder.path().join("data"))
        .arg("--headless")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let mut client = Client {
        child,
        lines: BufReader::new(stdout).lines(),
    };
    client.send(&json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": { "name": "test", "version": "1" }
        }
    }));
    let Some(initialized) = client.answer(1) else {
        let out = client.child.wait_with_output().unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        panic!("ended with {} before answering: {stderr}", out.status);
    };
    assert_eq!(initialized["result"]["serverInfo"]["name"], "apertrust-mcp");
    client.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
    client.send(&json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }));
    let listed = client.answer(2).unwrap();
    let names: Vec<&str> = (listed["result"]["tools"].as_array().unwrap().iter())
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["list_tools", "open_photo", "get_state", "render"]);
    client.send(&json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "tools/call",
        "params": { "name": "open_photo", "arguments": { "path": not_raw } }
    }));
    let called = client.answer(3).unwrap();
    assert_eq!(called["result"]["isError"], true, "{called}");
    let words = called["result"]["content"][0]["text"].as_str().unwrap();
    assert!(words.starts_with("Apertrust could not open"), "{words}");
    drop(client.child.stdin.take());
    let status = client.child.wait().unwrap();
    assert!(status.success(), "{status}");
}
