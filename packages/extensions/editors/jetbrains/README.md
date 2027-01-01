# Tracers Dotenv for JetBrains IDEs

IntelliJ Platform plugin for [tracers](https://github.com/hieudoanm/tracers) —
dotenv (`.env`) editor support, a Kotlin port of the `@tracers/tracers-vscode`
extension. Built with the `org.jetbrains.intellij.platform` Gradle plugin.

## Features

- **File type** — `.env`, `.flaskenv`, `.env.*` (e.g. `.env.local`,
  `.env.production`) and `*.env` / `*.env.*` files get the Dotenv file type and
  icon.
- **Syntax highlighting** — hand-written line-oriented lexer mirroring
  `vscode/syntaxes/dotenv.tmLanguage.json`: `#` comments, `export` prefix, keys,
  `=`, quoted strings, bare and numeric values.
- **Validation** — `DotenvInspection` runs the Kotlin port of
  `vscode/src/dotenv.ts` on the current buffer (including unsaved changes) and
  reports structural issues: lines without `=`, missing/whitespace keys,
  duplicate keys, unterminated quotes.
- **Completion** — `DotenvCompletionContributor` suggests environment variable
  names collected from `.env*`/`*.env` files in the project (same globs and
  exclusions as the VS Code extension). Keys already defined in the current file
  are excluded; open unsaved buffers win over disk contents. Values are never
  shown.

## Settings

Settings → Tools → Tracers Dotenv:

- **Validate dotenv files** — on-the-fly structural diagnostics.
- **Complete environment variable names** — env-key completion.

## Build & run

```bash
cd packages/extensions/editors/jetbrains
./gradlew runIde       # sandbox IDE with the plugin installed
./gradlew buildPlugin  # → build/distributions/tracers-jetbrains-<version>.zip
./gradlew test         # JUnit4 tests (parser, key helpers, lexer)
./gradlew koverVerify  # 80% line/branch gate on non-excluded classes
```

The plugin targets IntelliJ IDEA Community 2024.3 (`IC-2024.3`); adjust the
platform version in `build.gradle.kts` to match your IDE.

## Layout

```text
src/main/
├── resources/META-INF/plugin.xml   # file type, highlighter, inspection, completion
├── resources/icons/dotenv.png      # file type icon (from the VS Code extension)
└── kotlin/com/tracers/idea/
    ├── DotenvLanguage.kt           # Language singleton
    ├── DotenvFileType.kt           # .env/.env.*/ *.env file type
    ├── DotenvTokens.kt             # IElementType set
    ├── DotenvLexer.kt              # line-oriented lexer (export/key/=/value)
    ├── DotenvSyntaxHighlighter.kt  # token → highlight attribute mapping
    ├── DotenvParser.kt             # pure parseEnv port (entries + issues)
    ├── DotenvKeys.kt               # extractKeys / isKeyPosition / collectKeys
    ├── DotenvInspection.kt         # validation LocalInspectionTool
    ├── DotenvCompletionContributor.kt  # env-key completion
    └── DotenvSettings*.kt          # validation/completion toggles
```
