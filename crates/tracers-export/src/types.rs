use serde::{Deserialize, Serialize};

use tracers_core::graph::Stats;
use tracers_core::node::NodeKind;

/// Metadata about the analysed repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryMetadata {
    pub id: String,
    pub name: String,
    pub root: String,
    pub file_count: usize,
    pub language_count: usize,
}

/// Metadata about the analysis run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisMetadata {
    pub format: String,
    pub cache_enabled: bool,
    pub semantic_mode: String,
    pub languages: Vec<String>,
}

/// Information about one supported language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LanguageInfo {
    pub language: String,
    pub grammar: String,
}

/// Information about one detected framework.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameworkInfo {
    pub name: String,
    pub display_name: String,
    pub family: String,
    pub version: Option<String>,
    pub confidence: String,
}

/// A detected graph community (cluster of densely connected nodes).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommunityInfo {
    pub id: usize,
    pub label: String,
    pub size: usize,
}

/// A versioned graph document suitable for JSON export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphDocument {
    pub schema_version: String,
    pub tracers_version: String,
    pub repository: RepositoryMetadata,
    pub analysis: AnalysisMetadata,
    pub languages: Vec<LanguageInfo>,
    pub frameworks: Vec<FrameworkInfo>,
    pub nodes: Vec<tracers_core::node::Node>,
    pub edges: Vec<tracers_core::edge::Edge>,
    pub diagnostics: Vec<tracers_core::diagnostic::Diagnostic>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub statistics: Option<Stats>,
    /// Detected communities. Node-to-community assignment is carried in each
    /// node's `metadata.community` field.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub communities: Vec<CommunityInfo>,
}

impl GraphDocument {
    pub fn file_count(&self) -> usize {
        self.nodes
            .iter()
            .filter(|n| n.kind == NodeKind::File)
            .count()
    }

    pub fn language_count(&self) -> usize {
        self.languages.len()
    }
}
