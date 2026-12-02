# 04 — Architecture

See `docs/spec.md` for the authoritative design.

- **`crates/tracers-parser`** — Tree-sitter parsing per language → ASTs.
- **`crates/tracers-core`** — shared types, graph model, config.
- **`crates/tracers-analysis`** — call chains, dependencies, references,
  impact analysis, framework detection.
- **`crates/tracers-export`** — graph export formats.
- **`crates/tracers-cli`** — thin `tracers` binary.
- **Visual explorer** — D3.js + HTML5 Canvas frontend (ego-network
  hover, search, filtering) served/emitted by the tool.
- **`packages/landing`** — Next.js marketing/docs site → GitHub Pages.
- **`fixtures/`** — parser/analysis test fixtures; **`schemas/`** — graph
  schema.
