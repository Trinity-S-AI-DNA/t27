use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU32, Ordering};

use anyhow::Result;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use uuid::Uuid;

// M1 gateway law: generated .t27 (V2); this adapter frames only.
#[path = "../../../gen/rust/tri/gateway_policy.rs"]
mod gateway_policy;
#[path = "../../../gen/rust/tri/gateway_log_contract.rs"]
mod gateway_log_contract;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ActiveSkill {
    skill_id: String,
    session_id: String,
    issue_id: String,
    description: String,
    started_at: String,
    started_by: String,
    status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CellEntry {
    cell_id: String,
    skill_id: String,
    created_at: String,
    steps: Vec<CheckpointStep>,
    seal: Option<CellSeal>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CheckpointStep {
    step: String,
    timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CellSeal {
    hash: String,
    sealed_at: String,
    step_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct AkashicEvent {
    ts: String,
    event: String,
    agent_id: String,
    trace_id: String,
    task_id: Option<String>,
    spec_path: Option<String>,
    result: String,
    error: Option<String>,
    metadata: Value,
}

fn gateway_observation_call(name: &str, args: &Value, root: &Path) -> Result<Value> {
    static WINDOW: AtomicU32 = AtomicU32::new(0);
    static DENIED: AtomicU32 = AtomicU32::new(0);
    // The generated law takes &'static str; interning here is framing only.
    let name: &'static str = Box::leak(name.to_string().into_boxed_str());
    let h2: String = args.get("host").and_then(|v| v.as_str()).unwrap_or_default().to_string();
    let host: &'static str = Box::leak(h2.into_boxed_str());
    let port = args.get("port").and_then(|v| v.as_u64()).unwrap_or(0) as u16;
    let scope: &'static str = Box::leak(format!("{}:{}", host, port).into_boxed_str());
    let count = WINDOW.fetch_add(1, Ordering::Relaxed) + 1;
    let idx = gateway_policy::tool_index(name, name.len());
    let d = gateway_policy::gateway_gate(gateway_policy::MCP_CALL, idx, host, host.len(), port, count);
    if d != gateway_policy::ALLOW { DENIED.fetch_add(1, Ordering::Relaxed); }
    let h = gateway_policy::request_hash(name, name.len());
    // Audit sink (host plumbing): one law-encoded line per call, appended to
    // the gateway's OWN audit log under .trinity/ -- no arbitrary file access.
    let mut abuf = [0u8; 256];
    let an = gateway_policy::audit_encode(&mut abuf, 256,
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|x| x.as_secs()).unwrap_or(0),
        "dsh-session", 11, name, name.len(), scope, scope.len(),
        d, if d == gateway_policy::DENY_RATE { 2 } else { 0 }, h);
    let log_path = root.join(".trinity/gateway-audit.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&log_path) {
        let _ = std::io::Write::write_all(&mut f, &abuf[..an]);
    }
    let mut buf = [0u8; 128];
    let n = gateway_policy::response_decision(&mut buf, 128, d,
        if d == gateway_policy::DENY_RATE { 2 } else { 0 }, h);
    let decision = String::from_utf8_lossy(&buf[..n]).to_string();
    if d != gateway_policy::ALLOW {
        anyhow::bail!("gateway policy denied: {}", decision);
    }
    // V7 read-only observation: only cdp.observe contacts a live endpoint, and
    // only GET /json/list -- no input events, no navigation, no storage reads.
    if name == "cdp.observe" {
        return cdp_observe_live(host, port, &decision);
    }
    // V12 introspection tools (all read-only, law-gated).
    if idx == 3 {
        return Ok(serde_json::json!({"tool": name,
            "requests": count, "denied": DENIED.load(Ordering::Relaxed),
            "decision": serde_json::from_str::<Value>(&decision)?}));
    }
    if idx == 4 {
        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
        let ok = std::net::TcpStream::connect_timeout(&addr,
            std::time::Duration::from_millis(800)).is_ok();
        return Ok(serde_json::json!({"tool": name, "reachable": ok,
            "host": host, "port": port}));
    }
    if idx == 5 || idx == 9 {
        // E2: local ingestion through the generated log-contract law.
        // E3 (T27_LOG_OBSERVABILITY_V1): host=="vps" ingests the VPS
        // journal via EXACTLY ONE allowlisted read-only journalctl command
        // over the existing ssh alias -- no shell, no writes; every MESSAGE
        // passes the law's mandatory redaction; malformed lines are dropped.
        let log_path = root.join(".trinity/gateway-audit.log");
        if host == "vps" {
            let data = vps_journal_bytes();
            let events = vps_events(&data, if idx == 5 { 20 } else { 10 });
            return Ok(serde_json::json!({"tool": name, "host": "vps",
                "events": events, "count": events.len(),
                "decision": serde_json::from_str::<Value>(&decision)?}));
        }
        let data = std::fs::read(&log_path).unwrap_or_default();
        let events = audit_events(&data, if idx == 5 { 20 } else { 10 }, idx == 9);
        return Ok(serde_json::json!({"tool": name, "host": "local",
            "events": events, "count": events.len(),
            "decision": serde_json::from_str::<Value>(&decision)?}));
    }
    let mut ob = [0u8; 256];
    let on = gateway_policy::observation_response(idx, &mut ob, 256);
    Ok(serde_json::json!({"tool": name,
        "observation": serde_json::from_str::<Value>(std::str::from_utf8(&ob[..on])?)?,
        "decision": serde_json::from_str::<Value>(&decision)?}))
}

// V7: one read-only HTTP/1.0 GET of the CDP target list. Anything beyond the
// law's OBSERVABLE outputs (url, title, a DOM type summary) is never fetched.
fn cdp_observe_live(host: &str, port: u16, decision: &str) -> Result<Value> {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    let envelope = |connected: bool, extra: Value| -> Result<Value> {
        Ok(serde_json::json!({
            "tool": "cdp.observe",
            "policy_version": gateway_policy::POLICY_VERSION,
            "connected": connected,
            "outputs": ["url", "title", "domSummary"],
            "actions": "none: navigation, click, input, form submit and credential or storage export are DENY rows in policy.t27",
            "decision": serde_json::from_str::<Value>(decision)?,
            "observed": extra,
        }))
    };
    let ok = (|| -> anyhow::Result<Value> {
        let mut s = TcpStream::connect((host, port))?;
        s.set_read_timeout(Some(std::time::Duration::from_secs(3)))?;
        s.write_all(format!("GET /json/list HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\n\r\n").as_bytes())?;
        let mut raw = String::new();
        // Chrome keeps the socket alive past Connection: close; the timeout
        // bounds the read once the full body is in.
        let _ = s.read_to_string(&mut raw);
        let body = raw.split("\r\n\r\n").nth(1).unwrap_or_default();
        let pages: Vec<Value> = serde_json::from_str::<Vec<Value>>(body)
            .unwrap_or_default()
            .iter()
            .filter(|t| t["type"] == "page")
            .map(|t| serde_json::json!({"url": t["url"], "title": t["title"],
                "domSummary": {"targetType": t["type"]}}))
            .collect();
        envelope(true, serde_json::json!({"pages": pages, "count": pages.len()}))
    })()
    .or_else(|e| envelope(false, serde_json::json!({"error": e.to_string()})))?;
    Ok(ok)
}

/// E3 (T27_LOG_OBSERVABILITY_V1): read-only VPS journal ingestion. The
/// spawned command is a PINNED constant -- read-only journalctl over the
/// existing ssh alias, no shell interpretation, no writes, bounded -n 60.
/// Output: one JSON object per line (journald --output=json).
fn vps_journal_bytes() -> Vec<u8> {
    const VPS_SSH_ALIAS: &str = "givel-vps";
    const VPS_JOURNALCTL_ARGS: [&str; 7] = ["journalctl", "--output=json", "-n", "60",
        "--unit=dsh.service", "--unit=dsh-ladder.service", "--unit=caddy"];
    let out = std::process::Command::new("ssh").arg(VPS_SSH_ALIAS)
        .args(VPS_JOURNALCTL_ARGS).output();
    match out {
        Ok(o) if o.status.success() => o.stdout,
        _ => Vec::new(),
    }
}

/// Map one journald JSON line to a law event: ts (micros->secs), unit->source
/// mapping, PRIORITY->level, MESSAGE redacted by the law. Host label "vps".
fn vps_line_to_event(line: &[u8], out: &mut [u8], cap: usize) -> usize {
    let v: Value = match serde_json::from_slice(line) { Ok(v) => v, Err(_) => return 0 };
    let unit = v.get("_SYSTEMD_UNIT").and_then(|x| x.as_str()).unwrap_or_default().as_bytes().to_vec();
    let unit_str = String::from_utf8_lossy(&unit).to_string();
    let source: &'static str = if unit_str.contains("ladder") { "dsh-ladder" }
        else if unit_str.contains("caddy") { "caddy" }
        else { "dsh-web" };
    let prio = v.get("PRIORITY").and_then(|x| x.as_str())
        .and_then(|p| p.parse::<u8>().ok()).unwrap_or(6);
    let level = if prio <= 2 { 3u8 } else if prio <= 4 { 2 } else { 1 };
    let msg = v.get("MESSAGE").and_then(|x| x.as_str()).unwrap_or_default()
        .replace('\\', "'").replace('"', "'")
        .replace('\n', " ").replace('\r', " ").replace('\t', " ");
    let ts_us = v.get("__REALTIME_TIMESTAMP").and_then(|x| x.as_str())
        .and_then(|t| t.parse::<u64>().ok()).unwrap_or(0) / 1_000_000;
    let mut rbuf = [0u8; 4096];
    let msg_bytes = msg.as_bytes();
    let rn = gateway_log_contract::redact_line(msg_bytes, msg.len(), &mut rbuf, 4096);
    let mut w = 0usize;
    w = gateway_log_contract::emit_tag(out, cap, w, "{\"timestamp\":", 13);
    w = gateway_log_contract::put_u64(out, cap, w, ts_us);
    w = gateway_log_contract::emit_tag(out, cap, w, ",\"host\":\"vps\",\"source\":\"", 24);
    w = gateway_log_contract::emit_tag(out, cap, w, source, source.len());
    w = gateway_log_contract::emit_tag(out, cap, w, "\",\"component\":\"", 15);
    w = gateway_log_contract::put_span(out, cap, w, &unit, 0, unit.len());
    w = gateway_log_contract::emit_tag(out, cap, w, "\",\"level\":", 10);
    w = gateway_log_contract::put_u64(out, cap, w, level as u64);
    w = gateway_log_contract::emit_tag(out, cap, w, ",\"message\":\"", 12);
    w = gateway_log_contract::put_span(out, cap, w, &rbuf[..rn], 0, rn);
    gateway_log_contract::emit_tag(out, cap, w, "\"}", 2)
}

/// E3: parse journald JSON lines (bounded count) into law events.
fn vps_events(raw: &[u8], max_lines: usize) -> Vec<Value> {
    let mut events = Vec::new();
    for line in raw.split(|b: &u8| *b == b'\n') {
        if line.is_empty() { continue; }
        if events.len() >= max_lines { break; }
        let mut ebuf = [0u8; 8192];
        let en = vps_line_to_event(line, &mut ebuf, 2048);
        if en > 0 {
            events.push(Value::String(String::from_utf8_lossy(&ebuf[..en]).to_string()));
        }
    }
    events
}

/// EPIC 2: turn raw audit bytes into redacted schema events via the
/// generated log-contract law. max_lines bounds the result; head selects
/// the FIRST max_lines (logs.head) instead of the LAST (policy.audit).
fn audit_events(data: &[u8], max_lines: usize, head: bool) -> Vec<Value> {
    let lines: Vec<&[u8]> = data.split(|b: &u8| *b == b'\n')
        .filter(|l: &&[u8]| !l.is_empty())
        .collect();
    let start = if head { 0 } else { lines.len().saturating_sub(max_lines) };
    let end = if head { max_lines.min(lines.len()) } else { lines.len() };
    let mut events = Vec::new();
    for line in &lines[start..end] {
        let mut rbuf = [0u8; 1024];
        let rn = gateway_log_contract::redact_line(line, line.len(), &mut rbuf, 1024);
        let mut ebuf = [0u8; 1024];
        let en = gateway_log_contract::audit_line_to_event(&rbuf[..rn], rn, &mut ebuf, 1024);
        if en > 0 {
            events.push(Value::String(String::from_utf8_lossy(&ebuf[..en]).to_string()));
        }
    }
    events
}

fn find_repo_root() -> Option<PathBuf> {
    let cwd = std::env::current_dir().ok()?;
    let mut dir = cwd.as_path();
    for _ in 0..8 {
        if dir.join(".trinity").is_dir() {
            return Some(dir.to_path_buf());
        }
        if dir.join("specs").is_dir() && dir.join(".git").exists() {
            return Some(dir.to_path_buf());
        }
        dir = dir.parent()?;
    }
    None
}

fn trinity_path(root: &Path, segments: &[&str]) -> PathBuf {
    let mut p = root.join(".trinity");
    for s in segments {
        p = p.join(s);
    }
    p
}

fn read_json_file(path: &Path) -> Option<Value> {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
}

fn write_json_file(path: &Path, value: &Value) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let formatted = serde_json::to_string_pretty(value)?;
    fs::write(path, formatted)?;
    Ok(())
}

fn append_akashic(root: &Path, event: &AkashicEvent) -> Result<()> {
    let path = trinity_path(root, &["events", "akashic-log.jsonl"]);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)?;
    let line = serde_json::to_string(event)?;
    writeln!(file, "{}", line)?;
    Ok(())
}

fn make_akashic_event(event_type: &str, result: &str, metadata: Value) -> AkashicEvent {
    AkashicEvent {
        ts: Utc::now().to_rfc3339(),
        event: event_type.to_string(),
        agent_id: "tri-mcp".to_string(),
        trace_id: Uuid::new_v4().to_string(),
        task_id: None,
        spec_path: None,
        result: result.to_string(),
        error: None,
        metadata,
    }
}

fn tool_result_text(text: &str) -> Value {
    serde_json::json!({
        "content": [{"type": "text", "text": text}],
        "isError": false
    })
}

fn tool_error_text(text: &str) -> Value {
    serde_json::json!({
        "content": [{"type": "text", "text": text}],
        "isError": true
    })
}

fn handle_initialize() -> Result<Value> {
    Ok(serde_json::json!({
        "protocolVersion": "2024-11-05",
        "capabilities": {
            "tools": { "listChanged": false }
        },
        "serverInfo": {
            "name": "tri-mcp",
            "version": "0.1.0"
        }
    }))
}

fn build_tools_list() -> Vec<Value> {
    vec![
        serde_json::json!({
            "name": "tri_status",
            "description": "Returns PHI LOOP status including active skill, cell, issue binding, and uncommitted changes.",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "required": []
            }
        }),
        serde_json::json!({
            "name": "tri_skill_begin",
            "description": "Begins a new PHI LOOP skill session bound to an issue.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "issue": {
                        "type": "integer",
                        "description": "Issue number to bind the skill to"
                    },
                    "description": {
                        "type": "string",
                        "description": "Human-readable description of the skill session"
                    }
                },
                "required": ["issue", "description"]
            }
        }),
        serde_json::json!({
            "name": "tri_skill_end",
            "description": "Ends the active PHI LOOP skill session.",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "required": []
            }
        }),
        serde_json::json!({
            "name": "tri_cell_checkpoint",
            "description": "Records a checkpoint step in the active cell.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "step": {
                        "type": "string",
                        "description": "Description of the checkpoint step"
                    }
                },
                "required": ["step"]
            }
        }),
        serde_json::json!({
            "name": "tri_cell_seal",
            "description": "Seals the active cell by computing a SHA-256 hash of its checkpoint history.",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "required": []
            }
        }),
        serde_json::json!({
            "name": "tri_gen",
            "description": "Generates backends from a .t27 spec file using t27c.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "spec_path": {
                        "type": "string",
                        "description": "Path to the .t27 spec file"
                    }
                },
                "required": ["spec_path"]
            }
        }),
        serde_json::json!({
            "name": "tri_test",
            "description": "Runs tests for a .t27 spec file using t27c.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "spec_path": {
                        "type": "string",
                        "description": "Path to the .t27 spec file"
                    }
                },
                "required": ["spec_path"]
            }
        }),
        serde_json::json!({
            "name": "tri_verdict",
            "description": "Checks for toxic regressions by analyzing swarm health metrics.",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "required": []
            }
        }),
        serde_json::json!({
            "name": "tri_experience_save",
            "description": "Saves an experience episode to the akashic log.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "episode_type": {
                        "type": "string",
                        "description": "Type of experience episode (e.g. success, failure, learning)"
                    },
                    "summary": {
                        "type": "string",
                        "description": "Summary of the experience"
                    },
                    "ring": {
                        "type": "integer",
                        "description": "Ring number associated with this experience"
                    }
                },
                "required": ["episode_type", "summary"]
            }
        }),
        serde_json::json!({
            "name": "tri_health",
            "description": "Returns queen and swarm health status from .trinity state.",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "required": []
            }
        }),
        serde_json::json!({"name": "gateway.status", "description": "Gateway policy version and counters (observation-only).", "inputSchema": {"type": "object", "properties": {"host": {"type": "string"}, "port": {"type": "integer"}}, "required": []}}),
        serde_json::json!({"name": "dsh.status", "description": "DSH health read via loopback 127.0.0.1:3081 only; V1 makes no live connection.", "inputSchema": {"type": "object", "properties": {"host": {"type": "string"}, "port": {"type": "integer"}}, "required": []}}),
        serde_json::json!({"name": "cdp.observe", "description": "CDP observation on loopback 127.0.0.1:9222..9332 only; observe-only.", "inputSchema": {"type": "object", "properties": {"host": {"type": "string"}, "port": {"type": "integer"}}, "required": []}}),
        serde_json::json!({"name": "gateway.metrics", "description": "Gateway call counters: requests served, denials (read-only).", "inputSchema": {"type": "object", "properties": {"host": {"type": "string"}, "port": {"type": "integer"}}, "required": []}}),
        serde_json::json!({"name": "gateway.health", "description": "Loopback TCP reachability probe of the requested endpoint (read-only).", "inputSchema": {"type": "object", "properties": {"host": {"type": "string"}, "port": {"type": "integer"}}, "required": []}}),
        serde_json::json!({"name": "gateway.policy.audit", "description": "Tail of the gateway audit log (law-encoded lines, hashes only).", "inputSchema": {"type": "object", "properties": {"host": {"type": "string"}, "port": {"type": "integer"}}, "required": []}}),
        serde_json::json!({"name": "gateway.config.get", "description": "Effective gateway policy summary (version, tools, routes; no secrets).", "inputSchema": {"type": "object", "properties": {"host": {"type": "string"}, "port": {"type": "integer"}}, "required": []}}),
        serde_json::json!({"name": "gateway.routes.list", "description": "Configured loopback routes: DSH 3081, CDP 9222..9332 (read-only).", "inputSchema": {"type": "object", "properties": {"host": {"type": "string"}, "port": {"type": "integer"}}, "required": []}}),
        serde_json::json!({"name": "gateway.version", "description": "Gateway policy version and tool count (read-only).", "inputSchema": {"type": "object", "properties": {"host": {"type": "string"}, "port": {"type": "integer"}}, "required": []}}),
        serde_json::json!({"name": "gateway.logs.head", "description": "Head of the gateway audit log (same source as policy.audit).", "inputSchema": {"type": "object", "properties": {"host": {"type": "string"}, "port": {"type": "integer"}}, "required": []}}),
    ]
}

