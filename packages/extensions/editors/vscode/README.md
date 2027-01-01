# Tracers Dotenv

Syntax highlighting, validation and key completion for `.env` files — a
drop-in replacement for [`mikestead.dotenv`](https://github.com/mikestead/vscode-dotenv).

## Features

- **Syntax highlighting** — comments, `export` prefix, keys, `=`, quoted
  values with escapes/`${VAR}` interpolation, unquoted numbers.
- **File coverage** — `.env`, `*.env`, `.env.*` (e.g. `.env.local`,
  `.env.production`) and `*.env.*` names; anything else can be associated
  via `files.associations` → `"dotenv"`.
- **Diagnostics** — missing `=`, empty/whitespace-containing keys,
  unterminated quotes, duplicate keys (dotenv loaders keep the first
  value). Toggle with `tracers.dotenv.validation.enabled`.
- **Key completion** — suggests variable names collected from `.env*`
  files in the workspace, excluding keys already defined in the current
  file. Typing `=` accepts the suggestion and inserts the separator.
  Toggle with `tracers.dotenv.completion.enabled`.

Values are never shown in UI surfaces — only key names and the file they
came from.

## Install

```bash
code --install-extension hieudoanm.@tracers/tracers-vscode
```

Or build from source:

```bash
pnpm install
pnpm --filter @tracers/tracers-vscode package   # → vsix/extension-vscode-tracers.vsix
code --install-extension vsix/extension-vscode-tracers.vsix
```
