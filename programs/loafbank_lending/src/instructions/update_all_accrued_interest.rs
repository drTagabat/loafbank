use anchor_lang::prelude::*;

use crate::{
    error::ErrorCode,
    state::{
        lending_market::{LendingMarket, TokenType, LENDING_MARKET_SEED},
        user_state::{UserState, USER_STATE_SEED},
    },
};

pub fn handler(ctx: Context<UpdateAllAccruedInterest>) -> Result<()> {
    let market = &mut ctx.accounts.lending_market;
    let user_state = &mut ctx.accounts.user_state;

    require!(
        ctx.accounts.admin.key() == market.admin,
        ErrorCode::Unauthorized
    );

    let now = Clock::get()?.unix_timestamp;
    let elapsed = now.saturating_sub(user_state.last_interest_update);
    if elapsed <= 0 {
        return Ok(());
    }

    if user_state.borrowed_amount > 0 {
        let borrow_interest =
            market.calculate_borrow_interest(user_state.borrowed_amount, elapsed)?;
        if borrow_interest > 0 {
            user_state.borrowed_amount = user_state
                .borrowed_amount
                .checked_add(borrow_interest)
                .ok_or(ErrorCode::MathOverflow)?;
            market.total_borrowed = market
                .total_borrowed
                .checked_add(borrow_interest)
                .ok_or(ErrorCode::MathOverflow)?;
            market.total_protocol_earnings = market
                .total_protocol_earnings
                .checked_add(borrow_interest)
                .ok_or(ErrorCode::MathOverflow)?;
        }
    }

    if user_state.deposited_amount > 0 {
        let interest = market.calculate_compound_interest_with_boost(
            user_state.deposited_amount,
            elapsed,
            TokenType::USDC,
            user_state.staking_boost_bps,
        )?;
        user_state.usdc_accrued_interest = user_state
            .usdc_accrued_interest
            .checked_add(interest)
            .ok_or(ErrorCode::MathOverflow)?;
    }

    if user_state.sol_deposited_amount > 0 {
        let sol_interest = market.calculate_compound_interest_with_boost(
            user_state.sol_deposited_amount,
            elapsed,
            TokenType::SOL,
            user_state.staking_boost_bps,
        )?;
        user_state.sol_accrued_interest = user_state
            .sol_accrued_interest
            .checked_add(sol_interest)
            .ok_or(ErrorCode::MathOverflow)?;
    }

    if user_state.loafcat_deposited_amount > 0 {
        let loafcat_interest = market.calculate_compound_interest_with_boost(
            user_state.loafcat_deposited_amount,
            elapsed,
            TokenType::LOAFCAT,
            user_state.staking_boost_bps,
        )?;
        user_state.loafcat_accrued_interest = user_state
            .loafcat_accrued_interest
            .checked_add(loafcat_interest)
            .ok_or(ErrorCode::MathOverflow)?;
    }

    user_state.last_interest_update = now;
    market.last_interest_update = now;

    Ok(())
}

#[derive(Accounts)]
pub struct UpdateAllAccruedInterest<'info> {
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

    /// CHECK: Used only for PDA derivation
    pub user: UncheckedAccount<'info>,

    #[account(mut)]
    pub admin: Signer<'info>,
}