// JSON-RPC error code for an adapter error: -32601 for the unknown
// method/tool family (owner-approved 2026-11-11), -32603 otherwise.
fn jsonrpc_error_code(msg: &str) -> i32 {
    if msg.starts_with("Unknown") {
        -32601
    } else {
        -32603
    }
}

fn handle_tools_list() -> Result<Value> {
    // D1 (owner-approved 2026-11-11): expose only the three observation-only
    // gateway tools; legacy tri_* handlers stay transport-only, unlisted.
    let gw = ["gateway.status", "dsh.status", "cdp.observe", "gateway.metrics",
        "gateway.health", "gateway.policy.audit", "gateway.config.get",
        "gateway.routes.list", "gateway.version", "gateway.logs.head"];
    let tools: Vec<Value> = build_tools_list()
        .into_iter()
        .filter(|t| t.get("name").and_then(|n| n.as_str())
            .map_or(false, |n| gw.contains(&n)))
        .collect();
    Ok(serde_json::json!({
        "tools": tools
    }))
}

fn handle_tools_call(request: Value, root: &Path) -> Result<Value> {
    let params = request
        .get("params")
        .cloned()
        .unwrap_or(serde_json::json!({}));
    let name = params.get("name").and_then(|n| n.as_str()).unwrap_or_default();
    let arguments = params
        .get("arguments")
        .cloned()
        .unwrap_or(serde_json::json!({}));

    let result = match name {
        "tri_status" => cmd_status(root),
        "tri_skill_begin" => cmd_skill_begin(root, &arguments),
        "tri_skill_end" => cmd_skill_end(root),
        "tri_cell_checkpoint" => cmd_cell_checkpoint(root, &arguments),
        "tri_cell_seal" => cmd_cell_seal(root),
        "tri_gen" => cmd_gen(root, &arguments),
        "tri_test" => cmd_test(root, &arguments),
        "tri_verdict" => cmd_verdict(root),
        "tri_experience_save" => cmd_experience_save(root, &arguments),
        "tri_health" => cmd_health(root),
        n if n == "gateway.status" || n == "dsh.status" || n == "cdp.observe"
            || n == "gateway.metrics" || n == "gateway.health"
            || n == "gateway.policy.audit" || n == "gateway.config.get"
            || n == "gateway.routes.list" || n == "gateway.version"
            || n == "gateway.logs.head" => {
            gateway_observation_call(n, &arguments, root)
        }
        _ => Err(anyhow::anyhow!("Unknown tool: {}", name)),
    };

    match result {
        Ok(v) => Ok(v),
        // D2 (owner-approved 2026-11-11): unknown tool surfaces as a JSON-RPC
        // -32601 error, not a text result; other failures stay text results.
        Err(e) if jsonrpc_error_code(&e.to_string()) == -32601 => Err(e),
        Err(e) => Ok(tool_error_text(&e.to_string())),
    }
}

