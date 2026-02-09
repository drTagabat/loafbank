use crate::error::ErrorCode;
use crate::state::lending_market::{LendingMarket, LENDING_MARKET_SEED};
use anchor_lang::prelude::*;

/// Update LOAFCAT collateral ratios
pub fn update_loafcat_ratios(
    ctx: Context<UpdateRiskParameters>,
    collateral_ratio_bps: u16,
    liquidation_threshold_bps: u16,
) -> Result<()> {
    require!(collateral_ratio_bps <= 65535, ErrorCode::InvalidParameter); // Max 100%
    require!(
        liquidation_threshold_bps <= collateral_ratio_bps,
        ErrorCode::InvalidParameter
    );
    require!(
        liquidation_threshold_bps >= 1000,
        ErrorCode::InvalidParameter
    ); // Min 10%

    let market = &mut ctx.accounts.lending_market;
    let old_collateral = market.loafcat_collateral_ratio_bps;
    let old_liquidation = market.loafcat_liquidation_threshold_bps;

    market.loafcat_collateral_ratio_bps = collateral_ratio_bps;
    market.loafcat_liquidation_threshold_bps = liquidation_threshold_bps;

    msg!(
        "LOAFCAT ratios updated: collateral {}->{}bps, liquidation {}->{}bps",
        old_collateral,
        collateral_ratio_bps,
        old_liquidation,
        liquidation_threshold_bps
    );

    emit!(RiskParametersUpdatedEvent {
        admin: ctx.accounts.admin.key(),
        collateral_type: "LOAFCAT".to_string(),
        old_collateral_ratio_bps: old_collateral,
        new_collateral_ratio_bps: collateral_ratio_bps,
        old_liquidation_threshold_bps: old_liquidation,
        new_liquidation_threshold_bps: liquidation_threshold_bps,
    });

    Ok(())
}

/// Update SOL collateral ratios
pub fn update_sol_ratios(
    ctx: Context<UpdateRiskParameters>,
    collateral_ratio_bps: u16,
    liquidation_threshold_bps: u16,
) -> Result<()> {
    require!(collateral_ratio_bps <= 65535, ErrorCode::InvalidParameter);
    require!(
        liquidation_threshold_bps <= collateral_ratio_bps,
        ErrorCode::InvalidParameter
    );
    require!(
        liquidation_threshold_bps >= 1000,
        ErrorCode::InvalidParameter
    );

    let market = &mut ctx.accounts.lending_market;
    let old_collateral = market.sol_collateral_ratio_bps;
    let old_liquidation = market.sol_liquidation_threshold_bps;

    market.sol_collateral_ratio_bps = collateral_ratio_bps;
    market.sol_liquidation_threshold_bps = liquidation_threshold_bps;

    msg!(
        "SOL ratios updated: collateral {}->{}bps, liquidation {}->{}bps",
        old_collateral,
        collateral_ratio_bps,
        old_liquidation,
        liquidation_threshold_bps
    );

    emit!(RiskParametersUpdatedEvent {
        admin: ctx.accounts.admin.key(),
        collateral_type: "SOL".to_string(),
        old_collateral_ratio_bps: old_collateral,
        new_collateral_ratio_bps: collateral_ratio_bps,
        old_liquidation_threshold_bps: old_liquidation,
        new_liquidation_threshold_bps: liquidation_threshold_bps,
    });

    Ok(())
}

/// Update liquidation bonus and partial liquidation percentage
pub fn update_liquidation_parameters(
    ctx: Context<UpdateRiskParameters>,
    liquidation_bonus_bps: u16,
    partial_liquidation_percentage_bps: u16,
) -> Result<()> {
    require!(liquidation_bonus_bps <= 2000, ErrorCode::InvalidParameter); // Max 20% bonus
    require!(
        partial_liquidation_percentage_bps <= 5000,
        ErrorCode::InvalidParameter
    ); // Max 50%
    require!(
        partial_liquidation_percentage_bps >= 1000,
        ErrorCode::InvalidParameter
    ); // Min 10%

    let market = &mut ctx.accounts.lending_market;
    let old_bonus = market.liquidation_bonus_bps;
    let old_partial = market.partial_liquidation_percentage_bps;

    market.liquidation_bonus_bps = liquidation_bonus_bps;
    market.partial_liquidation_percentage_bps = partial_liquidation_percentage_bps;

    msg!(
        "Liquidation parameters updated: bonus {}->{}bps, partial {}->{}bps",
        old_bonus,
        liquidation_bonus_bps,
        old_partial,
        partial_liquidation_percentage_bps
    );

    emit!(LiquidationParametersUpdatedEvent {
        admin: ctx.accounts.admin.key(),
        old_liquidation_bonus_bps: old_bonus,
        new_liquidation_bonus_bps: liquidation_bonus_bps,
        old_partial_liquidation_percentage_bps: old_partial,
        new_partial_liquidation_percentage_bps: partial_liquidation_percentage_bps,
    });

    Ok(())
}

#[derive(Accounts)]
pub struct UpdateRiskParameters<'info> {
    #[account(
        mut,
        seeds = [LENDING_MARKET_SEED],
        bump = lending_market.bump
    )]
    pub lending_market: Account<'info, LendingMarket>,

    #[account(
        constraint = admin.key() == lending_market.admin @ ErrorCode::Unauthorized
    )]
    pub admin: Signer<'info>,
}

#[event]
pub struct RiskParametersUpdatedEvent {
    pub admin: Pubkey,
    pub collateral_type: String,
    pub old_collateral_ratio_bps: u16,
    pub new_collateral_ratio_bps: u16,
    pub old_liquidation_threshold_bps: u16,
    pub new_liquidation_threshold_bps: u16,
}

#[event]
pub struct LiquidationParametersUpdatedEvent {
    pub admin: Pubkey,
    pub old_liquidation_bonus_bps: u16,
    pub new_liquidation_bonus_bps: u16,
    pub old_partial_liquidation_percentage_bps: u16,
    pub new_partial_liquidation_percentage_bps: u16,
}
