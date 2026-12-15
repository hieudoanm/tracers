//! External dependency extraction from package manifests.
//!
//! Produces the set of declared dependency names/paths so path-qualified
//! calls like `serde_json::json!` or `fmt.Println` can resolve to
//! `resolved_external` edges instead of `unresolved`.

use std::collections::BTreeSet;

use crate::framework::manifest::ManifestContents;

/// Extract declared dependency names from discovered manifest files.
///
/// Names are stored both verbatim (full module paths, group ids) and as
/// their final segment where applicable, since source code refers to
/// packages by import alias rather than manifest coordinates.
pub(crate) fn extract_external_deps(manifests: &ManifestContents) -> BTreeSet<String> {
    let mut deps = BTreeSet::new();
    for (path, text) in &manifests.files {
        let name = path.rsplit('/').next().unwrap_or(path);
        match name {
            "Cargo.toml" => cargo_toml(text, &mut deps),
            "go.mod" => go_mod(text, &mut deps),
            "package.json" | "composer.json" => json_manifest(text, &mut deps),
            "Gemfile" => gemfile(text, &mut deps),
            "pubspec.yaml" => pubspec(text, &mut deps),
            "build.gradle" | "build.gradle.kts" => gradle(text, &mut deps),
            "pom.xml" => pom(text, &mut deps),
            "Package.swift" => swift_pm(text, &mut deps),
            "build.sbt" => sbt(text, &mut deps),
            "Podfile" => podfile(text, &mut deps),
            "Cartfile" => cartfile(text, &mut deps),
            _ if name.starts_with("requirements") && name.ends_with(".txt") => {
                requirements(text, &mut deps)
            }
            _ if name == "pyproject.toml" => pyproject(text, &mut deps),
            _ if name.ends_with(".csproj") => csproj(text, &mut deps),
            _ => {}
        }
    }
    deps
}

fn add(deps: &mut BTreeSet<String>, raw: &str) {
    let raw = raw.trim().trim_matches(|c| c == '"' || c == '\'');
    if raw.is_empty() || raw.starts_with('#') || raw.starts_with("//") {
        return;
    }
    // Strip version constraints / extras.
    let name = raw
        .split(['=', '<', '>', '~', '^', ' ', '\t', '(', '['])
        .next()
        .unwrap_or("")
        .trim();
    if name.is_empty() {
        return;
    }
    deps.insert(name.to_string());
    // Rust crate names and Python modules use `_` where manifests write `-`
    // (`chess-core` → `chess_core`, `foo-bar` → `foo_bar`).
    if name.contains('-') {
        deps.insert(name.replace('-', "_"));
    }
    // Also index the final path segment: `github.com/x/y` is imported as `y`.
    if let Some(last) = name.rsplit('/').next() {
        deps.insert(last.to_string());
    }
    // Gradle `group:artifact:version` → artifact.
    if let Some(artifact) = name.split(':').nth(1) {
        if !artifact.is_empty() {
            deps.insert(artifact.to_string());
        }
    }
}

fn cargo_toml(text: &str, deps: &mut BTreeSet<String>) {
    let mut in_deps = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_deps = line.contains("dependencies");
            continue;
        }
        if !in_deps || line.starts_with('#') {
            continue;
        }
        let key = line.split('=').next().unwrap_or("").trim();
        let key = key.trim_matches('"');
        if !key.is_empty() && key != "workspace" {
            deps.insert(key.to_string());
        }
    }
}

fn go_mod(text: &str, deps: &mut BTreeSet<String>) {
    let mut in_require = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with("require (") {
            in_require = true;
            continue;
        }
        if in_require && line == ")" {
            in_require = false;
            continue;
        }
        if line.starts_with("require ") && !line.contains('(') {
            let rest = line.trim_start_matches("require ");
            if let Some(path) = rest.split_whitespace().next() {
                add(deps, path);
            }
            continue;
        }
        if in_require && !line.is_empty() && !line.starts_with("//") {
            if let Some(path) = line.split_whitespace().next() {
                add(deps, path);
            }
        }
    }
}

fn json_manifest(text: &str, deps: &mut BTreeSet<String>) {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
        return;
    };
    for section in [
        "dependencies",
        "devDependencies",
        "peerDependencies",
        "optionalDependencies",
        "require",
        "require-dev",
    ] {
        if let Some(obj) = value.get(section).and_then(|v| v.as_object()) {
            for key in obj.keys() {
                deps.insert(key.clone());
            }
        }
    }
}

