# packages/extensions — tracers editor extensions

Editor integrations for [tracers](../../README.md), the code-intelligence /
static-analysis toolkit. Currently these provide **dotenv (`.env`) editor
support** across all three editors — see each subdirectory's `AGENTS.md` for
details.

## Layout

- `editors/vscode/` (`@tracers/tracers-vscode`) — VS Code extension replacing
  `mikestead.dotenv`: dotenv grammar, structural diagnostics, and env-key
  completion harvested from workspace `.env*` files. Pure parser/helpers in
  `src/dotenv.ts`/`src/envKeys.ts` covered by vitest.
- `editors/zed/` (`tracers-zed`) — Zed extension: declarative tree-sitter
  grammar + language configuration, plus a minimal `cdylib` (`wasm32-wasip2`)
  that only satisfies Zed's required wasm entry point — no Rust-side behaviour.
- `editors/jetbrains/` (`tracers-jetbrains`) — IntelliJ Platform plugin
  (Kotlin): file types + highlighting for `.env`, `.flaskenv`, `.env.*` and
  `*.env` / `*.env.*`; modeled on the VS Code extension.

## Commands

Run inside each editor directory:

```bash
pnpm install && pnpm build && pnpm typecheck && pnpm lint   # vscode
cargo build --target wasm32-wasip2                          # zed
./gradlew build                                             # jetbrains
```

## Conventions

- Keep the three editors' file-type globs and diagnostic behaviour aligned — the
  VS Code extension is the reference implementation.
- Zed's extension is intentionally declarative; do not add Rust logic unless
  Zed's API requires it.
