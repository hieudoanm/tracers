//! SARIF 2.1.0 export for findings — lets `tracers diagnose` feed GitHub
//! code scanning, IDE problem panels, and SARIF-aware CI dashboards.

use serde_json::{Value, json};

use tracers_core::graph::{Finding, FindingSeverity};

fn sarif_level(severity: FindingSeverity) -> &'static str {
    match severity {
        FindingSeverity::Error => "error",
        FindingSeverity::Warning => "warning",
        FindingSeverity::Info => "note",
    }
}

/// Build a SARIF 2.1.0 log document from findings. `rules` metadata is
/// derived from the distinct finding codes present.
pub fn findings_to_sarif(findings: &[Finding], tool_name: &str, tool_version: &str) -> Value {
    let mut rule_ids: Vec<&str> = findings.iter().map(|f| f.code.as_str()).collect();
    rule_ids.sort_unstable();
    rule_ids.dedup();

    let rules: Vec<Value> = rule_ids
        .iter()
        .map(|code| {
            json!({
                "id": code,
                "name": code,
                "shortDescription": {"text": format!("tracers rule `{code}`")},
            })
        })
        .collect();

    let results: Vec<Value> = findings
        .iter()
        .map(|finding| {
            let mut result = json!({
                "ruleId": finding.code,
                "level": sarif_level(finding.severity),
                "message": {"text": finding.message},
            });
            if let (Some(file), line) = (&finding.file, finding.line) {
                let mut region = json!({});
                if let Some(line) = line {
                    region["startLine"] = json!(line);
                }
                result["locations"] = json!([{
                    "physicalLocation": {
                        "artifactLocation": {"uri": file},
                        "region": region,
                    }
                }]);
            }
            if let Some(node_id) = &finding.node_id {
                result["properties"] = json!({"nodeId": node_id});
            }
            result
        })
        .collect();

    json!({
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "version": "2.1.0",
        "runs": [{
            "tool": {
                "driver": {
                    "name": tool_name,
                    "version": tool_version,
                    "informationUri": "https://github.com/hieudoanm/tracers",
                    "rules": rules,
                }
            },
            "results": results,
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracers_core::graph::Finding;

    #[test]
    fn emits_valid_sarif_shape() {
        let findings = vec![
            Finding {
                code: "hub".into(),
                severity: FindingSeverity::Warning,
                message: "hub symbol".into(),
                node_id: Some("function:a.py::f".into()),
                file: Some("a.py".into()),
                line: Some(10),
            },
            Finding {
                code: "unresolved".into(),
                severity: FindingSeverity::Info,
                message: "3 unresolved".into(),
                node_id: None,
                file: None,
                line: None,
            },
        ];
        let sarif = findings_to_sarif(&findings, "tracers", "0.0.1");
        assert_eq!(sarif["version"], "2.1.0");
        let run = &sarif["runs"][0];
        assert_eq!(run["results"].as_array().unwrap().len(), 2);
        assert_eq!(run["tool"]["driver"]["rules"].as_array().unwrap().len(), 2);
        assert_eq!(run["results"][0]["level"], "warning");
        assert_eq!(run["results"][1]["level"], "note");
        assert_eq!(
            run["results"][0]["locations"][0]["physicalLocation"]["artifactLocation"]["uri"],
            "a.py"
        );
        assert!(run["results"][1].get("locations").is_none());
    }
}
