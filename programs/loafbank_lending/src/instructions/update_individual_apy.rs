use crate::error::ErrorCode;
use crate::state::lending_market::{LendingMarket, LENDING_MARKET_SEED};
use anchor_lang::prelude::*;

/// Update borrowing APY rate
///
/// # Arguments
/// * `new_apy_bps` - New borrowing APY in basis points (550 = 5.5%)
pub fn update_borrowing_apy(ctx: Context<UpdateAPY>, new_apy_bps: u16) -> Result<()> {
    require!(new_apy_bps <= 10000, ErrorCode::InvalidParameter); // Max 100%

    let market = &mut ctx.accounts.lending_market;
    let old_apy = market.borrowing_apy_bps;

    market.borrowing_apy_bps = new_apy_bps;

    msg!(
        "Borrowing APY updated: {} bps -> {} bps ({:.2}% -> {:.2}%)",
        old_apy,
        new_apy_bps,
        old_apy as f64 / 100.0,
        new_apy_bps as f64 / 100.0
    );

    emit!(APYUpdatedEvent {
        admin: ctx.accounts.admin.key(),
        token_type: "Borrowing".to_string(),
        old_apy_bps: old_apy,
        new_apy_bps,
    });

    Ok(())
}

/// Update all lending APY rates in a single transaction
///
/// # Arguments
/// * `usdc_apy_bps` - USDC APY in basis points
/// * `sol_apy_bps` - SOL APY in basis points  
/// * `loafcat_apy_bps` - LOAFCAT APY in basis points
pub fn update_all_lending_apy(
    ctx: Context<UpdateAPY>,
    usdc_apy_bps: u16,
    sol_apy_bps: u16,
    loafcat_apy_bps: u16,
) -> Result<()> {
    require!(usdc_apy_bps <= 10000, ErrorCode::InvalidParameter);
    require!(sol_apy_bps <= 10000, ErrorCode::InvalidParameter);
    require!(loafcat_apy_bps <= 10000, ErrorCode::InvalidParameter);

    let market = &mut ctx.accounts.lending_market;

    let old_usdc = market.usdc_lending_apy_bps;
    let old_sol = market.sol_lending_apy_bps;
    let old_loafcat = market.loafcat_lending_apy_bps;

    market.usdc_lending_apy_bps = usdc_apy_bps;
    market.sol_lending_apy_bps = sol_apy_bps;
    market.loafcat_lending_apy_bps = loafcat_apy_bps;

    msg!(
        "All lending APY rates updated - USDC: {}->{}bps, SOL: {}->{}bps, LOAFCAT: {}->{}bps",
        old_usdc,
        usdc_apy_bps,
        old_sol,
        sol_apy_bps,
        old_loafcat,
        loafcat_apy_bps
    );

    emit!(AllAPYUpdatedEvent {
        admin: ctx.accounts.admin.key(),
        old_usdc_apy_bps: old_usdc,
        new_usdc_apy_bps: usdc_apy_bps,
        old_sol_apy_bps: old_sol,
        new_sol_apy_bps: sol_apy_bps,
        old_loafcat_apy_bps: old_loafcat,
        new_loafcat_apy_bps: loafcat_apy_bps,
    });

    Ok(())
}

/// Account context for APY update instructions
#[derive(Accounts)]
pub struct UpdateAPY<'info> {
    #[account(
        mut,
        seeds = [LENDING_MARKET_SEED],
        bump = lending_market.bump
    )]
    pub lending_market: Account<'info, LendingMarket>,

    /// Market admin - only admin can update APY rates
    #[account(
        constraint = admin.key() == lending_market.admin @ ErrorCode::Unauthorized
    )]
    pub admin: Signer<'info>,
}

#[event]
pub struct APYUpdatedEvent {
    pub admin: Pubkey,
    pub token_type: String,
    pub old_apy_bps: u16,
    pub new_apy_bps: u16,
}

#[event]
pub struct AllAPYUpdatedEvent {
    pub admin: Pubkey,
    pub old_usdc_apy_bps: u16,
    pub new_usdc_apy_bps: u16,
    pub old_sol_apy_bps: u16,
    pub new_sol_apy_bps: u16,
    pub old_loafcat_apy_bps: u16,
    pub new_loafcat_apy_bps: u16,
}
