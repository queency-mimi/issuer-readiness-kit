// SPDX-License-Identifier: Apache-2.0
// The public mainnet tokens the kit reads (M17). Reading them says nothing about the issuers and implies
// no affiliation. Identity is recorded as evidence, not assumed: look-alike assets use the same codes.

export interface MainnetTarget {
  id: string;
  code: string;
  issuer: string;
  /** What ties this issuer account to the organisation it appears to be, as checked on `checkedAt`. */
  identity: { homeDomain: string; tomlListsIssuer: boolean; note: string; checkedAt: string };
}

export const MAINNET_TARGETS: MainnetTarget[] = [
  {
    id: "benji",
    code: "BENJI",
    issuer: "GBHNGLLIE3KWGKCHIKMHJ5HVZHYIK7WTBE4QF5PLAKL4CJGSEU7HZIW5",
    identity: {
      homeDomain: "www.franklintempleton.com",
      tomlListsIssuer: false,
      note: "The issuer account declares this home domain, but its stellar.toml could not be read (the site answered with a bot challenge), so the link is one-sided.",
      checkedAt: "2026-12-03",
    },
  },
  {
    id: "usdy",
    code: "USDY",
    issuer: "GAJMPX5NBOG6TQFPQGRABJEEB2YE7RFRLUKJDZAZGAD5GFX4J7TADAZ6",
    identity: { homeDomain: "ondo.finance", tomlListsIssuer: true, note: "Home domain and stellar.toml agree.", checkedAt: "2026-12-03" },
  },
  {
    id: "cetes",
    code: "CETES",
    issuer: "GCRYUGD5NVARGXT56XEZI5CIFCQETYHAPQQTHO2O3IQZTHDH4LATMYWC",
    identity: { homeDomain: "etherfuse.com", tomlListsIssuer: true, note: "Home domain and stellar.toml agree.", checkedAt: "2026-12-03" },
  },
];
