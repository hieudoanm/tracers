//! Deterministic JSON and DOT graph export for Tracers.
//!
//! Produces a versioned graph document that serializes a [`tracers_core::Graph`]
//! together with repository metadata, diagnostics, and statistics. Output is
//! sorted by canonical keys so identical inputs always produce byte-identical
//! JSON. Also supports DOT format for Graphviz visualization.

pub mod callflow;
pub mod dot;
pub mod export;
pub mod graphml;
pub mod import;
pub mod merge;
pub mod report;
pub mod sarif;
pub mod serialize;
pub mod tree;
pub mod types;
pub mod wiki;

#[cfg(test)]
mod tests;

pub use callflow::to_callflow_html;
pub use dot::to_dot;
pub use export::{SCHEMA_VERSION, TRACERS_VERSION, apply_community_metadata, export_graph};
pub use graphml::to_graphml;
pub use import::{ImportError, graph_from_document, load_document, load_graph};
pub use merge::{MergeResult, merge_documents};
pub use report::to_markdown_report;
pub use sarif::findings_to_sarif;
pub use serialize::{to_json_string, to_json_value, write_json};
pub use tree::to_tree_html;
pub use types::{
    AnalysisMetadata, CommunityInfo, FrameworkInfo, GraphDocument, LanguageInfo, RepositoryMetadata,
};
pub use wiki::{WikiStats, write_wiki};
