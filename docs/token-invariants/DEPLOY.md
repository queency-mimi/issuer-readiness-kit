# token-invariants: DEPLOY (later phase)

<!-- SPDX-License-Identifier: Apache-2.0 -->

Nothing in this file has been done. It is the checklist for the publishing phase, written so that phase is mechanical. Agents do not publish, deploy or push (programme rules); the user does, after review.

## 1. What gets published

| Artefact | Where | Name | Ready? |
|---|---|---|---|
| Static demo app (`web/dist/`) | Any static host (GitHub Pages, Cloudflare Pages, Netlify, S3 + CDN). Relative base (`base: './'`), no server, no env vars, no runtime network calls | e.g. `token-invariants.<domain>` | Builds offline from committed data (`pnpm build`) |
| Invariant packs (JSON) | Release assets of the GitHub repo, or a `packs/` directory in the docs site | `sep41-core.json`, `sep57-trex.json`, `oz-allowlist.json`, `oz-blocklist.json` (pack version 0.2.0, format 0.1.0, each with `contentHash`) | Exported by the CLI; golden-file versioning (INV-025) still TODO |
| `sik-token-invariants-spec` (catalogue + export) | crates.io | rename to a public name, e.g. `stellar-token-invariants-spec` | Code ready; `publish = false` in the workspace must be flipped per crate |
| `sik-token-invariants-harness` (runner, model, list and SEP-57 extensions) | crates.io (dev-dependency for token authors) | e.g. `stellar-token-invariants` | Code ready; depends on `soroban-sdk = "25"` with `testutils` |
| `token-invariants` CLI | crates.io (`cargo install`) and GitHub release binaries | `token-invariants` | `list`, `export`, `validate`, `schema` work offline; `run` drives a token on testnet (INV-022) |
| `token-census` | Not published as a crate at first; run from source | n/a | Read-only mainnet tool |
| Test subjects (`subject-min`, `subject-oz`) | **Never published.** Test fixtures with planted bugs | n/a | DEMO-ONLY |
| Optional GitHub Action | `uses: <owner>/token-invariants-action@v0` running a pack against a token crate's testutils build | not written | Future ticket (not in TASKS yet) |

## 2. Build commands

```sh
cd projects/token-invariants
bash scripts/check.sh                       # fmt, clippy -D warnings, tests, wasm build, census staleness, mutants
bash scripts/record-tests.sh                # fixtures/runs/tests.json
MUTANTS_JSON=fixtures/runs/mutants.json bash scripts/mutants.sh
bash scripts/demo-data.sh                   # web/src/data/*.json
cd web && pnpm install --frozen-lockfile && pnpm build   # -> web/dist/
```

Crates (per crate, after renaming and setting `publish = true`, `description`, `repository`, `readme`, `keywords`):

```sh
cargo publish -p <crate> --dry-run
cargo package -p <crate> --list             # check no fixtures/keys/target files are included
```

Order: spec, then harness, then cli.

## 3. Environment variables

None for the web app (static, no keys, no live calls). The census capture uses public endpoints only (`https://mainnet.sorobanrpc.com`, the AWS public data lake, Stellar Expert API); no API keys. CI for the crates needs no secrets beyond the registry token held by the user (`CARGO_REGISTRY_TOKEN`), which never enters this repository.

## 4. Before publishing

- [ ] Licence: Apache-2.0 headers present; OZ `stellar-tokens`/`stellar-contract-utils`/`stellar-macros`/`stellar-governance` 0.7.1 (MIT) are dependencies of the **test-only** `subject-oz` crate, not of anything published. Attribution rows proposed for `NOTICE` and `docs/THIRD_PARTY.md` (cross-project request in TASKS; G-LICENCE).
- [ ] `cargo deny check licenses` (INV-030, TODO).
- [ ] Golden export hashes and the pack version bump policy (INV-025, TODO) so consumers can pin packs.
- [ ] README and the web app say "not an audit, not a certification" (they do today).
- [ ] Re-run the census capture close to the publish date (`bash scripts/census.sh`, read-only, about 500 requests at <= 2 req/s) or keep the 2026-11-04 capture and its date label.
- [ ] Decide the OZ line: today the subjects pin OZ 0.7.1 because it shares `soroban-sdk` 25 with the CLI 25.2.0 template. Moving to OZ 0.8.0 means `soroban-sdk` 28 for the whole workspace (one ticket, rerun everything).

## 5. What must never go to mainnet

- No contract from this repository is deployed anywhere. `subject-min` and `subject-oz` are DEMO-ONLY test subjects with planted-bug features; they must never be deployed to mainnet or hold value (G-VALUE).
- `token-invariants run` (INV-022) refuses any network but testnet, generates its actor keys at run time and never stores them; the operator seed comes from an environment variable (G-SECRETS).
- The census is read-only: GET and JSON-RPC read methods only; it has no signing code path.
- The kit's shared demo token and its recorded run are in `fixtures/testnet/`.