fn read_active_skill(root: &Path) -> Option<ActiveSkill> {
    let path = trinity_path(root, &["state", "active-skill.json"]);
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

fn write_active_skill(root: &Path, skill: &ActiveSkill) -> Result<()> {
    let path = trinity_path(root, &["state", "active-skill.json"]);
    write_json_file(&path, &serde_json::to_value(skill)?)
}

fn read_cells_registry(root: &Path) -> Vec<CellEntry> {
    let path = trinity_path(root, &["cells", "registry.json"]);
    let raw = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

fn write_cells_registry(root: &Path, cells: &[CellEntry]) -> Result<()> {
    let path = trinity_path(root, &["cells", "registry.json"]);
    write_json_file(&path, &serde_json::to_value(cells)?)
}

fn find_active_cell(cells: &[CellEntry], skill_id: &str) -> Option<usize> {
    cells
        .iter()
        .position(|c| c.skill_id == skill_id && c.seal.is_none())
}

fn git_status_short(root: &Path) -> String {
    let output = Command::new("git")
        .args(["status", "--short"])
        .current_dir(root)
        .output();
    match output {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        _ => "unable to read git status".to_string(),
    }
}

fn cmd_status(root: &Path) -> Result<Value> {
    let skill = read_active_skill(root);
    let cells = read_cells_registry(root);
    let git = git_status_short(root);

    let active_cell = skill.as_ref().and_then(|s| {
        let idx = find_active_cell(&cells, &s.skill_id)?;
        Some(&cells[idx])
    });

    let issue_binding = read_json_file(&trinity_path(root, &["state", "issue-binding.json"]));

    let mut status = serde_json::json!({
        "active_skill": skill,
        "active_cell": active_cell.map(|c| serde_json::json!({
            "cell_id": c.cell_id,
            "step_count": c.steps.len(),
            "sealed": c.seal.is_some()
        })),
        "issue_binding": issue_binding,
        "uncommitted_changes": if git.is_empty() { "none" } else { &git },
    });

    let mut text_parts = Vec::new();
    text_parts.push("=== PHI LOOP Status ===".to_string());

    if let Some(ref s) = skill {
        text_parts.push(format!("Skill: {} [{}]", s.skill_id, s.status));
        text_parts.push(format!("  Issue: {}", s.issue_id));
        text_parts.push(format!("  Description: {}", s.description));
        text_parts.push(format!("  Started: {}", s.started_at));
    } else {
        text_parts.push("No active skill session.".to_string());
    }

    if let Some(ref c) = active_cell {
        text_parts.push(format!("Cell: {} ({} steps)", c.cell_id, c.steps.len()));
    }

    if git.is_empty() {
        text_parts.push("Git: clean".to_string());
    } else {
        let count = git.lines().count();
        text_parts.push(format!("Git: {} uncommitted change(s)", count));
    }

    if let Some(obj) = status.as_object_mut() {
        obj.insert("_display".to_string(), Value::String(text_parts.join("\n")));
    }

    Ok(tool_result_text(&serde_json::to_string_pretty(&status)?))
}

fn cmd_skill_begin(root: &Path, args: &Value) -> Result<Value> {
    let issue = args
        .get("issue")
        .and_then(|v| v.as_i64())
        .ok_or_else(|| anyhow::anyhow!("missing or invalid 'issue' parameter"))?;
    let description = args
        .get("description")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow::anyhow!("missing 'description' parameter"))?;

    let now = Utc::now().to_rfc3339();
    let session_id = format!("{}#{}", &now[..19], Uuid::new_v4().as_simple());
    let skill_id = format!("issue-{}", issue);

    let existing = read_active_skill(root);
    if let Some(ref s) = existing {
        if s.status == "active" {
            return Ok(tool_error_text(&format!(
                "Active skill already exists: {} (status: {}). End it first with tri_skill_end.",
                s.skill_id, s.status
            )));
        }
    }

    let skill = ActiveSkill {
        skill_id: skill_id.clone(),
        session_id: session_id.clone(),
        issue_id: format!("#{}", issue),
        description: description.to_string(),
        started_at: now.clone(),
        started_by: "tri-mcp".to_string(),
        status: "active".to_string(),
    };

    write_active_skill(root, &skill)?;

    let cell = CellEntry {
        cell_id: format!("cell-{}", Uuid::new_v4().as_simple()),
        skill_id: skill_id.clone(),
        created_at: now.clone(),
        steps: vec![CheckpointStep {
            step: "skill.begin".to_string(),
            timestamp: now.clone(),
        }],
        seal: None,
    };

    let mut cells = read_cells_registry(root);
    cells.push(cell);
    write_cells_registry(root, &cells)?;

    append_akashic(
        root,
        &make_akashic_event(
            "skill.begin",
            "success",
            serde_json::json!({
                "skill_id": skill_id,
                "session_id": session_id,
                "issue": issue,
                "description": description,
                "origin": "mcp"
            }),
        ),
    )?;

    let result = serde_json::json!({
        "skill_id": skill_id,
        "session_id": session_id,
        "issue": issue,
        "status": "active",
        "message": format!("PHI LOOP skill session started for issue #{}", issue)
    });

    Ok(tool_result_text(&serde_json::to_string_pretty(&result)?))
}

fn cmd_skill_end(root: &Path) -> Result<Value> {
    let mut skill =
        read_active_skill(root).ok_or_else(|| anyhow::anyhow!("No active skill session to end"))?;

    if skill.status != "active" {
        return Ok(tool_error_text(&format!(
            "Skill {} is not active (status: {})",
            skill.skill_id, skill.status
        )));
    }

    let now = Utc::now().to_rfc3339();
    skill.status = "complete".to_string();
    write_active_skill(root, &skill)?;

    let mut cells = read_cells_registry(root);
    if let Some(idx) = find_active_cell(&cells, &skill.skill_id) {
        cells[idx].steps.push(CheckpointStep {
            step: "skill.end".to_string(),
            timestamp: now.clone(),
        });
        write_cells_registry(root, &cells)?;
    }

    append_akashic(
        root,
        &make_akashic_event(
            "skill.end",
            "success",
            serde_json::json!({
                "skill_id": skill.skill_id,
                "session_id": skill.session_id,
                "origin": "mcp"
            }),
        ),
    )?;

    let result = serde_json::json!({
        "skill_id": skill.skill_id,
        "status": "complete",
        "message": format!("PHI LOOP skill session ended: {}", skill.skill_id)
    });

    Ok(tool_result_text(&serde_json::to_string_pretty(&result)?))
}

fn cmd_cell_checkpoint(root: &Path, args: &Value) -> Result<Value> {
    let step = args
        .get("step")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow::anyhow!("missing 'step' parameter"))?;

    let skill =
        read_active_skill(root).ok_or_else(|| anyhow::anyhow!("No active skill session"))?;

    if skill.status != "active" {
        return Ok(tool_error_text(&format!(
            "Skill is not active (status: {})",
            skill.status
        )));
    }

    let now = Utc::now().to_rfc3339();
    let mut cells = read_cells_registry(root);
    let idx = find_active_cell(&cells, &skill.skill_id)
        .ok_or_else(|| anyhow::anyhow!("No active cell for skill {}", skill.skill_id))?;

    cells[idx].steps.push(CheckpointStep {
        step: step.to_string(),
        timestamp: now.clone(),
    });

    let step_count = cells[idx].steps.len();
    write_cells_registry(root, &cells)?;

    append_akashic(
        root,
        &make_akashic_event(
            "cell.checkpoint",
            "success",
            serde_json::json!({
                "skill_id": skill.skill_id,
                "cell_id": cells[idx].cell_id,
                "step": step,
                "step_count": step_count
            }),
        ),
    )?;

    let result = serde_json::json!({
        "cell_id": cells[idx].cell_id,
        "step": step,
        "step_count": step_count,
        "message": format!("Checkpoint recorded: '{}' (step {})", step, step_count)
    });

    Ok(tool_result_text(&serde_json::to_string_pretty(&result)?))
}

