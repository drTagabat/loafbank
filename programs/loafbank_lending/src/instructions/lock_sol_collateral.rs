use crate::{
    error::ErrorCode,
    state::{
        lending_market::{LendingMarket, TokenType, LENDING_MARKET_SEED},
        user_state::{UserState, USER_STATE_SEED},
    },
};
use anchor_lang::prelude::*;
use anchor_lang::system_program::{self, Transfer};

pub fn handler(ctx: Context<LockSolCollateral>, amount: u64) -> Result<()> {
    let market = &mut ctx.accounts.lending_market;
    let user_state = &mut ctx.accounts.user_state;
    let clock = Clock::get()?;

    require!(amount > 0, ErrorCode::InvalidAmount);
    require!(!market.paused, ErrorCode::MarketPaused);

    // Update user's accrued interest for all deposit types before modifying state
    let time_elapsed = clock.unix_timestamp - user_state.last_interest_update;
    if time_elapsed > 0 {
        user_state.update_all_accrued_interest(&*market, clock.unix_timestamp)?;
    }

    // Calculate SOL fee (2%) and net amount (lamports)
    let sol_fee = (amount * 200) / 10_000; // 2%
    let net_amount = amount.checked_sub(sol_fee).ok_or(ErrorCode::MathOverflow)?;

    // Transfer fee to sol_fee_vault
    if sol_fee > 0 {
        let fee_accounts = Transfer {
            from: ctx.accounts.user.to_account_info(),
            to: ctx.accounts.sol_fee_vault.to_account_info(),
        };
        let sys = ctx.accounts.system_program.to_account_info();
        let cpi_ctx = CpiContext::new(sys, fee_accounts);
        system_program::transfer(cpi_ctx, sol_fee)?;
    }

    // Transfer net SOL from user to sol_collateral_vault
    if net_amount > 0 {
        let cpi_accounts = Transfer {
            from: ctx.accounts.user.to_account_info(),
            to: ctx.accounts.sol_collateral_vault.to_account_info(),
        };
        let cpi_program = ctx.accounts.system_program.to_account_info();
        let cpi_ctx = CpiContext::new(cpi_program, cpi_accounts);
        system_program::transfer(cpi_ctx, net_amount)?;
    }

    // Update user state
    user_state.sol_collateral_locked += net_amount;
    // Track collected SOL fee
    user_state.sol_fee_paid = user_state
        .sol_fee_paid
        .checked_add(sol_fee)
        .ok_or(ErrorCode::MathOverflow)?;
    user_state.last_interest_update = clock.unix_timestamp;

    emit!(LockSolCollateralEvent {
        user: ctx.accounts.user.key(),
        amount: net_amount,
        total_sol_collateral: user_state.sol_collateral_locked,
        total_loafcat_collateral: user_state.collateral_locked,
    });

    Ok(())
}

#[derive(Accounts)]
pub struct LockSolCollateral<'info> {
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

    /// CHECK: This is the SOL collateral vault account
    #[account(
        mut,
        address = lending_market.sol_collateral_vault
    )]
    pub sol_collateral_vault: UncheckedAccount<'info>,

    /// CHECK: This is the SOL fee vault account
    #[account(
        mut,
        address = lending_market.sol_fee_vault
    )]
    pub sol_fee_vault: UncheckedAccount<'info>,

    #[account(mut)]
    pub user: Signer<'info>,

    pub system_program: Program<'info, System>,
}

#[event]
pub struct LockSolCollateralEvent {
    pub user: Pubkey,
    pub amount: u64,
    pub total_sol_collateral: u64,
    pub total_loafcat_collateral: u64,
}
