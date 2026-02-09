use anchor_lang::prelude::*;

use crate::{
    error::ErrorCode,
    state::{
        lending_market::{LendingMarket, LENDING_MARKET_SEED},
        staking_pool::{
            RewardPhaseInput, StakingPool, TierConfig, MAX_REWARD_PHASES, STAKING_POOL_SEED,
        },
    },
};

pub fn handler(
    ctx: Context<UpdateStakingConfig>,
    base_staking_apy_bps: u16,
    real_yield_apy_bps: u16,
    tiers: [TierConfig; 6],
    phases: [RewardPhaseInput; MAX_REWARD_PHASES],
    launch_ts: i64,
) -> Result<()> {
    let market = &ctx.accounts.lending_market;
    require_keys_eq!(
        market.admin,
        ctx.accounts.admin.key(),
        ErrorCode::Unauthorized
    );

    let pool = &mut ctx.accounts.staking_pool;
    pool.base_staking_apy_bps = base_staking_apy_bps;
    pool.real_yield_apy_bps = real_yield_apy_bps;
    pool.tiers = tiers;
    pool.phase_count = MAX_REWARD_PHASES as u8;
    pool.launch_ts = launch_ts;

    for (target, input) in pool.phases.iter_mut().zip(phases.iter()) {
        let already_distributed = target.distributed.min(target.allocation);
        *target = (*input).into();
        target.distributed = already_distributed.min(target.allocation);
    }

    if let Some((index, _, _)) = pool.active_phase_bounds(Clock::get()?.unix_timestamp) {
        pool.current_phase_index = index as u8;
    } else {
        pool.current_phase_index = pool.phase_count;
    }

    Ok(())
}

#[derive(Accounts)]
pub struct UpdateStakingConfig<'info> {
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

    pub admin: Signer<'info>,
}
