// SPDX-License-Identifier: Apache-2.0
pragma solidity 0.8.28;

import {Test} from "forge-std/Test.sol";
import {Rail} from "../src/Rail.sol";
import {RailToken} from "../src/RailToken.sol";
import {Message, RailMessage} from "../src/RailMessage.sol";
import {Ed25519} from "../src/stellar/Ed25519.sol";
import {EventProof, StellarVerifier, Vote} from "../src/stellar/StellarVerifier.sol";
import {StellarXdr} from "../src/stellar/StellarXdr.sol";
import {SCL_EIP6565} from "../vendor/scl/src/lib/libSCL_EIP6565.sol";

/// Internal library functions, reachable with calldata.
contract Harness {
    function invokeHash(bytes calldata results, uint256 i) external pure returns (bytes32) {
        return StellarXdr.invokeHash(results, i);
    }

    function eventHash(bytes calldata outcome, uint256 i) external pure returns (bytes32) {
        return StellarXdr.eventHash(outcome, i);
    }

    function burned(bytes calldata message) external pure returns (Message memory m, bytes32 h) {
        m = RailMessage.decode(message);
        h = RailMessage.burnedEventHash(m, message);
    }

    function verify(bytes memory m, bytes32 r, bytes32 s, bytes32 raw, uint256 x) external view returns (bool) {
        return Ed25519.verify(m, r, s, Ed25519.expand(raw, x));
    }

    function expand(bytes32 raw, uint256 x) external view returns (Ed25519.Key memory) {
        return Ed25519.expand(raw, x);
    }
}

