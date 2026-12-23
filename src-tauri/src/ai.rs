//! AI assistants (Claude, ChatGPT, Copilot, Cursor…) over MCP.
//!
//! The same executable plays two parts:
//! - The app listens on a local socket (a Unix socket only this user can open,
//!   or a named pipe on Windows) while Settings → AI assistants is on, and
//!   answers tool calls against the unlocked vault. Every request must carry
//!   a random token that the app writes to a file only this user can read.
//! - `rapport --mcp` is what an assistant launches: a stdio MCP server that
//!   lists the tools and relays each call to the running app. It never sees
//!   the master password or the vault file.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::sync::atomic::Ordering;

use interprocess::local_socket::{prelude::*, ListenerOptions, Stream};
use rapport_core::assistant;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};

use crate::state::AppState;

/// Must match `identifier` in tauri.conf.json (Tauri's app data folder).
const APP_ID: &str = "app.rapport.desktop";
const TOKEN_FILE: &str = "mcp.token";
/// Largest request the app reads (a big import is well under this).
const MAX_REQUEST: u64 = 16 << 20;

const NOT_RUNNING: &str = "Rapport isn't open, or AI access is off. Ask the user to open Rapport, unlock it, and turn on Settings → AI assistants.";

fn ai_dir() -> io::Result<PathBuf> {
    dirs::data_dir()
        .map(|d| d.join(APP_ID))
        .ok_or_else(|| io::Error::other("no app data folder"))
}

#[cfg(unix)]
fn socket_name() -> io::Result<interprocess::local_socket::Name<'static>> {
    use interprocess::local_socket::GenericFilePath;
    ai_dir()?
        .join("mcp.sock")
        .to_fs_name::<GenericFilePath>()
        .map(|n| n.into_owned())
}

#[cfg(windows)]
fn socket_name() -> io::Result<interprocess::local_socket::Name<'static>> {
    use interprocess::local_socket::GenericNamespaced;
    let user = std::env::var("USERNAME").unwrap_or_default();
    format!("rapport-mcp-{user}")
        .to_ns_name::<GenericNamespaced>()
        .map(|n| n.into_owned())
}

/// The command an assistant should run: this executable (or the AppImage).
pub fn launch_command() -> String {
    std::env::var("APPIMAGE")
        .ok()
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::current_exe().ok())
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "rapport".into())
}

// ---------------------------------------------------------------- app side

/// Starts the listener once, the first time AI access is on.
pub fn start_if_enabled(app: &AppHandle) {
    let state = app.state::<AppState>();
    if !state.settings.lock().unwrap().ai_access || state.ai_listening.swap(true, Ordering::SeqCst)
    {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let handler = {
            let app = app.clone();
            move |token: &str, line: &str| answer(&app, token, line)
        };
        if let Err(e) = listen(handler) {
            eprintln!("Rapport: AI assistant access unavailable: {e}");
            app.state::<AppState>()
                .ai_listening
                .store(false, Ordering::SeqCst);
        }
    });
}

fn write_private(path: &std::path::Path, text: &str) -> io::Result<()> {
    let _ = std::fs::remove_file(path);
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
    opts.open(path)?.write_all(text.as_bytes())
}

/// Serves requests until the process ends; `handler(token, request_line)`.
fn listen(
    handler: impl Fn(&str, &str) -> Result<String, String> + Clone + Send + 'static,
) -> io::Result<()> {
    let dir = ai_dir()?;
    std::fs::create_dir_all(&dir)?;
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| io::Error::other(e.to_string()))?;
    let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    write_private(&dir.join(TOKEN_FILE), &token)?;

    let listener = ListenerOptions::new()
        .name(socket_name()?)
        .try_overwrite(true)
        .create_sync()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ =
            std::fs::set_permissions(dir.join("mcp.sock"), std::fs::Permissions::from_mode(0o600));
    }
    for conn in listener.incoming().filter_map(Result::ok) {
        let handler = handler.clone();
        let token = token.clone();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(conn);
            let mut line = String::new();
            if (&mut reader)
                .take(MAX_REQUEST)
                .read_line(&mut line)
                .is_err()
            {
                return;
            }
            let reply = match handler(&token, &line) {
                Ok(text) => json!({ "ok": text }),
                Err(e) => json!({ "error": e }),
            };
            let _ = writeln!(reader.get_mut(), "{reply}");
        });
    }
    Ok(())
}

fn answer(app: &AppHandle, token: &str, line: &str) -> Result<String, String> {
    answer_with(&app.state::<AppState>(), token, line, |changed| {
        let _ = app.emit("vault-changed", changed);
    })
}

