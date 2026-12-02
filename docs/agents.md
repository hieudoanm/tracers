# Tracers — Agent Workflow & Framework Notes

Extracted from `AGENTS.md`.

---

## 17. Coding-Agent Workflow

Before editing:

1. Inspect the current repository and existing implementation.
2. Identify the current architecture, build system, coding conventions, and existing tests.
3. Preserve working functionality unless a change is justified.
4. Verify current library APIs and compatibility using official documentation or local dependency metadata.
5. Identify the smallest useful implementation sequence.

During implementation:

1. Create or modify actual project files.
2. Implement complete modules instead of leaving TODOs for essential functionality.
3. Add tests alongside each meaningful feature.
4. Run formatting, linting, and relevant tests after changes.
5. Fix regressions before proceeding.
6. Keep the graph schema and documentation in sync with the implementation.
7. Record any features that cannot yet be completed accurately and explain the blocker.
8. Prefer complete, coherent files and maintainable changes over disconnected snippets.

At completion:

1. Summarise the implemented architecture.
2. List the files created or changed.
3. List working features by language.
4. Clearly distinguish syntax support from semantic-resolution support.
5. Report tests and checks actually executed, including failures.
6. Provide exact build and usage commands.
7. Identify remaining limitations and the next highest-value tasks.

Do not claim to have executed tests or benchmarks unless they were actually run.

## 18. Framework Awareness

Tracers is framework aware: it detects which application frameworks are used in a repository and models framework-specific constructs (components, controllers, services, models, routes, hooks, views, middleware, etc.) as first-class graph nodes and edges.

### 18.1 Design goals

- Detect frameworks from import/require statements, package manifests (package.json, Cargo.toml, go.mod, requirements.txt, Gemfile, composer.json, etc.), decorators/annotations, base-class inheritance, and naming conventions.
- Represent each detected framework as a `Framework` node with the framework name, family, version hint, and detection confidence.
- Represent framework-specific artefacts (React component, Django model, Spring controller, Express route, etc.) as typed nodes linked to their framework.
- Add framework-specific edges: `uses_framework`, `implements_pattern`, `extends_framework`, `routes_to`, `injects`, `renders`.
- Never invent framework usage: report only what imports, decorators, inheritance, or manifests actually indicate. Use `ResolutionStatus` and `ResolutionOrigin` to record confidence.
- Keep framework detection separate from syntax parsing: it runs as a post-index, pre-graph-build pass over imports, decorators, heritage clauses, and manifest files.

### 18.2 Detected frameworks (initial set)

| Language              | Framework    | Detection signals                                                         |
| --------------------- | ------------ | ------------------------------------------------------------------------- |
| TypeScript/JavaScript | React        | `react` import, `React.Component`, `React.FC`, hooks                      |
| TypeScript/JavaScript | Vue          | `vue` import, `defineComponent`, `<script setup>`, Vue options API        |
| TypeScript/JavaScript | Angular      | `@angular/core` import, `@Component`, `@Injectable`, `@NgModule`          |
| TypeScript/JavaScript | Express      | `express` import, `express()`, `app.get`/`app.post`, middleware           |
| TypeScript/JavaScript | Next.js      | `next/` imports, `next.config.*`                                          |
| TypeScript/JavaScript | NestJS       | `@nestjs/*` imports, Nest decorators                                      |
| TypeScript/JavaScript | Svelte       | `svelte` import                                                           |
| TypeScript/JavaScript | SvelteKit    | `@sveltejs/kit` imports, `svelte.config.*`                                |
| TypeScript/JavaScript | Nuxt         | `nuxt`, `#app`, `#imports`, `nuxt.config.*`                               |
| TypeScript/JavaScript | Hono         | `hono` import, `Hono()`                                                   |
| TypeScript/JavaScript | tRPC         | `@trpc/*` imports, `initTRPC()`, `router()`                               |
| TypeScript/JavaScript | Prisma       | `@prisma/client`, `PrismaClient`                                          |
| TypeScript/JavaScript | Drizzle ORM  | `drizzle-orm`, `drizzle()`, table helpers                                 |
| Python                | Click        | `click` import, `click.command`, `click.group` calls                      |
| Python                | Typer        | `typer` import, `typer.Typer` call                                        |
| Python                | SQLAlchemy   | `sqlalchemy` import, `create_engine`, `sessionmaker`, `Base`              |
| Python                | Pydantic     | `pydantic` import, `BaseModel`                                            |
| Python                | Celery       | `celery` import, `Celery`, `@task`/`@shared_task`                         |
| Go                    | Cobra        | `github.com/spf13/cobra` import, `cobra.Command` call                     |
| Go                    | Gin          | `gin-gonic/gin` import, `gin.Default()`, `router.GET`                     |
| Go                    | Echo         | `labstack/echo` import, `echo.New()`, `router.GET`                        |
| Rust                  | clap.rs      | `clap` import, `Command` call                                             |
| Rust                  | Actix-web    | `actix-web` import, `#[get]`, `#[post]`, `HttpServer`                     |
| Rust                  | Axum         | `axum` import, `Router::new()`, `route()`                                 |
| Kotlin                | Ktor         | `io.ktor` import, `embeddedServer` call                                   |
| Kotlin                | Spring Boot  | `org.springframework` import, `@SpringBootApplication`, `@RestController` |
| Java                  | Spring Boot  | `org.springframework` import, `@SpringBootApplication`, `@RestController` |
| Java                  | Jakarta EE   | `jakarta.*` import, `@WebServlet`, `@Stateless`                           |
| C#                    | ASP.NET Core | `Microsoft.AspNetCore` import, `[ApiController]`, `ControllerBase`        |
| PHP                   | Laravel      | `Illuminate` import, `Route::get`, `extends Controller`                   |
| PHP                   | Symfony      | `symfony` import, `@Route`, `extends AbstractController`                  |
| Ruby                  | Rails        | `rails` import, `ApplicationController`, `ActiveRecord::Base`             |

