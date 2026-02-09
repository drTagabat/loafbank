use crate::{
    error::ErrorCode,
    state::{
        lending_market::{LendingMarket, LENDING_MARKET_SEED},
        user_state::{UserState, USER_STATE_SEED},
    },
};
use anchor_lang::prelude::*;
use anchor_spl::token::{self, Token, TokenAccount, Transfer};

pub fn handler(ctx: Context<Repay>, amount: u64) -> Result<()> {
    let market = &mut ctx.accounts.lending_market;
    let user_state = &mut ctx.accounts.user_state;
    let clock = Clock::get()?;

    require!(amount > 0, ErrorCode::InvalidAmount);
    require!(user_state.borrowed_amount > 0, ErrorCode::NothingToRepay);

    // Update borrowing interest before repayment
    let time_elapsed = clock.unix_timestamp - user_state.last_interest_update;
    if time_elapsed > 0 && user_state.borrowed_amount > 0 {
        // Calculate borrowing interest at 5.5% APY
        let borrow_interest =
            market.calculate_borrow_interest(user_state.borrowed_amount, time_elapsed)?;
        user_state.borrowed_amount += borrow_interest;

        // CRITICAL FIX: Update market total_borrowed to reflect interest accrual
        market.total_borrowed += borrow_interest;

        // Protocol earns the spread (5.5% - 4.5% = 1%)
        market.total_protocol_earnings += borrow_interest;
    }

    // Update lending interest for all deposit types
    if time_elapsed > 0 {
        user_state.update_all_accrued_interest(&*market, clock.unix_timestamp)?;
    }

    // Determine actual repayment amount (can't repay more than owed)
    let actual_repay_amount = std::cmp::min(amount, user_state.borrowed_amount);

    // Transfer USDC from user to liquidity vault
    let cpi_accounts = Transfer {
        from: ctx.accounts.user_usdc_account.to_account_info(),
        to: ctx.accounts.liquidity_vault.to_account_info(),
        authority: ctx.accounts.user.to_account_info(),
    };
    let cpi_program = ctx.accounts.token_program.to_account_info();
    let cpi_ctx = CpiContext::new(cpi_program, cpi_accounts);
    token::transfer(cpi_ctx, actual_repay_amount)?;

    // Update user state
    user_state.borrowed_amount -= actual_repay_amount;
    user_state.last_interest_update = clock.unix_timestamp;

    // Update market state
    market.total_borrowed -= actual_repay_amount;
    market.last_interest_update = clock.unix_timestamp;

    emit!(RepayEvent {
        user: ctx.accounts.user.key(),
        amount: actual_repay_amount,
        remaining_borrowed: user_state.borrowed_amount,
    });

    Ok(())
}

#[derive(Accounts)]
pub struct Repay<'info> {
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
pub struct RepayEvent {
    pub user: Pubkey,
    pub amount: u64,
    pub remaining_borrowed: u64,
}
