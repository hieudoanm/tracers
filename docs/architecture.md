# Architecture — tracers

## Crates

| Crate              | Role                                        |
| ------------------ | ------------------------------------------- |
| `tracers-core`     | Shared types, graph model, config           |
| `tracers-parser`   | Tree-sitter parsing (23 languages)          |
| `tracers-analysis` | Call chains, deps, refs, impact, frameworks |
| `tracers-export`   | Graph export formats                        |
| `tracers-cli`      | `tracers` binary (clap)                     |

## Explorer

D3.js + HTML5 Canvas frontend — force-directed graph, ego-network hover,
search, filtering. Static assets; no server.

## Supporting dirs

- `fixtures/` — per-language test sources.
- `schemas/` — graph schema (export contract).
- `docs/` — flat detailed docs (`spec.md`, `cli.md`, `quality.md`,
  `delivery.md`, `requirements.md`, `agents.md`) + this spec set.
- `packages/landing` — Next.js site → GitHub Pages.

## Key decisions

- Tree-sitter for uniform multi-language parsing.
- Analysis produces a single unified graph — one model for calls, deps,
  refs, impact.
- Explorer is a static D3/canvas app — no backend.
- Deterministic analysis for reproducible graphs.
