use anchor_lang::prelude::*;
use anchor_spl::token::TokenAccount;

use crate::{
    error::ErrorCode,
    state::{
        lending_market::{LendingMarket, LENDING_MARKET_SEED},
        staking_pool::{
            FeeSplit, RewardPhase, StakingPool, TierConfig, MAX_REWARD_PHASES, SECONDS_PER_DAY,
            STAKING_POOL_SEED,
        },
    },
};

pub fn handler(ctx: Context<InitializeStakingPool>) -> Result<()> {
    let market = &mut ctx.accounts.lending_market;
    require!(
        market.staking_pool == Pubkey::default(),
        ErrorCode::StakingPoolAlreadyInitialized
    );

    let staking_pool = &mut ctx.accounts.staking_pool;
    let clock = Clock::get()?;
    let bump = ctx.bumps.staking_pool;

    staking_pool.authority = ctx.accounts.admin.key();
    staking_pool.staking_vault = market.reward_vault;
    staking_pool.total_staked = 0;
    staking_pool.reward_per_token_scaled = 0;
    staking_pool.pending_rewards = 0;
    staking_pool.total_rewards_issued = 0;
    staking_pool.last_update_ts = clock.unix_timestamp;
    staking_pool.base_staking_apy_bps = 0;
    staking_pool.real_yield_apy_bps = 2000; // default 20% once phases end, funded by profits
    staking_pool.total_reward_weight = 0;
    staking_pool.launch_ts = clock.unix_timestamp;
    staking_pool.current_phase_index = 0;
    staking_pool.phase_count = MAX_REWARD_PHASES as u8;
    staking_pool.staking_paused = false;
    staking_pool.fee_split = FeeSplit::default_split();
    staking_pool.total_voting_power = 0;
    staking_pool.bump = bump;

    staking_pool.tiers = InitializeStakingPool::default_tiers();
    staking_pool.phases = InitializeStakingPool::default_phases();

    market.staking_pool = staking_pool.key();
    market.staking_pool_bump = bump;

    Ok(())
}

fn tokens(amount: u64) -> u64 {
    amount.saturating_mul(100_000_000)
}

impl InitializeStakingPool<'_> {
    pub fn default_tiers() -> [TierConfig; 6] {
        [
            TierConfig {
                min_amount: tokens(100_000),
                max_amount: tokens(1_000_000),
                lending_boost_bps: 30,
                voting_multiplier_bps: 10_000,
                reward_multiplier_bps: 10_000,
            },
            TierConfig {
                min_amount: tokens(1_000_001),
                max_amount: tokens(100_000_000),
                lending_boost_bps: 60,
                voting_multiplier_bps: 20_000,
                reward_multiplier_bps: 11_000,
            },
            TierConfig {
                min_amount: tokens(100_000_001),
                max_amount: tokens(200_000_000),
                lending_boost_bps: 90,
                voting_multiplier_bps: 30_000,
                reward_multiplier_bps: 12_500,
            },
            TierConfig {
                min_amount: tokens(200_000_001),
                max_amount: tokens(500_000_000),
                lending_boost_bps: 120,
                voting_multiplier_bps: 40_000,
                reward_multiplier_bps: 15_000,
            },
            TierConfig {
                min_amount: tokens(500_000_001),
                max_amount: tokens(1_000_000_000),
                lending_boost_bps: 150,
                voting_multiplier_bps: 50_000,
                reward_multiplier_bps: 17_500,
            },
            TierConfig {
                min_amount: tokens(1_000_000_001),
                max_amount: u64::MAX,
                lending_boost_bps: 180,
                voting_multiplier_bps: 60_000,
                reward_multiplier_bps: 20_000,
            },
        ]
    }

    pub fn default_phases() -> [RewardPhase; MAX_REWARD_PHASES] {
        const MONTH: i64 = 30 * SECONDS_PER_DAY;

        [
            RewardPhase {
                allocation: tokens(400_000_000),
                distributed: 0,
                duration_seconds: MONTH,
                lockup_seconds: MONTH,
                apy_floor_bps: 8_000,
                apy_ceiling_bps: 10_000,
            },
            RewardPhase {
                allocation: tokens(400_000_000),
                distributed: 0,
                duration_seconds: MONTH,
                lockup_seconds: MONTH,
                apy_floor_bps: 4_000,
                apy_ceiling_bps: 6_000,
            },
            RewardPhase {
                allocation: tokens(200_000_000),
                distributed: 0,
                duration_seconds: MONTH,
                lockup_seconds: MONTH,
                apy_floor_bps: 1_500,
                apy_ceiling_bps: 2_500,
            },
        ]
    }
}

#[derive(Accounts)]
pub struct InitializeStakingPool<'info> {
    #[account(
        mut,
        seeds = [LENDING_MARKET_SEED],
        bump = lending_market.bump,
        has_one = admin
    )]
    pub lending_market: Account<'info, LendingMarket>,

    #[account(
        init,
        payer = admin,
        seeds = [STAKING_POOL_SEED, lending_market.key().as_ref()],
        bump,
        space = StakingPool::LEN
    )]
    pub staking_pool: Account<'info, StakingPool>,

    #[account(mut)]
    pub admin: Signer<'info>,

    #[account(
        mut,
        address = lending_market.reward_vault
    )]
    pub reward_vault: Account<'info, TokenAccount>,

    pub system_program: Program<'info, System>,
}