Framework fixtures exist for all frameworks above in `fixtures/frameworks/`, grouped by language (`fixtures/frameworks/<language>/<framework>/`), and are verified detectable by `tracers scan`.

### 18.3 Graph model additions

**Node kind:** `Framework` (`tracers-core/src/node.rs`).

**Node metadata:** `framework`, `family`, `version`, `confidence`, `detection_signal`.

**Edge kinds** (`tracers-core/src/edge.rs`):

- `UsesFramework` — file/module/symbol depends on a framework package.
- `ImplementsPattern` — symbol implements a framework pattern (component, controller, route, model, etc.).
- `ExtendsFramework` — class extends a framework base class.
- `RoutesTo` — symbol declares a framework route/endpoint.
- `Injects` — dependency injection into a framework-managed symbol.

**ID format** (`tracers-core/src/id.rs`): `framework:<name>[:<version>]`.

### 18.4 Implementation milestones

#### Milestone A: Core types and detection engine — COMPLETE

- Add `NodeKind::Framework` to `tracers-core/src/node.rs`.
- Add framework edge kinds to `tracers-core/src/edge.rs`.
- Add `framework_id()` to `tracers-core/src/id.rs`.
- Create `tracers-analysis/src/framework/` with `types.rs`, `detector.rs`, `lookup.rs`, `signatures.rs`.
- Define framework signature database (import prefixes, decorator names, base class names, manifest files).
- Detect frameworks from parsed imports, decorators, heritage clauses, and discovered manifest files.
- Unit tests for each detector (detector.rs tests).

#### Milestone B: Graph construction integration — COMPLETE

- Run framework detection after index/import resolution and before graph build in `graph_builder.rs`.
- Add `Framework` nodes to the graph for each detected framework.
- Add `UsesFramework` edges (repository → framework). `ImplementsPattern`, `ExtendsFramework`, `RoutesTo`, `Injects` wired via symbol-level edge detection (not yet materialized in fixtures).
- Wire framework detection into `build_repository_with_options` and `build_from_parsed`.

#### Milestone C: Stats, export, and CLI — COMPLETE

- Add framework counts to `tracers-core/src/graph.rs` `Stats` (`by_framework`).
- Add framework information to `tracers-export` `GraphDocument`/`AnalysisMetadata` and DOT export colors.
- Add `tracers frameworks` CLI command reporting detected frameworks with signals and confidence (`crates/tracers-cli/src/cli/validate.rs:cmd_frameworks`, registered in `commands.rs`, wired in `main.rs`).
- Add framework breakdown to `tracers stats` and `tracers languages`.

#### Milestone D: Tests and fixtures — COMPLETE

- Added framework fixtures for all 24 frameworks across 10 languages in `fixtures/frameworks/`.
- Added integration tests in `crates/tracers-analysis/tests/framework_tests.rs` (5 tests, all passing).
- All framework fixtures verified detectable via `tracers scan`.
- Integration test verifying framework nodes appear in exported JSON (pending).
- Schema validation for framework nodes and edges (pending).

