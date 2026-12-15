//! GraphML export for interoperability with Gephi, yEd, Cytoscape and
//! other graph tools.

use tracers_core::edge::ResolutionStatus;
use tracers_core::graph::Graph;
use tracers_core::node::NodeKind;

/// Export a graph to GraphML 1.0 (XML). Node and edge ordering is sorted by
/// canonical ID so identical graphs produce byte-identical output.
pub fn to_graphml(graph: &Graph) -> String {
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str("<graphml xmlns=\"http://graphml.graphdrawing.org/xmlns\">\n");
    out.push_str("  <key id=\"kind\" for=\"node\" attr.name=\"kind\" attr.type=\"string\"/>\n");
    out.push_str("  <key id=\"name\" for=\"node\" attr.name=\"name\" attr.type=\"string\"/>\n");
    out.push_str("  <key id=\"file\" for=\"node\" attr.name=\"file\" attr.type=\"string\"/>\n");
    out.push_str(
        "  <key id=\"language\" for=\"node\" attr.name=\"language\" attr.type=\"string\"/>\n",
    );
    out.push_str(
        "  <key id=\"community\" for=\"node\" attr.name=\"community\" attr.type=\"string\"/>\n",
    );
    out.push_str(
        "  <key id=\"edge_kind\" for=\"edge\" attr.name=\"kind\" attr.type=\"string\"/>\n",
    );
    out.push_str("  <key id=\"status\" for=\"edge\" attr.name=\"status\" attr.type=\"string\"/>\n");
    out.push_str("  <key id=\"origin\" for=\"edge\" attr.name=\"origin\" attr.type=\"string\"/>\n");
    out.push_str("  <graph id=\"tracers\" edgedefault=\"directed\">\n");

    let mut nodes: Vec<_> = graph.nodes().iter().collect();
    nodes.sort_by(|a, b| a.id.cmp(&b.id));
    for node in nodes {
        out.push_str(&format!("    <node id=\"{}\">\n", xml_escape(&node.id)));
        out.push_str(&format!(
            "      <data key=\"kind\">{}</data>\n",
            node.kind.as_str()
        ));
        out.push_str(&format!(
            "      <data key=\"name\">{}</data>\n",
            xml_escape(&node.name)
        ));
        if let Some(file) = &node.file {
            out.push_str(&format!(
                "      <data key=\"file\">{}</data>\n",
                xml_escape(file)
            ));
        }
        if let Some(language) = node.language {
            out.push_str(&format!(
                "      <data key=\"language\">{}</data>\n",
                language.as_str()
            ));
        }
        if let Some(community) = node.metadata.get("community") {
            out.push_str(&format!(
                "      <data key=\"community\">{}</data>\n",
                xml_escape(community)
            ));
        }
        out.push_str("    </node>\n");
    }

    let mut edges: Vec<_> = graph.edges().iter().collect();
    edges.sort_by(|a, b| {
        a.source
            .cmp(&b.source)
            .then(a.kind.cmp(&b.kind))
            .then(a.target.cmp(&b.target))
            .then(a.status.cmp(&b.status))
            .then(a.origin.cmp(&b.origin))
    });
    for edge in edges {
        out.push_str(&format!(
            "    <edge source=\"{}\" target=\"{}\">\n",
            xml_escape(&edge.source),
            xml_escape(&edge.target)
        ));
        out.push_str(&format!(
            "      <data key=\"edge_kind\">{}</data>\n",
            edge.kind.as_str()
        ));
        out.push_str(&format!(
            "      <data key=\"status\">{}</data>\n",
            edge.status.as_str()
        ));
        out.push_str(&format!(
            "      <data key=\"origin\">{}</data>\n",
            edge.origin.as_str()
        ));
        // Unresolved/ambiguous edges carry a flag so tools can style them.
        if matches!(
            edge.status,
            ResolutionStatus::Unresolved | ResolutionStatus::Ambiguous
        ) {
            out.push_str("      <data key=\"unresolved\">true</data>\n");
        }
        out.push_str("    </edge>\n");
    }

    out.push_str("  </graph>\n</graphml>\n");
    out
}

/// Escape text for XML content and attribute values.
fn xml_escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

/// Node kind → CSS-ish colour name shared by the HTML exporters.
pub(crate) fn kind_color_name(kind: &NodeKind) -> &'static str {
    match kind {
        NodeKind::Repository => "#a855f7",
        NodeKind::File => "#10b981",
        NodeKind::Module | NodeKind::Package | NodeKind::Namespace => "#06b6d4",
        NodeKind::Class | NodeKind::Struct | NodeKind::Interface | NodeKind::Trait => "#8b5cf6",
        NodeKind::Enum => "#f97316",
        NodeKind::Function | NodeKind::Method | NodeKind::Constructor => "#f59e0b",
        NodeKind::Variable | NodeKind::Constant | NodeKind::Property | NodeKind::Parameter => {
            "#94a3b8"
        }
        NodeKind::Type => "#38bdf8",
        NodeKind::Document => "#d97706",
        NodeKind::ExternalSymbol | NodeKind::Unknown => "#64748b",
        NodeKind::Framework => "#e879f9",
    }
}
