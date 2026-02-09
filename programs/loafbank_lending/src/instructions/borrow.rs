use crate::{
    error::ErrorCode,
    state::{
        lending_market::{
            LendingMarket, LOAFCAT_SCALE, SOL_SCALE, LENDING_MARKET_SEED, VAULT_AUTHORITY_SEED,
        },
        user_state::{UserState, USER_STATE_SEED},
    },
};
use anchor_lang::prelude::*;
use anchor_spl::token::{self, Token, TokenAccount, Transfer};

pub fn handler(ctx: Context<Borrow>, amount: u64) -> Result<()> {
    let market = &mut ctx.accounts.lending_market;
    let user_state = &mut ctx.accounts.user_state;
    let clock = Clock::get()?;

    require!(amount > 0, ErrorCode::InvalidAmount);
    require!(!market.paused, ErrorCode::MarketPaused);
    require!(!market.emergency_mode, ErrorCode::EmergencyMode);

    // Update user's accrued interest for all deposit types before borrowing
    let time_elapsed = clock.unix_timestamp - user_state.last_interest_update;
    if time_elapsed > 0 {
        // Update borrow interest (debt grows at borrowing APY)
        if user_state.borrowed_amount > 0 {
            let borrow_interest =
                market.calculate_borrow_interest(user_state.borrowed_amount, time_elapsed)?;
            user_state.borrowed_amount += borrow_interest;
            market.total_borrowed += borrow_interest;
            market.total_protocol_earnings += borrow_interest;
        }

        user_state.update_all_accrued_interest(&*market, clock.unix_timestamp)?;
    }

    // Check vault has sufficient liquidity
    let vault_balance = ctx.accounts.liquidity_vault.amount;
    require!(amount <= vault_balance, ErrorCode::InsufficientLiquidity);

    // Risk-weighted collateral check (per-asset liquidation thresholds)
    // Prices
    let loafcat_price_usdc = if market.emergency_mode {
        market.emergency_price
    } else if market.last_known_good_price > 0 {
        market.last_known_good_price
    } else {
        return Err(ErrorCode::InvalidPrice.into());
    };
    let sol_price_usdc = market.get_sol_price()?;

    // Current collateral values (USDC, 6 decimals)
    let loaf_val = user_state
        .collateral_locked
        .checked_mul(loafcat_price_usdc)
        .ok_or(ErrorCode::MathOverflow)?
        .checked_div(LOAFCAT_SCALE)
        .ok_or(ErrorCode::MathOverflow)?;
    let sol_val = user_state
        .sol_collateral_locked
        .checked_mul(sol_price_usdc)
        .ok_or(ErrorCode::MathOverflow)?
        .checked_div(SOL_SCALE)
        .ok_or(ErrorCode::MathOverflow)?;

    let new_borrowed_amount = user_state.borrowed_amount + amount;

    // Effective supported debt = V_loaf*10k/LT_loaf + V_sol*10k/LT_sol
    require!(
        market.loafcat_liquidation_threshold_bps > 0,
        ErrorCode::InvalidParameter
    );
    require!(
        market.sol_liquidation_threshold_bps > 0,
        ErrorCode::InvalidParameter
    );
    let effective_supported = (loaf_val as u128)
        .checked_mul(10_000u128)
        .ok_or(ErrorCode::MathOverflow)?
        .checked_div(market.loafcat_liquidation_threshold_bps as u128)
        .ok_or(ErrorCode::MathOverflow)?
        + (sol_val as u128)
            .checked_mul(10_000u128)
            .ok_or(ErrorCode::MathOverflow)?
            .checked_div(market.sol_liquidation_threshold_bps as u128)
            .ok_or(ErrorCode::MathOverflow)?;

    require!(
        effective_supported >= new_borrowed_amount as u128,
        ErrorCode::InsufficientCollateral
    );

    // Prepare signer seeds for vault authority
    let seeds = &[VAULT_AUTHORITY_SEED, &[market.vault_authority_bump]];
    let signer_seeds = &[&seeds[..]];

    // Transfer USDC from liquidity vault to user
    let cpi_accounts = Transfer {
        from: ctx.accounts.liquidity_vault.to_account_info(),
        to: ctx.accounts.user_usdc_account.to_account_info(),
        authority: ctx.accounts.vault_authority.to_account_info(),
    };
    let cpi_program = ctx.accounts.token_program.to_account_info();
    let cpi_ctx = CpiContext::new_with_signer(cpi_program, cpi_accounts, signer_seeds);
    token::transfer(cpi_ctx, amount)?;

    // Update user state
    user_state.borrowed_amount += amount;
    user_state.last_interest_update = clock.unix_timestamp;

    // Update market state
    market.total_borrowed += amount;
    market.last_interest_update = clock.unix_timestamp;

    let collateral_value_usdc = loaf_val + sol_val;

    emit!(BorrowEvent {
        user: ctx.accounts.user.key(),
        amount,
        total_borrowed: user_state.borrowed_amount,
        collateral_value: collateral_value_usdc,
        collateral_ratio: ((effective_supported * 10_000u128) / new_borrowed_amount as u128) as u64,
    });

    Ok(())
}

#[derive(Accounts)]
pub struct Borrow<'info> {
    #[account(
        mut,
        seeds = [LENDING_MARKET_SEED],
        bump = lending_market.bump
    )]
    pub lending_market: Account<'info, LendingMarket>,

    #[account(
        mut,
        seeds = [USER_STATE_SEED, user.key().as_ref()],
        bump = user_state.bump
    )]
    pub user_state: Account<'info, UserState>,

    /// CHECK: This is a PDA used as vault authority
    #[account(
        seeds = [VAULT_AUTHORITY_SEED],
        bump = lending_market.vault_authority_bump
    )]
    pub vault_authority: UncheckedAccount<'info>,

    #[account(
        mut,
        address = lending_market.liquidity_vault
    )]
    pub liquidity_vault: Account<'info, TokenAccount>,

    #[account(mut)]
    pub user_usdc_account: Account<'info, TokenAccount>,

    #[account(mut)]
    pub user: Signer<'info>,

    pub token_program: Program<'info, Token>,
}

#[event]
pub struct BorrowEvent {
    pub user: Pubkey,
    pub amount: u64,
    pub total_borrowed: u64,
    pub collateral_value: u64,
    pub collateral_ratio: u64,
}