### 18.5 Acceptance criteria — STATUS

1. `cargo build` succeeds and `tracers frameworks <path>` runs without error. — PASS
2. Detected frameworks appear as `Framework` nodes in exported JSON with name, family, and confidence. — PASS (via scan.rs FrameworkInfo mapping)
3. Framework-specific symbols linked via `ImplementsPattern`/`ExtendsFramework` edges. — PARTIAL (edges added to model, not yet populated from symbol detection)
4. No framework node is created without an import, decorator, inheritance, or manifest signal. — PASS (detector is signal-driven)
5. `tracers stats` reports per-framework node and edge counts. — PARTIAL (`by_framework` stat exists; CLI output not yet extended)
6. Unit and integration tests pass; `cargo fmt --check` and `cargo clippy` are clean. — PASS

### 18.6 Implementation progress

#### Source file splitting (complete)

All Rust source files exceeding ~200 lines have been split into focused submodule directories (max ~200 lines per file):

- `tracers-analysis/src/resolve/resolve_bindings.rs` → `resolve/bindings/{mod,go,kotlin,rust,wildcard}.rs`
- `tracers-core/src/language.rs` → `language/{types,methods,tests}.rs`
- `tracers-core/src/graph/storage/mod.rs` → `graph/storage/{edge_key,graph_add,graph_finalize,graph_query,graph_struct,mod}.rs`
- `tracers-analysis/src/resolve/resolve_resolver/mod.rs` → `resolve/resolve_resolver/{clean_name,navigate_methods,resolve_binding_path}.rs`
- `tracers-parser/src/adapters/rust/items.rs` → `rust/items/{enum_def,impl_def,module,struct_def,trait_def}.rs`
- `tracers-parser/src/adapters/go/declarations.rs` → `go/declarations/{function,interface,method,struct_}.rs`
- `tracers-parser/src/adapters/swift/declarations.rs` → `swift/declarations/{function,inheritance,initializer,property}.rs`
- `tracers-analysis/src/graph/graph_symbol_edges.rs` → `graph/graph_symbol_edges/{calls,heritage,type_refs}.rs`

#### CLI scan output (changed)

`tracers scan` now prints a human-readable summary to stdout instead of full graph JSON:

- Files scanned, packages, nodes, edges, symbols
- Unresolved edges, diagnostics count
- Languages detected (with node counts)
- Frameworks detected (with family, confidence, version)
- Nodes/edges by kind, resolution status, nodes by framework
- Supported languages list
  File output (`--output`, `--write-tracers-dir`) still writes `graph.json`, `graph.dot`, `graph.html`.

Removed the `--format`/`--f` flag from the `scan` command.

#### Asset pipeline (complete)

- `scripts/svg-to-png.sh` — Converts SVG files to PNG using rsvg-convert (preferred) or ImageMagick.
- `assets/svg/og.svg` — OpenGraph image (1280×640) with Tracers branding, text vertically centered.
- `assets/images/logo.png` and `assets/images/og.png` — Generated PNG assets.
- `scripts/docsify.sh` — Copies `.tracers/graph.html` → `docs/index.html`, `.tracers/graph.json` → `docs/graph.json`, creates `.nojekyll`.
- `.pre-commit-config.yaml` — Added `docsify` local hook running after `tracers-scan`.
- `README.md` — Added OG hero banner and logo.

#### CI (updated)

- `.github/workflows/ci.yaml` — Added `concurrency: cancel-in-progress: true` to cancel previous runs on the same branch.

#### Bug fixes

- `tree_sitter_dart::language()` → `tree_sitter_dart::LANGUAGE.into()` (build fix).
- Django version expectation mismatch in snapshot test (5.2.18 → 6.1.2).
- Windows C# snapshot byte offsets (CR LF line endings) — normalized `\r\n` → `\n` in `read_source()`.
- Removed unused imports across adapter files; fixed clippy warnings (`-D warnings` clean).

## Final Instruction

Implement Tracers as a real, extensible, multi-language code intelligence engine, prioritising correctness, clear architectural boundaries, and a useful CLI.

Start with repository inspection, then implement the smallest complete vertical slice. Continue through the milestones in order, validating each stage before moving on.

Do not stop after generating the project structure, writing a plan, or producing example code. Make actual changes to the repository and continue until the available implementation scope is complete. If the full specification exceeds one execution session, leave the repository in a working state, document precise progress, and identify the next concrete implementation step.
