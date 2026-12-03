# Product: readiness report for your own token

Status: **defined 2026-12-03; M21 to M24 built, released as 0.2.0.** Demand is untested: no issuer, customer or partner uses the kit.

## Decisions

| Question | Decision |
|---|---|
| First user | An issuer of a real-asset token on Stellar |
| Surface | A web page that runs in the user's browser |
| First goal | Find real users: an issuer runs it on their own token and says what is missing |
| First scope | Classic assets (`CODE:ISSUER`), read-only. Contract tokens come later |

## The promise

Paste your asset. See what holds up, what fails and what nobody has proven yet, then save the report.

No account, no keys, no wallet connection. Nothing is signed or sent to the network.

## What the first version answers

| Question | Answered from public data | Not checked in this version |
|---|---|---|
| Is this really your asset? | Home domain of the issuer account, and whether its `stellar.toml` lists that account | Who legally stands behind it |
| What can the issuer do? | Authorisation, revocation, clawback and immutability flags; signers and thresholds, including whether one key can act alone | Whether each past action was approved |
| Can these wallets receive it? | For addresses the user enters: accounts from their ledger entry, contracts by simulation, with the reason for a refusal | Behaviour of any particular wallet app |
| Does the token behave? | The read-only SEP-41 probes the kit already runs | Every property that needs a transaction |
| Who holds it? | Holder totals and concentration **now**; the listed balances compared with Horizon's total, with supply outside accounts named | Holders at a past record date |
| DTC-shaped readiness | Nothing | All rows |

Each line says **pass**, **fail** or **not checked**. Not checked is never shown as a pass.

## Limits to keep visible

- Anyone can enter any asset, so a report is an observation: no affiliation, no endorsement, no certification.
- DTC-shaped, not DTC-certified (gate G-DTCC). Not an audit and not legal advice.
- Mainnet is read-only (gate G-VALUE).
- A report is hashed, not signed: the hash shows it was not altered, not who produced it.
- The behaviour probes and the simulated receive check need the asset's Stellar Asset Contract. Where it is not deployed, those lines need another method or read not checked.
- Holder totals only. The report does not list holder addresses.

## Hosting and gate G-LEGAL

The page is static. It reads public Stellar endpoints from the user's browser; the project runs no server, stores no report and collects no analytics. The owner chose this surface on 2026-12-03 as outside the "hosted evidence service" that G-LEGAL blocks. That is a project judgement, not legal advice. Any server, saved report or account reopens the question.

Checked on 2026-12-03: Horizon and Soroban RPC, mainnet and testnet, allow requests from a browser on another origin. Reading `stellar.toml` works where the issuer's site allows it. Not yet checked: bundling the receive libraries for the browser.

## Build plan

The page comes first, so a stranger can use it early and say what is missing. Reordered 2026-12-03.

| # | Step | Size | Done when | Status |
|---|---|---|---|---|
| M21 | The page: identity and issuer powers | M | paste an asset and read both, on the deployed site; works at 375 px; plain errors for a wrong or missing asset | built |
| M22 | Wallet checks | M | a list of addresses gets an answer each | built |
| M23 | Behaviour probes and holders now | M | the read-only probes run; holder totals reconcile to supply or say why not | built |
| M24 | Saved report, release, first users | M | download a sealed report that `irk verify` checks; released as 0.2.0; tried on assets the project did not set up; a way to send feedback; outreach drafts ready for the owner | built |

Bundling the TOML reader and the Stellar SDK for the browser works. Issuer sites that block other origins or bots read as not checked.

## How we know it worked

Proposed target: by the end of March 2027, three issuers or people who work for one have run it on their own asset and said what their file would need. Downloads and page views do not count. Outreach is the owner's (gate G-OUTREACH).

## Later, only if a first user asks

Contract tokens; full behaviour tests on a testnet copy; approval records; holders at a record date; DTC-shaped rows from the issuer's own answers.
