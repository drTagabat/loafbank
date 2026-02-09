use anchor_lang::prelude::*;
use anchor_spl::token::TokenAccount;
use super::settle_position_rewards;

use crate::{
    error::ErrorCode,
    state::{
        lending_market::{LendingMarket, LENDING_MARKET_SEED},
        staker_position::StakerPosition,
        staking_pool::{StakingPool, STAKING_POOL_SEED},
        user_state::{UserState, USER_STATE_SEED},
    },
};

pub fn handler(ctx: Context<CompoundStakingRewards>) -> Result<()> {
    let clock = Clock::get()?;
    let market = &ctx.accounts.lending_market;
    let pool = &mut ctx.accounts.staking_pool;
    require!(
        market.staking_pool == pool.key(),
        ErrorCode::StakingPoolNotInitialized
    );
    require!(
        pool.staking_vault == ctx.accounts.reward_vault.key(),
        ErrorCode::InvalidStakingVault
    );
    require!(!pool.staking_paused, ErrorCode::StakingPaused);

    let position = &mut ctx.accounts.staker_position;
    require!(
        position.owner == ctx.accounts.user.key(),
        ErrorCode::Unauthorized
    );
    settle_position_rewards(pool, position, clock.unix_timestamp)?;

    let user_state = &mut ctx.accounts.user_state;

    let rewards = position.pending_rewards;
    require!(rewards > 0, ErrorCode::NothingToCompound);

    let available = ctx.accounts.reward_vault.amount;
    let new_total = pool
        .total_staked
        .checked_add(rewards)
        .ok_or(ErrorCode::MathOverflow)?;
    require!(
        available >= new_total,
        ErrorCode::InsufficientRewardVaultBalance
    );

    position.pending_rewards = 0;
    position.staked_amount = position
        .staked_amount
        .checked_add(rewards)
        .ok_or(ErrorCode::MathOverflow)?;
    pool.total_staked = new_total;

    let previous_voting_power = position.voting_power;
    let previous_reward_weight = position.reward_weight;
    position.sync_tier(pool)?;
    pool.total_voting_power = pool
        .total_voting_power
        .checked_sub(previous_voting_power)
        .ok_or(ErrorCode::MathOverflow)?
        .checked_add(position.voting_power)
        .ok_or(ErrorCode::MathOverflow)?;
    pool.total_reward_weight = pool
        .total_reward_weight
        .checked_sub(previous_reward_weight)
        .ok_or(ErrorCode::MathOverflow)?
        .checked_add(position.reward_weight)
        .ok_or(ErrorCode::MathOverflow)?;

    position.reward_debt = pool.reward_per_token_scaled;
    user_state.staking_boost_bps = position.lending_boost_bps;

    msg!(
        "Compounded {} LOAFCAT rewards back into stake for {}",
        rewards,
        position.owner
    );

    Ok(())
}

#[derive(Accounts)]
pub struct CompoundStakingRewards<'info> {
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
        seeds = [crate::state::staking_pool::STAKER_POSITION_SEED, user.key().as_ref()],
        bump = staker_position.bump
    )]
    pub staker_position: Account<'info, StakerPosition>,

    #[account(
        mut,
        seeds = [USER_STATE_SEED, user.key().as_ref()],
        bump = user_state.bump
    )]
    pub user_state: Account<'info, UserState>,

    #[account(
        mut,
        address = staking_pool.staking_vault
    )]
    pub reward_vault: Account<'info, TokenAccount>,

    #[account(mut)]
    pub user: Signer<'info>,
}