fn gemfile(text: &str, deps: &mut BTreeSet<String>) {
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("gem") {
            let rest = rest.trim_start();
            if let Some(first) = rest.split([',', ' ', '\t']).next() {
                add(deps, first);
            }
        }
    }
}

fn pubspec(text: &str, deps: &mut BTreeSet<String>) {
    let mut in_deps = false;
    for line in text.lines() {
        let trimmed = line.trim_end();
        if trimmed.ends_with(':') && !trimmed.starts_with(' ') {
            in_deps = matches!(trimmed, "dependencies:" | "dev_dependencies:");
            continue;
        }
        if in_deps && line.starts_with(' ') && !line.trim().is_empty() {
            if let Some((key, _)) = line.trim().split_once(':') {
                deps.insert(key.trim().to_string());
            }
        }
    }
}

fn gradle(text: &str, deps: &mut BTreeSet<String>) {
    for line in text.lines() {
        let line = line.trim();
        for config in [
            "implementation",
            "api",
            "compileOnly",
            "runtimeOnly",
            "testImplementation",
            "kapt",
            "annotationProcessor",
        ] {
            if let Some(idx) = line.find(&format!("{config}(")) {
                let rest = &line[idx + config.len() + 1..];
                if let Some(first) = rest.split([',', ')']).next() {
                    let first = first.trim().trim_matches('"').trim_matches('\'');
                    add(deps, first);
                }
                break;
            }
        }
    }
}

fn pom(text: &str, deps: &mut BTreeSet<String>) {
    for cap in text.split("<dependency>") {
        let mut artifact = None;
        for tag in ["<artifactId>", "<groupId>"] {
            if let Some(start) = cap.find(tag) {
                let rest = &cap[start + tag.len()..];
                if let Some(end) = rest.find('<') {
                    let value = rest[..end].trim();
                    if tag == "<artifactId>" {
                        artifact = Some(value.to_string());
                    } else if let Some(a) = &artifact {
                        deps.insert(format!("{value}:{a}"));
                    }
                }
            }
        }
        if let Some(a) = artifact {
            deps.insert(a);
        }
    }
}

fn swift_pm(text: &str, deps: &mut BTreeSet<String>) {
    for line in text.lines() {
        if let Some(idx) = line.find(".package(url:") {
            let rest = &line[idx..];
            if let Some(q1) = rest.find('"') {
                let after = &rest[q1 + 1..];
                if let Some(q2) = after.find('"') {
                    let url = &after[..q2];
                    let last = url.trim_end_matches('/').rsplit('/').next().unwrap_or("");
                    let last = last.strip_suffix(".git").unwrap_or(last);
                    if !last.is_empty() {
                        deps.insert(last.to_string());
                    }
                }
            }
        }
    }
}

fn sbt(text: &str, deps: &mut BTreeSet<String>) {
    for line in text.lines() {
        // "group" % "artifact" % "version"
        let parts: Vec<&str> = line.split('%').collect();
        if parts.len() >= 2 {
            let artifact = parts[1].trim().trim_matches('"');
            if !artifact.is_empty() {
                deps.insert(artifact.to_string());
            }
        }
    }
}

fn podfile(text: &str, deps: &mut BTreeSet<String>) {
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("pod") {
            if let Some(first) = rest.split([',', ' ', '\t']).next() {
                add(deps, first);
            }
        }
    }
}

fn cartfile(text: &str, deps: &mut BTreeSet<String>) {
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("github") {
            if let Some(first) = rest.split([',', ' ', '\t']).next() {
                let first = first.trim_matches('"').trim_matches('\'');
                if let Some(last) = first.rsplit('/').next() {
                    deps.insert(last.to_string());
                }
            }
        }
    }
}

fn requirements(text: &str, deps: &mut BTreeSet<String>) {
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty()
            || line.starts_with('#')
            || line.starts_with("-e")
            || line.starts_with("git+")
        {
            continue;
        }
        add(deps, line);
    }
}

