use crate::{
    error::ErrorCode,
    state::{
        lending_market::{LendingMarket, LOAFCAT_SCALE, SOL_SCALE, LENDING_MARKET_SEED},
        user_state::{UserState, USER_STATE_SEED},
    },
};
use anchor_lang::prelude::*;

/// Check if a user's position is eligible for liquidation
/// This is a view-only function that doesn't modify state
pub fn handler(ctx: Context<CheckLiquidation>) -> Result<()> {
    let market = &ctx.accounts.lending_market;
    let user_state = &ctx.accounts.user_state;

    // Get current prices
    let loafcat_price_usdc = if market.emergency_mode {
        market.emergency_price
    } else if market.last_known_good_price > 0 {
        market.last_known_good_price
    } else {
        return Err(ErrorCode::InvalidPrice.into());
    };
    let sol_price_usdc = market.get_sol_price()?;

    // Calculate current values
    let loaf_val = (user_state.collateral_locked * loafcat_price_usdc) / LOAFCAT_SCALE;
    let sol_val = (user_state.sol_collateral_locked * sol_price_usdc) / SOL_SCALE;
    let total_borrowed = user_state.borrowed_amount;

    if total_borrowed == 0 {
        msg!("User has no debt - not liquidatable");
        return Ok(());
    }

    // Risk-weighted health: Effective = V_loaf*10k/LT_loaf + V_sol*10k/LT_sol
    require!(
        market.loafcat_liquidation_threshold_bps > 0,
        ErrorCode::InvalidParameter
    );
    require!(
        market.sol_liquidation_threshold_bps > 0,
        ErrorCode::InvalidParameter
    );
    let effective_supported = (loaf_val as u128) * 10_000u128
        / (market.loafcat_liquidation_threshold_bps as u128)
        + (sol_val as u128) * 10_000u128 / (market.sol_liquidation_threshold_bps as u128);
    let health_ratio = ((effective_supported * 10_000u128) / total_borrowed as u128) as u64;
    let is_liquidatable = effective_supported < total_borrowed as u128;

    // Calculate max liquidation amounts if position is liquidatable
    let (max_repay, max_seize) = if is_liquidatable {
        // Can liquidate up to 50% of the debt
        let max_repay_amount = total_borrowed / 2;

        // Calculate collateral that would be seized
        let repay_value = max_repay_amount;
        let bonus_value = (repay_value * market.liquidation_bonus_bps as u64) / 10_000;
        let total_seize_value = repay_value + bonus_value;
        let max_seize_amount = ((total_seize_value * LOAFCAT_SCALE) / loafcat_price_usdc)
            .min(user_state.collateral_locked);

        (max_repay_amount, max_seize_amount)
    } else {
        (0, 0)
    };

    let display_threshold = market
        .loafcat_liquidation_threshold_bps
        .min(market.sol_liquidation_threshold_bps);

    emit!(LiquidationCheckEvent {
        user: ctx.accounts.user.key(),
        health_ratio,
        liquidation_threshold: display_threshold,
        is_liquidatable,
        collateral_value_usdc: loaf_val + sol_val,
        borrowed_amount: total_borrowed,
        loafcat_price: loafcat_price_usdc,
        max_repay_amount: max_repay,
        max_seize_amount: max_seize,
    });

    msg!(
        "User: {}, Health: {}bps, Threshold: {}bps, Liquidatable: {}",
        ctx.accounts.user.key(),
        health_ratio,
        display_threshold,
        is_liquidatable
    );

    Ok(())
}

#[derive(Accounts)]
pub struct CheckLiquidation<'info> {
    #[account(
        seeds = [LENDING_MARKET_SEED],
        bump = lending_market.bump
    )]
    pub lending_market: Account<'info, LendingMarket>,

    #[account(
        seeds = [USER_STATE_SEED, user.key().as_ref()],
        bump = user_state.bump
    )]
    pub user_state: Account<'info, UserState>,

    /// The user whose position we're checking
    /// CHECK: This account is validated through the user_state PDA
    pub user: UncheckedAccount<'info>,

    /// Anyone can call this to check liquidation status
    pub caller: Signer<'info>,
}

#[event]
pub struct LiquidationCheckEvent {
    pub user: Pubkey,
    pub health_ratio: u64,
    pub liquidation_threshold: u16,
    pub is_liquidatable: bool,
    pub collateral_value_usdc: u64,
    pub borrowed_amount: u64,
    pub loafcat_price: u64,
    pub max_repay_amount: u64,
    pub max_seize_amount: u64,
}
