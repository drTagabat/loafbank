use crate::{
    error::ErrorCode,
    state::lending_market::{LendingMarket, SolVaultKind, LENDING_MARKET_SEED},
};
use anchor_lang::prelude::*;

pub fn handler(
    ctx: Context<UpdateSolVault>,
    kind: SolVaultKind,
    new_address: Pubkey,
) -> Result<()> {
    let _ = (ctx, kind, new_address);
    err!(ErrorCode::InstructionDisabled)
}

#[derive(Accounts)]
pub struct UpdateSolVault<'info> {
    #[account(
        mut,
        seeds = [LENDING_MARKET_SEED],
        bump = lending_market.bump
    )]
    pub lending_market: Account<'info, LendingMarket>,

    #[account(constraint = admin.key() == lending_market.admin @ ErrorCode::Unauthorized)]
    pub admin: Signer<'info>,
}
