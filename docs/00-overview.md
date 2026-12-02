# 00 — Overview

Product vision and scope for `tracers`.

- **What it is:** a multi-language code intelligence and graph analysis
  tool — Tree-sitter parsing across 23 languages produces a unified graph
  of symbols, calls, dependencies, and references, viewable in an
  Obsidian-style D3/canvas explorer.
- **Why it exists:** understand codebase organization, follow call chains,
  inspect dependencies, and gauge change impact without an IDE.
- **Surfaces:** `crates/tracers-{core,parser,analysis,export,cli}`,
  `packages/landing`, `fixtures/`, `schemas/`.
- **Scope boundary:** static analysis only — no runtime instrumentation;
  Markdown support is opt-in (`--language markdown`).
