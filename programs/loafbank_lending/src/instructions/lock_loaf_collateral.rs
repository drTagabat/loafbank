use crate::{
    error::ErrorCode,
    state::{
        lending_market::{LendingMarket, TokenType, LENDING_MARKET_SEED, VAULT_AUTHORITY_SEED},
        staking_pool::{StakingPool, STAKING_POOL_SEED},
        user_state::{UserState, USER_STATE_SEED},
    },
};
use anchor_lang::prelude::*;
use anchor_spl::token::{self, Token, TokenAccount, Transfer};

pub fn handler(ctx: Context<LockLoafCollateral>, amount: u64) -> Result<()> {
    let market = &mut ctx.accounts.lending_market;
    let user_state = &mut ctx.accounts.user_state;
    let clock = Clock::get()?;

    require!(amount > 0, ErrorCode::InvalidAmount);
    require!(!market.paused, ErrorCode::MarketPaused);

    // Update user's accrued interest for all deposit types before modifying state
    let time_elapsed = clock.unix_timestamp - user_state.last_interest_update;
    if time_elapsed > 0 {
        user_state.update_all_accrued_interest(&*market, clock.unix_timestamp)?;
    }

    // Calculate LOAFCAT fee (2%) and net amount
    let loafcat_fee = (amount * 200) / 10_000; // 2% fee
    let reward_share = (loafcat_fee as u128)
        .checked_mul(4_000u128)
        .ok_or(ErrorCode::MathOverflow)?
        .checked_div(10_000u128)
        .ok_or(ErrorCode::MathOverflow)? as u64;
    let buyback_share = (loafcat_fee as u128)
        .checked_mul(3_000u128)
        .ok_or(ErrorCode::MathOverflow)?
        .checked_div(10_000u128)
        .ok_or(ErrorCode::MathOverflow)? as u64;
    let treasury_share = loafcat_fee
        .checked_sub(reward_share)
        .ok_or(ErrorCode::MathOverflow)?
        .checked_sub(buyback_share)
        .ok_or(ErrorCode::MathOverflow)?;
    let net_amount = amount
        .checked_sub(loafcat_fee)
        .ok_or(ErrorCode::MathOverflow)?;

    if reward_share > 0 {
        require!(
            market.staking_pool == ctx.accounts.staking_pool.key(),
            ErrorCode::StakingPoolNotInitialized
        );
        ctx.accounts.staking_pool.distribute_rewards(reward_share)?;

        let reward_accounts = Transfer {
            from: ctx.accounts.user_loafcat_account.to_account_info(),
            to: ctx.accounts.reward_vault.to_account_info(),
            authority: ctx.accounts.user.to_account_info(),
        };
        let cpi_program = ctx.accounts.token_program.to_account_info();
        let cpi_ctx = CpiContext::new(cpi_program.clone(), reward_accounts);
        token::transfer(cpi_ctx, reward_share)?;
    }

    if buyback_share > 0 {
        let buyback_accounts = Transfer {
            from: ctx.accounts.user_loafcat_account.to_account_info(),
            to: ctx.accounts.buyback_vault.to_account_info(),
            authority: ctx.accounts.user.to_account_info(),
        };
        let cpi_program = ctx.accounts.token_program.to_account_info();
        let cpi_ctx = CpiContext::new(cpi_program.clone(), buyback_accounts);
        token::transfer(cpi_ctx, buyback_share)?;
    }

    if treasury_share > 0 {
        let fee_accounts = Transfer {
            from: ctx.accounts.user_loafcat_account.to_account_info(),
            to: ctx.accounts.fee_vault.to_account_info(),
            authority: ctx.accounts.user.to_account_info(),
        };
        let cpi_program = ctx.accounts.token_program.to_account_info();
        let cpi_ctx = CpiContext::new(cpi_program, fee_accounts);
        token::transfer(cpi_ctx, treasury_share)?;
    }

    // Transfer net LOAFCAT tokens from user to collateral vault
    if net_amount > 0 {
        let cpi_accounts = Transfer {
            from: ctx.accounts.user_loafcat_account.to_account_info(),
            to: ctx.accounts.collateral_vault.to_account_info(),
            authority: ctx.accounts.user.to_account_info(),
        };
        let cpi_program = ctx.accounts.token_program.to_account_info();
        let cpi_ctx = CpiContext::new(cpi_program, cpi_accounts);
        token::transfer(cpi_ctx, net_amount)?;
    }

    // Update user state
    user_state.collateral_locked += net_amount;
    user_state.last_interest_update = clock.unix_timestamp;

    user_state.loafcat_fee_paid += loafcat_fee;

    emit!(LockCollateralEvent {
        user: ctx.accounts.user.key(),
        amount,
        total_collateral: user_state.collateral_locked,
        loafcat_fee,
    });

    Ok(())
}

#[derive(Accounts)]
pub struct LockLoafCollateral<'info> {
    #[account(
        mut,
        seeds = [LENDING_MARKET_SEED],
        bump = lending_market.bump
    )]
    pub lending_market: Account<'info, LendingMarket>,

    #[account(
        mut,
        seeds = [USER_STATE_SEED, user.key().as_ref()],
        bump = user_state.bump
    )]
    pub user_state: Account<'info, UserState>,

    #[account(
        mut,
        seeds = [STAKING_POOL_SEED, lending_market.key().as_ref()],
        bump = staking_pool.bump
    )]
    pub staking_pool: Box<Account<'info, StakingPool>>,

    #[account(
        mut,
        address = lending_market.collateral_vault
    )]
    pub collateral_vault: Box<Account<'info, TokenAccount>>,

    #[account(
        mut,
        address = lending_market.fee_vault
    )]
    pub fee_vault: Box<Account<'info, TokenAccount>>,

    #[account(
        mut,
        address = lending_market.reward_vault
    )]
    pub reward_vault: Box<Account<'info, TokenAccount>>,

    #[account(
        mut,
        address = lending_market.buyback_vault
    )]
    pub buyback_vault: Box<Account<'info, TokenAccount>>,

    #[account(mut)]
    pub user_loafcat_account: Box<Account<'info, TokenAccount>>,

    #[account(mut)]
    pub user: Signer<'info>,

    pub token_program: Program<'info, Token>,
}

#[event]
pub struct LockCollateralEvent {
    pub user: Pubkey,
    pub amount: u64,
    pub total_collateral: u64,
    pub loafcat_fee: u64,
}
