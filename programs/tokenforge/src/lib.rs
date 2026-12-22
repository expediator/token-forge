use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    metadata::{
        create_metadata_accounts_v3,
        CreateMetadataAccountsV3,
        Metadata,
        mpl_token_metadata::types::DataV2,
    },
    token::{mint_to, Mint, MintTo, Token, TokenAccount},
};

declare_id!("TokenFrgxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx");

#[program]
pub mod tokenforge {
    use super::*;

    /// Create a new SPL token with on-chain metadata via Metaplex
    pub fn create_token(
        ctx: Context<CreateToken>,
        params: CreateTokenParams,
    ) -> Result<()> {
        let cpi_ctx = CpiContext::new(
            ctx.accounts.metadata_program.to_account_info(),
            CreateMetadataAccountsV3 {
                metadata:       ctx.accounts.metadata.to_account_info(),
                mint:           ctx.accounts.mint.to_account_info(),
                mint_authority: ctx.accounts.authority.to_account_info(),
                payer:          ctx.accounts.payer.to_account_info(),
                update_authority: ctx.accounts.authority.to_account_info(),
                system_program: ctx.accounts.system_program.to_account_info(),
                rent:           ctx.accounts.rent.to_account_info(),
            },
        );
        create_metadata_accounts_v3(
            cpi_ctx,
            DataV2 {
                name:                 params.name.clone(),
                symbol:               params.symbol.clone(),
                uri:                  params.metadata_uri.clone(),
                seller_fee_basis_points: 0,
                creators:             None,
                collection:           None,
                uses:                 None,
            },
            false, // is_mutable
            true,  // update_authority_is_signer
            None,
        )?;

        // Mint initial supply to creator's ATA
        let cpi_ctx_mint = CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            MintTo {
                mint:      ctx.accounts.mint.to_account_info(),
                to:        ctx.accounts.creator_token_account.to_account_info(),
                authority: ctx.accounts.authority.to_account_info(),
            },
        );
        mint_to(cpi_ctx_mint, params.initial_supply)?;

        // Store token config in PDA
        let config = &mut ctx.accounts.token_config;
        config.mint          = ctx.accounts.mint.key();
        config.creator       = ctx.accounts.authority.key();
        config.name          = params.name;
        config.symbol        = params.symbol;
        config.total_supply  = params.initial_supply;
        config.created_at    = Clock::get()?.unix_timestamp;
        config.vesting_enabled = false;

        emit!(TokenCreated {
            mint:    config.mint,
            creator: config.creator,
            supply:  config.total_supply,
        });
        Ok(())
    }

    /// Create a vesting schedule: cliff + linear unlock
    pub fn create_vesting(
        ctx: Context<CreateVesting>,
        params: VestingParams,
    ) -> Result<()> {
        require!(params.cliff_seconds <= params.duration_seconds, TokenForgeError::InvalidVestingSchedule);
        require!(params.amount > 0, TokenForgeError::ZeroAmount);

        // Lock tokens in vesting vault (PDA-owned ATA)
        let cpi_ctx = CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            anchor_spl::token::Transfer {
                from:      ctx.accounts.funder_token_account.to_account_info(),
                to:        ctx.accounts.vesting_vault.to_account_info(),
                authority: ctx.accounts.funder.to_account_info(),
            },
        );
        anchor_spl::token::transfer(cpi_ctx, params.amount)?;

        let schedule = &mut ctx.accounts.vesting_schedule;
        schedule.mint             = ctx.accounts.mint.key();
        schedule.beneficiary      = ctx.accounts.beneficiary.key();
        schedule.funder           = ctx.accounts.funder.key();
        schedule.total_amount     = params.amount;
        schedule.claimed_amount   = 0;
        schedule.start_time       = Clock::get()?.unix_timestamp;
        schedule.cliff_seconds    = params.cliff_seconds;
        schedule.duration_seconds = params.duration_seconds;
        schedule.revocable        = params.revocable;

        emit!(VestingCreated {
            beneficiary: schedule.beneficiary,
            amount:      params.amount,
            cliff:       params.cliff_seconds,
            duration:    params.duration_seconds,
        });
        Ok(())
    }

    /// Claim vested tokens — releases what is currently unlocked
    pub fn claim_vested(ctx: Context<ClaimVested>) -> Result<()> {
        let schedule = &mut ctx.accounts.vesting_schedule;
        let now = Clock::get()?.unix_timestamp;
        let elapsed = now.saturating_sub(schedule.start_time);

        // Before cliff: nothing to claim
        require!(elapsed >= schedule.cliff_seconds as i64, TokenForgeError::CliffNotReached);

        let vested = if elapsed >= schedule.duration_seconds as i64 {
            schedule.total_amount
        } else {
            (schedule.total_amount as u128)
                .checked_mul(elapsed as u128)
                .unwrap()
                .checked_div(schedule.duration_seconds as u128)
                .unwrap() as u64
        };

        let claimable = vested.saturating_sub(schedule.claimed_amount);
        require!(claimable > 0, TokenForgeError::NothingToClaim);

        schedule.claimed_amount = schedule.claimed_amount.checked_add(claimable).unwrap();

        // Transfer from vault to beneficiary — vault is PDA-owned
        let seeds: &[&[u8]] = &[
            b"vesting_vault",
            schedule.mint.as_ref(),
            schedule.beneficiary.as_ref(),
            &[ctx.bumps.vesting_vault],
        ];
        let signer_seeds = &[seeds];
        let cpi_ctx = CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            anchor_spl::token::Transfer {
                from:      ctx.accounts.vesting_vault.to_account_info(),
                to:        ctx.accounts.beneficiary_token_account.to_account_info(),
                authority: ctx.accounts.vesting_vault.to_account_info(),
            },
            signer_seeds,
        );
        anchor_spl::token::transfer(cpi_ctx, claimable)?;

        emit!(VestingClaimed {
            beneficiary: schedule.beneficiary,
            amount:      claimable,
        });
        Ok(())
    }
}