/// One request against the app's state; `changed` is told what a write did.
fn answer_with(
    state: &AppState,
    token: &str,
    line: &str,
    changed: impl FnOnce(String),
) -> Result<String, String> {
    if !state.settings.lock().unwrap().ai_access {
        return Err(NOT_RUNNING.into());
    }
    let req: Value = serde_json::from_str(line).map_err(|e| format!("bad request: {e}"))?;
    if req["token"].as_str() != Some(token) {
        return Err("Rapport refused the request (bad token). Restart the assistant.".into());
    }
    let tool = req["tool"].as_str().unwrap_or_default();
    let args = req.get("args").cloned().unwrap_or(json!({}));
    if state.vault.lock().unwrap().is_none() {
        return Err("Rapport is locked. Ask the user to unlock it, then try again.".into());
    }
    let out = state
        .with_vault(|v| v.assistant_call(tool, &args))
        .map_err(|e| e.0)?;
    if let Some(c) = out.changed {
        changed(c);
    }
    Ok(out.text)
}

// ------------------------------------------------------ `rapport --mcp` side

/// Protocol revisions with the `initialize` handshake, newest first.
const LEGACY_VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
/// Stateless revisions (no handshake; version in each request's `_meta`).
const STATELESS_VERSIONS: &[&str] = &["2026-07-28"];
const VERSION_KEY: &str = "io.modelcontextprotocol/protocolVersion";

fn server_info() -> Value {
    json!({ "name": "rapport", "title": "Rapport", "version": env!("CARGO_PKG_VERSION") })
}

/// Relays one tool call to the running app.
fn relay(tool: &str, args: &Value) -> Result<String, String> {
    let token = std::fs::read_to_string(ai_dir().map_err(|e| e.to_string())?.join(TOKEN_FILE))
        .map_err(|_| NOT_RUNNING.to_string())?;
    let conn = Stream::connect(socket_name().map_err(|e| e.to_string())?)
        .map_err(|_| NOT_RUNNING.to_string())?;
    let mut conn = BufReader::new(conn);
    let req = json!({ "token": token.trim(), "tool": tool, "args": args });
    writeln!(conn.get_mut(), "{req}").map_err(|_| NOT_RUNNING.to_string())?;
    let mut line = String::new();
    conn.read_line(&mut line)
        .map_err(|_| NOT_RUNNING.to_string())?;
    let reply: Value = serde_json::from_str(&line).map_err(|_| NOT_RUNNING.to_string())?;
    match (reply["ok"].as_str(), reply["error"].as_str()) {
        (Some(ok), _) => Ok(ok.into()),
        (_, Some(e)) => Err(e.into()),
        _ => Err(NOT_RUNNING.into()),
    }
}

type RpcError = (i64, String, Option<Value>);

fn handle(
    method: &str,
    params: &Value,
    call: &dyn Fn(&str, &Value) -> Result<String, String>,
) -> Result<Value, RpcError> {
    if let Some(v) = params["_meta"][VERSION_KEY].as_str() {
        if !STATELESS_VERSIONS.contains(&v) && !LEGACY_VERSIONS.contains(&v) {
            let supported: Vec<&str> = STATELESS_VERSIONS
                .iter()
                .chain(LEGACY_VERSIONS)
                .copied()
                .collect();
            return Err((
                -32022,
                format!("unsupported protocol version {v}"),
                Some(json!({ "supported": supported, "requested": v })),
            ));
        }
    }
    let mut result = match method {
        "initialize" => {
            let asked = params["protocolVersion"].as_str().unwrap_or_default();
            let version = LEGACY_VERSIONS
                .iter()
                .find(|v| **v == asked)
                .unwrap_or(&LEGACY_VERSIONS[0]);
            json!({
                "protocolVersion": version,
                "capabilities": { "tools": {} },
                "serverInfo": server_info(),
                "instructions": assistant::INSTRUCTIONS,
            })
        }
        "server/discover" => json!({
            "supportedVersions": STATELESS_VERSIONS.iter().chain(LEGACY_VERSIONS).collect::<Vec<_>>(),
            "capabilities": { "tools": {} },
            "_meta": { "io.modelcontextprotocol/serverInfo": server_info() },
            "instructions": assistant::INSTRUCTIONS,
            "ttlMs": 3_600_000,
            "cacheScope": "private",
        }),
        "ping" => json!({}),
        "tools/list" => {
            json!({ "tools": assistant::tools(), "ttlMs": 3_600_000, "cacheScope": "private" })
        }
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or_default();
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            let (text, is_error) = match call(name, &args) {
                Ok(t) => (t, false),
                Err(e) => (e, true),
            };
            json!({ "content": [{ "type": "text", "text": text }], "isError": is_error })
        }
        other => return Err((-32601, format!("method not found: {other}"), None)),
    };
    result["resultType"] = "complete".into();
    Ok(result)
}

/// One JSON-RPC message in, at most one response out.
fn respond(line: &str, call: &dyn Fn(&str, &Value) -> Result<String, String>) -> Option<Value> {
    let msg: Value = match serde_json::from_str(line) {
        Ok(m) => m,
        Err(e) => {
            return Some(
                json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": e.to_string() } }),
            )
        }
    };
    let id = msg.get("id").filter(|i| !i.is_null())?.clone(); // notifications get no reply
    let method = msg["method"].as_str().unwrap_or_default();
    Some(match handle(method, &msg["params"], call) {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err((code, message, data)) => {
            let mut error = json!({ "code": code, "message": message });
            if let Some(d) = data {
                error["data"] = d;
            }
            json!({ "jsonrpc": "2.0", "id": id, "error": error })
        }
    })
}

