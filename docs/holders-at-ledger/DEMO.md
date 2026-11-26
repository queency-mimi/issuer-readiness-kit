# holders-at-ledger: demo

<!-- SPDX-License-Identifier: Apache-2.0 -->

Two surfaces: the **Snapshot Explorer** (`web/`, the investor demo) and the **developer docs** (`site/`). Both build offline from files committed in this directory. Nothing in the demo signs or sends a transaction; the only network call is an optional, button-triggered read of public Horizon.

## 1. Run it from a clean checkout

Needs Node >= 22.18 and pnpm 10.22.0. No Rust is needed to show the demo: the snapshots are committed in `fixtures/explorer/`.

```sh
cd projects/holders-at-ledger/web
pnpm install                 # pinned lockfile; `--offline` works when the pnpm store has the packages
pnpm test                    # 7 tests: browser verifier vs all 49 committed snapshots
pnpm build                   # runs `pnpm demo:data` (fixtures -> src/data/catalog.json + public/data/), tsc, vite build
pnpm preview                 # http://localhost:4173/
```

Docs site:

```sh
cd projects/holders-at-ledger/site
pnpm install && pnpm build && pnpm preview   # http://localhost:4321/
```

The page must be served over http(s) (not opened as a file): it fetches the snapshot files, and WebCrypto needs a secure context (`localhost` counts).

### Optional: regenerate the data with the Rust CLI

Only needed to show the pipeline itself. Needs Rust 1.97.1 and either the local `.cache/` (index + lake objects, 1.3 GB, not committed) or a fresh download.

```sh
cd projects/holders-at-ledger
cargo build --release -p sik-holders-at-ledger-cli                     # ~3-6 min on a 4-core laptop
# index the demo window (network, read-only: 1,285 anonymous GETs, ~200 MB; skip if .cache/ exists)
target/release/holders-at-ledger index --db .cache/index.redb --from 65289616 --to 65290900 --cache-dir .cache/lake
bash scripts/capture-explorer.sh      # 49 snapshots in one pass, each verified by Rust and Python
(cd web && pnpm build)
```

The lake keeps every ledger, so the same window can be rebuilt later; the hashes in `fixtures/explorer/snapshots/manifest.json` must come out identical.

## 2. Investor demo script (4 minutes)

Open `http://localhost:4173/`. Light or dark theme both work (toggle top right).

**0:00 Problem, in one line (hero).** "Every dividend, vote or airdrop on a tokenised asset needs the list of who held it at a record date. On Stellar today you get current holders, or day-level tables behind a cloud login. This tool gives you the list at an exact ledger, proves it adds up, and seals it so anyone can check it."
Point at the gate badges: mainnet read-only, unaudited, G-VALUE closed. "It never signs anything."

**0:30 Signature figure (hero panel, right).** "We rebuild past ledger state from the public archive. On 2026-11-08 we built a fresh 250-ledger index with the current decoder, sampled 158 answers at its head and compared them with Stellar's own RPC: zero mismatches." Point at the chip: recorded capture, ledger 65,375,697, 2026-11-08. Say plainly that this is a separate small index from the one behind the snapshots (the footnote says so); the snapshot index itself is checked by 2,198,642 pre-image comparisons, shown in the Evidence section.

**0:50 Explorer: an exact snapshot.** Click **Open explorer**. `robovac` is selected (an asset created during our window).
* Click ledger chips **65,290,884 -> 65,290,886 -> 65,290,887**: 0 holders, then a trustline with 0, then 1 holder with 100,008 after the mint. The chart steps up.
* Green banner: **Reconciliation: Exact**. "The holders sum equals an independent figure, the contract's mint and burn events, to the last unit (0.0000001). Delta 0."
* Coverage: all four holder classes included. Checks RC-01..03 pass; RC-04..06 are honestly marked "not built yet" with ticket ids.

**1:40 Re-verify in the browser.** Scroll to **Re-verify this file**. "This page just downloaded the file and recomputed both SHA-256 hashes itself, with code that shares nothing with our Rust tool." All five rows Pass.
Tick **Add 1 stroop to the first holder**: both hashes, the sum and coverage turn to Fail. "Change one ten-millionth of a token and the seal breaks." Untick it.

**2:20 Proven completeness.** Click **ADA** (issuer GDZ4...TC6Y; note the line under the list: these codes reuse famous names but come from an unrelated issuer). "Here the issuer account itself was created inside our window, so completeness is proven, not asserted." Banner: Exact. Chart: holders appear at 65,290,700.

**2:45 The honest refusal.** Click **USDC** (Circle). Amber banner: **Unreconciled**. "USDC existed long before our two-hour window. We can prove 4,216 balances at this ledger, but not the holders who did not move, so the tool refuses to call it complete, and seals that refusal in the file." Reference supply and delta show **Unknown** with the reason.
Optional: scroll to **Compare with the network now**, click **Read now**. Live read from Horizon shows about 2.5 million authorized USDC trustlines (figure varies). "That gap is exactly why we say unreconciled. Closing it needs a baseline snapshot at the window start: our top roadmap item."

**3:30 Evidence.** Click **Evidence** in the nav. Five rows, each with its own recorded source: RPC tip check, 2,198,642 pre-image checks with 0 mismatches, the same hash from two independent runs, three verifiers agreeing on all 49 files, and past state loading in Soroban's test environment. Click **Verify all 49 here** (1.7 s on a quiet machine, 2026-11-08; 37 s when the CPU is busy with other jobs, because the 570 KB USDC file dominates and the hashing is in the page. A live counter shows progress). Then the four "Not yet available" cards: what is not built, with ticket ids.

**4:00 Close.** "Open source, Apache-2.0, a Rust library, CLI and JSON-RPC server. Developer docs are in the second site." Optionally open `http://localhost:4321/` and show the Quickstart.

### Questions you may get

* *Why only two hours of data?* Disk on the build machine: 1,285 ledgers is 1.08 GB of index. One day is about 17 GB by linear extrapolation [E]; compression and pruning are planned (HAL-045).
* *Why are the exact examples tiny assets?* Because only assets born inside the window can be proven complete without a baseline. That is the rule working, not a gap in the demo.
* *Is anything here live?* Only the Horizon read in "Compare with the network now", labelled Live read with its ledger. Everything else is a recorded capture with ledger and date.
