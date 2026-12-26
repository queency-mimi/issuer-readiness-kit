// SPDX-License-Identifier: Apache-2.0
pragma solidity 0.8.28;

import {SCL_EIP6565} from "../../vendor/scl/src/lib/libSCL_EIP6565.sol";
import {SCL_sha512} from "../../vendor/scl/src/hash/SCL_sha512.sol";
import {a, d, gx, gy, n, p, pMINUS_1} from "../../vendor/scl/src/fields/SCL_wei25519.sol";

/// Checks ed25519 signatures with the Smooth Crypto Library (vendor/scl). Same steps as its `Verify_LE`, which is an
/// external function and would need its own deployment; a test compares the two.
library Ed25519 {
    struct Key {
        bytes32 raw; // as published, little-endian
        uint256 x; // the same point in the form the library computes with
        uint256 y;
    }

    error BadKey();

    /// `edX` is the point's x coordinate. It is checked, not trusted: the curve equation and the sign bit in the raw
    /// key leave exactly one value that passes.
    function expand(bytes32 raw, uint256 edX) internal view returns (Key memory k) {
        uint256 be = SCL_sha512.Swap256(uint256(raw));
        uint256 edY = be & ((1 << 255) - 1);
        // x = 0 only for the identity and its twin, which are not usable keys
        if (edX == 0 || edX >= p || edY >= p || (edX & 1) != be >> 255) revert BadKey();
        uint256 xx = mulmod(edX, edX, p);
        uint256 yy = mulmod(edY, edY, p);
        // -x^2 + y^2 = 1 + d x^2 y^2
        if (addmod(mulmod(pMINUS_1, xx, p), yy, p) != addmod(1, mulmod(d, mulmod(xx, yy, p), p), p)) revert BadKey();
        k.raw = raw;
        (k.x, k.y) = SCL_EIP6565.Edwards2WeierStrass(edX, edY);
    }

    function verify(bytes memory message, bytes32 r, bytes32 s, Key memory k) internal view returns (bool) {
        uint256 scalar = SCL_sha512.Swap256(uint256(s));
        if (scalar == 0 || scalar >= n) return false;
        uint256 h = SCL_EIP6565.SHA512_modq(abi.encodePacked(r, k.raw, message));
        uint256[6] memory q = [k.x, k.y, p, a, gx, gy];
        return SCL_sha512.Swap256(SCL_EIP6565.ecMulmuladd_edCompress(q, scalar, n - h)) == uint256(r);
    }
}