fn cmd_cell_seal(root: &Path) -> Result<Value> {
    let skill =
        read_active_skill(root).ok_or_else(|| anyhow::anyhow!("No active skill session"))?;

    if skill.status != "active" {
        return Ok(tool_error_text(&format!(
            "Skill is not active (status: {})",
            skill.status
        )));
    }

    let mut cells = read_cells_registry(root);
    let idx = find_active_cell(&cells, &skill.skill_id)
        .ok_or_else(|| anyhow::anyhow!("No active cell for skill {}", skill.skill_id))?;

    if cells[idx].seal.is_some() {
        return Ok(tool_error_text(&format!(
            "Cell {} is already sealed",
            cells[idx].cell_id
        )));
    }

    let now = Utc::now().to_rfc3339();
    let mut hasher = Sha256::new();
    for s in &cells[idx].steps {
        hasher.update(s.step.as_bytes());
        hasher.update(s.timestamp.as_bytes());
    }
    hasher.update(skill.skill_id.as_bytes());
    hasher.update(cells[idx].cell_id.as_bytes());
    let hash_bytes = hasher.finalize();
    let hash_hex = format!("{:x}", hash_bytes);

    cells[idx].seal = Some(CellSeal {
        hash: hash_hex.clone(),
        sealed_at: now.clone(),
        step_count: cells[idx].steps.len(),
    });

    let cell_id = cells[idx].cell_id.clone();
    let step_count = cells[idx].steps.len();
    write_cells_registry(root, &cells)?;

    let seal_path = trinity_path(root, &["seals", &format!("{}.json", skill.skill_id)]);
    let seal_data = serde_json::json!({
        "cell_id": cell_id,
        "skill_id": skill.skill_id,
        "hash": hash_hex,
        "sealed_at": now,
        "step_count": step_count,
        "session_id": skill.session_id
    });
    write_json_file(&seal_path, &seal_data)?;

    append_akashic(
        root,
        &make_akashic_event(
            "cell.seal",
            "success",
            serde_json::json!({
                "skill_id": skill.skill_id,
                "cell_id": cell_id,
                "hash": hash_hex,
                "step_count": step_count
            }),
        ),
    )?;

    let result = serde_json::json!({
        "cell_id": cell_id,
        "hash": hash_hex,
        "step_count": step_count,
        "sealed_at": now,
        "message": format!("Cell sealed with hash {}", &hash_hex[..16])
    });

    Ok(tool_result_text(&serde_json::to_string_pretty(&result)?))
}

