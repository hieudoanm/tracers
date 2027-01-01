# tracers — Zed extension

Syntax highlighting and language support for `.env` (dotenv) files in
[Zed](https://zed.dev).

## What it provides

- **Tree-sitter grammar** (`grammars/@tracers/tree-sitter-dotenv`) — comments,
  `export ` prefix, `KEY=VALUE` entries, single/double-quoted values with `\`
  escapes and `${VAR}` interpolation, bare values.
- **Language configuration** (`languages/dotenv`) — file-type detection, `#`
  line comments, indentation settings, and highlight queries mapping grammar
  nodes to Zed capture names.

## Install (local sideload)

```bash
make package   # → download/extension-zed-tracers.tar.gz
```

Then in Zed: `zed: install extension` → "Install from local file" (or place the
tarball where Zed expects local extensions).

## File detection

`path_suffixes` covers `*.env` and `*.dotenv` names. Zed does not support globs
there, so names like `.env.local` or `foo.env.production` need a `file_types`
entry in your Zed `settings.json`:

```json
"file_types": {
  ".env.*": "dotenv",
  "*.env.*": "dotenv"
}
```

## Grammar development

```bash
cd grammars/@tracers/tree-sitter-dotenv
pnpm generate   # regenerate src/ after editing grammar.js
pnpm test       # corpus tests in test/corpus/
```
