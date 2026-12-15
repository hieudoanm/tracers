//! `watch` command: rebuild the graph when source files change and print diffs.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Duration;

use anyhow::Result;
use tracers_parser::discovery::{DiscoveryOptions, discover};

use crate::cli::scan::{build_graph_for_path, discovery_options};

fn snapshot(root: &Path, options: &DiscoveryOptions) -> BTreeMap<String, (u64, u64)> {
    let mut files = BTreeMap::new();
    if let Ok(report) = discover(root, options) {
        for file in report.files {
            if let Ok(meta) = std::fs::metadata(&file.absolute) {
                let mtime = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                files.insert(file.path, (mtime, meta.len()));
            }
        }
    }
    files
}

fn clock() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // UTC HH:MM:SS without pulling in a time crate.
    let days = secs / 86_400;
    let rem = secs % 86_400;
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // civil-from-days (Howard Hinnant's algorithm)
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if mo <= 2 { y + 1 } else { y };
    format!("{y:04}-{mo:02}-{d:02} {h:02}:{m:02}:{s:02}Z")
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn cmd_watch(
    path: &Path,
    include: &[String],
    exclude: &[String],
    language: Option<&str>,
    no_cache: bool,
    jobs: Option<usize>,
    config_path: Option<&Path>,
    interval: u64,
) -> Result<()> {
    let (result, tracers_config) = build_graph_for_path(
        path,
        include,
        exclude,
        language,
        no_cache,
        jobs,
        config_path,
    )?;
    let options = discovery_options(&tracers_config, include, exclude, language)?;
    let mut files = snapshot(path, &options);
    let mut graph = result.graph;

    println!(
        "Watching {} file(s) under {} (interval {}s, Ctrl-C to stop)",
        files.len(),
        path.display(),
        interval
    );
    println!(
        "Initial graph: {} nodes, {} edges",
        graph.nodes().len(),
        graph.edges().len()
    );

    loop {
        std::thread::sleep(Duration::from_secs(interval));
        let next = snapshot(path, &options);
        if next == files {
            continue;
        }
        let added: Vec<String> = next
            .keys()
            .filter(|k| !files.contains_key(*k))
            .cloned()
            .collect();
        let removed: Vec<String> = files
            .keys()
            .filter(|k| !next.contains_key(*k))
            .cloned()
            .collect();
        let modified = next
            .iter()
            .filter(|(k, v)| files.get(*k).is_some_and(|old| old != *v))
            .count();
        files = next;

        let (result, _config) = build_graph_for_path(
            path,
            include,
            exclude,
            language,
            no_cache,
            jobs,
            config_path,
        )?;
        let new_graph = result.graph;
        let old_nodes: BTreeSet<&str> = graph.nodes().iter().map(|n| n.id.as_str()).collect();
        let new_nodes: BTreeSet<&str> = new_graph.nodes().iter().map(|n| n.id.as_str()).collect();
        let added_nodes = new_nodes.difference(&old_nodes).count();
        let removed_nodes = old_nodes.difference(&new_nodes).count();
        fn edge_key(e: &tracers_core::Edge) -> (&str, &str, tracers_core::EdgeKind) {
            (e.source.as_str(), e.target.as_str(), e.kind)
        }
        let old_edges: BTreeSet<_> = graph.edges().iter().map(edge_key).collect();
        let new_edges: BTreeSet<_> = new_graph.edges().iter().map(edge_key).collect();
        let added_edges = new_edges.difference(&old_edges).count();
        let removed_edges = old_edges.difference(&new_edges).count();

        println!(
            "[{}] {} file(s) changed (+{} added, -{} removed, ~{} modified)",
            clock(),
            added.len() + removed.len() + modified,
            added.len(),
            removed.len(),
            modified
        );
        for f in added.iter().take(10) {
            println!("    + {f}");
        }
        for f in removed.iter().take(10) {
            println!("    - {f}");
        }
        if added.len() + removed.len() > 20 {
            println!("    … {} more", added.len() + removed.len() - 20);
        }
        println!(
            "    graph: {} nodes (+{} -{}), {} edges (+{} -{})",
            new_graph.nodes().len(),
            added_nodes,
            removed_nodes,
            new_graph.edges().len(),
            added_edges,
            removed_edges
        );
        graph = new_graph;
    }
}