fn pyproject(text: &str, deps: &mut BTreeSet<String>) {
    // Covers [project] dependencies arrays and [tool.poetry.dependencies].
    let mut in_poetry = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_poetry = trimmed.contains("poetry") && trimmed.contains("dependencies");
        }
        if in_poetry {
            if let Some((key, _)) = trimmed.split_once('=') {
                let key = key.trim().trim_matches('"');
                if !key.is_empty() && key != "python" {
                    deps.insert(key.to_string());
                }
            }
        } else if let Some(stripped) = trimmed.strip_prefix('"') {
            // Quoted requirement inside a dependencies array.
            if let Some(end) = stripped.find('"') {
                add(deps, &stripped[..end]);
            }
        }
    }
}

fn csproj(text: &str, deps: &mut BTreeSet<String>) {
    for cap in text.split("<PackageReference") {
        for attr in ["Include=\"", "Update=\""] {
            if let Some(idx) = cap.find(attr) {
                let rest = &cap[idx + attr.len()..];
                if let Some(end) = rest.find('"') {
                    deps.insert(rest[..end].to_string());
                }
            }
        }
    }
}

/// Map Rust crate names (as used in `use crate_name::...`) to their
/// crate-root directory (the directory containing `Cargo.toml`).
///
/// The crate name is `[lib] name` when present, else `[package] name`
/// with `-` replaced by `_` (the identifier Rust code actually uses).
pub(crate) fn extract_rust_crates(
    manifests: &ManifestContents,
) -> std::collections::BTreeMap<String, String> {
    let mut crates = std::collections::BTreeMap::new();
    for (path, text) in &manifests.files {
        if !path.ends_with("Cargo.toml") {
            continue;
        }
        let Ok(value) = toml::from_str::<toml::Value>(text) else {
            continue;
        };
        let package_name = value
            .get("package")
            .and_then(|p| p.get("name"))
            .and_then(|n| n.as_str());
        let lib_name = value
            .get("lib")
            .and_then(|l| l.get("name"))
            .and_then(|n| n.as_str());
        let crate_name = lib_name.or(package_name).map(|name| name.replace('-', "_"));
        let Some(crate_name) = crate_name else {
            continue;
        };
        let crate_root = path
            .rsplit_once('/')
            .map(|(dir, _)| dir.to_string())
            .unwrap_or_default();
        crates.insert(crate_name, crate_root);
    }
    crates
}

// ── Manifest dependency edges ────────────────────────────────────────────
//
// `extract_external_deps` above produces an alias-expanded name set used to
// resolve call targets. The functions below extract the *declared*
// coordinates instead, so the graph can carry honest `depends_on` edges from
// each package to the external symbols it declares.

/// Language ecosystem a manifest file belongs to, used for `external:` IDs.
fn manifest_language(manifest_path: &str) -> Option<tracers_core::Language> {
    use tracers_core::Language;
    let name = manifest_path.rsplit('/').next().unwrap_or(manifest_path);
    Some(match name {
        "Cargo.toml" => Language::Rust,
        "go.mod" => Language::Go,
        "package.json" | "package-lock.json" | "pnpm-lock.yaml" | "yarn.lock" => {
            Language::JavaScript
        }
        "composer.json" => Language::Php,
        "pyproject.toml" | "setup.py" | "setup.cfg" | "Pipfile" => Language::Python,
        _ if name.starts_with("requirements") && name.ends_with(".txt") => Language::Python,
        "Gemfile" | "Gemfile.lock" | "gems.rb" => Language::Ruby,
        "pom.xml" | "build.gradle" | "build.gradle.kts" | "settings.gradle"
        | "libs.versions.toml" => Language::Java,
        "pubspec.yaml" => Language::Dart,
        "Package.swift" | "Podfile" | "Cartfile" => Language::Swift,
        "build.sbt" => Language::Scala,
        _ if name.ends_with(".csproj") => Language::CSharp,
        _ => return None,
    })
}