fn cmd_gen(root: &Path, args: &Value) -> Result<Value> {
    let spec_path = args
        .get("spec_path")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow::anyhow!("missing 'spec_path' parameter"))?;

    let spec = Path::new(spec_path);
    if !spec.exists() {
        return Ok(tool_error_text(&format!(
            "Spec file not found: {}",
            spec_path
        )));
    }

    let output = Command::new("t27c")
        .args(["gen", spec_path])
        .current_dir(root)
        .output();

    match output {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout).to_string();
            let stderr = String::from_utf8_lossy(&out.stderr).to_string();
            let success = out.status.success();

            append_akashic(
                root,
                &make_akashic_event(
                    "tri.gen",
                    if success { "success" } else { "failure" },
                    serde_json::json!({
                        "spec_path": spec_path,
                        "exit_code": out.status.code()
                    }),
                ),
            )?;

            let result = serde_json::json!({
                "success": success,
                "exit_code": out.status.code(),
                "stdout": stdout,
                "stderr": stderr,
                "spec_path": spec_path
            });

            Ok(tool_result_text(&serde_json::to_string_pretty(&result)?))
        }
        Err(e) => {
            let msg = format!("Failed to execute t27c: {}. Is t27c on PATH?", e);
            Ok(tool_error_text(&msg))
        }
    }
}

