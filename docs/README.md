# tracers — Product Specification

Product strategy · Functional requirements · Architecture · Data model ·
Delivery roadmap

> This document is the product-strategy source. The normative implementation set
> is [`00`–`12`](#normative-documents). Where this document and the numbered
> documents disagree on implementation detail, the numbered documents govern.
> Existing flat docs (`spec.md`, `requirements.md`, `cli.md`, `quality.md`,
> `delivery.md`, `agents.md`) remain the detailed references.

## Normative documents

| #   | Document                                                 | Governs                                    |
| --- | -------------------------------------------------------- | ------------------------------------------ |
| 00  | [`00-overview.md`](00-overview.md)                       | Product vision and scope                   |
| 01  | [`01-requirements.md`](01-requirements.md)               | Functional/non-functional requirements     |
| 02  | [`02-features.md`](02-features.md)                       | User-visible behaviour                     |
| 03  | [`03-user-stories.md`](03-user-stories.md)               | User goals and acceptance scenarios        |
| 04  | [`04-architecture.md`](04-architecture.md)               | Crate boundaries, graph model, explorer    |
| 05  | [`05-data-model.md`](05-data-model.md)                   | Graph schema, nodes/edges, fixtures        |
| 06  | [`06-api-specification.md`](06-api-specification.md)     | CLI reference, config, graph schema        |
| 07  | [`07-ui-ux-design.md`](07-ui-ux-design.md)               | Visual graph explorer UX, landing site     |
| 08  | [`08-tech-stack.md`](08-tech-stack.md)                   | Allowed technologies and dependency policy |
| 09  | [`09-testing-strategy.md`](09-testing-strategy.md)       | Test layers, fixtures, acceptance criteria |
| 10  | [`10-implementation-plan.md`](10-implementation-plan.md) | Phased delivery plan                       |
| 11  | [`11-deployment.md`](11-deployment.md)                   | CI, releases, GitHub Pages                 |
| 12  | [`12-operations.md`](12-operations.md)                   | Operations: monitoring, security, rollback |

---

## 1. Product vision

A high-performance, multi-language code intelligence and graph analysis
tool: analyse repositories into a unified graph of internal structure
and relationships — call chains, dependencies, symbol references,
change impact — with an Obsidian-style interactive visual explorer.

## 2. Target users

| Persona    | Primary need          | Desired outcome               |
| ---------- | --------------------- | ----------------------------- |
| Developer  | Understand a codebase | Graph explorer + CLI queries  |
| Maintainer | Assess change impact  | Dependency/reference analysis |

## 3. Scope and priorities

- **P0** — Tree-sitter parsing (23 languages), unified graph model,
  CLI analysis/export, D3/canvas visual explorer, framework detection.
- **P1** — Additional languages, deeper framework semantics.

## 4. Functional requirements

See [`01-requirements.md`](01-requirements.md).

## 5. User journeys

### Journey A — Explore a codebase

1. `tracers <repo>` → builds the graph → open the visual explorer →
   hover/search/filter nodes and edges.

### Journey B — Trace impact

1. Query symbols/references/dependencies via CLI → export graph data.

## 6. Application surface

| Surface            | Purpose                             |
| ------------------ | ----------------------------------- |
| `crates/tracers-*` | core, parser, analysis, export, cli |
| `packages/landing` | Next.js site → GitHub Pages         |
| `fixtures/`        | Test fixtures                       |
| `schemas/`         | Graph schema                        |
| `docs/`            | Flat detailed docs + this spec set  |

## 7. Technical architecture

See [`04-architecture.md`](04-architecture.md) and `docs/spec.md`.

## 8. Current implementation status

Full crate suite + explorer + landing implemented; 23 languages via
Tree-sitter; framework detection; fixtures + schemas in repo.

## 9. Non-functional requirements

See [`01-requirements.md`](01-requirements.md).

## 10. Design and UX

See [`07-ui-ux-design.md`](07-ui-ux-design.md).

## 11. Testing strategy

See [`09-testing-strategy.md`](09-testing-strategy.md).

## 12. Deployment

See [`11-deployment.md`](11-deployment.md) and [`12-operations.md`](12-operations.md).

## 13. Contributing

See [`CONTRIBUTING.md`](../CONTRIBUTING.md) and [`AGENTS.md`](../AGENTS.md).

## 14. License

See [LICENSE](../LICENSE) (MIT).
