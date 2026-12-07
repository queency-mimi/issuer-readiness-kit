# Security

## Reporting a problem

Report security problems privately, not in a public issue: open the repository's **Security** tab and choose **Report a vulnerability**. That reaches the maintainer only.

Include what you found, how to reproduce it, and what an attacker could do with it. This is a one-person project; expect an acknowledgement within a week.

## Supported versions

Only the latest release (currently 0.2.x) and `main` receive fixes.

## What this project is and is not

The kit is **unaudited**. Everything that signs or sends a transaction runs on testnet, and mainnet use is read-only. Don't use it to hold or move real value. See [`docs/GATES.md`](docs/GATES.md).

Especially worth reporting:

- an issuer-controlled value (such as its home domain) making the web page fetch something other than that issuer's `stellar.toml`, or show a wrong answer;
- a report or evidence pack that can be altered without `irk verify` noticing;
- a key, seed or token appearing in a log, fixture or build output;
- a check that shows **pass** when the evidence does not support it.

Known dependency advisories that cannot be fixed here are listed in the Risks sections of `docs/holders-at-ledger/README.md` and `docs/token-invariants/README.md`.
