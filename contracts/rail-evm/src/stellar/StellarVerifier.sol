// SPDX-License-Identifier: Apache-2.0
pragma solidity 0.8.28;

import {Ed25519} from "./Ed25519.sol";
import {StellarXdr} from "./StellarXdr.sol";

/// One validator's signed vote that a ledger is closed.
struct Vote {
    uint256 validator; // position in the verifier's list
    bytes statement; // the signed statement, after the validator's own key
    bytes32 r;
    bytes32 s;
}

struct EventProof {
    Vote[] votes;
    bytes txSet; // transaction set of the ledger the votes are for
    bytes[] headers; // from the one that `txSet` names, back to the event's ledger
    bytes results; // every transaction result of the event's ledger
    uint256 resultIndex;
    bytes outcome; // what the contract call left behind: its return value and events
    uint256 eventIndex;
}

/// A light client of Stellar: it says whether a contract event happened there, by checking the signatures of Stellar's
/// own validators. TESTNET ONLY, NOT AUDITED. It has no owner and holds nothing.
///
///   votes -> transaction set of ledger M -> header M-1 -> ... -> header N -> results of N -> outcome -> event
///
/// Validators do not sign the header of ledger N, only what led to it, so a later ledger has to confirm it.
/// Which validators to trust is a choice made at deployment. Stellar keeps no list of them on the ledger.
contract StellarVerifier {
    uint256 private constant MAX_VALIDATORS = 64;
    uint32 private constant ENVELOPE_TYPE_SCP = 1;
    uint32 private constant EXTERNALIZE = 2;

    bytes32 public immutable networkId;
    uint256 public immutable threshold;
    /// A newer protocol may change the layouts read here, so it is refused until a new verifier is deployed.
    uint32 public immutable maxProtocol;
    Ed25519.Key[] private _keys;

    error BadConfig();
    error BadVotes();
    error BadTransactionSet();
    error BadHeader();
    error UnknownProtocol();
    error BadResults();
    error BadOutcome();
    error WrongEvent();

    constructor(bytes32 networkId_, bytes32[] memory keys, uint256[] memory edX, uint256 threshold_, uint32 maxProtocol_) {
        uint256 n = keys.length;
        if (networkId_ == 0 || n > MAX_VALIDATORS || edX.length != n || threshold_ > n || threshold_ * 2 <= n) revert BadConfig();
        for (uint256 i; i < n; i++) {
            for (uint256 j; j < i; j++) if (keys[j] == keys[i]) revert BadConfig();
            _keys.push(Ed25519.expand(keys[i], edX[i]));
        }
        (networkId, threshold, maxProtocol) = (networkId_, threshold_, maxProtocol_);
    }

    function validators() external view returns (bytes32[] memory out) {
        out = new bytes32[](_keys.length);
        for (uint256 i; i < out.length; i++) out[i] = _keys[i].raw;
    }

    /// Reverts unless the event whose XDR hashes to `eventHash` happened in a successful Stellar transaction.
    function check(EventProof calldata p, bytes32 eventHash) external view {
        if (sha256(p.txSet) != _agreedTxSet(p.votes)) revert BadTransactionSet();
        if (StellarXdr.u32(p.txSet, 0) != 1) revert BadTransactionSet();
        bytes32 expected = StellarXdr.word(p.txSet, 4);
        if (p.headers.length == 0) revert BadHeader();
        for (uint256 i; i < p.headers.length; i++) {
            if (sha256(p.headers[i]) != expected) revert BadHeader();
            expected = StellarXdr.word(p.headers[i], 4);
        }
        bytes calldata header = p.headers[p.headers.length - 1];
        if (StellarXdr.u32(header, 0) > maxProtocol) revert UnknownProtocol();
        if (sha256(p.results) != StellarXdr.resultHash(header)) revert BadResults();
        // A transaction that is not a successful contract call gives zero, which no outcome hashes to.
        if (sha256(p.outcome) != StellarXdr.invokeHash(p.results, p.resultIndex)) revert BadOutcome();
        if (StellarXdr.eventHash(p.outcome, p.eventIndex) != eventHash) revert WrongEvent();
    }

    /// The transaction set that `threshold` different validators signed as final.
    function _agreedTxSet(Vote[] calldata votes) private view returns (bytes32 agreed) {
        if (votes.length != threshold) revert BadVotes();
        for (uint256 i; i < votes.length; i++) {
            Vote calldata v = votes[i];
            if (v.validator >= _keys.length || (i > 0 && v.validator <= votes[i - 1].validator)) revert BadVotes();
            // slot 8, kind 4, ballot counter 4, value length 4, then the value, which starts with the transaction set
            if (StellarXdr.u32(v.statement, 8) != EXTERNALIZE) revert BadVotes();
            bytes32 txSet = StellarXdr.word(v.statement, 20);
            if (i == 0) agreed = txSet;
            else if (txSet != agreed) revert BadVotes();
            Ed25519.Key memory k = _keys[v.validator];
            if (!Ed25519.verify(abi.encodePacked(networkId, ENVELOPE_TYPE_SCP, uint32(0), k.raw, v.statement), v.r, v.s, k)) revert BadVotes();
        }
    }
}
