# AGENTS.md — `packages/extensions/editors/zed`

Zed extension for tracers dotenv support: a declarative extension — a
tree-sitter grammar plus a language configuration — with a minimal Rust `cdylib`
(`wasm32-wasip2`) that only satisfies Zed's required wasm entry point. There is
no Rust-side behaviour.

## Layout

| Path                                    | Holds                                                             |
| --------------------------------------- | ----------------------------------------------------------------- |
| `extension.toml`                        | Zed manifest: id `tracers`, `[[languages]]`, `[grammars.dotenv]`  |
| `Cargo.toml` / `src/lib.rs`             | cdylib crate; empty `Extension` impl (`zed_extension_api =0.7.0`) |
| `languages/dotenv/`                     | `config.toml` (name, path_suffixes, comments) + `highlights.scm`  |
| `grammars/@tracers/tree-sitter-dotenv/` | `grammar.js` + generated `src/` (parser.c, grammar.json, …)       |
| `Makefile`                              | `build` / `package` / `clean`                                     |
| `download/`                             | `extension-zed-tracers.tar.gz` release artifact (gitignored)      |

## Commands

```bash
make build      # wasm32-wasip2 release build
make package    # → download/extension-zed-tracers.tar.gz
```

Regenerate the parser after editing `grammar.js`:

```bash
cd grammars/@tracers/tree-sitter-dotenv && pnpm generate && pnpm test
```

## Conventions

- Build target is **`wasm32-wasip2`**. Keep `Cargo.lock` committed — Zed builds
  from source.
- The crate is **excluded** from the root Cargo workspace
  (`exclude = ["packages/extensions/editors/zed"]` in root `Cargo.toml`) — it is
  standalone like `api-zed`.
- Zed extensions cannot ship TextMate grammars — the tree-sitter grammar in
  `grammars/` is required. `[grammars.dotenv] repository = "file://./…"` is the
  local-sideload convention used by `mars`; a published extension would point at
  a git URL instead.
- Generated parser sources (`src/parser.c`, `grammar.json`, `node-types.json`)
  **are committed** — Zed expects a buildable grammar repo.
- `path_suffixes` cannot express `.env.*`/`*.env.*` globs — those names need
  `"file_types"` in the user's Zed settings (documented in `config.toml`).
- Grammar notes: `bare_value` uses `token(prec(1, …))` to win the lexical tie
  against `key` after `=`; quotes are excluded as its first char so strings
  reach the string rules; `$` is excluded from the plain chunk so `${…}`
  interpolation parses (a lone `$` falls back to an anonymous token). Inline `#`
  inside a bare value stays part of the value.
- Release artifact name is fixed: `extension-zed-tracers.tar.gz`.

## Validation

- `cd grammars/@tracers/tree-sitter-dotenv && pnpm test` — corpus tests must
  pass.
- `make build` for `wasm32-wasip2` must pass; `make package` must produce a
  tarball without `node_modules`/`target`.
