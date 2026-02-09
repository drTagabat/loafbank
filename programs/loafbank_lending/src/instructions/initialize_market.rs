use crate::state::lending_market::{LendingMarket, LENDING_MARKET_SEED, VAULT_AUTHORITY_SEED};
use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token, TokenAccount};

pub fn handler(ctx: Context<InitializeMarket>) -> Result<()> {
    let market = &mut ctx.accounts.lending_market;

    // Admin & governance
    market.admin = ctx.accounts.admin.key();
    market.vault_authority = ctx.accounts.vault_authority.key();
    market.vault_authority_bump = ctx.bumps.vault_authority;

    // Vault addresses
    market.liquidity_vault = ctx.accounts.liquidity_vault.key();
    market.collateral_vault = ctx.accounts.collateral_vault.key();
    market.sol_vault = ctx.accounts.sol_vault.key();
    market.sol_collateral_vault = ctx.accounts.sol_collateral_vault.key();
    market.sol_fee_vault = ctx.accounts.sol_fee_vault.key();
    market.loafcat_vault = ctx.accounts.loafcat_vault.key();
    market.fee_vault = ctx.accounts.fee_vault.key();
    market.reward_vault = ctx.accounts.reward_vault.key();
    market.buyback_vault = ctx.accounts.buyback_vault.key();
    market.reserve_vault = ctx.accounts.reserve_vault.key();
    market.staking_pool = Pubkey::default();
    market.staking_pool_bump = 0;

    // Price oracle configuration (set to default, will be configured later)
    market.loafcat_usdc_pool = Pubkey::default();
    market.backup_loafcat_sol_pool = Pubkey::default();
    market.sol_usdc_pool = Pubkey::default();

    // Price safety defaults
    market.max_price_staleness_seconds = 300; // 5 minutes
    market.max_price_deviation_bps = 1000; // 10%
    market.min_pool_liquidity = 10_000_000_000; // $10k
    market.last_known_good_price = 0;
    market.last_price_update = 0;
    market.last_known_good_sol_price = 0;
    market.last_sol_price_update = 0;

    // Emergency controls
    market.emergency_mode = false;
    market.emergency_price = 0;
    market.emergency_activated_at = 0;
    market.paused = false;

    // Interest rates - individual APYs per token type
    market.usdc_lending_apy_bps = 450; // 4.5% for USDC
    market.sol_lending_apy_bps = 400; // 4.0% for SOL
    market.loafcat_lending_apy_bps = 500; // 5.0% for LOAFCAT
    market.borrowing_apy_bps = 550; // 5.5%

    // Differentiated risk parameters
    // LOAFCAT risk parameters (conservative for meme token)
    market.loafcat_collateral_ratio_bps = 50000; // 500% - borrow max 20%
    market.loafcat_liquidation_threshold_bps = 45000; // 450% - liquidate at 22.2%

    // SOL risk parameters (efficient for less volatile asset)
    market.sol_collateral_ratio_bps = 17000; // 170% - borrow max 58.8%
    market.sol_liquidation_threshold_bps = 15000; // 150% - liquidate at 66.7%

    market.liquidation_bonus_bps = 200; // 2% protocol bonus
    market.partial_liquidation_percentage_bps = 2500; // 25% partial liquidation

    // Core accounting
    market.total_deposits = 0;
    market.total_borrowed = 0;
    market.total_sol_deposits = 0;
    market.total_loafcat_deposits = 0;

    // Interest tracking
    market.last_interest_update = Clock::get()?.unix_timestamp;
    market.global_borrow_index = 1_000_000_000;
    market.total_protocol_earnings = 0;

    market.bump = ctx.bumps.lending_market;
    Ok(())
}

#[derive(Accounts)]
pub struct InitializeMarket<'info> {
    #[account(
        init,
        payer = admin,
        space = LendingMarket::LEN,
        seeds = [LENDING_MARKET_SEED],
        bump
    )]
    pub lending_market: Account<'info, LendingMarket>,

    /// CHECK: This is a PDA used as vault authority
    #[account(
        seeds = [VAULT_AUTHORITY_SEED],
        bump
    )]
    pub vault_authority: UncheckedAccount<'info>,

    // Core vaults - liquidity_vault created manually in deployment script
    /// CHECK: This will be initialized as a token account externally
    #[account(mut)]
    pub liquidity_vault: UncheckedAccount<'info>,

    #[account(
        init,
        payer = admin,
        token::mint = loafcat_mint,
        token::authority = vault_authority,
    )]
    pub loafcat_vault: Account<'info, TokenAccount>,

    // Secondary vaults - use Box<Account<>> to reduce stack size
    #[account(
        init,
        payer = admin,
        token::mint = loafcat_mint,
        token::authority = vault_authority,
    )]
    pub fee_vault: Box<Account<'info, TokenAccount>>,

    #[account(
        init,
        payer = admin,
        token::mint = loafcat_mint,
        token::authority = vault_authority,
    )]
    pub reward_vault: Box<Account<'info, TokenAccount>>,

    #[account(
        init,
        payer = admin,
        token::mint = loafcat_mint,
        token::authority = vault_authority,
    )]
    pub buyback_vault: Box<Account<'info, TokenAccount>>,

    #[account(
        init,
        payer = admin,
        token::mint = usdc_mint,
        token::authority = vault_authority,
    )]
    pub reserve_vault: Box<Account<'info, TokenAccount>>,

    // Manual vaults - keep as UncheckedAccount for now (created separately)
    /// CHECK: This will be initialized as a token account externally
    #[account(mut)]
    pub collateral_vault: UncheckedAccount<'info>,

    /// CHECK: This is the SOL vault account that will hold SOL deposits
    #[account(mut)]
    pub sol_vault: UncheckedAccount<'info>,

    /// CHECK: This is the SOL collateral vault account that will hold SOL collateral
    #[account(mut)]
    pub sol_collateral_vault: UncheckedAccount<'info>,

    /// CHECK: This is the SOL fee vault account (program-owned system account)
    #[account(mut)]
    pub sol_fee_vault: UncheckedAccount<'info>,

    pub usdc_mint: Account<'info, Mint>,
    pub loafcat_mint: Account<'info, Mint>,

    #[account(mut)]
    pub admin: Signer<'info>,

    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}
