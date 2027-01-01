# AGENTS.md — packages/extensions/editors/vscode

VS Code extension (`@tracers/tracers-vscode`, publisher `hieudoanm`) — dotenv
language support replacing `mikestead.dotenv`: grammar, structural
diagnostics, and env-key completion from workspace `.env*` files.

## Structure

- `src/dotenv.ts` — pure parser: entries + structural issues. No vscode
  imports; fully covered by vitest.
- `src/envKeys.ts` — pure helpers: `extractKeys`, `isKeyPosition`,
  `collectKeys`.
- `src/diagnostics.ts` — `DiagnosticCollection` wiring; `diagnosticsFor()`
  is the testable seam.
- `src/completion.ts` — `EnvKeyCompletionProvider`: workspace env-file
  scan (cached per uri, invalidated on save/create/delete/rename), open
  unsaved buffers override disk contents.
- `src/extension.ts` — activation wiring only.
- `syntaxes/dotenv.tmLanguage.json` — TextMate grammar (scope
  `source.dotenv`, same scope as VS Code's built-in dotenv grammar so this
  one takes precedence for the language).
- `language-configuration.json` — `#` comments, bracket/quote pairs.

## Commands

```bash
pnpm --filter @tracers/tracers-vscode typecheck
pnpm --filter @tracers/tracers-vscode lint
pnpm --filter @tracers/tracers-vscode test
pnpm --filter @tracers/tracers-vscode build      # tsc → out/
pnpm --filter @tracers/tracers-vscode package    # → vsix/extension-vscode-tracers.vsix
```

## Conventions

- `package.json` is public API: the `dotenv` language id, grammar
  `scopeName`, configuration keys (`tracers.dotenv.*`) and file
  associations must stay in sync with `src/`.
- Keep the `dotenv` language `id` — VS Code's built-in dotenv extension
  registers the same id; contributions merge.
- Strict TS, no `any`, arrow-function style (`func-style` lint), dispose
  every registration through the extension context, files ≤200 lines.
- Never surface env **values** in UI (hover/completion detail shows key
  names and source file names only) — values are secrets.
- Tests: vitest, node environment; `vscode` is mocked in
  `vitest.setup.ts` — extend the mock rather than importing the real API.

## Validation

`typecheck` + `lint` + `test` + `build` + `package` must pass; the vsix
must include `out/`, `syntaxes/`, `language-configuration.json` and
`icons/`.
