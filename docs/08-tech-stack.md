# 08 — Tech Stack

| Layer     | Technology                                      |
| --------- | ----------------------------------------------- |
| Core      | Rust (Cargo workspace `crates/tracers-*`)       |
| Parsing   | Tree-sitter (40 languages)                      |
| Explorer  | D3.js + HTML5 Canvas                            |
| CLI       | `tracers-cli` — clap                            |
| Schema    | `schemas/` graph schema                         |
| Fixtures  | `examples/` per-language sources                |
| Landing   | Next.js static export → GitHub Pages            |
| Toolchain | `rust-toolchain.toml`, `rustfmt.toml`, Makefile |
| CI        | GitHub Actions → releases + Pages               |
