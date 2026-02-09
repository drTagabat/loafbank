use anchor_lang::prelude::*;

use crate::{
    error::ErrorCode,
    state::lending_market::{LendingMarket, LENDING_MARKET_SEED},
};

pub fn handler(ctx: Context<SetMarketPause>, paused: bool) -> Result<()> {
    let market = &mut ctx.accounts.lending_market;

    require!(
        ctx.accounts.admin.key() == market.admin,
        ErrorCode::Unauthorized
    );

    market.paused = paused;

    emit!(MarketPauseEvent {
        admin: ctx.accounts.admin.key(),
        paused,
        timestamp: Clock::get()?.unix_timestamp,
    });

    Ok(())
}

#[derive(Accounts)]
pub struct SetMarketPause<'info> {
    #[account(
        mut,
        seeds = [LENDING_MARKET_SEED],
        bump = lending_market.bump
    )]
    pub lending_market: Account<'info, LendingMarket>,

    #[account(mut)]
    pub admin: Signer<'info>,
}

#[event]
pub struct MarketPauseEvent {
    pub admin: Pubkey,
    pub paused: bool,
    pub timestamp: i64,
}
