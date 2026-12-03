# @sik/dtc-kit-adapter-stellar-sep57

`ChainAdapter` for a SEP-57 (T-REX style) token: Draft v0.4.0, updated 2026-09-08 (function names read 2026-10-31 [P]). Plans unsigned single-invocation actions; never signs; `testnet`/`local` only.

| DTC need | SEP-57 function (operator argument omitted) |
|---|---|
| Force transfer | `forced_transfer(from, to, amount)` |
| Freeze address / part of a balance | `set_address_frozen(user, freeze)`, `freeze_partial_tokens(user, amount)` |
| Pause everything | `pause(caller)` / `unpause(caller)` |
| Mint / burn | `mint(to, amount)`, `burn(user, amount)` |
| Wallet recovery | `recover_balance(old, new)` |
| Allowlist | identity verifier + compliance modules (`set_identity_verifier`, `set_compliance`); no single "register wallet" call |

## What the SEP does not say, as observed (DTC-024)

Observed on testnet 2026-12-03 against the kit demo token (OpenZeppelin `stellar-tokens` 0.7.1), by simulation; the record is [`sep57-semantics.json`](../../fixtures/testnet/controls/sep57-semantics.json). Another implementation may behave differently, and DTC's expectation is unknown.

| Variant | Result |
|---|---|
| `forced_transfer` from a frozen address | succeeds |
| `forced_transfer` from a partly frozen address, more than the free balance | succeeds, unfreezing what it needs (`tokens_unfrozen` event) |
| `forced_transfer` while paused | succeeds |
| `forced_transfer` to a frozen address | succeeds |
| `forced_transfer` to an address the identity verifier rejects | **succeeds** |
| `set_address_frozen` while paused | succeeds |
| ordinary transfer to a frozen address | fails, `#302` |
| ordinary transfer to an unverified address | fails, `#304` |

So the registered-wallet rule for an override has to be enforced before the call (the DTC layer refuses `DTC_DEST_NOT_REGISTERED`; maker-checker's recipients list refuses it too). From the OZ source, not observed separately: `forced_transfer` only notifies the compliance contract (`transferred`), it does not ask it. It emits an ordinary `transfer` event, so on its own it is not distinguishable from one (DTC-027 stays open).

Whole-token rule: deploy with decimals 0 (inference, DTC-022). SDF docs say wallets do not yet support transfers and control functions of SEP-57 tokens (per discovery notes).

Status: all seven `plan*` methods implemented (DTC-025): one `invoke_contract` step each, with an unsigned envelope when the addresses are valid strkeys; allowlist add/remove depend on the identity registry and carry no envelope. Freeze, unfreeze and force-transfer arguments come from maker-checker's builders. The five plans with envelopes were submitted on testnet on 2026-12-03 (DTC-026, [`adapter-run.json`](../../fixtures/testnet/controls/adapter-run.json); `pnpm demo-token:controls`).
