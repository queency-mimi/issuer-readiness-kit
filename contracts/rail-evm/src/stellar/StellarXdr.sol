// SPDX-License-Identifier: Apache-2.0
pragma solidity 0.8.28;

/// Reads the few Stellar structures a burn proof needs, always from the first byte and in order.
///
/// It never searches. An ordinary path payment lets its sender put 32 chosen bytes (the receiving account) after
/// numbers of their choice in Stellar's results, so a verifier that looks for a hash, or starts where the caller says,
/// can be shown a burn that never happened. Anything unknown reverts.
/// Layouts: https://github.com/stellar/stellar-xdr, protocol 30.
library StellarXdr {
    error BadXdr();

    uint32 private constant TX_SUCCESS = 0;
    uint32 private constant TX_FAILED = type(uint32).max; // -1
    uint32 private constant FEE_BUMP_SUCCESS = 1;
    uint32 private constant FEE_BUMP_FAILED = uint32(int32(-13));
    uint32 private constant NO_ISSUER = uint32(int32(-9));
    uint32 private constant INVOKE_HOST_FUNCTION = 24;
    uint32 private constant LAST_OPERATION = 26;

    function u32(bytes calldata b, uint256 at) internal pure returns (uint32) {
        return uint32(bytes4(b[at:at + 4]));
    }

    function word(bytes calldata b, uint256 at) internal pure returns (bytes32) {
        return bytes32(b[at:at + 32]);
    }

    /// Variable-length bytes, padded to four.
    function skipBytes(bytes calldata b, uint256 at) internal pure returns (uint256) {
        return at + 4 + ((uint256(u32(b, at)) + 3) & ~uint256(3));
    }

    // --- ledger header ---

    /// `txSetResultHash`: the hash of every transaction result in this ledger.
    function resultHash(bytes calldata header) internal pure returns (bytes32) {
        uint256 at = 4 + 32 + 32 + 8; // version, previous header, transaction set, close time
        uint256 upgrades = u32(header, at);
        at += 4;
        for (; upgrades > 0; upgrades--) at = skipBytes(header, at);
        uint32 kind = u32(header, at);
        at += 4;
        // The two "empty" kinds are ledgers without transactions, so without a burn.
        if (kind == 3) at += 8; // milliseconds
        else if (kind != 1) revert BadXdr();
        if (u32(header, at) != 0) revert BadXdr();
        at = skipBytes(header, at + 36); // the proposer's key and signature
        return word(header, at);
    }

    // --- transaction results ---

    /// The hash a successful contract call left at position `index`, or zero if that transaction is anything else.
    function invokeHash(bytes calldata b, uint256 index) internal pure returns (bytes32 found) {
        if (index >= u32(b, 0)) revert BadXdr();
        uint256 at = 4;
        for (uint256 i; i <= index; i++) {
            at += 32 + 8; // transaction hash, fee
            uint32 code = u32(b, at);
            at += 4;
            bool bumped = code == FEE_BUMP_SUCCESS || code == FEE_BUMP_FAILED;
            if (bumped) {
                at += 32 + 8;
                code = u32(b, at);
                at += 4;
            }
            found = 0;
            if (code == TX_SUCCESS || code == TX_FAILED) {
                uint256 count = u32(b, at);
                at += 4;
                // A contract call is always the only operation of its transaction.
                if (code == TX_SUCCESS && count == 1 && u32(b, at) == 0 && u32(b, at + 4) == INVOKE_HOST_FUNCTION && u32(b, at + 8) == 0) {
                    found = word(b, at + 12);
                }
                for (; count > 0; count--) at = _skipOperation(b, at);
            }
            if (bumped) at = _zero(b, at);
            at = _zero(b, at);
        }
    }

    function _zero(bytes calldata b, uint256 at) private pure returns (uint256) {
        if (u32(b, at) != 0) revert BadXdr();
        return at + 4;
    }

    function _skipOperation(bytes calldata b, uint256 at) private pure returns (uint256) {
        if (u32(b, at) != 0) return at + 4; // refused before it ran
        uint32 op = u32(b, at + 4);
        uint32 code = u32(b, at + 8);
        at += 12;
        if (op > LAST_OPERATION) revert BadXdr();
        bool path = op == 2 || op == 13;
        if (path && code == NO_ISSUER) return _skipAsset(b, at);
        if (code != 0) return at;
        if (path) return _skipAsset(b, _skipClaims(b, at) + 36) + 8; // receiver, asset, amount
        if (op == 3 || op == 4 || op == 12) {
            at = _skipClaims(b, at);
            uint32 effect = u32(b, at);
            at += 4;
            if (effect == 2) return at; // deleted
            if (effect > 2) revert BadXdr();
            at = _skipAsset(b, _skipAsset(b, at + 36 + 8)); // seller, offer, two assets
            return at + 8 + 8 + 4 + 4; // amount, price, flags, extension
        }
        if (op == 8) return at + 8; // account merge: the balance
        if (op == 9) return at + 4 + uint256(u32(b, at)) * 44; // inflation: payouts
        if (op == 14) return at + 36; // claimable balance id
        if (op == INVOKE_HOST_FUNCTION) return at + 32;
        return at;
    }

    function _skipClaims(bytes calldata b, uint256 at) private pure returns (uint256) {
        uint256 count = u32(b, at);
        at += 4;
        for (; count > 0; count--) {
            uint32 kind = u32(b, at);
            if (kind > 2) revert BadXdr();
            at += 4 + (kind == 0 ? 40 : kind == 1 ? 44 : 32); // who sold it
            at = _skipAsset(b, at) + 8;
            at = _skipAsset(b, at) + 8;
        }
        return at;
    }

    function _skipAsset(bytes calldata b, uint256 at) private pure returns (uint256) {
        uint32 kind = u32(b, at);
        if (kind > 2) revert BadXdr();
        return at + 4 + (kind == 0 ? 0 : kind == 1 ? 40 : 48);
    }

    // --- contract events ---

    /// keccak256 of the event at position `index` in what a contract call left behind (its return value, then events).
    function eventHash(bytes calldata b, uint256 index) internal pure returns (bytes32) {
        uint256 at = _skipValue(b, 0);
        if (index >= u32(b, at)) revert BadXdr();
        at += 4;
        for (; index > 0; index--) at = _skipEvent(b, at);
        return keccak256(b[at:_skipEvent(b, at)]);
    }

    function _skipEvent(bytes calldata b, uint256 at) private pure returns (uint256) {
        at = _zero(b, at);
        uint32 hasContract = u32(b, at);
        if (hasContract > 1) revert BadXdr();
        at += 4 + 32 * uint256(hasContract) + 4; // contract, type
        at = _zero(b, at);
        uint256 topics = u32(b, at);
        at += 4;
        for (; topics > 0; topics--) at = _skipValue(b, at);
        return _skipValue(b, at);
    }

    function _skipValue(bytes calldata b, uint256 at) private pure returns (uint256) {
        for (uint256 left = 1; left > 0; left--) {
            uint32 kind = u32(b, at);
            at += 4;
            if (kind == 1) continue; // void
            if (kind == 0 || kind == 3 || kind == 4) at += 4;
            else if (kind == 2 || (kind >= 5 && kind <= 8)) at += 8; // error, and 64-bit numbers
            else if (kind == 9 || kind == 10) at += 16;
            else if (kind == 11 || kind == 12) at += 32;
            else if (kind >= 13 && kind <= 15) at = skipBytes(b, at);
            else if (kind == 16 || kind == 17) {
                uint32 present = u32(b, at);
                if (present > 1) revert BadXdr();
                at += 4;
                if (present == 1) {
                    left += uint256(u32(b, at)) * (kind == 17 ? 2 : 1);
                    at += 4;
                }
            } else if (kind == 18) {
                uint32 who = u32(b, at);
                if (who > 5) revert BadXdr();
                at += 4 + (who == 1 || who == 4 ? 32 : who == 0 || who == 3 ? 36 : 40);
            } else {
                revert BadXdr();
            }
        }
        return at;
    }
}
