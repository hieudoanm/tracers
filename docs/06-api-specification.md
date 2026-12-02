# 06 — API Specification

See `docs/cli.md` for the full CLI reference.

## CLI (`tracers`)

- Analyse a repository → build the unified graph.
- Export graph data; open the visual explorer.
- `--language markdown` opts into Markdown parsing.
- Config file support for languages/frameworks/filters.

## Graph schema

`schemas/` defines the node/edge model exported by `tracers-export`.

## Site routes

`packages/landing` static export → GitHub Pages.
