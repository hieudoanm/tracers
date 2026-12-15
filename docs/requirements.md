# Tracers — Functional Requirements & Language Adapters

Extracted from `AGENTS.md`.

---

## 5. Functional Requirements

### 5.1 Repository discovery

Tracers must accept a repository path and discover supported source files.

Requirements:

- Respect `.gitignore` by default.
- Exclude `.git`, build outputs, generated code, vendored dependencies, caches, and common dependency directories by default.
- Allow explicit include and exclude patterns.
- Allow users to override relevant defaults.
- Detect supported languages by file extension and, where necessary, project metadata.
- Recognise common source extensions, including `.ts`, `.tsx`, `.js`, `.jsx`, `.py`, `.go`, `.rs`, `.kt`, `.kts`, `.swift`, `.java`, `.cs`, `.php`, and `.rb`.
- Avoid following symbolic links by default.
- Handle unreadable files and malformed source safely.
- Report scanned, skipped, failed, and unsupported files.
- Support monorepos and repositories containing multiple languages.
- Avoid scanning binary files.
- Avoid unexpectedly traversing enormous generated directories.

All traversal and exclusion rules must be documented and tested.

### 5.2 Syntax parsing

Parse source files into a common intermediate representation.

Extract, where supported:

- Files.
- Modules and packages.
- Namespaces.
- Classes.
- Structs.
- Interfaces.
- Traits.
- Enums.
- Functions.
- Methods.
- Constructors.
- Variables and constants.
- Imports and exports.
- Type aliases.
- Implementations and extensions.
- Inheritance and interface implementations.
- Function call expressions.
- Attribute and decorator declarations.
- References to symbols.
- Relevant language-specific constructs.

Not every construct exists in every language. Each adapter must map language-specific syntax into common concepts without discarding important metadata.

Each extracted symbol should include:

- A stable identifier.
- A symbol kind.
- A name.
- A qualified name when available.
- A repository-relative file path.
- A source range.
- A language identifier.
- Optional parent symbol.
- Optional signature and type metadata.
- Export or visibility information where applicable.

Use byte offsets internally when required by parser APIs, and define a consistent convention for line and column positions in exported data.

### 5.3 Unified graph model

Model a repository as a directed, attributed graph.

A node represents a source-code entity.

An edge represents a relationship between entities.

Support at least these node kinds:

- `repository`
- `file`
- `module`
- `package`
- `namespace`
- `class`
- `struct`
- `interface`
- `trait`
- `enum`
- `function`
- `method`
- `constructor`
- `variable`
- `constant`
- `type`
- `property`
- `parameter`
- `external_symbol`
- `unknown`

Support at least these relationship kinds:

- `contains`
- `imports`
- `exports`
- `calls`
- `references`
- `inherits`
- `implements`
- `uses_type`
- `defines`
- `overrides`
- `depends_on`

Use a consistent naming convention in the actual Rust types and JSON schema.

The graph model must support adding new node and edge kinds without requiring a redesign of the engine.

### 5.4 Stable identity

Do not use transient array indices as public symbol identifiers.

Create stable identifiers using a documented strategy based on repository-relative paths, qualified names, symbol kinds, and disambiguating information such as source positions or signatures.

Requirements:

- Identifiers must remain deterministic for unchanged source and configuration.
- Distinguish overloads and same-named local symbols.
- Handle anonymous functions and closures.
- Avoid collisions between files and modules.
- Avoid machine-specific absolute paths in portable graph exports.
- Document which edits can cause identifiers to change.
- Keep display labels separate from canonical IDs.

Do not promise perfectly stable identity when code is moved, renamed, or structurally changed unless a robust identity mechanism actually supports it.

### 5.5 Symbol resolution

Implement a layered symbol-resolution strategy.

Resolution should consider:

1. Lexical scope.
2. Local declarations.
3. Imports and exports.
4. Module and package boundaries.
5. Qualified names.
6. Type information when available.
7. Language-specific rules.
8. External dependencies when their metadata is available.

Distinguish at least:

- Resolved internal relationships.
- Resolved external relationships.
- Unresolved relationships.
- Ambiguous relationships.
- Syntax-only inferences.

Each relationship should record its origin and resolution status where relevant.

Do not connect two same-named functions merely because their names match.

When a relationship cannot be resolved, preserve useful information without inventing a target symbol.

### 5.6 Function call graph

Build a call graph containing functions and methods and the relationships between them.

Requirements:

- Identify direct function calls.
- Identify method calls where resolvable.
- Handle qualified calls.
- Handle constructors.
- Handle imported functions.
- Handle calls across files and modules.
- Preserve source locations of call sites.
- Support multiple call sites between the same pair of symbols.
- Distinguish known targets from possible or unresolved targets.
- Support recursive calls.
- Support mutually recursive functions.
- Avoid claiming complete call coverage for dynamic dispatch or reflective calls that cannot be resolved statically.

