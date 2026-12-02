//! Integration tests for framework detection on fixture repositories.

use std::path::PathBuf;

use tracers_analysis::framework::{FrameworkDetector, ManifestContents};
use tracers_analysis::graph::GraphBuilder;

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/frameworks")
}

#[test]
fn detects_react_on_fixture() {
    let path = fixtures_dir().join("typescript/react");
    let builder = GraphBuilder::new();
    let result = builder.build_repository(&path).unwrap();
    let names: Vec<&str> = result.frameworks.iter().map(|f| f.name.as_str()).collect();
    assert!(names.contains(&"react"), "expected react, got {names:?}");
    let react = result
        .frameworks
        .iter()
        .find(|f| f.name == "react")
        .unwrap();
    assert_eq!(react.display_name, "React");
    assert!(!react.signals.is_empty());
}

#[test]
fn detects_django_on_fixture() {
    let path = fixtures_dir().join("python/django");
    let builder = GraphBuilder::new();
    let result = builder.build_repository(&path).unwrap();
    let names: Vec<&str> = result.frameworks.iter().map(|f| f.name.as_str()).collect();
    assert!(names.contains(&"django"), "expected django, got {names:?}");
    let django = result
        .frameworks
        .iter()
        .find(|f| f.name == "django")
        .unwrap();
    assert_eq!(django.display_name, "Django");
    // Version comes from the fixture's requirements.txt — read it there so
    // dependency bumps (e.g. Renovate) don't require test edits.
    let requirements = std::fs::read_to_string(path.join("requirements.txt")).unwrap();
    let pinned = requirements
        .lines()
        .find_map(|l| l.trim().strip_prefix("django=="))
        .expect("fixture requirements.txt must pin django==<version>");
    assert_eq!(django.version.as_deref(), Some(pinned));
}

#[test]
fn detects_express_on_fixture() {
    let path = fixtures_dir().join("javascript/express");
    let builder = GraphBuilder::new();
    let result = builder.build_repository(&path).unwrap();
    let names: Vec<&str> = result.frameworks.iter().map(|f| f.name.as_str()).collect();
    assert!(
        names.contains(&"express"),
        "expected express, got {names:?}"
    );
    let express = result
        .frameworks
        .iter()
        .find(|f| f.name == "express")
        .unwrap();
    assert_eq!(express.display_name, "Express");
}

#[test]
fn detects_actix_web_on_fixture() {
    let path = fixtures_dir().join("rust/actix-web");
    let builder = GraphBuilder::new();
    let result = builder.build_repository(&path).unwrap();
    let names: Vec<&str> = result.frameworks.iter().map(|f| f.name.as_str()).collect();
    assert!(
        names.contains(&"actix-web"),
        "expected actix-web, got {names:?}"
    );
    let actix = result
        .frameworks
        .iter()
        .find(|f| f.name == "actix-web")
        .unwrap();
    assert_eq!(actix.display_name, "Actix Web");
}

#[test]
fn nextjs_use_router_does_not_detect_nuxt() {
    use tracers_core::Language;
    use tracers_parser::SyntaxParser;

    let mut parser = SyntaxParser::new().unwrap();
    let parsed = parser
        .parse(
            "app/page.tsx",
            Language::Tsx,
            "import { useRouter } from 'next/navigation';\nexport default function Page() {\n  const router = useRouter();\n  return null;\n}\n",
        )
        .unwrap();
    let detector = FrameworkDetector::new();
    let result = detector.detect(
        std::path::Path::new("."),
        &[parsed],
        &ManifestContents::empty(),
    );
    let names: Vec<&str> = result.frameworks.iter().map(|f| f.name.as_str()).collect();
    assert!(!names.contains(&"nuxt"), "nuxt false positive: {names:?}");
}

#[test]
fn detector_manifest_only_detection() {
    let mut manifests = ManifestContents::empty();
    manifests.files.insert(
        "package.json".to_string(),
        r#"{"dependencies": {"vue": "^3.3.0"}}"#.to_string(),
    );
    let detector = FrameworkDetector::new();
    let result = detector.detect(std::path::Path::new("."), &[], &manifests);
    let names: Vec<&str> = result.frameworks.iter().map(|f| f.name.as_str()).collect();
    assert!(names.contains(&"vue"), "expected vue, got {names:?}");
}
