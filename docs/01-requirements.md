# 01 — Requirements

## Functional requirements

- **FR-1** Parse 23 languages via Tree-sitter (TS/TSX, JS/JSX, Python,
  Go, Rust, Kotlin, Swift, Java, C#, PHP, Ruby, C, C++, Dart, Scala, R,
  Zig, MATLAB, GDScript, Bash; Markdown opt-in).
- **FR-2** Build a unified graph of internal structure and relationships.
- **FR-3** Follow function call chains; inspect dependencies; explore
  symbol references; determine change impact.
- **FR-4** Framework detection: React, Vue, Angular, Express, Next.js,
  NestJS, Svelte, SvelteKit, Nuxt, Hono, tRPC, Prisma, Drizzle.
- **FR-5** Interactive visual explorer: D3.js + HTML5 Canvas, physics,
  ego-network hover, search, filtering.
- **FR-6** CLI analysis + export; config support; `schemas/` graph
  schema.
- **FR-7** Landing site → GitHub Pages.

## Non-functional requirements

- **NFR-1** High-performance Rust implementation; `cargo test` +
  clippy/fmt clean.
- **NFR-2** Deterministic analysis — same repo → same graph.
- **NFR-3** Graph schema is versioned under `schemas/`.
- **NFR-4** `rust-toolchain.toml`/`rustfmt.toml` pinned; fixtures drive
  parser tests.
