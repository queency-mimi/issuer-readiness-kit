// SPDX-License-Identifier: Apache-2.0
import { Account, Networks, Operation, StrKey, TransactionBuilder } from "@stellar/stellar-sdk";
import type { AddressRequest, CapabilityMatrix, ChainActionKind, ChainActionPlan, ChainAdapter, ChainStep, TransferRequest, Tokens } from "@sik/dtc-kit-core";
import { weakestStatus } from "@sik/dtc-kit-profile-spec/pure";
import type { ResolvedProfile } from "@sik/dtc-kit-profile-spec/pure";
import { jsonToScVal } from "@sik/maker-checker/auth/scval";
import type { ScValJson } from "@sik/maker-checker/auth/scval";
import { SEP57_FUNCTIONS, buildControlAction } from "@sik/maker-checker/control";
import type { ControlActionParams } from "@sik/maker-checker/control";
import { SEP57_MATRIX } from "./matrix.ts";

export interface StellarSep57Config {
  /** Only "testnet" and "local" are permitted until gate G-VALUE opens. */
  network: "testnet" | "local";
  tokenContractId: string;
  /** Address holding the `operator` role. The adapter never holds its key. */
  operator: string;
  profile?: ResolvedProfile;
  localPassphrase?: string;
}

const ACTION_ROWS: Record<ChainActionKind, string[]> = {
  "allowlist-add": ["distribution_control.mechanism", "token.transfer-only-to-registered-wallets", "token.form"],
  "allowlist-remove": ["distribution_control.mechanism", "token.form"],
  restrict: ["authorities.chill-freeze-mechanism", "wallet.control-state-semantics", "token.form"],
  unrestrict: ["authorities.chill-freeze-mechanism", "wallet.control-state-semantics", "token.form"],
  mint: ["authorities.dtc-initiated-mint-burn", "token.form"],
  burn: ["authorities.dtc-initiated-mint-burn", "token.form"],
  "force-transfer": ["authorities.dtc-override-root-wallet", "authorities.force-transfer-mechanism", "authorities.root-key-holder", "token.form"],
};

type Arg = { kind: "address"; v: string } | { kind: "i128"; v: bigint } | { kind: "bool"; v: boolean };
type Named = { name: string; arg: Arg };

const address = (name: string, v: string): Named => ({ name, arg: { kind: "address", v } });

/**
 * ChainAdapter for a SEP-57 (T-REX style) token (DTC-025). Each plan is a single contract invocation signed
 * by the operator, so `atomic` is true by construction. Function names and argument order follow the SEP
 * text (sep-0057.md Draft v0.4.0, read 2026-10-31): forced_transfer(from, to, amount, operator),
 * mint(to, amount, operator), burn(user_address, amount, operator), set_address_frozen(user_address,
 * freeze, operator). Plans only: never signs (G-SECRETS). Run on testnet by
 * packages/demo-token/scripts/controls.ts (DTC-026).
 */
export class StellarSep57Adapter implements ChainAdapter {
  readonly id = "stellar-sep57";
  readonly config: StellarSep57Config;

  constructor(config: StellarSep57Config) {
    if ((config.network as string) !== "testnet" && (config.network as string) !== "local") {
      throw new Error(`G-VALUE: network ${String(config.network)} is not allowed; only testnet or local`);
    }
    this.config = config;
  }

  capabilityMatrix(): CapabilityMatrix {
    return SEP57_MATRIX;
  }

