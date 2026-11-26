#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Write the SYNTHETIC baseline fixtures for HAL-007 (fixtures/holders-at-ledger/baseline/*).
Addresses are derived from sha256(seed) and are not real holders. Offline,
standard library only. Usage: python3 -I scripts/holders-at-ledger/gen-baseline-fixtures.py"""
import hashlib, json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from importlib import util
spec = util.spec_from_file_location("sk", os.path.join(os.path.dirname(os.path.abspath(__file__)), "gen-strkey-vectors.py"))
sk = util.module_from_spec(spec); spec.loader.exec_module(sk)

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "fixtures", "holders-at-ledger", "baseline")
USDC = "USDC:GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN"
HEADER = "class,address,asset,balance,flags,last_modified_ledger"
META = {"asOfLedger": 65289000, "asOfClosedAtUnix": 1793730000, "source": "hubble-csv",
        "exportedAt": "2026-11-03T00:00:00Z", "query": "SYNTHETIC fixture (scripts/gen-baseline-fixtures.py); not a Hubble export"}

def addr(ver, seed, extra=b""):
    return sk.enc(ver, extra + hashlib.sha256(seed.encode()).digest())

def g(i): return addr(6 << 3, f"g{i}")
def c(i): return addr(2 << 3, f"c{i}")
def l(i): return addr(11 << 3, f"l{i}")
def b(i): return addr(1 << 3, f"b{i}", b"\x00")

def write(name, rows, header=HEADER, meta=META):
    d = os.path.join(ROOT, name); os.makedirs(d, exist_ok=True)
    with open(os.path.join(d, "baseline.csv"), "w") as f:
        f.write(header + "\n" + "".join(r + "\n" for r in rows))
    with open(os.path.join(d, "baseline.meta.json"), "w") as f:
        json.dump(meta, f, indent=2); f.write("\n")

mixed = []
for i in range(10): mixed.append(f"trustline,{g(i)},{USDC},{(i + 1) * 10_000_000},1,{65288000 + i}")
for i in range(4): mixed.append(f"native_account,{g(100 + i)},native,{(i + 5) * 10_000_000},,{65287000 + i}")
for i in range(2): mixed.append(f"contract_balance,{c(i)},{USDC},{(i + 1) * 3},,65288500")
mixed.append(f"claimable_balance,{b(0)},{USDC},5000000,,65286000")
for i in range(2): mixed.append(f"pool_reserve,{l(i)},{USDC},{(i + 1) * 777},,65285000")
mixed.append(f"pool_share,{g(5)},pool:{l(0)},100,1,65285000")
write("mixed", mixed)
write("bad-float", [f"trustline,{g(0)},{USDC},10.5,1,65288000"])
write("bad-exponent", [f"trustline,{g(0)},{USDC},1e7,1,65288000"])
write("bad-negative", [f"trustline,{g(0)},{USDC},-1,1,65288000"])
write("bad-header", [f"trustline,{g(0)},{USDC},1,1,65288000"], header="class,address,asset,balance,flags")
write("bad-fields", [f"trustline,{g(0)},{USDC},1,1"])
write("bad-after-asof", [f"trustline,{g(0)},{USDC},1,1,65289001"])
print("wrote", ROOT)
