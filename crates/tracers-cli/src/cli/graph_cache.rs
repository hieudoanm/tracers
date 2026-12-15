//! Whole-graph result cache for query commands.
//!
//! `tracers callers`/`diagram`/`impact`/… rebuild the full graph on every
//! invocation. When the discovered file set and contents are unchanged, the
//! exported document from the previous build is reused instead — turning a
//! multi-second rescan into a document load. The fingerprint covers file
//! paths, languages, content hashes, and the graph-affecting config, so any
//! source or configuration change misses cleanly. Bump
//! `GRAPH_CACHE_VERSION` when graph semantics change.

use std::path::{Path, PathBuf};

use tracers_analysis::config::TracersConfig;
use tracers_analysis::graph::graph_types::DiscoveryStats;
use tracers_parser::discovery::{self, DiscoveryOptions, DiscoveryReport};

/// Bump when graph construction semantics change so stale documents are
/// never served across upgrades.
const GRAPH_CACHE_VERSION: &str = "1";

fn report_stats(report: &DiscoveryReport) -> DiscoveryStats {
    DiscoveryStats {
        files: report.files.len(),
        skipped: report.skipped.len(),
        skip_reasons: report.skip_counts().into_iter().collect(),
        unsupported_files: report.unsupported_files,
        ignored_files: report.ignored_files,
    }
}

/// Content fingerprint of everything that can change the built graph:
/// discovered file paths, languages, contents, and graph-affecting config.
/// Returns `None` when discovery or a file read fails — callers then skip
/// the cache entirely rather than risk a stale hit.
fn fingerprint(report: &DiscoveryReport, config: &TracersConfig) -> Option<String> {
    let mut hasher = blake3::Hasher::new();
    hasher.update(GRAPH_CACHE_VERSION.as_bytes());
    hasher.update(env!("CARGO_PKG_VERSION").as_bytes());
    hasher.update(config.analysis.semantic.as_str().as_bytes());
    for pattern in &config.analysis.include {
        hasher.update(b"inc\0");
        hasher.update(pattern.as_bytes());
    }
    for pattern in &config.analysis.exclude {
        hasher.update(b"exc\0");
        hasher.update(pattern.as_bytes());
    }
    let mut files: Vec<&discovery::DiscoveredFile> = report.files.iter().collect();
    files.sort_by(|a, b| a.path.cmp(&b.path));
    for file in files {
        hasher.update(b"file\0");
        hasher.update(file.path.as_bytes());
        hasher.update(b"\0");
        hasher.update(file.language.as_str().as_bytes());
        hasher.update(b"\0");
        let bytes = std::fs::read(&file.absolute).ok()?;
        hasher.update(&bytes);
    }
    Some(hasher.finalize().to_hex().to_string())
}

/// Cache path plus fresh discovery stats for this input set, when caching
/// applies. `None` means "build without the graph cache".
pub(crate) fn lookup(
    root: &Path,
    options: &DiscoveryOptions,
    config: &TracersConfig,
) -> Option<(PathBuf, DiscoveryStats)> {
    if !config.cache.enabled {
        return None;
    }
    let report = discovery::discover(root, options).ok()?;
    let stats = report_stats(&report);
    let fp = fingerprint(&report, config)?;
    Some((
        config
            .cache_directory(root)
            .join("graph")
            .join(format!("{fp}.json")),
        stats,
    ))
}

/// Atomically store `json` as the cached document for `path`.
pub(crate) fn store(path: &Path, json: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, path)
}
