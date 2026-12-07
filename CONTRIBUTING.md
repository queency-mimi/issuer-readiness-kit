# Contributing

Thanks for helping. Issues, fixes and feedback from issuers, transfer agents, auditors and wallet teams are all welcome.

## Before you start

- For a bug or a small fix, open a pull request directly.
- For anything larger, open an issue first and say what you plan, so two people don't build the same thing.
- If you tried the [asset check](https://queency-mimi.github.io/issuer-readiness-kit/) and it missed something you needed, the **Feedback** issue form is the most useful thing you can send.

## Set up

You need Node.js 22.18 or later, pnpm 10.22.0, Rust 1.97.1 with the `wasm32v1-none` target (pinned in `rust-toolchain.toml`), and Python 3 with `jsonschema`. The TypeScript half needs only Node and pnpm.

```sh
pnpm install
pnpm check                              # TypeScript: lint, typecheck, tests, web build
SKIP_MUTANTS=1 bash scripts/check.sh    # everything, without the slow planted-bug run
bash scripts/check.sh                   # everything; what CI runs
```

CI runs `bash scripts/check.sh` on every push and pull request. A pull request is merged only when it passes.

## Rules the checks enforce

- **Licence header.** Every `.ts` file starts with `// SPDX-License-Identifier: Apache-2.0`.
- **No untracked open work.** A `TODO` or `FIXME` must name a ticket: `DTC-`, `PFH-`, `MKR-`, `HAL-` or `INV-` followed by three digits. Tickets are listed in the Tasks section of each tool's document in `docs/<tool>/README.md`.
- **No secrets.** No Stellar secret seed or recovery phrase anywhere in the repository, fixtures or logs.
- **Rust.** `cargo fmt` clean and `cargo clippy -- -D warnings` clean.
- **Links.** Every relative Markdown link and heading anchor resolves.

## Rules from the project's gates

The full list is in [`docs/GATES.md`](docs/GATES.md). The ones that most often matter in a pull request:

- Anything that signs or sends a transaction runs on **testnet only**. Mainnet is read-only.
- Keys are generated at run time and kept in the git-ignored `.cache/`. Never commit, log or print one.
- Don't claim DTC certification or compatibility. The kit is DTC-shaped, not DTC-certified.
- Don't call something "first" or "novel" without a dated prior-art search.
- Code copied from elsewhere must have a permissive licence (MIT, Apache-2.0, BSD) and an entry in [`NOTICE`](NOTICE).

## Fixtures and evidence

Recorded evidence under `fixtures/` is what the reports rest on, so it is never edited by hand. Each captured file is written by a script and has a `<name>.provenance.json` beside it saying what produced it, from where and when. To change a fixture, change or rerun its capture script. Claims in the per-tool documents carry a trust tag: [P] primary source, [S] secondary, [V] vendor, [I] inference, [E] estimate, [U] unverified.

## Where things go

Code lives in `packages/` (TypeScript) and `crates/` (Rust), prefixed with the tool name. Everything else a tool owns sits in a folder named after it: `fixtures/<tool>/`, `schemas/<tool>/`, `scripts/<tool>/`, `docs/<tool>/`. The console is in `web/`.

## Pull requests

- One topic per pull request. Link the issue it closes.
- Commit messages start with a type: `feat:`, `fix:`, `docs:`, `ci:` or `chore:`.
- Add or update tests for any change in behaviour.
- If a number in a README changes (a test count, a result), update it in the same pull request.

## Licence

Contributions are licensed under the [Apache License 2.0](LICENSE), the same as the project.
