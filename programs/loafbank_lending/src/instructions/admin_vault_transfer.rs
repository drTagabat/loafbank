use crate::{
    error::ErrorCode,
    state::lending_market::{LendingMarket, LENDING_MARKET_SEED, VAULT_AUTHORITY_SEED},
};
use anchor_lang::prelude::*;
use anchor_spl::token::{Token, TokenAccount};

/// Admin instruction to transfer vault funds to external protocols
/// Only liquidity_vault excess can be transferred (must maintain minimum reserves)
pub fn admin_transfer_to_protocol(
    ctx: Context<AdminVaultTransfer>,
    amount: u64,
    min_reserve_percentage: u16, // e.g., 2000 = 20% minimum reserve
) -> Result<()> {
    let _ = (ctx, amount, min_reserve_percentage);
    err!(ErrorCode::InstructionDisabled)
}

#[derive(Accounts)]
pub struct AdminVaultTransfer<'info> {
    #[account(
        mut,
        seeds = [LENDING_MARKET_SEED],
        bump = lending_market.bump
    )]
    pub lending_market: Account<'info, LendingMarket>,

    /// Vault authority PDA (controls all vaults)
    #[account(
        seeds = [VAULT_AUTHORITY_SEED],
        bump = lending_market.vault_authority_bump
    )]
    /// CHECK: This is a PDA used as signing authority for vaults
    pub vault_authority: UncheckedAccount<'info>,

    /// Source vault (liquidity_vault or reserve_vault) - must match market vault
    #[account(
        mut,
        address = lending_market.liquidity_vault @ ErrorCode::InvalidParameter
    )]
    pub source_vault: Account<'info, TokenAccount>,

    /// Destination account (external protocol's token account)
    #[account(mut)]
    pub destination_account: Account<'info, TokenAccount>,

    /// Program admin (must match lending_market.admin)
    #[account(mut)]
    pub admin: Signer<'info>,

    pub token_program: Program<'info, Token>,
}

#[event]
pub struct AdminVaultTransferEvent {
    pub admin: Pubkey,
    pub source_vault: Pubkey,
    pub destination: Pubkey,
    pub amount: u64,
    pub remaining_balance: u64,
    pub minimum_reserve: u64,
}
