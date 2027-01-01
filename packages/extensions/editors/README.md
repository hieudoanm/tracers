# packages/extensions/editors

Editor integrations for tracers. Each subdirectory is a standalone package for
one editor surface; they do not share code.

| Directory | Editor          | Package                   | Status                                                        |
| --------- | --------------- | ------------------------- | ------------------------------------------------------------- |
| `vscode/` | VS Code / forks | `@tracers/tracers-vscode` | dotenv language support (syntax, diagnostics, key completion) |

`@tracers/tracers-vscode` is a drop-in replacement for `mikestead.dotenv`: it
contributes the `dotenv` language (extending VS Code's built-in coverage to
`*.env.*` names), a TextMate grammar, structural diagnostics, and env-key
completion collected from `.env*` files in the workspace.
