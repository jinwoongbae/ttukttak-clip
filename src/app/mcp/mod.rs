//! An MCP (Model Context Protocol) server on stdin/stdout: `ttukttak-doc --mcp`.
//!
//! AI assistants edit videos with it: one project is open for the life of
//! the process, edits go in as steps (see `ops`), frames come back as
//! pictures to look at, and the finished video is exported to mp4.
//!
//! Messages are JSON-RPC 2.0, one per line.

mod tools;

use serde_json::{Value, json};
use std::io::{BufRead, Write};

/// Versions of the protocol this server speaks, newest first.
const VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str = "뚝딱클립(무료 멀티트랙 영상 편집기)으로 영상을 편집하는 서버입니다. \
프로젝트 하나가 열려 있습니다. new_project나 open_project로 시작해 edit에 편집 단계(파일 넣기, 자르기, 글자, 장면 전환, 움직임…)를 \
주고, project_info로 클립 번호와 시간을 확인하며, render_frames로 장면을 그림으로 봅니다. \
잘못 고쳤으면 undo. 다 되면 save_project(.ttv)와 export_video(.mp4)로 저장합니다. 파일 경로는 절대 경로로 주세요.";

pub fn serve() -> Result<(), String> {
    let mut server = tools::Server::new();
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(Value::Array(batch)) => {
                let r: Vec<Value> = batch.iter().filter_map(|m| handle(&mut server, m)).collect();
                (!r.is_empty()).then_some(Value::Array(r))
            }
            Ok(m) => handle(&mut server, &m),
            Err(e) => Some(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": format!("JSON이 아닙니다: {e}")}})),
        };
        if let Some(r) = reply {
            writeln!(out, "{r}").map_err(|e| e.to_string())?;
            out.flush().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// The answer to one message; none for a notification.
fn handle(server: &mut tools::Server, msg: &Value) -> Option<Value> {
    let id = msg.get("id")?.clone();
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    let result = match method {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or(VERSIONS[0]);
            let version = VERSIONS.iter().find(|v| **v == asked).copied().unwrap_or(VERSIONS[0]);
            Ok(json!({
                "protocolVersion": version,
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "ttukttak-clip", "title": "뚝딱클립", "version": env!("CARGO_PKG_VERSION")},
                "instructions": INSTRUCTIONS,
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": tools::list()})),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            match server.call(name, &args) {
                Some(r) => Ok(r),
                None => Err((-32602, format!("알 수 없는 도구: {name}"))),
            }
        }
        _ => Err((-32601, format!("지원하지 않는 메서드: {method}"))),
    };
    Some(match result {
        Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
        Err((code, message)) => json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}),
    })
}

/// Standard base64, for pictures.
fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            if k <= c.len() {
                s.push(T[(n >> (18 - 6 * k) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

#[cfg(test)]
mod tests;