Where multiple call sites exist, represent them consistently. Either aggregate them into a single edge with multiple source locations or preserve individual call-site relationships in a dedicated structure. Document the choice and ensure the JSON schema can represent it.

For dynamic dispatch, function pointers, callbacks, reflection, dynamic imports, and other difficult cases, provide conservative results and explicit uncertainty.

### 5.7 Dependency graph

Analyse:

- File-to-file dependencies.
- Module imports.
- Package dependencies.
- External package dependencies when metadata is available.
- Type dependencies.
- Cross-module references.
- Inheritance and implementation relationships.

Support dependency traversal, cycle detection, and identification of highly connected modules.

Distinguish direct dependencies from transitive dependencies.

Do not report a package dependency as a function call.

### 5.8 Graph queries

Implement a reusable query API in the core engine.

Support:

- Find a node by ID.
- Find nodes by name or qualified name.
- Find callers of a function.
- Find callees of a function.
- Find all references to a symbol.
- Find direct dependencies of a file or module.
- Find transitive dependencies.
- Find reverse dependencies.
- Find paths between two nodes.
- Find nodes reachable from a given node.
- Detect strongly connected components and dependency cycles.
- Find symbols that have no incoming call relationships, with clearly documented limitations.
- Filter nodes and edges by language, kind, file, relationship type, and resolution status.

Queries must operate on indexed graph data where appropriate. Avoid scanning every node for common lookups.

Provide depth limits and result limits for expensive traversals.

### 5.9 Impact analysis

Implement a basic impact-analysis command.

Given a file or symbol, identify:

- Direct dependents.
- Transitive dependents.
- Callers affected by changes.
- Related types and interfaces.
- Dependency paths explaining why a node is included.

Clearly separate graph reachability from claims about actual runtime impact.

The first version should provide static impact analysis only. Do not claim to know whether a change will break production behaviour.

### 5.10 Incremental analysis

Design for incremental analysis from the beginning, but implement it in stages.

First implement reliable full scans.

Then add caching based on:

- File content hashes.
- Parser and analyzer versions.
- Configuration.
- Relevant dependency information.
- Semantic-analysis environment where necessary.

When a file changes, invalidate affected syntax data and all dependent semantic results that may no longer be valid.

Do not use modification timestamps as the sole correctness mechanism.

Ensure cached and uncached analyses produce equivalent graph results.

If complete incremental semantic invalidation is not yet reliable, prefer a conservative rescan over incorrect cached results.

### 5.11 Diagnostics

Provide structured diagnostics for:

- Parse errors.
- Unsupported syntax.
- Missing language tooling.
- Unresolved imports.
- Ambiguous symbols.
- Failed external analyzer invocations.
- Invalid configuration.
- Unreadable files.
- Partial analysis.

Diagnostics must include relevant file paths and source positions when available.

A partially analysed repository should still produce useful output when safe.

The CLI must clearly distinguish successful complete analysis, successful partial analysis, and fatal failures.

## 6. Language Adapter Contract

Implement a common language adapter interface.

The interface should expose capabilities such as:

- Language detection.
- Syntax parsing.
- Symbol extraction.
- Import and export extraction.
- Call-site extraction.
- Reference extraction.
- Optional semantic resolution.
- Diagnostics.
- Incremental invalidation dependencies.

Use Rust traits and typed data structures instead of a collection of unstructured JSON objects inside the core engine.

The common contract must not force every language to implement capabilities that it cannot support.

Track capabilities separately, for example:

- Syntax parsing available.
- Symbol extraction available.
- Import resolution available.
- Type-aware resolution available.
- Call resolution available.
- Cross-file references available.

Expose those capabilities through a CLI command or analysis metadata.

### Generic adapter

Languages without a dedicated adapter use the shared heuristic adapter
(`tracers-parser/src/adapters/generic.rs`): tree-sitter node-kind names
are classified into symbol kinds (functions, types, modules, properties),
names are recovered from declaration-position nodes, and language-specific
macro forms (Elixir `def*`, Lisp `defun`-style lists, Nix bindings) are
handled explicitly. These languages report `symbols=true` but
`imports`/`calls`/`cross-file=false` in the capability matrix — symbol
edges are `contains`/`defines` only, never inferred calls.

### TypeScript

Implement support for:

- `.ts` and `.tsx`.
- JavaScript companion files where configured.
- ES module imports and exports.
- Named and default exports.
- Re-exports.
- Aliases.
- Classes, interfaces, functions, methods, and types.
- Type aliases and type references.
- Direct function calls.
- Imported function calls.
- Method calls where semantic resolution permits.
- Project references and path aliases where supported.
- `tsconfig.json` and relevant module-resolution rules.
- Package boundaries and workspace layouts.

