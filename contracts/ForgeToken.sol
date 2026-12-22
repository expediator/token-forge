// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

import "@openzeppelin/contracts/token/ERC20/ERC20.sol";
import "@openzeppelin/contracts/token/ERC20/extensions/ERC20Burnable.sol";
import "@openzeppelin/contracts/token/ERC20/extensions/ERC20Permit.sol";
import "@openzeppelin/contracts/access/Ownable.sol";

/// @title ForgeToken — ERC-20 with burn + permit (EIP-2612) + optional mint cap
contract ForgeToken is ERC20, ERC20Burnable, ERC20Permit, Ownable {
    uint8  private immutable _decimals;
    uint256 public immutable mintCap;      // 0 = uncapped
    bool   public mintingRevoked;

    event MintingRevoked(address indexed by);

    constructor(
        string memory name_,
        string memory symbol_,
        uint8  decimals_,
        uint256 initialSupply,
        uint256 mintCap_,
        address owner_
    )
        ERC20(name_, symbol_)
        ERC20Permit(name_)
        Ownable(owner_)
    {
        _decimals   = decimals_;
        mintCap     = mintCap_;
        if (initialSupply > 0) {
            _mint(owner_, initialSupply);
        }
    }

    function decimals() public view override returns (uint8) { return _decimals; }

    /// @notice Mint new tokens — capped if mintCap > 0
    function mint(address to, uint256 amount) external onlyOwner {
        require(!mintingRevoked, "minting revoked");
        if (mintCap > 0) {
            require(totalSupply() + amount <= mintCap, "exceeds mint cap");
        }
        _mint(to, amount);
    }

    /// @notice Permanently revoke minting authority — proves fixed supply
    function revokeMinting() external onlyOwner {
        mintingRevoked = true;
        emit MintingRevoked(msg.sender);
    }
}
