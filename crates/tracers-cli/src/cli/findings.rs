//! `diagnose` command: evaluate architecture rules over the graph and emit
//! findings. With `--fail-on`, exits non-zero when any finding meets the
//! threshold — the CI gate. `--format sarif` emits a SARIF 2.1.0 log for
//! code-scanning ingestion; `--layers` enables the layer-violation rule.

use std::path::Path;

use anyhow::Result;
use tracers_core::graph::{FindingSeverity, evaluate_findings_with_layers};

use crate::cli::scan::load_or_build_graph;

fn severity_at_least(severity: FindingSeverity, floor: FindingSeverity) -> bool {
    severity >= floor
}

/// Parse `--layers core=src/core,service=src/service,ui=src/ui` into the
/// ordered `(name, prefix)` pairs `evaluate_findings_with_layers` expects.
pub(crate) fn parse_layers(spec: &str) -> Result<Vec<(String, String)>> {
    let mut layers = Vec::new();
    for part in spec.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let Some((name, prefix)) = part.split_once('=') else {
            anyhow::bail!(
                "invalid --layers entry `{part}` (expected name=path-prefix, comma-separated)"
            );
        };
        let name = name.trim();
        let prefix = prefix.trim().trim_matches('/');
        if name.is_empty() || prefix.is_empty() {
            anyhow::bail!("invalid --layers entry `{part}` (empty name or prefix)");
        }
        layers.push((name.to_string(), prefix.to_string()));
    }
    if layers.len() < 2 {
        anyhow::bail!("--layers needs at least two `name=path-prefix` entries");
    }
    Ok(layers)
}

pub(crate) fn cmd_diagnose(
    path: &Path,
    graph_file: Option<&Path>,
    min_severity: FindingSeverity,
    fail_on: Option<FindingSeverity>,
    format: &str,
    limit: usize,
    layers: Option<&str>,
) -> Result<()> {
    let loaded = load_or_build_graph(path, graph_file)?;
    let layer_rules = match layers {
        Some(spec) => parse_layers(spec)?,
        None => Vec::new(),
    };
    let findings = evaluate_findings_with_layers(&loaded.graph, &layer_rules);
    let shown: Vec<_> = findings
        .iter()
        .filter(|f| severity_at_least(f.severity, min_severity))
        .take(limit)
        .collect();

    match format {
        "json" => {
            let value = serde_json::json!({
                "findings": shown.iter().map(|f| serde_json::to_value(f).unwrap_or_default()).collect::<Vec<_>>(),
                "total": findings.len(),
            });
            println!("{}", serde_json::to_string_pretty(&value)?);
        }
        "sarif" => {
            // SARIF consumers do their own filtering — emit every finding at
            // or above --min-severity, ignoring the display --limit.
            let all: Vec<_> = findings
                .iter()
                .filter(|f| severity_at_least(f.severity, min_severity))
                .cloned()
                .collect();
            let sarif =
                tracers_export::findings_to_sarif(&all, "tracers", env!("CARGO_PKG_VERSION"));
            println!("{}", serde_json::to_string_pretty(&sarif)?);
        }
        _ => {
            if shown.is_empty() {
                println!(
                    "No findings at or above `{}` severity.",
                    min_severity.as_str()
                );
            } else {
                let mut current = None;
                for finding in &shown {
                    if current != Some(finding.severity) {
                        current = Some(finding.severity);
                        println!("{}:", finding.severity.as_str());
                    }
                    let location = match (&finding.file, finding.line) {
                        (Some(file), Some(line)) => format!("{file}:{line}"),
                        (Some(file), None) => file.clone(),
                        _ => String::new(),
                    };
                    if location.is_empty() {
                        println!("  [{}] {}", finding.code, finding.message);
                    } else {
                        println!("  [{}] {} — {location}", finding.code, finding.message);
                    }
                    if let Some(node_id) = &finding.node_id {
                        println!("      {node_id}");
                    }
                }
            }
            let errors = findings
                .iter()
                .filter(|f| f.severity == FindingSeverity::Error)
                .count();
            let warnings = findings
                .iter()
                .filter(|f| f.severity == FindingSeverity::Warning)
                .count();
            println!(
                "\n{} finding(s): {} error(s), {} warning(s), {} info",
                findings.len(),
                errors,
                warnings,
                findings.len() - errors - warnings,
            );
        }
    }

    if let Some(floor) = fail_on {
        let worst = findings.iter().map(|f| f.severity).max();
        if worst.is_some_and(|s| severity_at_least(s, floor)) {
            eprintln!(
                "diagnose: findings at or above `{}` severity — failing (--fail-on {})",
                floor.as_str(),
                floor.as_str()
            );
            std::process::exit(2);
        }
    }
    Ok(())
}
