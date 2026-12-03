# Issuer Readiness Kit: pitch

**DTC-shaped, not DTC-certified.** Not an audit, not legal advice. No customer or partner uses this yet, and demand has not been tested.

## The problem

Putting a security on a public ledger adds questions that an issuer, transfer agent or auditor has to answer with something better than a screenshot: who can receive it, does it behave as its standard says, who froze or moved what and who approved that, and who held it on the record date.

The timing: DTCC's tokenization product page lists Stellar (token standard SEP-41) as anticipated in 2027 ([product page](https://www.dtcc.com/products-and-services/digital-assets/tokenization), read 2026-10-31). The SEC staff no-action letter to DTC of 2025-12-11 ([letter](https://www.sec.gov/files/tm/no-action/dtc-nal-121125.pdf)) describes registered wallets and override keys; this project has read it only through a saved copy and has not re-verified it. What DTC will require of a Stellar token or wallet is mostly not public.

## What the kit does

One token, five questions, one sealed file.

| Question | What you get |
|---|---|
| Can the holders receive it? | A yes or a refusal with its reason, per wallet |
| Does the token behave? | Pass, fail or not checked against SEP-41 and SEP-57 expectations |
| Were controls approved? | Each approval with its people and transaction, and the operations that have none |
| Who held it on the record date? | A holder list reconciled to total supply |
| How does it stand against DTC-shaped requirements? | Row by row, each marked published, inferred or unknown |

What makes the answers usable: every line points at the evidence file behind it, "not checked" is never shown as a pass, and changing the file or its evidence is detected.

## Who it is for

Issuers preparing a token, transfer agents who must keep records about it, and auditors who want to re-derive a result instead of trusting it.

## Where it stands

Any classic asset can be checked from public data in a web page, with a saved report. The full five-question evidence pack still covers only a testnet demo token and three read-only mainnet observations. No issuer has tried it, nothing is audited, and there is no hosted evidence service. Details: [release notes](docs/releases/0.2.0.md). Next steps: [`MILESTONES.md`](MILESTONES.md), part 2.

## The ask

One issuer or platform, one wallet or custody vendor, and one transfer agent or auditor willing to say what their file would need to contain.
