# Documentation

## Kit-wide

- [Product](PRODUCT.md): who it is for and what gets built next
- [Gates](GATES.md): what the kit must never claim or do
- [Milestones](../MILESTONES.md): roadmap and current status
- [Migration map](MIGRATION.md): where each source file landed
- [ADR-0001](adr/ADR-0001-monorepo.md): why one repository

## Per tool

| Tool | Start with | Rules and limits |
|---|---|---|
| dtc-kit | [README](dtc-kit/README.md), [SPEC](dtc-kit/SPEC.md) | [ARCHITECTURE](dtc-kit/ARCHITECTURE.md), [RISKS](dtc-kit/RISKS.md), [TESTING](dtc-kit/TESTING.md), [PRIOR-ART](dtc-kit/PRIOR-ART.md), [SOURCES](dtc-kit/SOURCES.md) |
| preflight-harness | [README](preflight-harness/README.md), [SPEC](preflight-harness/SPEC.md) | [ARCHITECTURE](preflight-harness/ARCHITECTURE.md), [RISKS](preflight-harness/RISKS.md), [TESTING](preflight-harness/TESTING.md), [PRIOR-ART](preflight-harness/PRIOR-ART.md), [SOURCES](preflight-harness/SOURCES.md) |
| maker-checker | [README](maker-checker/README.md), [SPEC](maker-checker/SPEC.md) | [ARCHITECTURE](maker-checker/ARCHITECTURE.md), [RISKS](maker-checker/RISKS.md), [TESTING](maker-checker/TESTING.md), [PRIOR-ART](maker-checker/PRIOR-ART.md), [SOURCES](maker-checker/SOURCES.md) |
| holders-at-ledger | [README](holders-at-ledger/README.md), [SPEC](holders-at-ledger/SPEC.md) | [ARCHITECTURE](holders-at-ledger/ARCHITECTURE.md), [RISKS](holders-at-ledger/RISKS.md), [TESTING](holders-at-ledger/TESTING.md), [PRIOR-ART](holders-at-ledger/PRIOR-ART.md), [SOURCES](holders-at-ledger/SOURCES.md) |
| token-invariants | [README](token-invariants/README.md), [SPEC](token-invariants/SPEC.md) | [ARCHITECTURE](token-invariants/ARCHITECTURE.md), [RISKS](token-invariants/RISKS.md), [TESTING](token-invariants/TESTING.md), [PRIOR-ART](token-invariants/PRIOR-ART.md), [SOURCES](token-invariants/SOURCES.md) |

## Reading the per-tool documents

Each tool was written as a standalone project and its documents are kept as written, including dated status notes and test counts. Where they name a path inside the project, read it as follows:

| In a tool's document | In this repository |
|---|---|
| `crates/<x>`, `packages/<x>` | `crates/<tool>-<x>`, `packages/dtc-kit-<x>` (preflight-harness and maker-checker are one package each, `packages/<tool>/`) |
| `fixtures/`, `schemas/`, `scripts/` | `fixtures/<tool>/`, `schemas/<tool>/`, `scripts/<tool>/` (preflight-harness and maker-checker scripts are in their package) |
| `SPEC.md`, `TASKS.md` and the other project documents | `docs/<tool>/` |
| `docs/GATES.md` | [`docs/GATES.md`](GATES.md) |

The standalone planning documents (`AGENTS.md`, `BUILD-PLAN.md`, `MVP-PLAN.md`, `PITCH.md`) were removed from this repository later; git history keeps them. Mentions of them in dated notes are history too.

Some documents also name files that were **never part of this repository**: the parent kit's programme documents (`AGENT_GUIDE.md`, `CONVENTIONS.md`, `ROADMAP.md`, `CHANGELOG.md`, `THIRD_PARTY.md`, a programme-wide `ARCHITECTURE.md` and `SOURCES.md`), research notes under `zero-to-one-discovery/`, and each project's old `web/` demo (replaced by the single console in milestone M19). Those references are history, not links.
