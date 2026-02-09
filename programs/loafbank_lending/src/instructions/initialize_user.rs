use crate::state::{
    lending_market::{LendingMarket, LENDING_MARKET_SEED},
    user_state::{UserState, USER_STATE_SEED},
};
use anchor_lang::prelude::*;

pub fn handler(ctx: Context<InitializeUserState>) -> Result<()> {
    let state = &mut ctx.accounts.user_state;
    state.owner = ctx.accounts.user.key();
    state.deposited_amount = 0;
    state.borrowed_amount = 0;
    state.collateral_locked = 0;
    state.loafcat_fee_paid = 0;
    state.sol_fee_paid = 0;
    state.last_interest_update = Clock::get()?.unix_timestamp;
    state.usdc_accrued_interest = 0;
    state.sol_accrued_interest = 0;
    state.loafcat_accrued_interest = 0;
    state.sol_deposited_amount = 0;
    state.loafcat_deposited_amount = 0;
    state.staking_boost_bps = 0;
    state.bump = ctx.bumps.user_state;
    Ok(())
}

#[derive(Accounts)]
pub struct InitializeUserState<'info> {
    #[account(
        seeds = [LENDING_MARKET_SEED],
        bump = lending_market.bump
    )]
    pub lending_market: Account<'info, LendingMarket>,
    #[account(
        init,
        payer = user,
        space = UserState::LEN,
        seeds = [USER_STATE_SEED, user.key().as_ref()],
        bump
    )]
    pub user_state: Account<'info, UserState>,
    #[account(mut)]
    pub user: Signer<'info>,
    pub system_program: Program<'info, System>,
}
