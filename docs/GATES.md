# Gates

A gate blocks a claim or an action until its condition is met. Nothing in this repository works around a gate. A task that needs a closed gate stops and is recorded as BLOCKED with the gate id in the tool's `TASKS.md`.

## Testnet-only writes

Everything that signs or submits a transaction runs on **testnet only**. Mainnet is read-only: the kit reads ledgers, events and contract state, and never signs or sends anything there. Testnet keys are generated at run time, funded by Friendbot, and never committed or logged.

## Gate list

| Gate | Blocks | Opens when |
|---|---|---|
| **G-VALUE** | Any mainnet write; any mainnet deployment holding user value | The code is audited (scope document exists), value is capped, and the owner has approved in writing. Not part of the MVP |
| **G-DTCC** | Treating any DTCC requirement as fact; any claim of DTC certification or compatibility | The profile row has `status: published` with a primary URL. Rows marked `inferred` or `unknown` are labelled in every output that uses them. The kit is **DTC-shaped, not DTC-certified** |
| **G-ZK** | Any claim that balances or amounts are "hidden", "private" or "zero-knowledge" | A ZK verifier is merged upstream, released, adopted by the token in use and independently audited. The kit makes no such claim |
| **G-CRYPTO** | Shipping hand-written cryptography as a dependency of anything that holds value | Audited libraries for primitives, test vectors from an independent implementation, a written threat model and an external review. Prototype code is labelled DEMO-ONLY |
| **G-LEGAL** | Auditor keys, hosted decrypted data, custody, sanctions screening, a hosted evidence service | Counsel review. Default: do not build the hosted variant |
| **G-LICENCE** | Copying third-party code | The licence is permissive (MIT, Apache-2.0, BSD) and attribution is added to [`NOTICE`](../NOTICE). Unlicensed, GPL or BUSL code: ideas only |
| **G-NOVELTY** | Calling something "first", "novel" or "nobody has built" | A dated prior-art search is recorded in the tool's `PRIOR-ART.md` |
| **G-OUTREACH** | Contacting anyone: issues, comments, emails, pull requests to other people's repositories | The owner does outreach. Drafts only |
| **G-SECRETS** | Handling keys | No private keys in the repository, in fixtures or in logs |
| **G-THIRD-PARTY-CODE** | Running downloaded third-party code (such as the clone in `.competitors/`) | The owner opts in. Until then it is read as text, never imported or executed |
| **G-SEP8** | Calling a SEP-8 approval server (a POST can have side effects) | Never. Discovery of a regulated asset reads `stellar.toml` only |

## Status

G-VALUE, G-ZK and G-LEGAL (for hosted variants) are closed. For G-DTCC, generic DTC rows are `published` from public sources; Stellar-specific rows are `inferred` or `unknown`.
