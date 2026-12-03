// SPDX-License-Identifier: Apache-2.0
// What anyone can learn about a classic asset from public data: whether the issuer's website points back at
// the issuer, and what the issuer can do to holders. Browser-safe: no Node imports, reads only, no keys.
import { Asset, Contract, Networks, StrKey, scValToNative, xdr } from "@stellar/stellar-sdk";
import { parse as parseToml } from "smol-toml";

export type Network = "mainnet" | "testnet";

export const ENDPOINTS: Record<Network, { horizon: string; rpc: string; passphrase: string }> = {
  mainnet: { horizon: "https://horizon.stellar.org", rpc: "https://mainnet.sorobanrpc.com", passphrase: Networks.PUBLIC },
  testnet: { horizon: "https://horizon-testnet.stellar.org", rpc: "https://soroban-testnet.stellar.org", passphrase: Networks.TESTNET },
};

export interface AssetRef {
  code: string;
  issuer: string;
}

export type Answer = "yes" | "no" | "unknown";

export interface Power {
  id: "freeze" | "take-back" | "approve" | "create" | "change";
  question: string;
  answer: Answer;
  /** Replaces "Yes" / "No" where the short word alone would say too much. */
  label?: string;
  detail: string;
}

export interface Level {
  level: "low" | "medium" | "high";
  /** What this level of signature allows. */
  allows: string;
  needed: number;
  /** Whether the account's keys together are strong enough: unknown while a pre-authorised transaction waits. */
  reach: Answer;
  oneKeyAlone: boolean;
}

export interface AssetReport {
  asset: AssetRef;
  network: Network;
  ledger: number;
  readAt: string;
  homeDomain: string | null;
  identity: { result: "pass" | "fail" | "not-checked"; detail: string };
  /** The asset's contract form (Stellar Asset Contract) and who administers it. */
  contract: { id: string; status: "not-deployed" | "issuer" | "other" | "unknown"; admin: string | null };
  keys: number;
  levels: Level[];
  /** One key can do everything the issuer account can do. */
  oneKeyAlone: boolean;
  powers: Power[];
}

export function parseAsset(text: string): AssetRef {
  // CODE:ISSUER, or CODE-ISSUER(-1|-2) as explorers write it in their addresses.
  const m = /^\s*([a-zA-Z0-9]{1,12})[:-](G[A-Z2-7]{55})(?:-[12])?\s*$/.exec(text);
  if (!m || !StrKey.isValidEd25519PublicKey(m[2]!)) {
    throw new Error("Enter the asset as CODE:ISSUER, for example ACME:G... with the full 56-character issuer address.");
  }
  return { code: m[1]!, issuer: m[2]! };
}

const TIMEOUT_MS = 20_000;

async function getJson(fetchImpl: typeof fetch, url: string): Promise<any> { // eslint-disable-line
  const res = await fetchImpl(url, { signal: AbortSignal.timeout(TIMEOUT_MS) });
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`${new URL(url).host} answered HTTP ${res.status}. Try again in a moment.`);
  return res.json();
}

