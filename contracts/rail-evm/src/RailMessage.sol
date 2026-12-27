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

    /// keccak256 of the `Burned` event that the Stellar rail emits for this message, in Stellar's own encoding:
    /// topics "burned", nonce and sender, and a map holding the message. Only that contract can emit it.
    function burnedEventHash(Message memory m, bytes calldata message) internal pure returns (bytes32) {
        bytes memory topics = abi.encodePacked(
            uint32(3), uint32(15), uint32(6), bytes8("burned"), uint32(5), m.nonce, uint32(18), uint32(m.senderKind),
            // an account is written with its key type in front
            m.senderKind == KIND_STELLAR_ACCOUNT ? abi.encodePacked(uint32(0), m.sender) : abi.encodePacked(m.sender)
        );
        bytes memory data = abi.encodePacked(
            uint32(17), uint32(1), uint32(1), uint32(15), uint32(7), bytes8("message"), uint32(13), uint32(LEN), message, bytes2(0)
        );
        // extension 0, contract present, its id, type contract, version 0
        return keccak256(abi.encodePacked(uint32(0), uint32(1), m.sourceRail, uint32(1), uint32(0), topics, data));
    }

    function fromAddress(address a) internal pure returns (bytes32) {
        return bytes32(uint256(uint160(a)));
    }
}