/// `rapport --mcp`: newline-delimited JSON-RPC on stdin/stdout.
pub fn serve_stdio() {
    let stdin = io::stdin();
    let mut out = io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = respond(&line, &relay) {
            if writeln!(out, "{reply}").and_then(|_| out.flush()).is_err() {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rpc(line: Value) -> Option<Value> {
        respond(&line.to_string(), &|tool, _| {
            if tool == "find" {
                Ok("{}".into())
            } else {
                Err("nope".into())
            }
        })
    }

    #[cfg(unix)]
    #[test]
    fn calls_reach_the_unlocked_vault_over_the_socket() {
        use std::sync::{Arc, Mutex};
        let dir = std::env::temp_dir().join(format!("rapport-ai-{}", std::process::id()));
        std::env::set_var("XDG_DATA_HOME", &dir);
        std::env::set_var("HOME", &dir); // macOS: ~/Library/Application Support
        assert_eq!(relay("overview", &json!({})).unwrap_err(), NOT_RUNNING);

        let state = Arc::new(AppState::new(
            dir.join("v.vault"),
            dir.join("settings.json"),
        ));
        let changes = Arc::new(Mutex::new(Vec::new()));
        let (s2, c2) = (state.clone(), changes.clone());
        std::thread::spawn(move || {
            listen(move |token: &str, line: &str| {
                let c = c2.clone();
                answer_with(&s2, token, line, move |what| c.lock().unwrap().push(what))
            })
        });
        let mut reply = Err(String::new());
        for _ in 0..50 {
            reply = relay("overview", &json!({}));
            if reply.is_ok() || reply.as_ref().is_err_and(|e| e != NOT_RUNNING) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        // Switched off, then locked, then working.
        assert_eq!(reply.unwrap_err(), NOT_RUNNING);
        state.settings.lock().unwrap().ai_access = true;
        assert!(relay("overview", &json!({}))
            .unwrap_err()
            .contains("locked"));
        *state.vault.lock().unwrap() =
            Some(rapport_core::Vault::create(dir.join("v.vault"), "pw-for-tests").unwrap());
        let saved = relay(
            "save",
            &json!({ "changes": { "people": [{ "name": "Guy", "interests": ["Golf"] }] } }),
        )
        .unwrap();
        assert!(saved.contains("added 1 person"), "{saved}");
        assert_eq!(changes.lock().unwrap().len(), 1);
        let got: Value =
            serde_json::from_str(&relay("get_people", &json!({ "names": ["Guy"] })).unwrap())
                .unwrap();
        assert_eq!(got["people"][0]["interests"], json!(["Golf"]));

        use std::os::unix::fs::PermissionsExt;
        for f in [TOKEN_FILE, "mcp.sock"] {
            let mode = std::fs::metadata(ai_dir().unwrap().join(f))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o077, 0, "{f} must be private");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn handshake_negotiates_a_known_version() {
        let r = rpc(json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } })).unwrap();
        assert_eq!(r["result"]["protocolVersion"], "2025-06-18");
        let r = rpc(json!({ "jsonrpc": "2.0", "id": 2, "method": "initialize", "params": { "protocolVersion": "1999-01-01" } })).unwrap();
        assert_eq!(r["result"]["protocolVersion"], LEGACY_VERSIONS[0]);
        assert!(rpc(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).is_none());
    }

    #[test]
    fn stateless_clients_discover_and_list_tools() {
        let meta = json!({ "_meta": { VERSION_KEY: "2026-07-28" } });
        let r = rpc(
            json!({ "jsonrpc": "2.0", "id": "d", "method": "server/discover", "params": meta }),
        )
        .unwrap();
        assert_eq!(r["result"]["supportedVersions"][0], "2026-07-28");
        let r = rpc(json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/list", "params": meta }))
            .unwrap();
        assert_eq!(r["result"]["tools"].as_array().unwrap().len(), 9);
        assert_eq!(r["result"]["resultType"], "complete");
        let bad = json!({ "_meta": { VERSION_KEY: "2030-01-01" } });
        let r = rpc(json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/list", "params": bad }))
            .unwrap();
        assert_eq!(r["error"]["code"], -32022);
    }

    #[test]
    fn tool_errors_are_results_not_protocol_errors() {
        let r = rpc(json!({ "jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": { "name": "save", "arguments": {} } })).unwrap();
        assert_eq!(r["result"]["isError"], true);
        let r = rpc(json!({ "jsonrpc": "2.0", "id": 6, "method": "tools/call", "params": { "name": "find", "arguments": {} } })).unwrap();
        assert_eq!(r["result"]["isError"], false);
        let r = rpc(json!({ "jsonrpc": "2.0", "id": 7, "method": "nope" })).unwrap();
        assert_eq!(r["error"]["code"], -32601);
    }
}