fn cmd_test(root: &Path, args: &Value) -> Result<Value> {
    let spec_path = args
        .get("spec_path")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow::anyhow!("missing 'spec_path' parameter"))?;

    let spec = Path::new(spec_path);
    if !spec.exists() {
        return Ok(tool_error_text(&format!(
            "Spec file not found: {}",
            spec_path
        )));
    }

    let output = Command::new("t27c")
        .args(["test", spec_path])
        .current_dir(root)
        .output();

    match output {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout).to_string();
            let stderr = String::from_utf8_lossy(&out.stderr).to_string();
            let success = out.status.success();

            append_akashic(
                root,
                &make_akashic_event(
                    "tri.test",
                    if success { "success" } else { "failure" },
                    serde_json::json!({
                        "spec_path": spec_path,
                        "exit_code": out.status.code()
                    }),
                ),
            )?;

            let result = serde_json::json!({
                "success": success,
                "exit_code": out.status.code(),
                "stdout": stdout,
                "stderr": stderr,
                "spec_path": spec_path
            });

            Ok(tool_result_text(&serde_json::to_string_pretty(&result)?))
        }
        Err(e) => {
            let msg = format!("Failed to execute t27c: {}. Is t27c on PATH?", e);
            Ok(tool_error_text(&msg))
        }
    }
}

