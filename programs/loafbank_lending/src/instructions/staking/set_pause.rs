use anchor_lang::prelude::*;

use crate::{
    error::ErrorCode,
    state::{
        lending_market::{LendingMarket, LENDING_MARKET_SEED},
        staking_pool::{StakingPool, STAKING_POOL_SEED},
    },
};

pub fn handler(ctx: Context<SetStakingPause>, paused: bool) -> Result<()> {
    let market = &ctx.accounts.lending_market;
    require_keys_eq!(
        market.admin,
        ctx.accounts.admin.key(),
        ErrorCode::Unauthorized
    );

    let pool = &mut ctx.accounts.staking_pool;
    require_keys_eq!(
        market.staking_pool,
        pool.key(),
        ErrorCode::StakingPoolNotInitialized
    );

    pool.staking_paused = paused;

    Ok(())
}

#[derive(Accounts)]
pub struct SetStakingPause<'info> {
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