/// Everything here runs on one real burn on Stellar testnet and the public record of it (fixtures/rail/proof.testnet.json).
contract StellarVerifierTest is Test {
    Harness h;
    StellarVerifier verifier;
    bytes encoded;
    bytes message;
    Message m;
    bytes32 burned;
    bytes32 networkId;
    bytes32[] validators;
    uint256[] xs;

    function setUp() public {
        h = new Harness();
        string memory f = vm.readFile("../../fixtures/rail/proof.testnet.json");
        networkId = vm.parseJsonBytes32(f, ".networkId");
        validators = vm.parseJsonBytes32Array(f, ".validators");
        bytes32[] memory x = vm.parseJsonBytes32Array(f, ".edX");
        for (uint256 i; i < x.length; i++) xs.push(uint256(x[i]));
        verifier = new StellarVerifier(networkId, validators, xs, 2, 30);
        message = vm.parseJsonBytes(f, ".message");
        encoded = vm.parseJsonBytes(f, ".proof");
        (m, burned) = h.burned(message);
    }

    function _proof() internal view returns (EventProof memory) {
        return abi.decode(encoded, (EventProof));
    }

    function _refused(EventProof memory p) internal view {
        try verifier.check(p, burned) {
            revert("a bad proof was accepted");
        } catch {}
    }

    // --- the proof ---

    function test_a_real_burn_is_proven_by_stellars_own_validators() public {
        EventProof memory p = _proof();
        uint256 before = gasleft();
        verifier.check(p, burned);
        emit log_named_uint("gas to check, without calldata", before - gasleft());
        emit log_named_uint("proof bytes", encoded.length);
        assertEq(m.amount, 5e7);
    }

    /// Flips one bit anywhere in what the proof carries. Every byte of it must matter.
    function testFuzz_no_bit_of_a_proof_can_change(uint256 where, uint8 part) public view {
        EventProof memory p = _proof();
        bytes memory b;
        part = part % 6;
        if (part == 0) b = p.txSet;
        else if (part == 1) b = p.headers[where % p.headers.length];
        else if (part == 2) b = p.results;
        else if (part == 3) b = p.outcome;
        else if (part == 4) b = p.votes[where % 2].statement;
        else {
            if (where & 1 == 0) p.votes[0].r ^= bytes32(uint256(1) << (where >> 248));
            else p.votes[1].s ^= bytes32(uint256(1) << (where >> 248));
            return _refused(p);
        }
        uint256 bit = uint256(keccak256(abi.encode(where))) % (b.length * 8);
        b[bit / 8] ^= bytes1(uint8(1 << (bit % 8)));
        _refused(p);
    }

    function test_two_different_known_validators_are_needed() public view {
        EventProof memory p = _proof();
        Vote[] memory both = p.votes;
        p.votes = new Vote[](0);
        _refused(p);
        p.votes = new Vote[](1);
        p.votes[0] = both[0];
        _refused(p);
        p.votes = new Vote[](2);
        (p.votes[0], p.votes[1]) = (both[0], both[0]);
        _refused(p);
        (p.votes[0], p.votes[1]) = (both[1], both[0]);
        _refused(p);
        (p.votes[0], p.votes[1]) = (both[0], both[1]);
        p.votes[1].validator = 2; // signed by another one
        _refused(p);
        p.votes[1].validator = 99;
        _refused(p);
    }

    /// The mistake two other Stellar light clients made: the votes for a ledger say nothing about its results.
    function test_the_ledger_must_be_confirmed_by_a_later_one() public view {
        EventProof memory p = _proof();
        bytes[] memory all = p.headers;
        p.headers = new bytes[](0);
        _refused(p);
        p.headers = new bytes[](1);
        p.headers[0] = all[all.length - 1]; // the right header, with the link to it cut out
        _refused(p);
        p.headers = new bytes[](all.length - 1);
        for (uint256 i; i < p.headers.length; i++) p.headers[i] = all[i]; // one ledger too early
        _refused(p);
    }

    function test_another_event_transaction_or_network_does_not_pass() public {
        EventProof memory p = _proof();
        p.eventIndex = 0; // the token's own burn event
        _refused(p);
        p.eventIndex = 2;
        _refused(p);
        (p.eventIndex, p.resultIndex) = (1, p.resultIndex - 1);
        _refused(p);
        vm.expectRevert(StellarVerifier.WrongEvent.selector);
        verifier.check(_proof(), keccak256("another event"));
        StellarVerifier mainnet = new StellarVerifier(sha256("Public Global Stellar Network ; September 2015"), validators, xs, 2, 30);
        vm.expectRevert(StellarVerifier.BadVotes.selector);
        mainnet.check(_proof(), burned);
        StellarVerifier older = new StellarVerifier(networkId, validators, xs, 2, 29);
        vm.expectRevert(StellarVerifier.UnknownProtocol.selector);
        older.check(_proof(), burned);
    }

    function test_a_weak_or_wrong_validator_list_is_refused() public {
        for (uint256 t; t <= 4; t++) {
            if (t == 2 || t == 3) continue;
            vm.expectRevert(StellarVerifier.BadConfig.selector);
            new StellarVerifier(networkId, validators, xs, t, 30);
        }
        (bytes32[] memory twice, uint256[] memory x) = (validators, xs);
        (twice[1], x[1]) = (twice[0], x[0]);
        vm.expectRevert(StellarVerifier.BadConfig.selector);
        new StellarVerifier(networkId, twice, x, 2, 30);
        x = xs;
        x[0] = 0x7fffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffed - x[0]; // the mirrored point
        vm.expectRevert(Ed25519.BadKey.selector);
        new StellarVerifier(networkId, validators, x, 2, 30);
    }

    // --- reading Stellar's records ---

    /// A busy mainnet ledger with offers, path payments, pools, sponsorships and fee bumps, compared with stellar-sdk.
    function test_mainnet_results_are_read_like_the_official_library_reads_them() public {
        string memory f = vm.readFile("../../fixtures/rail/results.mainnet.json");
        bytes memory results = vm.parseJsonBytes(f, ".results");
        bytes32[] memory hashes = vm.parseJsonBytes32Array(f, ".hashes");
        uint256 calls;
        for (uint256 i; i < hashes.length; i += 1) {
            if (hashes[i] == 0 && i % 8 != 0 && i != hashes.length - 1) continue; // all calls, and a sample of the rest
            assertEq(h.invokeHash(results, i), hashes[i]);
            if (hashes[i] != 0) calls++;
        }
        assertGt(calls, 10);
        vm.expectRevert(StellarXdr.BadXdr.selector);
        h.invokeHash(results, hashes.length);
    }

    /// A path payment whose sender picked the receiver and the amount so that its bytes look like a contract call.
    function test_a_path_payment_cannot_be_dressed_up_as_a_burn() public {
        bytes32 wanted = sha256(_proof().outcome);
        bytes memory claim = abi.encodePacked(uint32(1), uint32(0), bytes32("seller"), uint64(1), uint32(0), uint64(1), uint32(0), uint64(24));
        bytes memory path = abi.encodePacked(uint32(0), uint32(2), uint32(0), uint32(1), claim, uint32(0), wanted, uint32(0), uint64(24));
        bytes memory set = abi.encodePacked(uint32(1), bytes32("tx"), uint64(100), uint32(0), uint32(1), path, uint32(0));
        // The bytes a searching verifier would look for are really there: contract call, success, the wanted hash.
        assertTrue(vm.contains(vm.toString(set), vm.replace(vm.toString(abi.encodePacked(uint32(24), uint32(0), wanted)), "0x", "")));
        assertEq(h.invokeHash(set, 0), 0);
        bytes memory real = abi.encodePacked(uint32(1), bytes32("tx"), uint64(100), uint32(0), uint32(1), uint32(0), uint32(24), uint32(0), wanted, uint32(0));
        assertEq(h.invokeHash(real, 0), wanted);
    }

    // --- signatures ---

    function test_ed25519_matches_the_rfc_and_the_library() public view {
        // RFC 8032, 7.1, test 3
        bytes32 raw = 0xfc51cd8e6218a1a38da47ed00230f0580816ed13ba3303ac5deb911548908025;
        bytes32 r = 0x6291d657deec24024827e69c3abe01a30ce548a284743a445e3680d7db5ac3ac;
        bytes32 s = 0x18ff9b538d16f290ae67f760984dc6594a7c15e9716ed28dc027beceea1ec40a;
        uint256 x = _x(raw);
        assertTrue(h.verify(hex"af82", r, s, raw, x));
        assertFalse(h.verify(hex"af83", r, s, raw, x));
        // The same signature with the group order added to s, which a loose verifier accepts.
        bytes32 high = _swap(bytes32(uint256(_swap(s)) + 0x1000000000000000000000000000000014def9dea2f79cd65812631a5cf5d3ed));
        assertFalse(h.verify(hex"af82", r, high, raw, x));
        assertFalse(h.verify(hex"af82", r, 0, raw, x));
        Ed25519.Key memory k = h.expand(raw, x);
        uint256[5] memory q = [k.x, k.y, 0, 0, uint256(raw)];
        bytes memory good = hex"af82";
        bytes memory bad = hex"af83";
        assertTrue(SCL_EIP6565.Verify_LE(string(good), uint256(r), uint256(s), q));
        assertFalse(SCL_EIP6565.Verify_LE(string(bad), uint256(r), uint256(s), q));
    }

    function _swap(bytes32 v) internal pure returns (bytes32 out) {
        for (uint256 i; i < 32; i++) out |= bytes32(uint256(uint8(v[i])) << (8 * i));
    }

    /// Finds x for a compressed key, as the deploy script does off-chain.
    function _x(bytes32 raw) internal view returns (uint256 x) {
        uint256 p = 0x7fffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffed;
        uint256 d = 0x52036cee2b6ffe738cc740797779e89800700a4d4141d8ab75eb4dca135978a3;
        uint256 be = uint256(_swap(raw));
        uint256 y = be & ((1 << 255) - 1);
        uint256 yy = mulmod(y, y, p);
        uint256 xx = mulmod(addmod(yy, p - 1, p), _pow(addmod(mulmod(d, yy, p), 1, p), p - 2, p), p);
        x = _pow(xx, (p + 3) / 8, p);
        if (mulmod(x, x, p) != xx) x = mulmod(x, _pow(2, (p - 1) / 4, p), p);
        if (x & 1 != be >> 255) x = p - x;
    }

    function _pow(uint256 b, uint256 e, uint256 mod) internal view returns (uint256) {
        (, bytes memory out) = address(5).staticcall(abi.encode(32, 32, 32, b, e, mod));
        return abi.decode(out, (uint256));
    }

    // --- the bridge, at the address the real burn was made for ---

    uint128 constant CAP = 1e8; // twice the burn
    uint64 constant WINDOW = 1 hours;
    uint64 constant DELAY = 1 days;
    address owner = makeAddr("owner");
    address guardian = makeAddr("guardian");
    uint256[3] signerKeys;

    function _rail() internal returns (Rail rail, RailToken token) {
        address at = address(uint160(uint256(m.destRail)));
        vm.chainId(uint256(m.destNetwork));
        signerKeys = [uint256(1), 2, 3];
        for (uint256 i; i < 3; i++) {
            for (uint256 j = i + 1; j < 3; j++) {
                if (vm.addr(signerKeys[j]) < vm.addr(signerKeys[i])) (signerKeys[i], signerKeys[j]) = (signerKeys[j], signerKeys[i]);
            }
        }
        Rail.Config memory c;
        c.signers = new address[](3);
        for (uint256 i; i < 3; i++) c.signers[i] = vm.addr(signerKeys[i]);
        (c.threshold, c.cap, c.window) = (2, CAP, WINDOW);
        vm.setNonce(at, 1);
        deployCodeTo("Rail.sol:Rail", abi.encode("Demo", "DEMO", owner, guardian, DELAY, c, verifier), at);
        rail = Rail(at);
        token = rail.token();
        assertEq(RailMessage.fromAddress(address(token)), m.mintToken);
        vm.prank(owner);
        rail.setPeer(m.sourceNetwork, m.sourceRail, m.burnToken);
    }

    function _approve(bytes memory b) internal view returns (bytes[] memory s) {
        s = new bytes[](2);
        for (uint256 i; i < 2; i++) {
            (uint8 v, bytes32 r, bytes32 ss) = vm.sign(signerKeys[i], keccak256(b));
            s[i] = abi.encodePacked(r, ss, v);
        }
    }

    function _to() internal view returns (address) {
        return address(uint160(uint256(m.recipient)));
    }

    function test_a_proven_burn_is_minted_once_with_no_signer() public {
        (Rail rail, RailToken token) = _rail();
        rail.prove(message, _proof());
        assertEq(token.balanceOf(_to()), m.amount);
        assertEq(rail.unproven(), 0);
        vm.expectRevert(Rail.AlreadyProven.selector);
        rail.prove(message, _proof());
        bytes[] memory s = _approve(message);
        vm.expectRevert(Rail.AlreadyMinted.selector);
        rail.mint(message, s);
    }

    function test_a_proof_confirms_a_fast_mint_without_minting_again() public {
        (Rail rail, RailToken token) = _rail();
        rail.mint(message, _approve(message));
        assertEq(rail.unproven(), m.amount);
        rail.prove(message, _proof());
        assertEq(rail.unproven(), 0);
        assertEq(token.balanceOf(_to()), m.amount);
        assertTrue(rail.proven(m.nonce));
    }

    function test_a_proof_for_other_words_is_refused() public {
        (Rail rail,) = _rail();
        Message memory x = m;
        x.amount += 1;
        bytes memory b = RailMessage.encode(x);
        vm.expectRevert(StellarVerifier.WrongEvent.selector);
        rail.prove(b, _proof());
        x = m;
        x.recipient = RailMessage.fromAddress(makeAddr("thief"));
        b = RailMessage.encode(x);
        vm.expectRevert(StellarVerifier.WrongEvent.selector);
        rail.prove(b, _proof());
    }

    function test_when_the_signers_lied_the_rail_stops_itself_and_still_owes_the_true_burn() public {
        (Rail rail, RailToken token) = _rail();
        address thief = makeAddr("thief");
        Message memory x = m;
        x.recipient = RailMessage.fromAddress(thief);
        bytes memory lie = RailMessage.encode(x);
        rail.mint(lie, _approve(lie));
        vm.expectEmit(address(rail));
        emit Rail.FalseMint(m.nonce, keccak256(lie), keccak256(message));
        rail.prove(message, _proof());
        assertTrue(rail.paused());
        assertEq(token.balanceOf(_to()), 0);
        assertEq(rail.unproven(), m.amount); // the lie counts against the signers for good
        vm.expectRevert(Rail.IsPaused.selector);
        rail.prove(message, _proof());
        vm.prank(owner);
        rail.unpause();
        rail.prove(message, _proof());
        assertEq(token.balanceOf(_to()), m.amount);
        assertEq(rail.unproven(), m.amount);
    }

    /// With every signer key stolen, waiting does not help the thief.
    function test_stolen_keys_can_never_mint_past_one_cap() public {
        (Rail rail, RailToken token) = _rail();
        address thief = makeAddr("thief");
        Message memory x = m;
        x.recipient = RailMessage.fromAddress(thief);
        for (uint64 i; i < 10; i++) {
            x.nonce = 1000 + i;
            bytes memory b = RailMessage.encode(x);
            bytes[] memory s = _approve(b);
            if (i >= 2) vm.expectRevert(Rail.TooMuchUnproven.selector);
            rail.mint(b, s);
            vm.warp(block.timestamp + 30 days);
        }
        assertEq(token.balanceOf(thief), CAP);
        rail.prove(message, _proof()); // honest users are still served
        assertEq(token.balanceOf(_to()), m.amount);
    }

    function test_the_verifier_changes_only_after_the_wait() public {
        (Rail rail,) = _rail();
        StellarVerifier next = new StellarVerifier(networkId, validators, xs, 3, 30);
        vm.expectRevert(Rail.NotAllowed.selector);
        rail.proposeVerifier(next);
        vm.startPrank(owner);
        vm.expectRevert(Rail.BadConfig.selector);
        rail.proposeVerifier(StellarVerifier(makeAddr("no code")));
        rail.proposeVerifier(next);
        vm.expectRevert(Rail.TooEarly.selector);
        rail.applyVerifier(next);
        vm.warp(block.timestamp + DELAY);
        vm.expectRevert(Rail.NothingPending.selector);
        rail.applyVerifier(verifier);
        rail.applyVerifier(next);
        vm.stopPrank();
        vm.expectRevert(StellarVerifier.BadVotes.selector); // now three votes are needed
        rail.prove(message, _proof());
        vm.expectRevert(Rail.NotAllowed.selector);
        rail.applyVerifier(next);
    }
}
