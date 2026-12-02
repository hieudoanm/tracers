# AGENTS.md — crates/tracers-parser (`tracers-parser`)

File discovery, language detection, and Tree-sitter adapters for the 15
target languages (C, C++, C#, Dart, Go, Java, Kotlin, PHP, Python, R, Ruby,
Rust, Scala, Swift, TypeScript).

## Commands

```bash
cargo test -p tracers-parser
cargo clippy -p tracers-parser --all-targets -- -D warnings
```

## Conventions

- Per-language adapter contract is specified in `docs/requirements.md` —
  follow it for new languages.
- External language toolchains are optional and must degrade gracefully.
- `adapters/` holds per-language query files; `discovery/` holds file
  walking/ignore rules.

## Validation

`cargo test -p tracers-parser`; fixtures under `fixtures/` per language.
