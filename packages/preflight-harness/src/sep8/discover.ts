// SPDX-License-Identifier: Apache-2.0
// SEP-8 regulated-asset discovery (PFH-034): what the issuer account and its stellar.toml say. GET only. The
// approval server is never contacted: a POST to it may have side effects, and only the server can decide a
// payment, so the most this can report is REGULATED_ASSET_APPROVAL_REQUIRED, never an approval.
import { StrKey } from "@stellar/stellar-sdk";
import { parse } from "smol-toml";
import { PfhError } from "../errors.ts";
import type { NetworkName } from "../types.ts";

const HORIZON: Record<NetworkName, string> = { mainnet: "https://horizon.stellar.org", testnet: "https://horizon-testnet.stellar.org" };
const MAX_TOML = 100 * 1024; // SEP-1 limit
const DOMAIN = /^(?=.{3,253}$)([a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z]{2,63}$/i;

export interface Sep8Discovery {
  asset: { code: string; issuer: string };
  network: NetworkName;
  /**
   * regulated: the toml marks this asset regulated with an https approval server and the issuer flags SEP-8
   * requires are set. incomplete: marked regulated but something SEP-8 requires is missing. not-regulated: the
   * toml lists the asset without the mark. undetermined: no domain, no toml, or the asset is not listed.
   */
  status: "regulated" | "incomplete" | "not-regulated" | "undetermined";
  homeDomain?: string;
  approvalServer?: string;
  approvalCriteria?: string;
  issuerFlags: { authRequired: boolean; authRevocable: boolean };
  notes: string[];
}

/** The home domain is whatever the issuer typed; it does not show who the issuer is. */
const DOMAIN_NOTE = "The home domain is the issuer's own claim. It does not identify who the issuer is.";

export async function discoverSep8(asset: { code: string; issuer: string }, options: { network: NetworkName; fetchImpl?: typeof fetch }): Promise<Sep8Discovery> {
  if (!/^[A-Za-z0-9]{1,12}$/.test(asset.code) || !StrKey.isValidEd25519PublicKey(asset.issuer)) throw new PfhError("PFH_E_USAGE", "asset must be CODE:G...");
  const fetchImpl = options.fetchImpl ?? globalThis.fetch;
  const get = (url: string) => fetchImpl(url, { method: "GET", redirect: "error", signal: AbortSignal.timeout(20_000) });

  const res = await get(`${HORIZON[options.network]}/accounts/${asset.issuer}`);
  if (!res.ok && res.status !== 404) throw new PfhError("PFH_E_CAPTURE_NETWORK", `Horizon returned ${res.status} for the issuer`, { status: res.status });
  const account = res.ok ? ((await res.json()) as { home_domain?: string; flags?: Record<string, boolean> }) : undefined;
  const issuerFlags = { authRequired: account?.flags?.["auth_required"] === true, authRevocable: account?.flags?.["auth_revocable"] === true };
  const result: Sep8Discovery = { asset, network: options.network, status: "undetermined", issuerFlags, notes: [] };
  const undetermined = (note: string) => ({ ...result, notes: [...result.notes, note] });

  if (!account) return undetermined("the issuer account does not exist");
  const domain = account.home_domain;
  if (!domain) return undetermined("the issuer account has no home domain");
  if (!DOMAIN.test(domain)) return undetermined("the home domain is not a plain domain name");
  result.homeDomain = domain;
  result.notes.push(DOMAIN_NOTE);

  let currencies: unknown;
  try {
    const toml = await get(`https://${domain}/.well-known/stellar.toml`);
    if (!toml.ok) return undetermined(`stellar.toml returned ${toml.status}`);
    const text = await toml.text();
    if (text.length > MAX_TOML) return undetermined("stellar.toml is larger than the SEP-1 limit");
    currencies = parse(text)["CURRENCIES"];
  } catch {
    return undetermined("stellar.toml could not be fetched or parsed");
  }
  const entry = (Array.isArray(currencies) ? (currencies as Record<string, unknown>[]) : []).find((c) => c["code"] === asset.code && c["issuer"] === asset.issuer);
  if (!entry) return undetermined("stellar.toml does not list this asset and issuer");
  if (entry["regulated"] !== true) return { ...result, status: "not-regulated" };

  const server = typeof entry["approval_server"] === "string" ? entry["approval_server"] : undefined;
  if (server) result.approvalServer = server;
  if (typeof entry["approval_criteria"] === "string") result.approvalCriteria = entry["approval_criteria"];
  const missing = [
    ...(server?.startsWith("https://") ? [] : ["an https approval_server"]),
    ...(issuerFlags.authRequired ? [] : ["the issuer AUTH_REQUIRED flag"]),
    ...(issuerFlags.authRevocable ? [] : ["the issuer AUTH_REVOCABLE flag"]),
  ];
  if (missing.length) return { ...result, status: "incomplete", notes: [...result.notes, `SEP-8 also requires ${missing.join(", ")}`] };
  return { ...result, status: "regulated", notes: [...result.notes, "Each payment needs the approval server's signature; this tool does not ask for one."] };
}
