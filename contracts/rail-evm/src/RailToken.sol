// SPDX-License-Identifier: Apache-2.0
pragma solidity 0.8.28;

import {ERC20} from "@openzeppelin/contracts/token/ERC20/ERC20.sol";

/// The issuer's token on an EVM chain. TESTNET ONLY, NOT AUDITED.
/// Seven decimals, as on Stellar, so a transfer never has to round. No supply exists here that did not
/// arrive through the rail, and the issuer can freeze a holder here as on Stellar.
contract RailToken is ERC20 {
    address public immutable issuer;
    address public minter;
    mapping(address => bool) public frozen;

    event FrozenSet(address indexed holder, bool frozen);
    event MinterSet(address indexed minter);

    error NotMinter();
    error NotIssuer();
    error Frozen(address holder);
    error ZeroAddress();

    constructor(string memory name_, string memory symbol_, address issuer_) ERC20(name_, symbol_) {
        issuer = issuer_;
        minter = msg.sender;
    }

    modifier onlyMinter() {
        if (msg.sender != minter) revert NotMinter();
        _;
    }

    function decimals() public pure override returns (uint8) {
        return 7;
    }

    function mint(address to, uint256 amount) external onlyMinter {
        _mint(to, amount);
    }

    function burn(address from, uint256 amount) external onlyMinter {
        _burn(from, amount);
    }

    function setMinter(address next) external onlyMinter {
        if (next == address(0)) revert ZeroAddress();
        minter = next;
        emit MinterSet(next);
    }

    function setFrozen(address holder, bool value) external {
        if (msg.sender != issuer) revert NotIssuer();
        frozen[holder] = value;
        emit FrozenSet(holder, value);
    }

    function _update(address from, address to, uint256 amount) internal override {
        if (frozen[from]) revert Frozen(from);
        if (frozen[to]) revert Frozen(to);
        super._update(from, to, amount);
    }
}
