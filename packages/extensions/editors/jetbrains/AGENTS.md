# AGENTS.md — packages/extensions/editors/jetbrains

JetBrains (IntelliJ Platform) plugin for **Tracers Dotenv** — dotenv (`.env`)
editor support. Kotlin port of `packages/extensions/editors/vscode`
(`@tracers/tracers-vscode`); modeled on
`monkey/packages/extensions/editors/jetbrains`.

## Overview

- File type + syntax highlighting for `.env`, `.flaskenv`, `.env.*` and `*.env`
  / `*.env.*` files (registered via `extensions`, `fileNames` and `patterns` in
  `plugin.xml`).
- `DotenvInspection` — structural validation via `DotenvParser`, gated by the
  `validationEnabled` setting.
- `DotenvCompletionContributor` — env-key completion from project `.env*` files,
  gated by `completionEnabled`.

## Conventions

- Kotlin + `org.jetbrains.intellij.platform` Gradle plugin; platform is IntelliJ
  IDEA Community **2024.3**. Java toolchain 21. Gradle wrapper is committed
  (Gradle 9.9.3).
- `DotenvParser`, `DotenvKeys` and `DotenvLexer` are pure Kotlin (no IDE imports
  beyond `LexerBase`/`TokenType`) and must stay covered by JUnit — they are
  ports of `vscode/src/dotenv.ts` and `vscode/src/envKeys.ts`; keep behavior and
  messages identical to the TypeScript originals.
- Never surface env **values** in UI — completion details show source file names
  only.
- The plugin has no `ParserDefinition`: dotenv files get a plain-text PSI file
  carrying the `Dotenv` language, which is what the inspection and completion
  contributor key off (`file.language` / `language="Dotenv"`).
- Kover excludes `DotenvSettings*`, `DotenvInspection*`, `DotenvCompletion*`,
  `DotenvFileType`, `DotenvSyntaxHighlighter*` and `DotenvLanguage*`
  (IDE-bound); keep new pure logic in `DotenvParser.kt`, `DotenvKeys.kt` or
  `DotenvLexer.kt` with tests to stay above the 80% line/branch gate.
- Do not commit `.gradle/`, `build/`, `.intellijPlatform/`, `.idea/`.

## Commands

```bash
cd packages/extensions/editors/jetbrains
./gradlew test          # JUnit4 tests (parser, key helpers, lexer)
./gradlew buildPlugin   # plugin zip in build/distributions/
./gradlew runIde        # sandbox IDE (downloads IC on first run)
./gradlew koverVerify   # coverage gate
```

## Validation

`./gradlew test koverVerify` must pass before packaging.
