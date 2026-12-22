import * as anchor from "@coral-xyz/anchor";
import { Program } from "@coral-xyz/anchor";
import { Tokenforge } from "../target/types/tokenforge";
import { PublicKey, Keypair, SystemProgram, SYSVAR_RENT_PUBKEY } from "@solana/web3.js";
import { getAssociatedTokenAddress, TOKEN_PROGRAM_ID, ASSOCIATED_TOKEN_PROGRAM_ID } from "@solana/spl-token";
import { assert } from "chai";

const MPL_TOKEN_METADATA_ID = new PublicKey("metaqbxxUerdq28cj1RbAWkYQm3ybzjb6a8bt518x1s");

describe("tokenforge", () => {
  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);
  const program = anchor.workspace.Tokenforge as Program<Tokenforge>;

  let mint: Keypair;
  let creatorAta: PublicKey;
  let tokenConfig: PublicKey;
  let metadataPda: PublicKey;

  before(async () => {
    mint = Keypair.generate();
    creatorAta = await getAssociatedTokenAddress(mint.publicKey, provider.wallet.publicKey);
    [tokenConfig] = PublicKey.findProgramAddressSync(
      [Buffer.from("token_config"), mint.publicKey.toBuffer()],
      program.programId
    );
    [metadataPda] = PublicKey.findProgramAddressSync(
      [
        Buffer.from("metadata"),
        MPL_TOKEN_METADATA_ID.toBuffer(),
        mint.publicKey.toBuffer(),
      ],
      MPL_TOKEN_METADATA_ID
    );
  });

  it("creates a token with metadata and initial supply", async () => {
    const params = {
      name: "TestToken",
      symbol: "TTK",
      metadataUri: "https://arweave.net/test-metadata.json",
      initialSupply: new anchor.BN(1_000_000_000_000), // 1M tokens with 6 decimals
    };

    await program.methods
      .createToken(params)
      .accounts({
        payer:               provider.wallet.publicKey,
        authority:           provider.wallet.publicKey,
        mint:                mint.publicKey,
        creatorTokenAccount: creatorAta,
        metadata:            metadataPda,
        tokenConfig,
        tokenProgram:        TOKEN_PROGRAM_ID,
        associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID,
        metadataProgram:     MPL_TOKEN_METADATA_ID,
        systemProgram:       SystemProgram.programId,
        rent:                SYSVAR_RENT_PUBKEY,
      })
      .signers([mint])
      .rpc();

    const config = await program.account.tokenConfig.fetch(tokenConfig);
    assert.equal(config.name, "TestToken");
    assert.equal(config.symbol, "TTK");
    assert.ok(config.totalSupply.eq(new anchor.BN(1_000_000_000_000)));
  });

  it("creates a vesting schedule", async () => {
    const beneficiary = Keypair.generate().publicKey;
    const ONE_HOUR = 3600;
    const ONE_YEAR = 365 * 24 * 3600;

    const [vestingSchedulePda] = PublicKey.findProgramAddressSync(
      [Buffer.from("vesting"), mint.publicKey.toBuffer(), beneficiary.toBuffer()],
      program.programId
    );
    const vestingVault = await getAssociatedTokenAddress(mint.publicKey, vestingSchedulePda, true);

    await program.methods
      .createVesting({
        amount:           new anchor.BN(100_000_000), // 100 tokens
        cliffSeconds:     new anchor.BN(ONE_HOUR),
        durationSeconds:  new anchor.BN(ONE_YEAR),
        revocable:        true,
      })
      .accounts({
        funder:              provider.wallet.publicKey,
        beneficiary,
        mint:                mint.publicKey,
        funderTokenAccount:  creatorAta,
        vestingVault,
        vestingSchedule:     vestingSchedulePda,
        tokenProgram:        TOKEN_PROGRAM_ID,
        associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID,
        systemProgram:       SystemProgram.programId,
      })
      .rpc();

    const schedule = await program.account.vestingSchedule.fetch(vestingSchedulePda);
    assert.ok(schedule.totalAmount.eq(new anchor.BN(100_000_000)));
    assert.equal(schedule.revocable, true);
    assert.ok(schedule.claimedAmount.eq(new anchor.BN(0)));
  });
});