/// Extract declared dependency coordinates per manifest file.
///
/// Unlike [`extract_external_deps`], values are the coordinates as declared
/// (crate name, module path, `group:artifact`, package name) — no alias
/// expansion — so they can be emitted as graph edges without duplicating
/// imports under several names.
pub(crate) fn extract_manifest_deps(
    manifests: &ManifestContents,
) -> std::collections::BTreeMap<String, std::collections::BTreeSet<String>> {
    let mut out = std::collections::BTreeMap::new();
    for (path, text) in &manifests.files {
        let name = path.rsplit('/').next().unwrap_or(path);
        let mut deps = std::collections::BTreeSet::new();
        match name {
            "Cargo.toml" => cargo_toml(text, &mut deps),
            "go.mod" => go_mod_primary(text, &mut deps),
            "package.json" | "composer.json" => json_manifest(text, &mut deps),
            "Gemfile" => gemfile_primary(text, &mut deps),
            "pubspec.yaml" => pubspec(text, &mut deps),
            "build.gradle" | "build.gradle.kts" => gradle_primary(text, &mut deps),
            "pom.xml" => pom_primary(text, &mut deps),
            "Package.swift" => swift_pm(text, &mut deps),
            "build.sbt" => sbt(text, &mut deps),
            "Podfile" => podfile_primary(text, &mut deps),
            "Cartfile" => cartfile(text, &mut deps),
            _ if name.starts_with("requirements") && name.ends_with(".txt") => {
                requirements_primary(text, &mut deps)
            }
            _ if name == "pyproject.toml" => pyproject_primary(text, &mut deps),
            _ if name.ends_with(".csproj") => csproj(text, &mut deps),
            _ => continue,
        }
        if !deps.is_empty() {
            out.insert(path.clone(), deps);
        }
    }
    out
}

/// Emit `package:<dir> --depends_on--> external:<lang>:<dep>` edges for every
/// declared manifest dependency, plus the package/external nodes themselves.
///
/// Idempotent: `Graph::add_node`/`add_edge` deduplicate, so manifests whose
/// packages already exist in the index only gain the new edges. Call before
/// the final `graph.finalize()`… or call [`Graph::finalize`] afterwards.
pub(crate) fn add_manifest_dependency_edges(
    graph: &mut tracers_core::Graph,
    manifests: &ManifestContents,
) -> crate::error::Result<()> {
    use tracers_core::edge::{Edge, EdgeKind, ResolutionOrigin, ResolutionStatus};
    use tracers_core::node::{Node, NodeKind};
    use tracers_core::{external_id, package_id, repository_id};

    let deps_by_manifest = extract_manifest_deps(manifests);
    if deps_by_manifest.is_empty() {
        return Ok(());
    }
    let repository = repository_id();

    for (manifest_path, deps) in &deps_by_manifest {
        let Some(language) = manifest_language(manifest_path) else {
            continue;
        };
        let dir = manifest_path
            .rsplit_once('/')
            .map(|(dir, _)| dir)
            .unwrap_or("");
        let package = package_id(dir);
        graph.add_node(Node::new(
            package.clone(),
            NodeKind::Package,
            package.clone(),
        ))?;
        graph.add_edge(Edge::new(
            repository.clone(),
            package.clone(),
            EdgeKind::Contains,
            ResolutionStatus::ResolvedInternal,
            ResolutionOrigin::Syntax,
        ))?;

        for dep in deps {
            let target = external_id(language, dep);
            let node = Node::new(target.clone(), NodeKind::ExternalSymbol, dep.clone())
                .with_language(language);
            let _ = graph.add_node(node);
            graph.add_edge(Edge::new(
                package.clone(),
                target,
                EdgeKind::DependsOn,
                ResolutionStatus::ResolvedExternal,
                ResolutionOrigin::Import,
            ))?;
        }
    }
    graph.finalize();
    Ok(())
}

// ── Primary-coordinate parsers ───────────────────────────────────────────
// These mirror the alias-producing parsers above but keep only the declared
// dependency coordinate.

fn go_mod_primary(text: &str, deps: &mut BTreeSet<String>) {
    let mut in_require = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with("require (") {
            in_require = true;
            continue;
        }
        if in_require && line == ")" {
            in_require = false;
            continue;
        }
        let candidate = if line.starts_with("require ") && !line.contains('(') {
            line.trim_start_matches("require ")
                .split_whitespace()
                .next()
        } else if in_require && !line.is_empty() && !line.starts_with("//") {
            line.split_whitespace().next()
        } else {
            None
        };
        if let Some(path) = candidate {
            let path = path.trim().trim_matches('"');
            if !path.is_empty() && !path.starts_with("//") {
                deps.insert(path.to_string());
            }
        }
    }
}

fn gemfile_primary(text: &str, deps: &mut BTreeSet<String>) {
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("gem") {
            let name = rest
                .trim_start()
                .split([',', ' ', '\t'])
                .next()
                .unwrap_or("")
                .trim_matches('"')
                .trim_matches('\'');
            if !name.is_empty() {
                deps.insert(name.to_string());
            }
        }
    }
}

