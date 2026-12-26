// SPDX-License-Identifier: Apache-2.0
pragma solidity 0.8.28;

/// The one message both chains sign and check. Fixed-width fields only, so two different messages can
/// never share the same bytes. Byte-identical to contracts/rail/src/message.rs.
struct Message {
    bytes32 sourceNetwork;
    bytes32 destNetwork;
    bytes32 sourceRail;
    bytes32 destRail;
    uint64 nonce;
    bytes32 burnToken;
    bytes32 mintToken;
    uint128 amount;
    uint8 senderKind;
    bytes32 sender;
    uint8 recipientKind;
    bytes32 recipient;
}

library RailMessage {
    uint256 internal constant LEN = 290;
    bytes4 internal constant TAG = "IRKM";
    uint32 internal constant VERSION = 1;

    uint8 internal constant KIND_STELLAR_ACCOUNT = 0;
    uint8 internal constant KIND_STELLAR_CONTRACT = 1;
    uint8 internal constant KIND_EVM = 2;

    error BadMessage();

    function encode(Message memory m) internal pure returns (bytes memory) {
        return bytes.concat(
            abi.encodePacked(TAG, VERSION, m.sourceNetwork, m.destNetwork, m.sourceRail, m.destRail),
            abi.encodePacked(m.nonce, m.burnToken, m.mintToken, m.amount),
            abi.encodePacked(m.senderKind, m.sender, m.recipientKind, m.recipient)
        );
    }

    /// Reverts on a wrong length, tag or version. Field values are the caller's to check.
    function decode(bytes calldata b) internal pure returns (Message memory m) {
        if (b.length != LEN || bytes4(b[0:4]) != TAG || uint32(bytes4(b[4:8])) != VERSION) revert BadMessage();
        m.sourceNetwork = bytes32(b[8:40]);
        m.destNetwork = bytes32(b[40:72]);
        m.sourceRail = bytes32(b[72:104]);
        m.destRail = bytes32(b[104:136]);
        m.nonce = uint64(bytes8(b[136:144]));
        m.burnToken = bytes32(b[144:176]);
        m.mintToken = bytes32(b[176:208]);
        m.amount = uint128(bytes16(b[208:224]));
        m.senderKind = uint8(b[224]);
        m.sender = bytes32(b[225:257]);
        m.recipientKind = uint8(b[257]);
        m.recipient = bytes32(b[258:290]);
    }

    function fromAddress(address a) internal pure returns (bytes32) {
        return bytes32(uint256(uint160(a)));
    }
}