  private plan(action: ChainActionKind, fn: string | undefined, args: Named[], extra: { caveats?: string[]; op?: string; control?: ControlActionParams } = {}): ChainActionPlan {
    const rows = ACTION_ROWS[action];
    const step: ChainStep = {
      op: extra.op ?? fn ?? action,
      signer: this.config.operator,
      params: { contract: this.config.tokenContractId, ...Object.fromEntries(args.map((a) => [a.name, a.arg.v])) },
    };
    const caveats = ["SEP-57 does not specify how freeze, forced_transfer and pause combine; what was observed holds for OZ stellar-tokens 0.7.1 only (fixtures/testnet/controls/).", ...(extra.caveats ?? [])];
    const plan: ChainActionPlan = {
      adapterId: this.id,
      action,
      atomic: true,
      steps: [step],
      preconditions: [`${this.config.operator} holds the operator role on ${this.config.tokenContractId}.`],
      caveats,
      trust: this.config.profile ? weakestStatus(this.config.profile, rows) : "unknown",
      rows,
      network: this.config.network,
    };
    if (!fn) return plan;
    const addresses = [this.config.operator, this.config.tokenContractId, ...args.filter((a) => a.arg.kind === "address").map((a) => String(a.arg.v))];
    const bad = addresses.filter((a) => !StrKey.isValidEd25519PublicKey(a) && !StrKey.isValidContract(a));
    if (bad.length > 0 || !StrKey.isValidEd25519PublicKey(this.config.operator)) {
      caveats.push(`No envelope: ${bad.join(", ") || this.config.operator} is not a valid Stellar address.`);
      return plan;
    }
    // Control actions take their function and arguments from maker-checker's builder, so what the adapter
    // plans is what maker-checker approves. mint and burn have no control kind there.
    let scValues = args.map(({ arg }): ScValJson => (arg.kind === "i128" ? { type: "i128", value: arg.v.toString() } : arg.kind === "bool" ? { type: "bool", value: arg.v } : { type: "address", value: arg.v }));
    if (extra.control) {
      try {
        scValues = buildControlAction(extra.control).args;
      } catch (e) {
        caveats.push(`No envelope: ${(e as Error).message}`);
        return plan;
      }
    }
    const passphrase = this.config.network === "testnet" ? Networks.TESTNET : (this.config.localPassphrase ?? "Standalone Network ; February 2017");
    const tx = new TransactionBuilder(new Account(this.config.operator, "0"), { fee: "100", networkPassphrase: passphrase })
      .addOperation(Operation.invokeContractFunction({ contract: this.config.tokenContractId, function: fn, args: scValues.map(jsonToScVal) }))
      .setTimeout(0)
      .build();
    plan.envelopeXdr = tx.toXDR();
    return plan;
  }

  private op = (): Named => address("operator", this.config.operator);

  private freeze(kind: "freeze" | "unfreeze", user: string): ControlActionParams {
    return { kind, token: this.config.tokenContractId, operator: this.config.operator, userAddress: user };
  }

  /** Identity registration is wired through the token's identity verifier; SEP-57 does not standardise it. */
  planAllowlistAdd(req: AddressRequest): ChainActionPlan {
    return this.plan("allowlist-add", undefined, [address("account", req.address)], {
      op: "identity-registry:register",
      caveats: ["The call depends on the identity registry / verifier the token is wired to (set_identity_verifier); SEP-57 does not name it, so no envelope is built."],
    });
  }

  planAllowlistRemove(req: AddressRequest): ChainActionPlan {
    return this.plan("allowlist-remove", undefined, [address("account", req.address)], {
      op: "identity-registry:remove",
      caveats: ["Identity-registry dependent, as for allowlist-add."],
    });
  }

  /** set_address_frozen(user, true, operator). Blocks both directions on OZ 0.7.1; one-way is not expressible. */
  planRestrict(req: AddressRequest & { inbound: boolean; outbound: boolean }): ChainActionPlan {
    const caveats = req.inbound && req.outbound ? [] : ["A one-way chill is not expressible: SEP-57 does not say, and on OZ 0.7.1 a frozen address cannot receive (inbound) either."];
    return this.plan("restrict", SEP57_FUNCTIONS.freeze, [address("user_address", req.address), { name: "freeze", arg: { kind: "bool", v: true } }, this.op()], { caveats, control: this.freeze("freeze", req.address) });
  }

  planUnrestrict(req: AddressRequest): ChainActionPlan {
    return this.plan("unrestrict", SEP57_FUNCTIONS.unfreeze, [address("user_address", req.address), { name: "freeze", arg: { kind: "bool", v: false } }, this.op()], { control: this.freeze("unfreeze", req.address) });
  }

  planMint(req: AddressRequest & { tokens: Tokens }): ChainActionPlan {
    return this.plan("mint", "mint", [address("to", req.address), { name: "amount", arg: { kind: "i128", v: req.tokens } }, this.op()], {
      caveats: ["Amount is in base units; with decimals = 0 one unit is one share (DTC-022, not yet observed)."],
    });
  }

  planBurn(req: AddressRequest & { tokens: Tokens }): ChainActionPlan {
    return this.plan("burn", "burn", [address("user_address", req.address), { name: "amount", arg: { kind: "i128", v: req.tokens } }, this.op()]);
  }

  /** forced_transfer(from, to, amount, operator): one call, no holder signature. */
  planForceTransfer(req: TransferRequest): ChainActionPlan {
    return this.plan("force-transfer", SEP57_FUNCTIONS.forcedTransfer, [address("from", req.address), address("to", req.to), { name: "amount", arg: { kind: "i128", v: req.tokens } }, this.op()], {
      control: { kind: "forced_transfer", token: this.config.tokenContractId, operator: this.config.operator, from: req.address, to: req.to, amount: req.tokens.toString() },
    });
  }
}