fn gradle_primary(text: &str, deps: &mut BTreeSet<String>) {
    for line in text.lines() {
        let line = line.trim();
        for config in [
            "implementation",
            "api",
            "compileOnly",
            "runtimeOnly",
            "testImplementation",
            "kapt",
            "annotationProcessor",
        ] {
            if let Some(idx) = line.find(&format!("{config}(")) {
                let rest = &line[idx + config.len() + 1..];
                if let Some(first) = rest.split([',', ')']).next() {
                    let coord = first
                        .trim()
                        .trim_matches('"')
                        .trim_matches('\'')
                        .to_string();
                    // Keep `group:artifact` coordinates; `project(":x")` is
                    // internal and skipped.
                    if coord.starts_with("project(") || coord.is_empty() {
                        break;
                    }
                    deps.insert(coord);
                }
                break;
            }
        }
    }
}

fn pom_primary(text: &str, deps: &mut BTreeSet<String>) {
    for cap in text.split("<dependency>") {
        let mut group = None;
        let mut artifact = None;
        for (tag, slot) in [("<groupId>", &mut group), ("<artifactId>", &mut artifact)] {
            if let Some(start) = cap.find(tag) {
                let rest = &cap[start + tag.len()..];
                if let Some(end) = rest.find('<') {
                    *slot = Some(rest[..end].trim().to_string());
                }
            }
        }
        match (group, artifact) {
            (Some(group), Some(artifact)) => {
                deps.insert(format!("{group}:{artifact}"));
            }
            (None, Some(artifact)) => {
                deps.insert(artifact);
            }
            _ => {}
        }
    }
}

fn podfile_primary(text: &str, deps: &mut BTreeSet<String>) {
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("pod") {
            let name = rest
                .trim_start()
                .split([',', ' ', '\t'])
                .next()
                .unwrap_or("")
                .trim_matches('"')
                .trim_matches('\'');
            if !name.is_empty() {
                deps.insert(name.to_string());
            }
        }
    }
}

/// PEP 508 requirement → distribution name (`requests[security]>=2; python…`
/// → `requests`).
fn pep508_name(requirement: &str) -> Option<String> {
    let name: String = requirement
        .trim()
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_' || *c == '.')
        .collect();
    let name = name.trim_matches(['-', '_', '.']);
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

fn requirements_primary(text: &str, deps: &mut BTreeSet<String>) {
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty()
            || line.starts_with('#')
            || line.starts_with("-e")
            || line.starts_with("-r")
            || line.starts_with("git+")
        {
            continue;
        }
        if let Some(name) = pep508_name(line) {
            deps.insert(name);
        }
    }
}

