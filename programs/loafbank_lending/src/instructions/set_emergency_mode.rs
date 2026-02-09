use crate::{
    error::ErrorCode,
    oracle::price_validator::PriceOracle,
    state::lending_market::{LendingMarket, LENDING_MARKET_SEED},
};
use anchor_lang::prelude::*;

pub fn handler(
    ctx: Context<SetEmergencyMode>,
    enable: bool,
    emergency_price: Option<u64>,
) -> Result<()> {
    let market = &mut ctx.accounts.lending_market;

    // Only admin can control emergency mode
    require!(
        ctx.accounts.admin.key() == market.admin,
        ErrorCode::Unauthorized
    );

    if enable {
        let price = emergency_price.unwrap_or_else(|| {
            // Use 80% of last known good price as emergency fallback
            market
                .last_known_good_price
                .saturating_mul(80)
                .saturating_div(100)
        });

        require!(price > 0, ErrorCode::InvalidPrice);

        PriceOracle::activate_emergency_mode(market, price)?;

        msg!("Emergency mode ENABLED with price: {} micro-USDC", price);
    } else {
        market.emergency_mode = false;
        market.emergency_price = 0;
        market.emergency_activated_at = 0;

        msg!("Emergency mode DISABLED");
    }

    emit!(EmergencyModeEvent {
        admin: ctx.accounts.admin.key(),
        enabled: enable,
        emergency_price: if enable { market.emergency_price } else { 0 },
        timestamp: Clock::get()?.unix_timestamp,
    });

    Ok(())
}

#[derive(Accounts)]
pub struct SetEmergencyMode<'info> {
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
pub struct EmergencyModeEvent {
    pub admin: Pubkey,
    pub enabled: bool,
    pub emergency_price: u64,
    pub timestamp: i64,
}
