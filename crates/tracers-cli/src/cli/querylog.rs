//! Opt-in JSONL query telemetry for `mcp` and `serve`.
//!
//! Enabled with `--query-log PATH` or the `TRACERS_QUERY_LOG` environment
//! variable. Each line is one JSON object: timestamp, source, query name,
//! and the parameters used. The log is append-only and never blocks a
//! request on I/O failure — telemetry must not break the server.

use std::io::Write;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use serde_json::{Value, json};

static LOG: OnceLock<Mutex<std::fs::File>> = OnceLock::new();

/// Enable logging to `path` (creates/truncates? no — appends). Returns an
/// error only when the file cannot be opened; callers should warn, not fail.
pub(crate) fn init(path: &Path) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    let _ = LOG.set(Mutex::new(file));
    Ok(())
}

/// Resolve the log path from `--query-log` or `TRACERS_QUERY_LOG`.
pub(crate) fn configured_path(flag: Option<&Path>) -> Option<std::path::PathBuf> {
    flag.map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("TRACERS_QUERY_LOG").map(std::path::PathBuf::from))
}

/// Append one JSONL record. Silent on any I/O error.
pub(crate) fn record(source: &str, query: &str, params: Value) {
    let Some(log) = LOG.get() else {
        return;
    };
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let line = json!({
        "ts": ts,
        "source": source,
        "query": query,
        "params": params,
    });
    if let Ok(mut file) = log.lock() {
        let _ = writeln!(file, "{}", serde_json::to_string(&line).unwrap_or_default());
        let _ = file.flush();
    }
}
