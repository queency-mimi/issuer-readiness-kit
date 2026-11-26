#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Independent StrKey encoder (SEP-23) used to produce the test vectors in
crates/core/src/strkey.rs. Standard library only."""
import base64, struct

def crc16(b):
    crc = 0
    for x in b:
        crc ^= x << 8
        for _ in range(8):
            crc = ((crc << 1) ^ 0x1021) & 0xFFFF if crc & 0x8000 else (crc << 1) & 0xFFFF
    return crc

def enc(ver, payload):
    d = bytes([ver]) + payload
    d += struct.pack("<H", crc16(d))
    return base64.b32encode(d).decode().rstrip("=")

if __name__ == "__main__":
    print("G zero ", enc(6 << 3, bytes(32)))
    print("C zero ", enc(2 << 3, bytes(32)))
    print("G 0xff ", enc(6 << 3, bytes([0xFF] * 32)))
    print("G 0..31", enc(6 << 3, bytes(range(32))))
    print("C 0..31", enc(2 << 3, bytes(range(32))))
    print("L 0..31", enc(11 << 3, bytes(range(32))))
    print("B 0,0..31", enc(1 << 3, bytes([0]) + bytes(range(32))))
    print("M 0..39", enc(12 << 3, bytes(range(40))))
