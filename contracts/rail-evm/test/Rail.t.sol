// SPDX-License-Identifier: Apache-2.0
pragma solidity 0.8.28;

import {Test} from "forge-std/Test.sol";
import {Rail} from "../src/Rail.sol";
import {RailToken} from "../src/RailToken.sol";
import {Message, RailMessage} from "../src/RailMessage.sol";
import {EventProof, StellarVerifier} from "../src/stellar/StellarVerifier.sol";

/// Accepts every proof, so these tests can look at the rail alone. The real one is tested in StellarVerifier.t.sol.
contract YesVerifier {
    function check(EventProof calldata, bytes32) external pure {}
}

contract RailTest is Test {
    StellarVerifier verifier = StellarVerifier(address(new YesVerifier()));

    bytes32 constant STELLAR = keccak256("stellar network");
    bytes32 constant S_RAIL = keccak256("stellar rail");
    bytes32 constant S_TOKEN = keccak256("stellar token");
    bytes32 constant ALICE_S = keccak256("alice on stellar");
    uint128 constant CAP = 1_000;
    uint64 constant WINDOW = 3_600;
    uint64 constant DELAY = 1 days;

    address owner = makeAddr("owner");
    address guardian = makeAddr("guardian");
    address alice = makeAddr("alice");
    Rail rail;
    RailToken token;
    uint256[] keys;

    function setUp() public {
        keys = _sorted(1);
        rail = new Rail("Demo", "DEMO", owner, guardian, DELAY, _config(keys), verifier);
        token = rail.token();
        vm.prank(owner);
        rail.setPeer(STELLAR, S_RAIL, S_TOKEN);
    }

    // --- helpers ---

    function _sorted(uint256 from) internal pure returns (uint256[] memory k) {
        k = new uint256[](3);
        for (uint256 i; i < 3; i++) k[i] = from + i;
        for (uint256 i; i < 3; i++) {
            for (uint256 j = i + 1; j < 3; j++) {
                if (vm.addr(k[j]) < vm.addr(k[i])) (k[i], k[j]) = (k[j], k[i]);
            }
        }
    }

    function _config(uint256[] memory k) internal pure returns (Rail.Config memory c) {
        c.signers = new address[](k.length);
        for (uint256 i; i < k.length; i++) c.signers[i] = vm.addr(k[i]);
        (c.threshold, c.cap, c.window) = (2, CAP, WINDOW);
    }

    function _msg(uint64 nonce, address to, uint128 amount) internal view returns (Message memory) {
        return Message({
            sourceNetwork: STELLAR,
            destNetwork: bytes32(block.chainid),
            sourceRail: S_RAIL,
            destRail: RailMessage.fromAddress(address(rail)),
            nonce: nonce,
            burnToken: S_TOKEN,
            mintToken: RailMessage.fromAddress(address(token)),
            amount: amount,
            senderKind: 0,
            sender: ALICE_S,
            recipientKind: 2,
            recipient: RailMessage.fromAddress(to)
        });
    }

    function _sig(bytes memory b, uint256 key) internal pure returns (bytes memory) {
        (uint8 v, bytes32 r, bytes32 s) = vm.sign(key, keccak256(b));
        return abi.encodePacked(r, s, v);
    }

    function _pair(bytes memory b, uint256 k0, uint256 k1) internal pure returns (bytes[] memory s) {
        s = new bytes[](2);
        (s[0], s[1]) = (_sig(b, k0), _sig(b, k1));
    }

    function _mint(Message memory m) internal {
        bytes memory b = RailMessage.encode(m);
        rail.mint(b, _pair(b, keys[0], keys[1]));
    }

    /// Fast mint, then its proof, so that only the hourly bucket is left to limit the next one.
    function _mintProven(Message memory m) internal {
        _mint(m);
        EventProof memory p;
        rail.prove(RailMessage.encode(m), p);
    }

    function _refused(Message memory m, bytes4 err) internal {
        bytes memory b = RailMessage.encode(m);
        bytes[] memory s = _pair(b, keys[0], keys[1]);
        vm.expectRevert(err);
        rail.mint(b, s);
    }

    // --- minting ---

    function test_a_signed_stellar_burn_is_minted_once() public {
        Message memory m = _msg(7, alice, 300);
        _mint(m);
        assertEq(token.balanceOf(alice), 300);
        assertEq(token.totalSupply(), 300);
        assertEq(rail.available(), CAP - 300);
        assertEq(rail.minted(7), keccak256(RailMessage.encode(m)));
        _refused(m, Rail.AlreadyMinted.selector);
        _refused(_msg(7, alice, 1), Rail.AlreadyMinted.selector);
        vm.warp(block.timestamp + 3650 days);
        _refused(m, Rail.AlreadyMinted.selector);
    }

    function test_every_wrong_field_is_refused_even_when_fully_signed() public {
        bytes32 x = keccak256("other");
        Message memory m = _msg(1, alice, 10);
        m.destNetwork = x;
        _refused(m, Rail.WrongDestination.selector);
        m = _msg(1, alice, 10);
        m.destRail = x;
        _refused(m, Rail.WrongDestination.selector);
        m = _msg(1, alice, 10);
        m.sourceNetwork = x;
        _refused(m, Rail.UnknownNetwork.selector);
        m = _msg(1, alice, 10);
        m.sourceRail = x;
        _refused(m, Rail.UntrustedSource.selector);
        m = _msg(1, alice, 10);
        m.burnToken = x;
        _refused(m, Rail.WrongToken.selector);
        m = _msg(1, alice, 10);
        m.mintToken = x;
        _refused(m, Rail.WrongToken.selector);
        m = _msg(1, alice, 10);
        m.senderKind = 2;
        _refused(m, Rail.BadMessage.selector);
        m = _msg(1, alice, 10);
        m.recipientKind = 1;
        _refused(m, Rail.BadRecipient.selector);
        m = _msg(1, alice, 10);
        m.recipient |= bytes32(uint256(1) << 200);
        _refused(m, Rail.BadRecipient.selector);
        _refused(_msg(1, address(0), 10), Rail.BadRecipient.selector);
        _refused(_msg(1, address(rail), 10), Rail.BadRecipient.selector);
        _refused(_msg(1, address(token), 10), Rail.BadRecipient.selector);
        _refused(_msg(1, alice, 0), Rail.BadAmount.selector);
        _refused(_msg(1, alice, type(uint128).max), Rail.TooMuchUnproven.selector);
        _mint(_msg(1, alice, 10));
    }

    function test_malformed_bytes_are_refused() public {
        bytes memory good = RailMessage.encode(_msg(1, alice, 10));
        bytes[] memory bad = new bytes[](5);
        bad[0] = "";
        bad[1] = new bytes(289);
        for (uint256 i; i < 289; i++) bad[1][i] = good[i];
        bad[2] = bytes.concat(good, hex"00");
        bad[3] = bytes.concat(good);
        bad[3][0] = "X";
        bad[4] = bytes.concat(good);
        bad[4][7] = 0x02;
        for (uint256 i; i < bad.length; i++) {
            bytes[] memory s = _pair(bad[i], keys[0], keys[1]);
            vm.expectRevert(RailMessage.BadMessage.selector);
            rail.mint(bad[i], s);
        }
    }

    function _badSigs(bytes memory b, bytes[] memory s) internal {
        vm.expectRevert(Rail.BadSignatures.selector);
        rail.mint(b, s);
    }

    function test_only_enough_different_known_signers_can_approve() public {
        bytes memory b = RailMessage.encode(_msg(1, alice, 10));
        _badSigs(b, new bytes[](0));
        bytes[] memory one = new bytes[](1);
        one[0] = _sig(b, keys[0]);
        _badSigs(b, one);
        bytes[] memory three = new bytes[](3);
        for (uint256 i; i < 3; i++) three[i] = _sig(b, keys[i]);
        _badSigs(b, three);
        _badSigs(b, _pair(b, keys[0], keys[0]));
        _badSigs(b, _pair(b, keys[1], keys[0]));
        _badSigs(b, _pair(b, keys[0], 99));
        _badSigs(b, _pair(b, 99, keys[1]));
        _badSigs(b, _pair(RailMessage.encode(_msg(2, alice, 10)), keys[0], keys[1]));
        _badSigs(b, new bytes[](2));
        rail.mint(b, _pair(b, keys[0], keys[2]));
    }

    function test_the_mirrored_form_of_a_signature_is_refused() public {
        bytes memory b = RailMessage.encode(_msg(1, alice, 10));
        (uint8 v, bytes32 r, bytes32 s) = vm.sign(keys[0], keccak256(b));
        uint256 n = 0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEBAAEDCE6AF48A03BBFD25E8CD0364141;
        bytes[] memory sigs = _pair(b, keys[0], keys[1]);
        sigs[0] = abi.encodePacked(r, bytes32(n - uint256(s)), v == 27 ? uint8(28) : uint8(27));
        _badSigs(b, sigs);
    }

    function test_splitting_a_transfer_does_not_get_around_the_cap() public {
        for (uint64 i; i < 4; i++) _mintProven(_msg(i, alice, 250));
        _refused(_msg(4, alice, 1), Rail.CapExceeded.selector);
        vm.warp(block.timestamp + WINDOW / 2);
        assertEq(rail.available(), CAP / 2);
        _refused(_msg(5, alice, CAP / 2 + 1), Rail.CapExceeded.selector);
        _mint(_msg(4, alice, 1));
        vm.warp(block.timestamp + 100 * WINDOW);
        assertEq(rail.available(), CAP);
    }

    function test_a_mint_to_a_frozen_holder_changes_nothing_and_can_be_retried() public {
        vm.prank(owner);
        token.setFrozen(alice, true);
        bytes memory b = RailMessage.encode(_msg(1, alice, 10));
        bytes[] memory s = _pair(b, keys[0], keys[1]);
        vm.expectRevert(abi.encodeWithSelector(RailToken.Frozen.selector, alice));
        rail.mint(b, s);
        assertEq(rail.minted(1), 0);
        assertEq(rail.available(), CAP);
        vm.prank(owner);
        token.setFrozen(alice, false);
        rail.mint(b, s);
        assertEq(token.balanceOf(alice), 10);
    }

    // --- burning ---

    function test_a_burn_destroys_the_tokens_and_records_the_exact_message() public {
        _mint(_msg(0, alice, 500));
        vm.roll(1234);
        vm.prank(alice);
        assertEq(rail.burn(1, ALICE_S, 200), 0);
        assertEq(token.totalSupply(), 300);
        Message memory m = Message({
            sourceNetwork: bytes32(block.chainid),
            destNetwork: STELLAR,
            sourceRail: RailMessage.fromAddress(address(rail)),
            destRail: S_RAIL,
            nonce: 0,
            burnToken: RailMessage.fromAddress(address(token)),
            mintToken: S_TOKEN,
            amount: 200,
            senderKind: 2,
            sender: RailMessage.fromAddress(alice),
            recipientKind: 1,
            recipient: ALICE_S
        });
        (bytes32 digest, uint64 blockNumber) = rail.burned(0);
        assertEq(digest, keccak256(RailMessage.encode(m)));
        assertEq(blockNumber, 1234);
        assertEq(rail.nextNonce(), 1);
    }

    function _burnRefused(uint8 kind, bytes32 to, uint128 amount, bytes4 err) internal {
        vm.prank(alice);
        vm.expectRevert(err);
        rail.burn(kind, to, amount);
    }

    function test_a_burn_that_could_never_arrive_is_refused() public {
        _mint(_msg(0, alice, 500));
        _burnRefused(0, ALICE_S, 0, Rail.BadAmount.selector);
        _burnRefused(0, ALICE_S, CAP + 1, Rail.BadAmount.selector);
        _burnRefused(2, ALICE_S, 1, Rail.BadRecipient.selector);
        _burnRefused(0, 0, 1, Rail.BadRecipient.selector);
        _burnRefused(1, S_RAIL, 1, Rail.BadRecipient.selector);
        _burnRefused(1, S_TOKEN, 1, Rail.BadRecipient.selector);
        vm.expectRevert(); // no balance
        rail.burn(0, ALICE_S, 1);
        Rail fresh = new Rail("Demo", "DEMO", owner, guardian, DELAY, _config(keys), verifier);
        vm.expectRevert(Rail.UnknownNetwork.selector);
        fresh.burn(0, ALICE_S, 1);
    }

    // --- control ---

    function test_pause_stops_both_directions_and_only_the_owner_lifts_it() public {
        _mint(_msg(0, alice, 5));
        vm.prank(alice);
        vm.expectRevert(Rail.NotAllowed.selector);
        rail.pause();
        vm.prank(guardian);
        rail.pause();
        _refused(_msg(1, alice, 1), Rail.IsPaused.selector);
        _burnRefused(0, ALICE_S, 1, Rail.IsPaused.selector);
        vm.prank(guardian);
        vm.expectRevert(Rail.NotAllowed.selector);
        rail.unpause();
        vm.prank(owner);
        rail.unpause();
        _mint(_msg(1, alice, 1));
    }

    function test_a_linked_rail_can_never_be_replaced() public {
        vm.startPrank(owner);
        vm.expectRevert(Rail.PeerAlreadySet.selector);
        rail.setPeer(STELLAR, S_TOKEN, S_RAIL);
        Rail fresh = new Rail("Demo", "DEMO", owner, guardian, DELAY, _config(keys), verifier);
        bytes32 self = bytes32(block.chainid);
        bytes32[3][5] memory bad =
            [[bytes32(0), S_RAIL, S_TOKEN], [self, S_RAIL, S_TOKEN], [STELLAR, 0, S_TOKEN], [STELLAR, S_RAIL, 0], [STELLAR, S_RAIL, S_RAIL]];
        for (uint256 i; i < bad.length; i++) {
            vm.expectRevert(Rail.BadPeer.selector);
            fresh.setPeer(bad[i][0], bad[i][1], bad[i][2]);
        }
    }

    function test_new_signers_wait_and_the_guardian_can_cancel() public {
        uint256[] memory k = _sorted(11);
        Rail.Config memory c = _config(k);
        vm.startPrank(owner);
        vm.expectRevert(Rail.NothingPending.selector);
        rail.applyConfig(c);
        rail.proposeConfig(c);
        vm.warp(block.timestamp + DELAY - 1);
        vm.expectRevert(Rail.TooEarly.selector);
        rail.applyConfig(c);
        vm.stopPrank();
        vm.prank(guardian);
        rail.cancel();
        vm.warp(block.timestamp + 1);
        vm.startPrank(owner);
        vm.expectRevert(Rail.NothingPending.selector);
        rail.applyConfig(c);

        rail.proposeConfig(c);
        vm.warp(block.timestamp + DELAY);
        Rail.Config memory swapped = _config(_sorted(21));
        vm.expectRevert(Rail.NothingPending.selector);
        rail.applyConfig(swapped);
        rail.applyConfig(c);
        vm.stopPrank();
        _refused(_msg(1, alice, 1), Rail.BadSignatures.selector);
        keys = k;
        _mint(_msg(1, alice, 1));
    }

    function test_a_weak_signer_set_is_refused() public {
        vm.startPrank(owner);
        Rail.Config memory c = _config(keys);
        uint32[3] memory thresholds = [uint32(0), 1, 4];
        for (uint256 i; i < 3; i++) {
            c.threshold = thresholds[i];
            _badConfig(c);
        }
        c = _config(keys);
        c.signers[1] = c.signers[0];
        _badConfig(c);
        c = _config(keys);
        c.signers[0] = address(0);
        _badConfig(c);
        c = _config(keys);
        c.cap = 0;
        _badConfig(c);
        c.cap = uint128(uint64(type(int64).max)) + 1;
        _badConfig(c);
        c = _config(keys);
        c.window = 0;
        _badConfig(c);
        c = _config(keys);
        c.signers = new address[](4);
        for (uint160 i; i < 4; i++) c.signers[i] = address(i + 1);
        _badConfig(c); // 2 of 4 is not a majority
    }

    function _badConfig(Rail.Config memory c) internal {
        vm.expectRevert(Rail.BadConfig.selector);
        rail.proposeConfig(c);
    }

    function test_the_issuer_can_move_the_mint_right_after_the_wait() public {
        address next = makeAddr("next rail");
        vm.startPrank(owner);
        rail.proposeMinter(next);
        vm.expectRevert(Rail.TooEarly.selector);
        rail.applyMinter(next);
        vm.warp(block.timestamp + DELAY);
        rail.applyMinter(next);
        assertEq(token.minter(), next);
    }

    function test_strangers_can_do_nothing_privileged() public {
        Rail.Config memory c = _config(keys);
        vm.startPrank(alice);
        bytes4 no = Rail.NotAllowed.selector;
        vm.expectRevert(no);
        rail.unpause();
        vm.expectRevert(no);
        rail.cancel();
        vm.expectRevert(no);
        rail.proposeConfig(c);
        vm.expectRevert(no);
        rail.applyConfig(c);
        vm.expectRevert(no);
        rail.proposeMinter(alice);
        vm.expectRevert(no);
        rail.applyMinter(alice);
        vm.expectRevert(no);
        rail.setPeer(STELLAR, S_RAIL, S_TOKEN);
        vm.expectRevert(RailToken.NotMinter.selector);
        token.mint(alice, 1);
        vm.expectRevert(RailToken.NotMinter.selector);
        token.burn(alice, 0);
        vm.expectRevert(RailToken.NotMinter.selector);
        token.setMinter(alice);
        vm.expectRevert(RailToken.NotIssuer.selector);
        token.setFrozen(alice, true);
    }

    // --- shared vectors ---

    function test_the_shared_vectors_encode_and_decode_to_the_same_bytes() public view {
        string memory json = vm.readFile("../../fixtures/rail/vectors.json");
        for (uint256 i; i < 2; i++) {
            string memory at = string.concat("[", vm.toString(i), "]");
            bytes memory b = vm.parseJsonBytes(json, string.concat(at, ".bytes"));
            string memory f = string.concat(at, ".fields.");
            Message memory m;
            m.sourceNetwork = vm.parseJsonBytes32(json, string.concat(f, "sourceNetwork"));
            m.destNetwork = vm.parseJsonBytes32(json, string.concat(f, "destNetwork"));
            m.sourceRail = vm.parseJsonBytes32(json, string.concat(f, "sourceRail"));
            m.destRail = vm.parseJsonBytes32(json, string.concat(f, "destRail"));
            m.nonce = uint64(vm.parseJsonUint(json, string.concat(f, "nonce")));
            m.burnToken = vm.parseJsonBytes32(json, string.concat(f, "burnToken"));
            m.mintToken = vm.parseJsonBytes32(json, string.concat(f, "mintToken"));
            m.amount = uint128(vm.parseJsonUint(json, string.concat(f, "amount")));
            m.senderKind = uint8(vm.parseJsonUint(json, string.concat(f, "senderKind")));
            m.sender = vm.parseJsonBytes32(json, string.concat(f, "sender"));
            m.recipientKind = uint8(vm.parseJsonUint(json, string.concat(f, "recipientKind")));
            m.recipient = vm.parseJsonBytes32(json, string.concat(f, "recipient"));
            assertEq(RailMessage.encode(m), b);
            assertEq(keccak256(abi.encode(this.decode(b))), keccak256(abi.encode(m)));
            assertEq(keccak256(b), vm.parseJsonBytes32(json, string.concat(at, ".digest")));
        }
    }

    // --- properties ---

    function testFuzz_decode_undoes_encode(Message memory m) public view {
        bytes memory b = RailMessage.encode(m);
        assertEq(b.length, RailMessage.LEN);
        assertEq(keccak256(abi.encode(this.decode(b))), keccak256(abi.encode(m)));
    }

    function decode(bytes calldata b) external pure returns (Message memory) {
        return RailMessage.decode(b);
    }

    /// However transfers are split and spaced, one window never lets through more than two caps.
    function testFuzz_a_window_never_passes_two_caps(uint16[20] memory amounts, uint16[20] memory gaps) public {
        uint256 end = block.timestamp + WINDOW;
        for (uint64 i; i < 20; i++) {
            vm.warp(block.timestamp + gaps[i] % 400);
            if (block.timestamp > end) break;
            uint128 amount = uint128(amounts[i]) % CAP + 1;
            if (amount <= rail.available()) _mintProven(_msg(i, alice, amount));
            else _refused(_msg(i, alice, amount), Rail.CapExceeded.selector);
        }
        assertLe(token.totalSupply(), 2 * uint256(CAP));
    }
}
