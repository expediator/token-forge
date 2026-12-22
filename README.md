# TokenForge — Multi-Chain Token Launchpad

Create SPL tokens on Solana (Rust/Anchor) or ERC-20 tokens on Ethereum (Solidity). Includes vesting schedules, metadata via Metaplex/IPFS, and a React frontend with Wallet Adapter.

## Stack

| Layer | Tech |
|-------|------|
| Solana Program | Rust, Anchor v0.30, SPL Token, Metaplex |
| Ethereum Contracts | Solidity 0.8.20, OpenZeppelin, Hardhat |
| Frontend | React, TypeScript, Solana Wallet Adapter |
| File Storage | IPFS (Arweave/Pinata for metadata) |

## Structure

```
token-forge/
├── programs/tokenforge/   # Anchor/Rust Solana program
│   └── src/lib.rs         # create_token, create_vesting, claim_vested
├── contracts/             # Ethereum Solidity
│   ├── ForgeToken.sol     # ERC-20 with burn + permit + mint cap
│   └── TokenVesting.sol   # cliff + linear vesting
├── app/src/               # React frontend
│   └── CreateToken.tsx    # Wallet Adapter form
└── tests/tokenforge.ts    # Anchor test suite
```

## Solana Program Features

- **create_token** — SPL mint + Metaplex metadata on-chain + initial supply to creator ATA
- **create_vesting** — Lock tokens in PDA vault with cliff + linear unlock schedule
- **claim_vested** — Claim proportional unlocked tokens; PDA signer for vault transfer
- **revocable vesting** — Creator can revoke before cliff, vested portion still goes to beneficiary

## Ethereum Features

- `ForgeToken.sol` — ERC-20 + ERC-2612 Permit (gasless approvals) + optional burn + revocable minting
- `TokenVesting.sol` — `claimable()` view, cliff + linear math, re-entrancy guard, revoke sends unvested back to creator

## Key Concepts

- **PDAs** — Program Derived Addresses used as vault accounts — no private key, only the program can sign
- **Cliff + Linear** — `cliff=6mo, duration=4yr` means nothing for 6 months, then linear over 3.5 years
- **Metaplex** — On-chain NFT/Token metadata standard, `metadata` PDA stores name/symbol/URI

## Tests

```bash
# Solana
anchor build && anchor test

# Ethereum
cd contracts && npm install && npx hardhat test
```
