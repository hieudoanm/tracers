//! `diagnose` command: evaluate architecture rules over the graph and emit
//! findings. With `--fail-on`, exits non-zero when any finding meets the
//! threshold — the CI gate.

use std::path::Path;

use anyhow::Result;
use tracers_core::graph::{FindingSeverity, evaluate_findings};

use crate::cli::scan::load_or_build_graph;

fn severity_at_least(severity: FindingSeverity, floor: FindingSeverity) -> bool {
    severity >= floor
}

pub(crate) fn cmd_diagnose(
    path: &Path,
    graph_file: Option<&Path>,
    min_severity: FindingSeverity,
    fail_on: Option<FindingSeverity>,
    format: &str,
    limit: usize,
) -> Result<()> {
    let loaded = load_or_build_graph(path, graph_file)?;
    let findings = evaluate_findings(&loaded.graph);
    let shown: Vec<_> = findings
        .iter()
        .filter(|f| severity_at_least(f.severity, min_severity))
        .take(limit)
        .collect();

    if format == "json" {
        let value = serde_json::json!({
            "findings": shown.iter().map(|f| serde_json::to_value(f).unwrap_or_default()).collect::<Vec<_>>(),
            "total": findings.len(),
        });
        println!("{}", serde_json::to_string_pretty(&value)?);
    } else {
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
