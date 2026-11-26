# holders-at-ledger: deploy and publish checklist (later phase)

<!-- SPDX-License-Identifier: Apache-2.0 -->

Nothing here has been deployed or published (2026-11-08). This is the list of mechanical steps for when the user decides to launch. Agents do not run them: publishing, hosting accounts and logins are the user's (G-OUTREACH).

## What must never happen

* **No mainnet writes, ever** (G-VALUE). The tool has no signing code and holds no keys; keep it that way. No hosted variant may accept or store user keys.
* No secrets in the repo, the static sites or CI logs. None are needed: every read is anonymous (AWS Open Data lake, public RPC, public Horizon).
* Do not host decrypted or private data (G-LEGAL); HAL only handles public ledger data.
* Do not describe snapshots of assets older than the indexed window as complete. The UI and the files already say `unreconciled`; marketing copy must too.

## 1. Static sites

| Site | Build | Output | Size (2026-11-08) | Notes |
|---|---|---|---|---|
| Snapshot Explorer | `cd web && pnpm install --frozen-lockfile && pnpm build` | `web/dist/` | 2.5 MB | `base: './'`, so it works under any path. Needs https (WebCrypto). Data is baked in from `fixtures/explorer/` at build time |
| Docs | `cd site && pnpm install --frozen-lockfile && pnpm build` | `site/dist/` | 1.5 MB | Set `site:` in `site/astro.config.mjs` to the final URL (enables the sitemap) |

Any static host works (GitHub Pages, Cloudflare Pages, Netlify, S3 + CloudFront). No server, no env vars. Suggested headers:

```
Content-Security-Policy: default-src 'self'; connect-src 'self' https://horizon.stellar.org; img-src 'self' data:; style-src 'self' 'unsafe-inline'; script-src 'self' 'unsafe-inline'
```

(`'unsafe-inline'` covers the inline theme script in `index.html`; replace it with a hash if the host supports it. `connect-src` lists Horizon for the optional live read.)

Link the two sites to each other once their URLs exist (the explorer has no docs link yet because the URL is unknown).

## 2. Rust crates and binary

Today every crate has `publish = false` (workspace `Cargo.toml`) and version `0.0.0`.

1. Set `version = "0.1.0"`, remove `publish = false`, add `repository`, `homepage`, `readme`, `keywords`, `categories` in `[workspace.package]`.
2. Run `cargo deny check licenses` (HAL-035) and add `NOTICE` / `docs/THIRD_PARTY.md` entries for bundled licences.
3. Publish in dependency order: `sik-holders-at-ledger-core`, `-time`, `-sources`, `-assets`, `-reconcile`, `-state`, `-cli` (`cargo publish -p <name>`). Crate names are free on crates.io as far as checked [U: re-check right before publishing].
4. Release binaries: `cargo build --release -p sik-holders-at-ledger-cli` for linux-x86_64, linux-aarch64, macOS (aarch64, x86_64), Windows; attach to a GitHub release with SHA-256 sums. `rust-toolchain.toml` pins 1.97.1.
5. Pin `stellar-xdr = "=28.0.0"` stays until a protocol-30 decoder is tested on protocol-30 ledgers (soroban-env 29 pins it; SOURCES S-XDR-1).

## 3. JSON-RPC server (optional hosted read-only service)

`holders-at-ledger serve --db <index> --addr 0.0.0.0:8001 --upstream https://mainnet.sorobanrpc.com` behind a reverse proxy with TLS and rate limiting. Needs a machine with the index on local disk: about 1.1 MB per indexed ledger today (1.08 GB for 1,285 ledgers [P]; about 17 GB per day [E]). Run `index --last K` on a timer until follow mode exists (HAL-045). No env vars; flags only.

## 4. GitHub Action (proposed, not built)

A composite action `snapshot-at-record-date`: inputs `asset`, `ledger`, `index-cache` (actions/cache key); steps: build or download the binary, `index --from <window start> --to <ledger>`, `snapshot --assert-new|--baseline-csv`, `verify`, `python3 scripts/verify-snapshot.py`, upload the JSON as an artifact. Cache the lake objects between runs. Read-only; needs no secrets.

## 5. Testnet / contracts

None. HAL deploys no contracts, on testnet or mainnet. Testnet *reading* is HAL-031 (not built).

## 6. Before calling it production

* External review of the decoder apply order (SPEC 14.1), the index and the reconciliation rules (`RISKS.md`).
* Run `compare-tip` on a fresh window and on protocol < 23 ledgers; record results in `fixtures/state/`.
* Re-run the prior-art search (`PRIOR-ART.md`), in particular rs-soroban-sdk PR #1657 and stellar-rpc #375, before any public claim.
* Replace `fixtures/explorer/` with a window that includes the asset the audience cares about, re-run `scripts/capture-explorer.sh`, rebuild `web/`.
* Run `cargo audit` (workspace and `fork-test/`) and `pnpm audit` in `web/` and `site/`; the npm side was never audited from the build machine (RISKS.md HAL-R20).