Use Tree-sitter for syntax extraction and the TypeScript Compiler API for semantic analysis.

Keep the Rust engine as the source of truth for the unified graph. The TypeScript integration should return structured semantic facts, not implement a competing graph database.

### Python

Implement support for:

- Functions and methods.
- Classes and inheritance.
- Imports and aliases.
- Relative imports.
- Package and module relationships.
- Direct calls.
- Decorators.
- Type annotations.
- References that can be resolved statically.

Use Python AST facilities where appropriate for semantic enrichment. If a Python helper is needed, make its invocation explicit, version-aware, and optional for basic syntax parsing.

Handle dynamic imports, monkey-patching, decorators, and dynamic attribute access conservatively.

### Go

Implement support for:

- Packages and modules.
- Imports and aliases.
- Functions and methods.
- Structs, interfaces, and types.
- Method sets and interface implementations where resolvable.
- Function calls.
- Receiver methods.
- Type references.
- Workspace and module boundaries.

Use Go's parser and type-checking facilities when available.

Do not require Go tooling for basic syntax parsing.

### Rust

Implement support for:

- Modules.
- Crates.
- Functions and methods.
- Structs, enums, traits, and implementations.
- `use` declarations.
- Re-exports.
- Traits and trait implementations.
- Generic types and functions.
- Method calls where resolvable.
- Macro-related syntax to the extent supported.
- Workspace relationships and crate dependencies.

Use Tree-sitter for initial parsing and consider `syn` for syntax-level enrichment.

Investigate rust-analyzer or compiler-assisted semantic analysis for reliable symbol resolution.

Do not claim full macro expansion or type-aware resolution without implementing it.

### Kotlin

Implement support for:

- Packages and imports.
- Classes, objects, interfaces, and data classes.
- Functions and methods.
- Properties.
- Constructors.
- Inheritance and interface implementations.
- Extension functions.
- Type aliases.
- Function calls and references.
- Gradle project and module relationships where practical.

Use Tree-sitter for syntax-level analysis and integrate Kotlin compiler or IDE analysis facilities for semantic resolution where feasible.

Handle overloads, extension functions, and JVM interoperability conservatively.

### Swift

Implement support for:

- Modules and imports.
- Classes, structs, enums, protocols, and extensions.
- Functions and methods.
- Initializers.
- Properties and computed properties.
- Protocol conformance.
- Type references.
- Function calls and method calls.
- Swift package relationships.
- Relevant access-control declarations.

Use Tree-sitter for syntax-level analysis and SwiftSyntax, SourceKit, or compiler-assisted tooling for deeper semantic resolution.

Handle overloads, protocol dispatch, extensions, and dynamic dispatch without inventing targets.

### Java

Implement support for:

- Packages and single-type / on-demand imports (`import package.*`, `import static`).
- Classes, abstract classes, interfaces, and enums.
- Methods, constructors, and field declarations (constants and properties).
- Inheritance (`extends`) and interface implementations (`implements`).
- Method invocations, direct calls, and object instantiations (`new`).
- Parameter and return type references.
- Visibility modifiers (`public`, `protected`, `private`, package-private).

Use Tree-sitter for syntax-level analysis and Java compiler / symbol table tools for semantic resolution where feasible.

### C#

Implement support for:

- Namespaces (file-scoped and block-scoped) and `using` directives (including static and alias usings).
- Classes, structs, interfaces, and enums.
- Methods, constructors, properties, and fields.
- Base class inheritance and interface implementations.
- Method invocations and object creations.
- Parameter and return type references.
- Visibility and modifier extraction (`public`, `internal`, `private`, `protected`).

Use Tree-sitter for syntax-level analysis and Roslyn-based analysis facilities where feasible.

### PHP

Implement support for:

- Namespaces and `use` declarations (including aliased imports).
- Classes, abstract classes, interfaces, traits, and enums.
- Methods, functions, properties, and constants.
- Class inheritance (`extends`) and interface implementations (`implements`).
- Method calls, function invocations, and static calls.
- Type references in parameters and return types.

Use Tree-sitter for syntax-level analysis and static PHP AST/reflection facilities where feasible.

### Ruby

Implement support for:

- Modules and classes.
- Methods (instance methods and singleton/class methods `def self.foo`).
- Constants and global references.
- Module inclusions and class inheritance (`class Foo < Bar`).
- Method calls, command calls, and `require` / `require_relative` dependencies.
- Dynamic method definition handled conservatively without fabricating ungrounded targets.

Use Tree-sitter for syntax-level analysis and Prism / Ruby AST facilities where feasible.
