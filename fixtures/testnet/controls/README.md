# Control actions on the demo token

Recorded by `pnpm demo-token:controls` (`packages/demo-token/scripts/controls.ts`) on testnet. Fictional people, DEMO-ONLY token, no keys.

| File | What it holds |
|---|---|
| `maker-checker-run.json` | policy, refusals, the four approved and executed actions with token state after each |
| `audit.jsonl` | that run's audit log, hash-chained (its SHA-256 is in the run file) |
| `control-actions.csv` | the control-action entries of the log, for reading |
| `adapter-run.json` | the dtc-kit SEP-57 adapter's plans as submitted (DTC-026) |
| `sep57-semantics.json` | override behaviour the SEP does not specify (DTC-024) |