fn pyproject_primary(text: &str, deps: &mut BTreeSet<String>) {
    // [project] dependencies = ["a>=1", ...] and [tool.poetry.dependencies]
    // key = "version" entries.
    let mut in_poetry = false;
    let mut in_project_deps = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_poetry = trimmed.contains("poetry") && trimmed.contains("dependencies");
            in_project_deps = trimmed == "[project.dependencies]";
            continue;
        }
        if in_poetry {
            if let Some((key, _)) = trimmed.split_once('=') {
                let key = key.trim().trim_matches('"');
                if !key.is_empty() && key != "python" {
                    deps.insert(key.to_string());
                }
            }
        } else if in_project_deps {
            // `name = ">=1"` table style or array items on following lines.
            if let Some((key, _)) = trimmed.split_once('=') {
                let key = key.trim().trim_matches('"');
                if !key.is_empty() {
                    deps.insert(key.to_string());
                }
            } else if let Some(stripped) = trimmed.strip_prefix('"') {
                if let Some(end) = stripped.find('"') {
                    if let Some(name) = pep508_name(&stripped[..end]) {
                        deps.insert(name);
                    }
                }
            } else if let Some(stripped) = trimmed.strip_prefix('\'') {
                if let Some(end) = stripped.find('\'') {
                    if let Some(name) = pep508_name(&stripped[..end]) {
                        deps.insert(name);
                    }
                }
            }
        } else if trimmed.starts_with("dependencies") && trimmed.contains('=') {
            // `dependencies = ["a>=1", "b"]` possibly spanning lines.
            let rest = trimmed.split_once('=').map(|(_, r)| r).unwrap_or("");
            for quoted in rest.split('"').skip(1).step_by(2) {
                if let Some(name) = pep508_name(quoted) {
                    deps.insert(name);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::framework::manifest::ManifestContents;

    fn manifests(pairs: &[(&str, &str)]) -> ManifestContents {
        ManifestContents {
            files: pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        }
    }

    #[test]
    fn cargo_manifest_deps_are_primary_names() {
        let m = manifests(&[(
            "Cargo.toml",
            "[package]\nname = \"x\"\n[dependencies]\nserde = \"1\"\ntokio = { version = \"1\", features = [\"full\"] }\n",
        )]);
        let deps = extract_manifest_deps(&m);
        let names: Vec<&str> = deps["Cargo.toml"].iter().map(String::as_str).collect();
        assert_eq!(names, ["serde", "tokio"]);
    }

    #[test]
    fn package_json_deps_are_keys() {
        let m = manifests(&[(
            "package.json",
            "{\"dependencies\":{\"react\":\"^18\",\"lodash\":\"4\"},\"devDependencies\":{\"jest\":\"29\"}}",
        )]);
        let deps = extract_manifest_deps(&m);
        let names: Vec<&str> = deps["package.json"].iter().map(String::as_str).collect();
        assert_eq!(names, ["jest", "lodash", "react"]);
    }

    #[test]
    fn go_mod_deps_keep_full_module_paths() {
        let m = manifests(&[(
            "go.mod",
            "module example.com/x\n\ngo 1.21\n\nrequire (\n\tgithub.com/gin-gonic/gin v1.9.0\n\tgithub.com/stretchr/testify v1.8.4\n)\n",
        )]);
        let deps = extract_manifest_deps(&m);
        let names: Vec<&str> = deps["go.mod"].iter().map(String::as_str).collect();
        assert_eq!(
            names,
            ["github.com/gin-gonic/gin", "github.com/stretchr/testify"]
        );
    }

    #[test]
    fn requirements_strip_version_specs() {
        let m = manifests(&[(
            "requirements.txt",
            "flask>=2.0\nrequests[security]==2.31.0\n# comment\ndjango~=4.2 ; python_version>'3.8'\n",
        )]);
        let deps = extract_manifest_deps(&m);
        let names: Vec<&str> = deps["requirements.txt"]
            .iter()
            .map(String::as_str)
            .collect();
        assert_eq!(names, ["django", "flask", "requests"]);
    }

    #[test]
    fn pom_uses_group_artifact_coordinates() {
        let m = manifests(&[(
            "pom.xml",
            "<project><dependencies><dependency><groupId>org.slf4j</groupId><artifactId>slf4j-api</artifactId></dependency></dependencies></project>",
        )]);
        let deps = extract_manifest_deps(&m);
        let names: Vec<&str> = deps["pom.xml"].iter().map(String::as_str).collect();
        assert_eq!(names, ["org.slf4j:slf4j-api"]);
    }

    #[test]
    fn manifest_language_mapping() {
        assert_eq!(
            manifest_language("Cargo.toml"),
            Some(tracers_core::Language::Rust)
        );
        assert_eq!(
            manifest_language("a/b/go.mod"),
            Some(tracers_core::Language::Go)
        );
        assert_eq!(
            manifest_language("x/package.json"),
            Some(tracers_core::Language::JavaScript)
        );
        assert_eq!(
            manifest_language("x/composer.json"),
            Some(tracers_core::Language::Php)
        );
        assert_eq!(
            manifest_language("x/requirements-dev.txt"),
            Some(tracers_core::Language::Python)
        );
        assert_eq!(manifest_language("x/README.md"), None);
    }

    #[test]
    fn dependency_edges_link_package_to_external() {
        let m = manifests(&[("package.json", "{\"dependencies\":{\"react\":\"^18\"}}")]);
        let mut graph = tracers_core::Graph::new();
        add_manifest_dependency_edges(&mut graph, &m).unwrap();
        let edges: Vec<_> = graph.edges().iter().collect();
        assert!(edges.iter().any(|e| {
            e.kind == tracers_core::edge::EdgeKind::DependsOn
                && e.source == "package:"
                && e.target == "external:javascript:react"
                && e.status == tracers_core::edge::ResolutionStatus::ResolvedExternal
        }));
        assert!(graph.node("package:").is_some());
        assert!(graph.node("external:javascript:react").is_some());
    }
}
