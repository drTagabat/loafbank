use anchor_lang::prelude::*;
use anchor_spl::token::{self, Token, TokenAccount, Transfer};
use super::settle_position_rewards;

use crate::{
    error::ErrorCode,
    state::{
        lending_market::{LendingMarket, LENDING_MARKET_SEED},
        staker_position::StakerPosition,
        staking_pool::{StakingPool, STAKER_POSITION_SEED, STAKING_POOL_SEED},
        user_state::{UserState, USER_STATE_SEED},
    },
};

pub fn handler(ctx: Context<StakeLoafcat>, amount: u64) -> Result<()> {
    require!(amount > 0, ErrorCode::InvalidAmount);
    let clock = Clock::get()?;

    let market = &mut ctx.accounts.lending_market;
    let pool = &mut ctx.accounts.staking_pool;
    let position = &mut ctx.accounts.staker_position;
    let user_state = &mut ctx.accounts.user_state;

    require!(
        market.staking_pool == pool.key(),
        ErrorCode::StakingPoolNotInitialized
    );
    require!(
        pool.staking_vault == ctx.accounts.reward_vault.key(),
        ErrorCode::InvalidStakingVault
    );
    require!(!pool.staking_paused, ErrorCode::StakingPaused);

    // Update user interests before changing stake
    user_state.update_all_accrued_interest(market, clock.unix_timestamp)?;

    if position.owner == Pubkey::default() {
        position.owner = ctx.accounts.user.key();
        position.staked_amount = 0;
        position.pending_rewards = 0;
        position.reward_debt = 0;
        position.tier_index = 0;
        position.lending_boost_bps = 0;
        position.voting_power = 0;
        position.reward_multiplier_bps = 0;
        position.reward_weight = 0;
        position.last_reward_settlement_ts = clock.unix_timestamp;
        position.last_stake_ts = clock.unix_timestamp;
        position.last_admin_accrual_ts = 0;
        position.bump = ctx.bumps.staker_position;
    }
    require!(
        position.owner == ctx.accounts.user.key(),
        ErrorCode::Unauthorized
    );

    settle_position_rewards(pool, position, clock.unix_timestamp)?;

    // Transfer tokens from user to the staking vault (reward vault)
    let vault_balance_before = ctx.accounts.reward_vault.amount;

    let transfer_accounts = Transfer {
        from: ctx.accounts.user_loafcat_account.to_account_info(),
        to: ctx.accounts.reward_vault.to_account_info(),
        authority: ctx.accounts.user.to_account_info(),
    };
    let token_program = ctx.accounts.token_program.to_account_info();
    token::transfer(
        CpiContext::new(token_program.clone(), transfer_accounts),
        amount,
    )?;

    // Verify tokens were deposited correctly
    ctx.accounts.reward_vault.reload()?;
    let vault_balance_after = ctx.accounts.reward_vault.amount;
    require!(
        vault_balance_after == vault_balance_before.checked_add(amount).ok_or(ErrorCode::MathOverflow)?,
        ErrorCode::InvalidAmount
    );

    // Update staking totals
    let previous_voting_power = position.voting_power;
    let previous_reward_weight = position.reward_weight;
    position.staked_amount = position
        .staked_amount
        .checked_add(amount)
        .ok_or(ErrorCode::MathOverflow)?;
    pool.total_staked = pool
        .total_staked
        .checked_add(amount)
        .ok_or(ErrorCode::MathOverflow)?;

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
    position.last_stake_ts = clock.unix_timestamp;

    // Update market metadata for future claims
    emit!(StakeEvent {
        user: ctx.accounts.user.key(),
        amount,
        total_staked: position.staked_amount,
        tier_index: position.tier_index,
    });

    Ok(())
}

#[derive(Accounts)]
pub struct StakeLoafcat<'info> {
    #[account(
        mut,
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
        init_if_needed,
        payer = user,
        seeds = [STAKER_POSITION_SEED, user.key().as_ref()],
        bump,
        space = StakerPosition::LEN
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
        address = lending_market.reward_vault
    )]
    pub reward_vault: Account<'info, TokenAccount>,

    #[account(mut)]
    pub user_loafcat_account: Account<'info, TokenAccount>,

    #[account(mut)]
    pub user: Signer<'info>,

    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

#[event]
pub struct StakeEvent {
    pub user: Pubkey,
    pub amount: u64,
    pub total_staked: u64,
    pub tier_index: u8,
}