const HOSTNAME = /^(?=.{1,253}$)([a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z]{2,63}$/i;

async function checkIdentity(fetchImpl: typeof fetch, asset: AssetRef, domain: string | null): Promise<AssetReport["identity"]> {
  const unchecked = (detail: string) => ({ result: "not-checked" as const, detail });
  if (!domain) return unchecked("The issuer account names no website, so nothing ties it to an organisation.");
  // The domain is chosen by whoever controls the account: only a plain public host name is ever fetched.
  if (!HOSTNAME.test(domain)) return unchecked(`The issuer account names "${domain}", which is not a plain web address.`);
  const url = `https://${domain}/.well-known/stellar.toml`;
  let doc: Record<string, unknown>;
  try {
    const res = await fetchImpl(url, { signal: AbortSignal.timeout(TIMEOUT_MS) });
    if (!res.ok) return unchecked(`${url} answered HTTP ${res.status}.`);
    const text = await res.text();
    if (text.length > 200_000) return unchecked(`${url} is too large to be a stellar.toml.`);
    doc = parseToml(text) as Record<string, unknown>;
  } catch {
    return unchecked(`${url} could not be read from here.`);
  }
  const currencies = (Array.isArray(doc["CURRENCIES"]) ? doc["CURRENCIES"] : []) as Record<string, unknown>[];
  const accounts = (Array.isArray(doc["ACCOUNTS"]) ? doc["ACCOUNTS"] : []) as unknown[];
  const proof = "This does not show who legally stands behind it; check that the domain is the one you expect.";
  if (currencies.some((c) => c["code"] === asset.code && c["issuer"] === asset.issuer)) {
    return { result: "pass", detail: `The account names ${domain}, and that site lists this asset. ${proof}` };
  }
  if (accounts.includes(asset.issuer)) {
    return { result: "pass", detail: `The account names ${domain}, and that site lists the account, though not this asset by name. ${proof}` };
  }
  if (currencies.some((c) => typeof c["toml"] === "string")) return unchecked(`${url} keeps its asset list in other files, which this page does not follow.`);
  return { result: "fail", detail: `${url} does not list this issuer account. Anyone can name a website on an account.` };
}

async function readContract(fetchImpl: typeof fetch, network: Network, asset: AssetRef): Promise<AssetReport["contract"]> {
  const id = new Asset(asset.code, asset.issuer).contractId(ENDPOINTS[network].passphrase);
  try {
    const res = await fetchImpl(ENDPOINTS[network].rpc, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "getLedgerEntries", params: { keys: [new Contract(id).getFootprint().toXDR("base64")] } }),
      signal: AbortSignal.timeout(TIMEOUT_MS),
    });
    if (!res.ok) return { id, status: "unknown", admin: null };
    const body = (await res.json()) as { result?: { entries?: { xdr: string }[] } };
    if (!body.result) return { id, status: "unknown", admin: null };
    const entry = body.result.entries?.[0];
    if (!entry) return { id, status: "not-deployed", admin: null };
    const data = (xdr as any).LedgerEntryData.fromXDR(entry.xdr, "base64"); // eslint-disable-line
    for (const e of data.contractData.val.instance.storage ?? []) {
      if (String(scValToNative(e.key)) === "Admin") {
        const admin = String(scValToNative(e.val));
        return { id, status: admin === asset.issuer ? "issuer" : "other", admin };
      }
    }
    return { id, status: "unknown", admin: null };
  } catch {
    return { id, status: "unknown", admin: null };
  }
}

interface Account {
  home_domain?: string;
  flags: { auth_required: boolean; auth_revocable: boolean; auth_immutable: boolean; auth_clawback_enabled: boolean };
  thresholds: { low_threshold: number; med_threshold: number; high_threshold: number };
  signers: { key: string; weight: number; type: string }[];
}

function signing(account: Account) {
  const live = account.signers.filter((s) => s.weight > 0);
  const keys = live.filter((s) => s.type !== "preauth_tx");
  const preauthorised = live.length > keys.length;
  const total = keys.reduce((sum, s) => sum + s.weight, 0);
  const level = (name: Level["level"], threshold: number, allows: string) => {
    // A threshold of 0 still needs one signature with some weight.
    const needed = Math.max(threshold, 1);
    const reach: Answer = total >= needed ? "yes" : preauthorised ? "unknown" : "no";
    return { level: name, allows, needed, reach, oneKeyAlone: keys.some((s) => s.weight >= needed) };
  };
  const t = account.thresholds;
  return {
    keys: keys.length,
    low: level("low", t.low_threshold, "Approve or freeze a holder"),
    medium: level("medium", t.med_threshold, "Create supply, take tokens back"),
    high: level("high", t.high_threshold, "Change settings and signers"),
  };
}

const NO_KEY = "No set of keys on the issuer account is strong enough any more.";
const WAITING = "The keys are not strong enough, but a pre-authorised transaction is still waiting on the account.";

