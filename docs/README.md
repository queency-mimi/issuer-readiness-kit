# Documentation

## Kit-wide

- [Product](PRODUCT.md): who it is for and what gets built next
- [Gates](GATES.md): what the kit must never claim or do
- [Milestones](../MILESTONES.md): roadmap and current status
- [Migration map](MIGRATION.md): where each source file landed
- [ADR-0001](adr/ADR-0001-monorepo.md): why one repository

## Bridge

- [rail](rail/README.md): burn-and-mint between Stellar and Monad testnet

## Per tool

Each tool has one document: an overview, then sections for the demo, specification, architecture, tasks, testing, risks, prior art, sources and deploy checklist.

| Tool | Document | Also |
|---|---|---|
| dtc-kit | [dtc-kit/README.md](dtc-kit/README.md) ([specification](dtc-kit/README.md#specification-normative)) | [readiness pack](dtc-kit/readiness-pack/README.md) |
| preflight-harness | [preflight-harness/README.md](preflight-harness/README.md) ([specification](preflight-harness/README.md#specification-normative)) | [findings 2026-11-08](preflight-harness/FINDINGS-2026-11-08.md) |
| maker-checker | [maker-checker/README.md](maker-checker/README.md) ([specification](maker-checker/README.md#specification-normative)) | - |
| holders-at-ledger | [holders-at-ledger/README.md](holders-at-ledger/README.md) ([specification](holders-at-ledger/README.md#specification-normative)) | - |
| token-invariants | [token-invariants/README.md](token-invariants/README.md) ([specification](token-invariants/README.md#specification-normative)) | - |

## Reading the per-tool documents

Each tool was written as a standalone project and its documents are kept as written, including dated status notes and test counts. Where they name a path inside the project, read it as follows:

| In a tool's document | In this repository |
|---|---|
| `crates/<x>`, `packages/<x>` | `crates/<tool>-<x>`, `packages/dtc-kit-<x>` (preflight-harness and maker-checker are one package each, `packages/<tool>/`) |
| `fixtures/`, `schemas/`, `scripts/` | `fixtures/<tool>/`, `schemas/<tool>/`, `scripts/<tool>/` (preflight-harness and maker-checker scripts are in their package) |
| `SPEC.md`, `TASKS.md`, `RISKS.md` and the other project documents | sections of `docs/<tool>/README.md` (Specification, Tasks, Risks, ...); they were separate files until 2026-12-07 |
| `docs/GATES.md` | [`docs/GATES.md`](GATES.md) |

The standalone planning documents (`AGENTS.md`, `BUILD-PLAN.md`, `MVP-PLAN.md`, `PITCH.md`) were removed from this repository later; git history keeps them. Mentions of them in dated notes are history too.

Code comments and documents that cite `docs/CONVENTIONS.md` or `docs/AGENT_GUIDE.md` (licence headers, ticket ids, fixture provenance, trust tags) mean the rules now in [`CONTRIBUTING.md`](../CONTRIBUTING.md).

Some documents also name files that were **never part of this repository**: the parent kit's programme documents (`AGENT_GUIDE.md`, `CONVENTIONS.md`, `ROADMAP.md`, `CHANGELOG.md`, `THIRD_PARTY.md`, a programme-wide `ARCHITECTURE.md` and `SOURCES.md`), research notes under `zero-to-one-discovery/`, and each project's old `web/` demo (replaced by the single console in milestone M19). Those references are history, not links.
