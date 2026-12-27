// SPDX-License-Identifier: Apache-2.0
pragma solidity 0.8.28;

import {ECDSA} from "@openzeppelin/contracts/utils/cryptography/ECDSA.sol";
import {Message, RailMessage} from "./RailMessage.sol";
import {RailToken} from "./RailToken.sol";
import {EventProof, StellarVerifier} from "./stellar/StellarVerifier.sol";

/// The EVM side of a burn-and-mint rail for one Stellar asset. TESTNET ONLY, NOT AUDITED.
///
/// Two ways in. `mint` is fast: signers vouch for a burn, and what they vouched for may not exceed `cap` in total until
/// it is proven. `prove` checks the signatures of Stellar's own validators and needs no signer at all.
/// Same rules as contracts/rail/src/lib.rs. No upgrade function, no external calls except to its own token.
contract Rail {
    /// Settings that can change, and only after the waiting period.
    struct Config {
        address[] signers; // strictly increasing
        uint32 threshold;
        uint128 cap; // largest single transfer, and the size of the inbound bucket
        uint64 window; // seconds for a used-up bucket to refill completely
    }

    struct Pending {
        bytes32 hash;
        uint64 readyAt;
    }

    struct BurnRecord {
        bytes32 digest;
        uint64 blockNumber; // where the Burned event is, so it can be found without scanning logs
    }

    uint256 private constant MIN_THRESHOLD = 2;
    uint256 private constant MAX_SIGNERS = 16;

    address public immutable owner;
    address public immutable guardian; // can only pause and cancel
    RailToken public immutable token;
    uint64 public immutable delay;

    bytes32 public peerNetwork;
    bytes32 public peerRail;
    bytes32 public peerToken;

    Config private _config;
    Pending public pending;
    bool public paused;
    uint64 public nextNonce;
    uint128 private _bucketUsed;
    uint64 private _bucketAt;
    /// Minted on the signers' word alone. Time never lowers it; only proofs do.
    uint128 public unproven;
    StellarVerifier public verifier;

    mapping(uint64 nonce => BurnRecord) public burned;
    /// Digest of the message minted for a source nonce.
    mapping(uint64 nonce => bytes32) public minted;
    mapping(uint64 nonce => bool) public proven;

    event Burned(uint64 indexed nonce, address indexed from, bytes message);
    event Minted(uint64 indexed nonce, address indexed to, uint256 amount, bytes32 digest);
    event PeerSet(bytes32 network, bytes32 rail, bytes32 token);
    event PausedSet(bool paused);
    event ConfigProposed(Config config, uint64 readyAt);
    event ConfigApplied(Config config);
    event MinterProposed(address minter, uint64 readyAt);
    event MinterApplied(address minter);
    event Cancelled();
    event Proven(uint64 indexed nonce, bytes32 digest);
    /// The signers approved something else than what Stellar recorded.
    event FalseMint(uint64 indexed nonce, bytes32 mintedDigest, bytes32 provenDigest);
    event VerifierProposed(address verifier, uint64 readyAt);
    event VerifierApplied(address verifier);

    error IsPaused();
    error BadAmount();
    error BadRecipient();
    error UnknownNetwork();
    error PeerAlreadySet();
    error BadPeer();
    error BadMessage();
    error WrongDestination();
    error UntrustedSource();
    error WrongToken();
    error AlreadyMinted();
    error AlreadyProven();
    error TooMuchUnproven();
    error BadSignatures();
    error CapExceeded();
    error BadConfig();
    error NothingPending();
    error TooEarly();
    error NotAllowed();

    modifier onlyOwner() {
        if (msg.sender != owner) revert NotAllowed();
        _;
    }

    modifier ownerOrGuardian() {
        if (msg.sender != owner && msg.sender != guardian) revert NotAllowed();
        _;
    }

    modifier live() {
        if (paused) revert IsPaused();
        _;
    }

    constructor(string memory name, string memory symbol, address owner_, address guardian_, uint64 delay_, Config memory config_, StellarVerifier verifier_) {
        if (owner_ == guardian_ || owner_ == address(0) || guardian_ == address(0)) revert BadConfig();
        _check(config_);
        _checkVerifier(verifier_);
        verifier = verifier_;
        owner = owner_;
        guardian = guardian_;
        delay = delay_;
        _config = config_;
        _bucketAt = uint64(block.timestamp);
        token = new RailToken(name, symbol, owner_);
    }

    // --- users ---

    /// Burns the caller's tokens and records a message for Stellar. `recipientKind` is 0 for an account
    /// (G...) and 1 for a contract (C...); `recipient` is its 32 raw bytes.
    function burn(uint8 recipientKind, bytes32 recipient, uint128 amount) external live returns (uint64 nonce) {
        if (peerNetwork == 0) revert UnknownNetwork();
        // Above the cap a transfer could never be minted on the other side.
        if (amount == 0 || amount > _config.cap) revert BadAmount();
        if (recipientKind > RailMessage.KIND_STELLAR_CONTRACT || recipient == 0 || recipient == peerRail || recipient == peerToken) {
            revert BadRecipient();
        }
        nonce = nextNonce++;
        bytes memory message = RailMessage.encode(
            Message({
                sourceNetwork: bytes32(block.chainid),
                destNetwork: peerNetwork,
                sourceRail: RailMessage.fromAddress(address(this)),
                destRail: peerRail,
                nonce: nonce,
                burnToken: RailMessage.fromAddress(address(token)),
                mintToken: peerToken,
                amount: amount,
                senderKind: RailMessage.KIND_EVM,
                sender: RailMessage.fromAddress(msg.sender),
                recipientKind: recipientKind,
                recipient: recipient
            })
        );
        burned[nonce] = BurnRecord(keccak256(message), uint64(block.number));
        token.burn(msg.sender, amount);
        emit Burned(nonce, msg.sender, message);
    }

    /// Mints what a Stellar burn paid for. Anyone may submit it; only the signatures matter.
    /// `signatures` holds exactly `threshold` 65-byte signatures, ordered by signer address.
    function mint(bytes calldata message, bytes[] calldata signatures) external live {
        (Message memory m, address to) = _accept(message);
        if (minted[m.nonce] != 0) revert AlreadyMinted();
        bytes32 digest = keccak256(message);
        _checkSignatures(digest, signatures);
        if (uint256(unproven) + m.amount > _config.cap) revert TooMuchUnproven();
        unproven += m.amount;
        _release(m, to, digest);
    }

    /// Proves a Stellar burn with the signatures of Stellar's validators. Anyone may submit it. If the signers already
    /// minted it, this only confirms it. If they did not, it mints. If they minted something else under this number,
    /// they lied: the rail pauses itself, and the true burn can be proven again once the owner has unpaused.
    function prove(bytes calldata message, EventProof calldata proof) external live {
        (Message memory m, address to) = _accept(message);
        if (proven[m.nonce]) revert AlreadyProven();
        verifier.check(proof, RailMessage.burnedEventHash(m, message));
        bytes32 digest = keccak256(message);
        bytes32 before = minted[m.nonce];
        if (before != 0 && before != digest) {
            // `unproven` stays as it is, so what they made up counts against the signers for good.
            delete minted[m.nonce];
            paused = true;
            emit FalseMint(m.nonce, before, digest);
            emit PausedSet(true);
            return;
        }
        proven[m.nonce] = true;
        if (before == digest) unproven -= m.amount;
        else _release(m, to, digest);
        emit Proven(m.nonce, digest);
    }

    /// Everything a message must be, whoever vouches for it.
    function _accept(bytes calldata message) private view returns (Message memory m, address to) {
        m = RailMessage.decode(message);
        if (m.destNetwork != bytes32(block.chainid) || m.destRail != RailMessage.fromAddress(address(this))) {
            revert WrongDestination();
        }
        if (peerNetwork == 0 || m.sourceNetwork != peerNetwork) revert UnknownNetwork();
        if (m.sourceRail != peerRail) revert UntrustedSource();
        if (m.burnToken != peerToken || m.mintToken != RailMessage.fromAddress(address(token))) revert WrongToken();
        if (m.senderKind > RailMessage.KIND_STELLAR_CONTRACT) revert BadMessage();
        to = address(uint160(uint256(m.recipient)));
        if (
            m.recipientKind != RailMessage.KIND_EVM || m.recipient != RailMessage.fromAddress(to) || to == address(0)
                || to == address(this) || to == address(token)
        ) revert BadRecipient();
        if (m.amount == 0) revert BadAmount();
    }

    function _release(Message memory m, address to, bytes32 digest) private {
        _takeFromBucket(m.amount);
        // Recorded before the token is touched. A failed mint (frozen holder) reverts all of it, so the
        // same message can be submitted again once that is fixed.
        minted[m.nonce] = digest;
        token.mint(to, m.amount);
        emit Minted(m.nonce, to, m.amount, digest);
    }

    // --- owner and guardian ---

    /// Links the Stellar rail and its token. Final: it can never be swapped for another.
    function setPeer(bytes32 network, bytes32 rail, bytes32 token_) external onlyOwner {
        if (peerNetwork != 0) revert PeerAlreadySet();
        if (network == 0 || network == bytes32(block.chainid) || rail == 0 || token_ == 0 || rail == token_) revert BadPeer();
        (peerNetwork, peerRail, peerToken) = (network, rail, token_);
        emit PeerSet(network, rail, token_);
    }

    function pause() external ownerOrGuardian {
        paused = true;
        emit PausedSet(true);
    }

    function unpause() external onlyOwner {
        paused = false;
        emit PausedSet(false);
    }

    /// Starts the waiting period. A second proposal of either kind replaces the first and restarts it.
    function proposeConfig(Config calldata c) external onlyOwner {
        _check(c);
        emit ConfigProposed(c, _propose(keccak256(abi.encode("config", c))));
    }

    /// Hands the token's mint right to another contract, for example a replacement rail.
    function proposeMinter(address next) external onlyOwner {
        if (next == address(0)) revert BadConfig();
        emit MinterProposed(next, _propose(keccak256(abi.encode("minter", next))));
    }

    function cancel() external ownerOrGuardian {
        delete pending;
        emit Cancelled();
    }

    function applyConfig(Config calldata c) external onlyOwner {
        _consume(keccak256(abi.encode("config", c)));
        // Settle the bucket under the old settings so a new window does not refill it early.
        // casting to 'uint128' is safe because the level never exceeds the stored uint128
        // forge-lint: disable-next-line(unsafe-typecast)
        _bucketUsed = uint128(_bucketLevel());
        _bucketAt = uint64(block.timestamp);
        _config = c;
        emit ConfigApplied(c);
    }

    /// Follows a change of Stellar's validators or protocol. Whoever controls the verifier controls minting, so it waits
    /// like every other change.
    function proposeVerifier(StellarVerifier next) external onlyOwner {
        _checkVerifier(next);
        emit VerifierProposed(address(next), _propose(keccak256(abi.encode("verifier", next))));
    }

    function applyVerifier(StellarVerifier next) external onlyOwner {
        _consume(keccak256(abi.encode("verifier", next)));
        verifier = next;
        emit VerifierApplied(address(next));
    }

    function applyMinter(address next) external onlyOwner {
        _consume(keccak256(abi.encode("minter", next)));
        token.setMinter(next);
        emit MinterApplied(next);
    }

    // --- views ---

    function config() external view returns (Config memory) {
        return _config;
    }

    /// How much can be minted right now before the cap stops it.
    function available() external view returns (uint256) {
        uint256 used = _bucketLevel();
        return used >= _config.cap ? 0 : _config.cap - used;
    }

    // --- internals ---

    function _propose(bytes32 hash) private returns (uint64 readyAt) {
        readyAt = uint64(block.timestamp) + delay;
        pending = Pending(hash, readyAt);
    }

    function _consume(bytes32 hash) private {
        if (pending.hash == 0 || pending.hash != hash) revert NothingPending();
        // A validator can shift the time by seconds; the waiting period is hours.
        // forge-lint: disable-next-line(block-timestamp)
        if (block.timestamp < pending.readyAt) revert TooEarly();
        delete pending;
    }

    function _check(Config memory c) private pure {
        uint256 n = c.signers.length;
        // The Stellar asset contract holds balances as int64, so no cap may exceed that.
        if (
            n > MAX_SIGNERS || c.threshold < MIN_THRESHOLD || c.threshold > n || uint256(c.threshold) * 2 <= n || c.cap == 0
                || c.cap > uint128(uint64(type(int64).max)) || c.window == 0
        ) revert BadConfig();
        // Strictly increasing from zero also rules out duplicates and the zero address.
        address last;
        for (uint256 i; i < n; i++) {
            if (c.signers[i] <= last) revert BadConfig();
            last = c.signers[i];
        }
    }

    function _checkVerifier(StellarVerifier v) private view {
        if (address(v).code.length == 0) revert BadConfig();
    }

    function _checkSignatures(bytes32 digest, bytes[] calldata signatures) private view {
        if (signatures.length != _config.threshold) revert BadSignatures();
        address last;
        for (uint256 i; i < signatures.length; i++) {
            (address signer, ECDSA.RecoverError err,) = ECDSA.tryRecover(digest, signatures[i]);
            if (err != ECDSA.RecoverError.NoError || signer <= last || !_isSigner(signer)) revert BadSignatures();
            last = signer;
        }
    }

    function _isSigner(address a) private view returns (bool) {
        for (uint256 i; i < _config.signers.length; i++) {
            if (_config.signers[i] == a) return true;
        }
        return false;
    }

    /// What is still used of the bucket after refilling at `cap / window` per second.
    function _bucketLevel() private view returns (uint256) {
        uint256 elapsed = block.timestamp - _bucketAt;
        if (elapsed > _config.window) elapsed = _config.window;
        uint256 refilled = uint256(_config.cap) * elapsed / _config.window;
        return _bucketUsed > refilled ? _bucketUsed - refilled : 0;
    }

    function _takeFromBucket(uint256 amount) private {
        uint256 used = _bucketLevel() + amount;
        if (used > _config.cap) revert CapExceeded();
        // casting to 'uint128' is safe because used <= cap, which is a uint128
        // forge-lint: disable-next-line(unsafe-typecast)
        _bucketUsed = uint128(used);
        _bucketAt = uint64(block.timestamp);
    }
}
