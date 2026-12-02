# 05 — Data Model

- **Graph** — nodes (files, symbols, modules) + edges (calls,
  dependencies, references, contains); schema under `schemas/`.
- **Symbols** — functions, types, imports per language AST.
- **Edges** — call, dependency, reference, containment relations.
- **Framework metadata** — detected framework per project.
- **Fixtures** — small per-language source fixtures driving tests.
- **Config** — analysis configuration (languages, frameworks, filters).
