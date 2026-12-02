# token-invariants: instructions for agents

Follow `docs/AGENT_GUIDE.md` (programme root), then read in this order: `README.md`, `SPEC.md`, `ARCHITECTURE.md`, `TASKS.md`, `TESTING.md`, `RISKS.md`, `PRIOR-ART.md`, `SOURCES.md`.

Project rules:

1. Work only inside `projects/token-invariants/`. Cross-project needs go under "Cross-project requests" in `TASKS.md`.
2. Take the lowest-numbered `TODO` ticket whose dependencies are `DONE`; set `IN-PROGRESS(date)`; on finish set `DONE(date, note)` and add a line to `docs/CHANGELOG.md` at the programme root.
3. **Quote, do not invent.** Every `sep-text` invariant must point to the SEP section and version; every `oz-observed` one to an OZ file and commit. If you cannot find the text, the basis is `project-policy` and the statement says "SEP-41 silent".
4. **Status is earned.** Flip an invariant to `Implemented` only with a harness check, a passing test, a catching mutant, and the SPEC row updated (`token-invariants list --format md`).
5. **Do not define dtc-kit's runner or the `ScenarioPack` schema.** Extend our export only; mapping is INV-015.
6. **No network in default tests; no keys; no testnet/mainnet writes** (G-VALUE, G-SECRETS). INV-022 stays BLOCKED until the user says go.
7. OZ and any other third-party code: dev-dependency by exact version only, never copied; attribution rows proposed for `NOTICE` and `docs/THIRD_PARTY.md` (G-LICENCE). Apache-2.0 SPDX header in every source file.
8. Contracts here are DEMO-ONLY test subjects. Do not describe them as secure, audited or production-ready. Never say a pack "certifies" or "proves compliance".
9. Stub code is `todo!("INV-NNN")`; no `TODO` without a ticket id.
10. Tag every fact in docs ([P] with URL/path and date, [S], [V], [I], [E], [U]).
11. The first build is slow (many minutes); run long commands in the background and wait.
12. Before DONE: `bash scripts/check.sh` passes and the mutation-style checks in `TESTING.md` were run. Do not commit; the user commits.