function powersOf(account: Account, s: ReturnType<typeof signing>, contract: AssetReport["contract"]): Power[] {
  const f = account.flags;
  const power = (id: Power["id"], question: string, answer: Answer, detail: string, label?: string): Power => ({ id, question, answer, detail, ...(label ? { label } : {}) });

  // A power the issuer's own keys can no longer use may still be held through the contract form.
  const used = (id: Power["id"], question: string, reach: Answer, yes: string): Power => {
    if (reach === "yes") return power(id, question, "yes", yes);
    if (contract.status === "other") return power(id, question, "unknown", `The issuer's keys cannot, but ${contract.admin} administers the contract form of this asset. What it does depends on that party, which this page does not examine.`);
    if (contract.status === "unknown") return power(id, question, "unknown", "The issuer's keys cannot, and the contract form of this asset could not be read to see whether someone else can.");
    return power(id, question, reach, reach === "no" ? NO_KEY : WAITING);
  };
  const switchable = f.auth_immutable ? " The settings are fixed, so this cannot be switched on." : s.high.reach === "no" ? " No key can switch it on." : " The issuer can switch it on.";

  const freezeQ = "Can the issuer freeze a holder?";
  const freeze = f.auth_revocable
    ? used("freeze", freezeQ, s.low.reach, "The issuer can stop a holder from sending or receiving this asset.")
    : power("freeze", freezeQ, "no", `Freezing is switched off.${switchable}`);

  const backQ = "Can tokens be taken back from a holder?";
  const takeBack = f.auth_clawback_enabled
    ? used("take-back", backQ, s.medium.reach, "The issuer can remove tokens from holders who added the asset while this setting was on.")
    : power("take-back", backQ, "no", `Switched off for anyone adding the asset now. Holders who added it while it was on are not checked here.${f.auth_immutable ? "" : switchable + " That would not reach existing holders."}`, "Not for new holders");

  const approveQ = "Do holders need approval before receiving?";
  const approve = f.auth_required
    ? power("approve", approveQ, "yes", s.low.reach === "no" && contract.status !== "other" ? "Approval is required, and no issuer key can give it any more." : "A wallet cannot receive this asset until the issuer approves it.")
    : power("approve", approveQ, "no", `Anyone can add this asset and receive it.${f.auth_immutable ? " The settings are fixed." : ""}`);

  const create = used("create", "Can more supply be created?", s.medium.reach, "The issuer account can issue any further amount. There is no maximum.");

  const changeQ = "Can these settings still change?";
  const change = f.auth_immutable
    ? power("change", changeQ, "no", "The issuer account is marked immutable: these four settings are fixed. Its signers can still change.")
    : s.high.reach === "yes"
      ? power("change", changeQ, "yes", "The settings above can be changed by the issuer at any time.")
      : power("change", changeQ, s.high.reach, s.high.reach === "no" ? NO_KEY : WAITING);

  return [freeze, takeBack, approve, create, change];
}

export async function inspectAsset(input: AssetRef & { network: Network }, fetchImpl: typeof fetch = globalThis.fetch.bind(globalThis)): Promise<AssetReport> {
  const { network, code, issuer } = input;
  const asset = { code, issuer };
  const { horizon } = ENDPOINTS[network];
  const [account, assets, ledgers] = await Promise.all([
    getJson(fetchImpl, `${horizon}/accounts/${issuer}`) as Promise<Account | null>,
    getJson(fetchImpl, `${horizon}/assets?asset_code=${encodeURIComponent(code)}&asset_issuer=${issuer}`),
    getJson(fetchImpl, `${horizon}/ledgers?order=desc&limit=1`),
  ]);
  if (!account) throw new Error(`The issuer account does not exist on ${network}. Check the address and the network.`);
  if (!assets?._embedded.records.length) throw new Error(`No asset ${code} from this issuer was found on ${network}. Check the code and the network.`);
  const homeDomain = account.home_domain || null;
  const [identity, contract] = await Promise.all([checkIdentity(fetchImpl, asset, homeDomain), readContract(fetchImpl, network, asset)]);
  const s = signing(account);
  const levels = [s.low, s.medium, s.high];
  return {
    asset,
    network,
    ledger: Number(ledgers._embedded.records[0].sequence),
    readAt: new Date().toISOString(),
    homeDomain,
    identity,
    contract,
    keys: s.keys,
    levels,
    oneKeyAlone: levels.every((l) => l.oneKeyAlone),
    powers: powersOf(account, s, contract),
  };
}