// ─── ACCOUNTS ─────────────────────────────────────────────────────────────────

#[derive(Accounts)]
#[instruction(params: CreateTokenParams)]
pub struct CreateToken<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    #[account(mut)]
    pub authority: Signer<'info>,
    #[account(
        init,
        payer = payer,
        mint::decimals = 6,
        mint::authority = authority,
        mint::freeze_authority = authority,
    )]
    pub mint: Account<'info, Mint>,
    #[account(
        init,
        payer = payer,
        associated_token::mint = mint,
        associated_token::authority = authority,
    )]
    pub creator_token_account: Account<'info, TokenAccount>,
    /// CHECK: Metaplex validates this
    #[account(mut)]
    pub metadata: UncheckedAccount<'info>,
    #[account(
        init,
        payer = payer,
        space = TokenConfig::LEN,
        seeds = [b"token_config", mint.key().as_ref()],
        bump,
    )]
    pub token_config: Account<'info, TokenConfig>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub metadata_program: Program<'info, Metadata>,
    pub system_program: Program<'info, System>,
    pub rent: Sysvar<'info, Rent>,
}

#[derive(Accounts)]
pub struct CreateVesting<'info> {
    #[account(mut)]
    pub funder: Signer<'info>,
    /// CHECK: beneficiary receives tokens
    pub beneficiary: UncheckedAccount<'info>,
    pub mint: Account<'info, Mint>,
    #[account(mut)]
    pub funder_token_account: Account<'info, TokenAccount>,
    #[account(
        init,
        payer = funder,
        associated_token::mint = mint,
        associated_token::authority = vesting_schedule,
    )]
    pub vesting_vault: Account<'info, TokenAccount>,
    #[account(
        init,
        payer = funder,
        space = VestingSchedule::LEN,
        seeds = [b"vesting", mint.key().as_ref(), beneficiary.key().as_ref()],
        bump,
    )]
    pub vesting_schedule: Account<'info, VestingSchedule>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct ClaimVested<'info> {
    pub beneficiary: Signer<'info>,
    pub mint: Account<'info, Mint>,
    #[account(
        mut,
        seeds = [b"vesting", mint.key().as_ref(), beneficiary.key().as_ref()],
        bump,
        constraint = vesting_schedule.beneficiary == beneficiary.key(),
    )]
    pub vesting_schedule: Account<'info, VestingSchedule>,
    #[account(
        mut,
        seeds = [b"vesting_vault", mint.key().as_ref(), beneficiary.key().as_ref()],
        bump,
    )]
    pub vesting_vault: Account<'info, TokenAccount>,
    #[account(
        init_if_needed,
        payer = beneficiary,
        associated_token::mint = mint,
        associated_token::authority = beneficiary,
    )]
    pub beneficiary_token_account: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

// ─── STATE ────────────────────────────────────────────────────────────────────

#[account]
pub struct TokenConfig {
    pub mint:            Pubkey,
    pub creator:         Pubkey,
    pub name:            String,    // max 32 chars
    pub symbol:          String,    // max 10 chars
    pub total_supply:    u64,
    pub created_at:      i64,
    pub vesting_enabled: bool,
}
impl TokenConfig {
    pub const LEN: usize = 8 + 32 + 32 + 36 + 14 + 8 + 8 + 1;
}

#[account]
pub struct VestingSchedule {
    pub mint:             Pubkey,
    pub beneficiary:      Pubkey,
    pub funder:           Pubkey,
    pub total_amount:     u64,
    pub claimed_amount:   u64,
    pub start_time:       i64,
    pub cliff_seconds:    u64,
    pub duration_seconds: u64,
    pub revocable:        bool,
}
impl VestingSchedule {
    pub const LEN: usize = 8 + 32*3 + 8 + 8 + 8 + 8 + 8 + 1;
}

// ─── PARAMS ───────────────────────────────────────────────────────────────────

#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct CreateTokenParams {
    pub name:           String,
    pub symbol:         String,
    pub metadata_uri:   String,
    pub initial_supply: u64,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct VestingParams {
    pub amount:           u64,
    pub cliff_seconds:    u64,
    pub duration_seconds: u64,
    pub revocable:        bool,
}

// ─── EVENTS ───────────────────────────────────────────────────────────────────

#[event]
pub struct TokenCreated { pub mint: Pubkey, pub creator: Pubkey, pub supply: u64 }

#[event]
pub struct VestingCreated { pub beneficiary: Pubkey, pub amount: u64, pub cliff: u64, pub duration: u64 }

#[event]
pub struct VestingClaimed { pub beneficiary: Pubkey, pub amount: u64 }

// ─── ERRORS ───────────────────────────────────────────────────────────────────

#[error_code]
pub enum TokenForgeError {
    #[msg("Invalid vesting schedule: cliff > duration")]
    InvalidVestingSchedule,
    #[msg("Amount must be greater than zero")]
    ZeroAmount,
    #[msg("Cliff period has not been reached yet")]
    CliffNotReached,
    #[msg("No tokens available to claim")]
    NothingToClaim,
}