fn cmd_verdict(root: &Path) -> Result<Value> {
    let swarm_health = read_json_file(&trinity_path(root, &["state", "swarm-health.json"]));
    let queen_health = read_json_file(&trinity_path(root, &["state", "queen-health.json"]));

    let mut toxic_found = false;
    let mut details = Vec::new();

    if let Some(ref swarm) = swarm_health {
        let toxic_rate = swarm
            .get("metrics")
            .and_then(|m| m.get("toxic_rate"))
            .and_then(|r| r.as_f64())
            .unwrap_or(0.0);
        let repeat_failures = swarm
            .get("metrics")
            .and_then(|m| m.get("repeat_failures"))
            .and_then(|r| r.as_i64())
            .unwrap_or(0);
        let stuck_tasks = swarm
            .get("metrics")
            .and_then(|m| m.get("stuck_tasks"))
            .and_then(|r| r.as_i64())
            .unwrap_or(0);

        if toxic_rate > 0.1 {
            toxic_found = true;
            details.push(format!("High toxic rate: {:.3}", toxic_rate));
        }
        if repeat_failures > 3 {
            toxic_found = true;
            details.push(format!("Repeat failures: {}", repeat_failures));
        }
        if stuck_tasks > 2 {
            toxic_found = true;
            details.push(format!("Stuck tasks: {}", stuck_tasks));
        }
    } else {
        details.push("No swarm health data available".to_string());
    }

    if let Some(ref queen) = queen_health {
        let score = queen.get("score").and_then(|s| s.as_f64()).unwrap_or(1.0);
        if score < 0.5 {
            toxic_found = true;
            details.push(format!("Low queen score: {:.3}", score));
        }
    }

    let verdict = if toxic_found { "TOXIC" } else { "CLEAN" };

    let result = serde_json::json!({
        "verdict": verdict,
        "toxic_regressions": toxic_found,
        "details": details,
        "swarm_health": swarm_health,
        "queen_health": queen_health,
        "message": if toxic_found {
            format!("TOXIC REGRESSIONS DETECTED: {}", details.join("; "))
        } else {
            "No toxic regressions detected. All systems nominal.".to_string()
        }
    });

    Ok(tool_result_text(&serde_json::to_string_pretty(&result)?))
}

fn cmd_experience_save(root: &Path, args: &Value) -> Result<Value> {
    let episode_type = args
        .get("episode_type")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow::anyhow!("missing 'episode_type' parameter"))?;
    let summary = args
        .get("summary")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow::anyhow!("missing 'summary' parameter"))?;
    let ring = args.get("ring").and_then(|v| v.as_i64());

    let now = Utc::now().to_rfc3339();
    let episode_id = format!("ep-{}", Uuid::new_v4().as_simple());

    let mut experience = serde_json::json!({
        "episode_id": episode_id,
        "episode_type": episode_type,
        "summary": summary,
        "saved_at": now,
        "source": "tri-mcp"
    });

    if let Some(r) = ring {
        experience["ring"] = serde_json::json!(r);
    }

    if let Some(skill) = read_active_skill(root) {
        experience["skill_id"] = serde_json::json!(skill.skill_id);
        experience["session_id"] = serde_json::json!(skill.session_id);
    }

    let exp_path = trinity_path(root, &["experience", "episodes.jsonl"]);
    if let Some(parent) = exp_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&exp_path)?;
    writeln!(file, "{}", serde_json::to_string(&experience)?)?;

    append_akashic(
        root,
        &make_akashic_event(
            "experience.save",
            "success",
            serde_json::json!({
                "episode_id": episode_id,
                "episode_type": episode_type,
                "ring": ring
            }),
        ),
    )?;

    let result = serde_json::json!({
        "episode_id": episode_id,
        "message": format!("Experience episode saved: {}", episode_id)
    });

    Ok(tool_result_text(&serde_json::to_string_pretty(&result)?))
}

fn cmd_health(root: &Path) -> Result<Value> {
    let queen = read_json_file(&trinity_path(root, &["state", "queen-health.json"]));
    let swarm = read_json_file(&trinity_path(root, &["state", "swarm-health.json"]));

    let queen_verdict = queen
        .as_ref()
        .and_then(|q| q.get("verdict"))
        .and_then(|v| v.as_str())
        .unwrap_or("UNKNOWN");
    let swarm_status = swarm
        .as_ref()
        .and_then(|s| s.get("status"))
        .and_then(|v| v.as_str())
        .unwrap_or("UNKNOWN");

    let overall = match (queen_verdict, swarm_status) {
        ("GREEN", "GREEN") => "GREEN",
        ("YELLOW", _) | (_, "YELLOW") => "YELLOW",
        ("RED", _) | (_, "RED") => "RED",
        _ => "UNKNOWN",
    };

    let result = serde_json::json!({
        "overall": overall,
        "queen": queen,
        "swarm": swarm,
        "message": format!("Overall health: {} (queen: {}, swarm: {})", overall, queen_verdict, swarm_status)
    });

    Ok(tool_result_text(&serde_json::to_string_pretty(&result)?))
}

fn main() -> Result<()> {
    let root = find_repo_root().ok_or_else(|| {
        anyhow::anyhow!("Cannot find .trinity/ directory. Run from within a t27 repository.")
    })?;

    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut stdout = stdout.lock();

    for line in stdin.lock().lines() {
        let line = line?;
        if line.is_empty() {
            continue;
        }

        let request: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(e) => {
                let err = serde_json::json!({
                    "jsonrpc": "2.0",
                    "id": null,
                    "error": {"code": -32700, "message": format!("Parse error: {}", e)}
                });
                writeln!(stdout, "{}", serde_json::to_string(&err)?)?;
                stdout.flush()?;
                continue;
            }
        };

        let id = request.get("id").cloned();
        let method = request.get("method").and_then(|m| m.as_str()).unwrap_or_default();

        let result = match method {
            "initialize" => handle_initialize(),
            "tools/list" => handle_tools_list(),
            "tools/call" => handle_tools_call(request, &root),
            _ if method.starts_with("notifications/") => {
                continue;
            }
            _ => Err(anyhow::anyhow!("Unknown method: {}", method)),
        };

        if let Some(id) = id {
            let response = match result {
                Ok(r) => serde_json::json!({"jsonrpc": "2.0", "id": id, "result": r}),
                Err(e) => serde_json::json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": {"code": jsonrpc_error_code(&e.to_string()), "message": e.to_string()}
                }),
            };
            writeln!(stdout, "{}", serde_json::to_string(&response)?)?;
            stdout.flush()?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod gateway_adapter_tests {
    use super::*;
    // D1: exactly the three gateway tools; D2: -32601 for the unknown family.
    #[test]
    fn adapter_d1_d2() {
        let names: Vec<String> = handle_tools_list().unwrap()["tools"]
            .as_array().unwrap().iter()
            .map(|t| t["name"].as_str().unwrap().to_string()).collect();
        assert_eq!(names, vec![
            "gateway.status", "dsh.status", "cdp.observe", "gateway.metrics",
            "gateway.health", "gateway.policy.audit", "gateway.config.get",
            "gateway.routes.list", "gateway.version", "gateway.logs.head"]);
        assert_eq!(jsonrpc_error_code("Unknown tool: shell.run"), -32601);
        assert_eq!(jsonrpc_error_code("Unknown method: bogus"), -32601);
        assert_eq!(jsonrpc_error_code("gateway policy denied"), -32603);
    }
}

