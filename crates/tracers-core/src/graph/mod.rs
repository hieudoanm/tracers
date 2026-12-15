//! In-memory directed attributed graph with lookup indexes.

pub mod communities;
pub mod filter;
pub mod findings;
pub mod lookup;
pub mod metrics;
pub mod resolve;
pub mod stats;
pub mod storage;
pub mod validation;

#[cfg(test)]
mod tests;

pub use filter::NodeFilter;
pub use findings::{
    Finding, FindingSeverity, evaluate as evaluate_findings,
    evaluate_with_layers as evaluate_findings_with_layers,
};
pub use lookup::{
    find_by_kind, find_by_name, find_by_qualified_name, in_edges, node, out_edges, require_node,
};
pub use resolve::edge_kind_counts;
pub use stats::Stats;
pub use storage::{Graph, repository_node};
pub use validation::{validate, validation_issues};
