# holders-at-ledger: instructions for agents

Follow `docs/AGENT_GUIDE.md` (programme root), then read in this order: `README.md`, `SPEC.md`, `ARCHITECTURE.md`, `TASKS.md`, `TESTING.md`, `RISKS.md`, `PRIOR-ART.md`, `SOURCES.md`.

Project rules:

1. Work only inside `projects/holders-at-ledger/`. Cross-project needs go under "Cross-project requests" in `TASKS.md`.
2. Take the lowest-numbered `TODO` ticket whose dependencies are `DONE`. Set `IN-PROGRESS(date)`; on finish set `DONE(date, note)` and add a line to `docs/CHANGELOG.md` at the programme root.
3. **SPEC first.** Any change to a shape, hash input, error code or CLI flag edits `SPEC.md` and `schemas/holders-snapshot.schema.json` in the same change, regenerates the example hash, and passes both the Rust tests and `scripts/verify-snapshot.py`. A hashed-member change is a schema major or minor bump and needs an ADR under `docs/decisions/` because dtc-kit and Concord consume it.
4. **Determinism is a feature.** No floats after baseline load, no `HashMap` iteration in output paths, nothing time- or host-dependent outside `provenance`.
5. **`exact` must be earned.** Never emit `reconciliation.status = exact` while a class is excluded or no reference supply exists. If a test is hard to pass, fix the data, not the rule.
6. **No network in default tests.** Live checks are `#[ignore]` and read-only. Never log in (no BigQuery, no Google Cloud), never post or contact anyone (G-OUTREACH: draft in `drafts/`), never download more than the caps in `TESTING.md`.
7. Third-party code: ideas only until G-LICENCE steps are done (`NOTICE`, `docs/THIRD_PARTY.md` requests). Apache-2.0 SPDX header in every source file.
8. Stub code is `todo!("HAL-NNN")`; do not leave a `TODO` without a ticket id.
9. Tag every fact you add to a doc ([P] with URL/path and date, [S], [V], [I], [E], [U]); unknown means [U] plus a spike ticket.
10. Before DONE: `bash scripts/check.sh` passes, and you ran the mutation-style checks in `TESTING.md` that apply.
11. Do not commit; the user commits.