#[cfg(test)]
mod gateway_contract_tests {
    use super::*;

    /// EPIC 2 acceptance: ingestion applies the law -- redaction is
    /// mandatory, malformed lines fail closed, events carry schema fields.
    #[test]
    fn audit_events_redacts_and_parses() {
        let mut data: Vec<u8> = Vec::new();
        data.extend_from_slice(b"1794336737\tdsh-session\tdsh.status\t127.0.0.1:3081\t0\t0\t111\n");
        data.extend_from_slice(b"1794336738\tdsh-session\tgateway.metrics\t127.0.0.1:3081\t0\t0 --token=secretvalue\t222\n");
        let ev = audit_events(&data, 20, false);
        assert_eq!(ev.len(), 2, "both well-formed lines become events");
        let joined: String = ev.iter()
            .map(|v| v.as_str().unwrap_or_default())
            .collect();
        assert!(joined.contains("\"tool\":\"dsh.status\""));
        assert!(joined.contains("\"tool\":\"gateway.metrics\""));
        assert!(joined.contains("[REDACTED]"), "token value must be redacted");
        assert!(!joined.contains("secretvalue"), "the secret must not survive");
    }

    #[test]
    fn audit_events_head_vs_tail() {
        let mut data: Vec<u8> = Vec::new();
        for i in 0..15 {
            data.extend_from_slice(format!("100{}\tbee\ttri-mcp\t127.0.0.1:3081\t0\t0\t{}\n", i, 900 + i).as_bytes());
        }
        assert_eq!(audit_events(&data, 10, true).len(), 10);
        let tail = audit_events(&data, 10, false);
        assert_eq!(tail.len(), 10);
        assert!(tail[9].as_str().unwrap().contains("\"timestamp\":10014"), "tail keeps the LAST lines");
    }

    #[test]
    fn audit_events_malformed_lines_fail_closed() {
        let data = b"garbage line with no tabs\nanother\n".to_vec();
        assert_eq!(audit_events(&data, 20, false).len(), 0, "malformed lines produce no events");
    }
}

#[cfg(test)]
mod vps_ingestion_tests {
    use super::*;

    /// E3 acceptance: a journald JSON line becomes a vps-labelled law event
    /// with the MESSAGE redacted (token value consumed by [REDACTED]).
    #[test]
    fn vps_line_maps_unit_priority_and_redacts_message() {
        let raw = format!("{{\"__REALTIME_TIMESTAMP\":\"1794337015000000\",\"_SYSTEMD_UNIT\":\"dsh.service\",\"PRIORITY\":\"6\",\"MESSAGE\":\"dsh web answered token=secretvalue\"}}");
        let mut out = [0u8; 512];
        let n = vps_line_to_event(raw.as_bytes(), &mut out, 512);
        assert!(n > 80, "event emitted, n={n}");
        let s = String::from_utf8_lossy(&out[..n]).to_string();
        assert!(s.contains("\"host\":\"vps\""), "{}", s);
        assert!(s.contains("\"source\":\"dsh-web\""), "{}", s);
        assert!(s.contains("\"level\":1"), "{}", s);
        assert!(s.contains("[REDACTED]"), "{}", s);
        assert!(!s.contains("secretvalue"), "{}", s);
    }

    /// A malformed journald line fails closed (no event).
    #[test]
    fn vps_malformed_line_dropped() {
        let raw = b"not json at all";
        let mut out = [0u8; 128];
        assert_eq!(vps_line_to_event(raw, &mut out, 128), 0);
    }

    /// Level mapping: PRIORITY 0-2 -> error(3), 3-4 -> warn(2), 5+ -> info(1).
    #[test]
    fn vps_priority_maps_to_contract_levels() {
        for (prio, want) in [("0", 3u8), ("3", 2u8), ("6", 1u8)] {
            let raw = format!("{{\"__REALTIME_TIMESTAMP\":\"1\",\"PRIORITY\":\"{prio}\",\"MESSAGE\":\"m\"}}");
            let mut out = [0u8; 256];
            vps_line_to_event(raw.as_bytes(), &mut out, 256);
            let s = String::from_utf8_lossy(&out[..]).to_string();
            assert!(s.contains(&format!("\"level\":{want}")), "prio={prio}: {s}");
        }
    }
}

#[cfg(test)]
mod gateway_package_tests {
    use super::*;

    /// Regression: cordis.patch.json MUST contain both registrations
    /// (t27-gateway mcp-client, t27-gateway-ui dashboard), each exactly
    /// once, with no duplicate ids. The patch file is read from the repo
    /// tree; if it is missing or malformed the test fails with evidence.
    #[test]
    fn cordis_patch_json_has_both_registrations_exactly_once() {
        let manifest = env!("CARGO_MANIFEST_DIR");
        let patch_path = std::path::Path::new(manifest)
            .join("../../mcp/gateway-package/cordis.patch.json");
        let raw = std::fs::read_to_string(&patch_path)
            .unwrap_or_else(|e| panic!("cannot read {}: {e}", patch_path.display()));
        let v: Value = serde_json::from_str(&raw)
            .unwrap_or_else(|e| panic!("cordis.patch.json is not valid JSON: {e}"));
        let mut ids = Vec::new();
        for entry in v.as_array().expect("patch root is an array") {
            for row in entry.get("insert").and_then(|x| x.as_array())
                .expect("insert is an array") {
                let id = row.get("id").and_then(|x| x.as_str())
                    .unwrap_or_else(|| panic!("row without id")).to_string();
                ids.push(id);
            }
        }
        ids.sort();
        assert_eq!(ids, vec![
            "t27-gateway".to_string(),
            "t27-gateway-ui".to_string(),
        ], "unexpected patch ids: {ids:?}");
    }
}
