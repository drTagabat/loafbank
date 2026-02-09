use anchor_lang::prelude::*;
use anchor_spl::token::TokenAccount;

use crate::{
    error::ErrorCode,
    state::{
        lending_market::{LendingMarket, LENDING_MARKET_SEED},
        staker_position::StakerPosition,
        staking_pool::{StakingPool, SECONDS_PER_DAY, STAKING_POOL_SEED},
        user_state::{UserState, USER_STATE_SEED},
    },
};

pub fn handler(ctx: Context<AccrueStakingRewards>) -> Result<()> {
    let market = &ctx.accounts.lending_market;
    require!(
        ctx.accounts.admin.key() == market.admin,
        ErrorCode::Unauthorized
    );

    let pool = &mut ctx.accounts.staking_pool;
    require!(
        pool.staking_vault == ctx.accounts.reward_vault.key(),
        ErrorCode::InvalidStakingVault
    );

    let position = &mut ctx.accounts.staker_position;
    require!(
        position.owner == ctx.accounts.staker.key(),
        ErrorCode::Unauthorized
    );
    require!(
        position.owner != Pubkey::default(),
        ErrorCode::InvalidParameter
    );

    let user_state = &mut ctx.accounts.user_state;

    let now = Clock::get()?.unix_timestamp;
    let last_admin = position.last_admin_accrual_ts;
    if last_admin != 0 {
        require!(
            now.saturating_sub(last_admin) >= SECONDS_PER_DAY,
            ErrorCode::RewardsRecentlyAccrued
        );
    }

    pool.update_global_rewards(now)?;

    // Verify vault has sufficient balance to cover all obligations
    // before accruing new rewards that may not be payable
    let vault_balance = ctx.accounts.reward_vault.amount;
    let total_obligations = pool
        .total_staked
        .checked_add(pool.pending_rewards)
        .ok_or(ErrorCode::MathOverflow)?;

    require!(
        vault_balance >= total_obligations,
        ErrorCode::InsufficientRewardVaultBalance
    );

    let reward = position.settle_rewards(pool)?;
    user_state.staking_boost_bps = position.lending_boost_bps;
    position.last_admin_accrual_ts = now;

    if reward > 0 {
        msg!(
            "Accrued {} LOAFCAT rewards for staker {}",
            reward,
            position.owner
        );
    }

    Ok(())
}

#[derive(Accounts)]
pub struct AccrueStakingRewards<'info> {
    #[account(
        seeds = [LENDING_MARKET_SEED],
        bump = lending_market.bump
    )]
    pub lending_market: Account<'info, LendingMarket>,

    #[account(
        mut,
        seeds = [STAKING_POOL_SEED, lending_market.key().as_ref()],
        bump = staking_pool.bump
    )]
    pub staking_pool: Account<'info, StakingPool>,

    #[account(
        mut,
        seeds = [crate::state::staking_pool::STAKER_POSITION_SEED, staker.key().as_ref()],
        bump = staker_position.bump
    )]
    pub staker_position: Account<'info, StakerPosition>,

    #[account(
        mut,
        seeds = [USER_STATE_SEED, staker.key().as_ref()],
        bump = user_state.bump
    )]
    pub user_state: Account<'info, UserState>,

    /// CHECK: Staker whose position is being updated
    pub staker: UncheckedAccount<'info>,

    #[account(
        mut,
        address = staking_pool.staking_vault
    )]
    pub reward_vault: Account<'info, TokenAccount>,

    #[account(mut)]
    pub admin: Signer<'info>,
}
