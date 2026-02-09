use anchor_lang::prelude::*;
use anchor_spl::token::{self, Token, TokenAccount, Transfer};

use crate::{
    error::ErrorCode,
    state::lending_market::{LendingMarket, LENDING_MARKET_SEED, VAULT_AUTHORITY_SEED},
};

/// Withdraw LOAFCAT fees (treasury share) to a destination token account.
pub fn withdraw_loafcat_fees(ctx: Context<WithdrawLoafcatFees>, amount: u64) -> Result<()> {
    let market = &ctx.accounts.lending_market;
    require!(!market.paused, ErrorCode::MarketPaused);
    require!(
        ctx.accounts.admin.key() == market.admin,
        ErrorCode::Unauthorized
    );
    require!(amount > 0, ErrorCode::InvalidAmount);

    let seeds = &[VAULT_AUTHORITY_SEED, &[market.vault_authority_bump]];
    let signer = &[&seeds[..]];

    let cpi_accounts = Transfer {
        from: ctx.accounts.fee_vault.to_account_info(),
        to: ctx.accounts.destination.to_account_info(),
        authority: ctx.accounts.vault_authority.to_account_info(),
    };
    let token_program = ctx.accounts.token_program.to_account_info();
    let cpi_ctx = CpiContext::new_with_signer(token_program, cpi_accounts, signer);
    token::transfer(cpi_ctx, amount)?;

    emit!(WithdrawLoafcatFeesEvent {
        admin: ctx.accounts.admin.key(),
        destination: ctx.accounts.destination.key(),
        amount,
    });

    Ok(())
}

/// Withdraw LOAFCAT buyback funds to a destination token account.
pub fn withdraw_buyback_loafcat(ctx: Context<WithdrawBuybackLoafcat>, amount: u64) -> Result<()> {
    let _ = (ctx, amount);
    err!(ErrorCode::InstructionDisabled)
}

/// Withdraw SOL fees (lamports) from program-owned sol_fee_vault to destination system account.
pub fn withdraw_sol_fees(ctx: Context<WithdrawSolFees>, amount: u64) -> Result<()> {
    let market = &ctx.accounts.lending_market;
    require!(!market.paused, ErrorCode::MarketPaused);
    require!(
        ctx.accounts.admin.key() == market.admin,
        ErrorCode::Unauthorized
    );
    require!(amount > 0, ErrorCode::InvalidAmount);

    // Move lamports directly between system accounts
    **ctx
        .accounts
        .sol_fee_vault
        .to_account_info()
        .try_borrow_mut_lamports()? -= amount;
    **ctx
        .accounts
        .destination
        .to_account_info()
        .try_borrow_mut_lamports()? += amount;

    emit!(WithdrawSolFeesEvent {
        admin: ctx.accounts.admin.key(),
        destination: ctx.accounts.destination.key(),
        amount,
    });
    Ok(())
}

#[derive(Accounts)]
pub struct WithdrawLoafcatFees<'info> {
    #[account(
        seeds = [LENDING_MARKET_SEED],
        bump = lending_market.bump
    )]
    pub lending_market: Account<'info, LendingMarket>,

    /// CHECK: Vault authority PDA
    #[account(
        seeds = [VAULT_AUTHORITY_SEED],
        bump = lending_market.vault_authority_bump
    )]
    pub vault_authority: UncheckedAccount<'info>,

    #[account(
        mut,
        address = lending_market.fee_vault
    )]
    pub fee_vault: Account<'info, TokenAccount>,

    #[account(mut)]
    pub destination: Account<'info, TokenAccount>,

    #[account(mut)]
    pub admin: Signer<'info>,

    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
pub struct WithdrawBuybackLoafcat<'info> {
    #[account(
        seeds = [LENDING_MARKET_SEED],
        bump = lending_market.bump
    )]
    pub lending_market: Account<'info, LendingMarket>,

    /// CHECK: Vault authority PDA
    #[account(
        seeds = [VAULT_AUTHORITY_SEED],
        bump = lending_market.vault_authority_bump
    )]
    pub vault_authority: UncheckedAccount<'info>,

    #[account(
        mut,
        address = lending_market.buyback_vault
    )]
    pub buyback_vault: Account<'info, TokenAccount>,

    #[account(mut)]
    pub destination: Account<'info, TokenAccount>,

    #[account(mut)]
    pub admin: Signer<'info>,

    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
pub struct WithdrawSolFees<'info> {
    #[account(
        seeds = [LENDING_MARKET_SEED],
        bump = lending_market.bump
    )]
    pub lending_market: Account<'info, LendingMarket>,

    /// CHECK: program-owned SOL fee vault
    #[account(
        mut,
        address = lending_market.sol_fee_vault
    )]
    pub sol_fee_vault: UncheckedAccount<'info>,

    /// CHECK: destination system account
    #[account(mut)]
    pub destination: UncheckedAccount<'info>,

    #[account(mut)]
    pub admin: Signer<'info>,
}

#[event]
pub struct WithdrawLoafcatFeesEvent {
    pub admin: Pubkey,
    pub destination: Pubkey,
    pub amount: u64,
}

#[event]
pub struct WithdrawBuybackEvent {
    pub admin: Pubkey,
    pub destination: Pubkey,
    pub amount: u64,
}

#[event]
pub struct WithdrawSolFeesEvent {
    pub admin: Pubkey,
    pub destination: Pubkey,
    pub amount: u64,
}
