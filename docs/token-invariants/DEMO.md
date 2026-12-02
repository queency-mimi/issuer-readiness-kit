# token-invariants: DEMO

<!-- SPDX-License-Identifier: Apache-2.0 -->

How to run the demo from a clean checkout, and a 3-5 minute investor walkthrough. Every number on screen comes from a recorded run in this repository (`fixtures/runs/*.json`, `census/census.json`); the app labels which.

## 1. Run it

Prerequisites: Node >= 22.18 with pnpm 10, and (only to regenerate data) Rust 1.97.1 via `rust-toolchain.toml`.

**Fast path (committed data, no Rust build, no network after install):**

```sh
cd projects/token-invariants/web
pnpm install --frozen-lockfile
pnpm build                      # tsc --noEmit + vite build -> dist/
pnpm preview                    # http://localhost:4173
```

**Full path (regenerate every number first):**

```sh
cd projects/token-invariants
bash scripts/record-tests.sh                                   # cargo test --workspace -> fixtures/runs/tests.json (~5 min warm, much longer cold)
MUTANTS_JSON=fixtures/runs/mutants.json bash scripts/mutants.sh  # 56 planted bugs, one build each (about 10 min warm, much longer cold, on 4 shared cores)
bash scripts/census.sh --offline                               # optional: re-derive census/census.json from committed mainnet fixtures
bash scripts/demo-data.sh                                      # -> web/src/data/*.json
cd web && pnpm install --frozen-lockfile && pnpm build && pnpm preview
```

The first Rust build compiles the Soroban host and takes many minutes on a small machine. Nothing in either path writes to any network; the census capture itself (`bash scripts/census.sh` without `--offline`) is a read-only mainnet job and is not needed for the demo.

Optional screenshot: `node scripts/screenshot.mjs out.png 1440 light '#/overview'` (needs Chrome).

## 2. Investor walkthrough (3-5 minutes)

**0:00 Overview (`#/overview`).** "Tokens on Stellar follow written standards: SEP-41 for any token, SEP-57 for regulated real-world assets, and OpenZeppelin's allowlist and blocklist extensions. This project turns those standards into executable checks." Point at the gate badges in the header: the test tokens are demo-only, nothing is audited, the census only reads mainnet.

**0:30 The signature figure.** "We planted 56 bugs in test tokens, covering 55 of the 61 rules. The harness reported every one of them, under the exact invariant it breaks." If asked about the other six: the catalogue says why for each (the host returns no events for a failed call, two are checker unit tests, two are guards that an earlier check pre-empts, one is defined by another rule). Point at the provenance chip: a fixture file from a recorded run, with the time. Mention that a bug counts only when the right invariant fires, not just any failure.

**1:00 What is checked today.** Four tiles: 61 of 61 invariants checked, 69 of 69 tests passing, 45 mainnet tokens in the census, 6 token implementations exercised. Each tile names its source file.

**1:30 Findings.** "Running the SEP-57 pack against OpenZeppelin's RWA token (version 0.7.1, the newest that matches the Stellar CLI template) reproduced two differences from the SEP-57 text: a forced transfer accepts a recipient that fails identity verification, and transfers to a muxed address lose their id. Reading OpenZeppelin 0.8.0's source, both are handled there; we have not run 0.8.0 yet." Then the two mainnet observations from the census: 33 of 42 Wasm tokens declare a transfer destination that cannot carry a muxed id, and 5 tokens emit the old mint event layout. Point out the "No outreach has been made" notice.

**2:15 Planted bugs (`#/mutants`).** Toggle Minimal token / OpenZeppelin. Read one row: the message under it is the harness's recorded output, naming the invariant, the step, and what was expected versus observed (for `bug-oz-rwa-forced-keeps-frozen`: the `tokens_unfrozen` event expected before the transfer is missing). "This is the property you are buying: a regression in a token's code is named, with the step that exposed it."

**2:45 Invariant catalogue (`#/catalogue`).** Click the sep57-trex pack card, expand IV-T57-05. Show the statement, the basis (observed in OpenZeppelin code because SEP-57 is silent), the source with version, and the planted bug that trips it. "Every rule says where it comes from; where the standard is silent we say so."

**3:15 Tokens under test (`#/subjects`).** Six implementations, each with its recorded tests. Expand the OpenZeppelin RWA card to show the test names, including the two that pin the 0.7.1 differences.

**3:45 Mainnet census (`#/census`).** "The same rules, applied to live tokens without writing anything: do a token's events replay to its stored balances?" Charts (with a Table switch), then the token table sorted by holders. Read the limits at the bottom aloud: sampled ledgers, not full history; consistent means "no mismatch in the sample".

**4:30 Reproduce (`#/reproduce`).** Five commands regenerate everything on screen. Close on what is not built: running a pack against a deployed testnet token (INV-022) and a mainnet fork (INV-023), both shown as not yet available on the overview.

## 3. If something goes wrong

- `pnpm build` fails on missing `src/data/*.json`: run `bash scripts/demo-data.sh` (needs the Rust CLI build) or restore the committed files.
- Figures look stale: the chips show the recording time; rerun the full path.
- Do not edit `web/src/data/*.json` by hand. They are generated.
