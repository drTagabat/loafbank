use anchor_lang::prelude::*;
use anchor_spl::token::{Token, TokenAccount};

use crate::{
    error::ErrorCode,
    state::lending_market::{LendingMarket, LENDING_MARKET_SEED, VAULT_AUTHORITY_SEED},
};

pub fn handler(ctx: Context<AdminRewardVaultTransfer>, amount: u64) -> Result<()> {
    let _ = (ctx, amount);
    err!(ErrorCode::InstructionDisabled)
}

#[derive(Accounts)]
pub struct AdminRewardVaultTransfer<'info> {
    #[account(
        mut,
        seeds = [LENDING_MARKET_SEED],
        bump = lending_market.bump
    )]
    pub lending_market: Account<'info, LendingMarket>,

    #[account(
        seeds = [VAULT_AUTHORITY_SEED],
        bump = lending_market.vault_authority_bump
    )]
    /// CHECK: PDA that owns the reward vault
    pub vault_authority: UncheckedAccount<'info>,

    #[account(
        mut,
        address = lending_market.reward_vault
    )]
    pub reward_vault: Account<'info, TokenAccount>,

    #[account(mut)]
    pub destination_account: Account<'info, TokenAccount>,

    pub admin: Signer<'info>,

    pub token_program: Program<'info, Token>,
}

#[event]
pub struct AdminRewardVaultTransferEvent {
    pub admin: Pubkey,
    pub destination: Pubkey,
    pub amount: u64,
    pub remaining_balance: u64,
}
