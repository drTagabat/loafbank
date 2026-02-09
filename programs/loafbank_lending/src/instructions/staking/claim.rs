use anchor_lang::prelude::*;
use anchor_spl::token::{self, Token, TokenAccount, Transfer};
use super::settle_position_rewards;

use crate::{
    error::ErrorCode,
    state::{
        lending_market::{LendingMarket, LENDING_MARKET_SEED, VAULT_AUTHORITY_SEED},
        staker_position::StakerPosition,
        staking_pool::{StakingPool, STAKER_POSITION_SEED, STAKING_POOL_SEED},
        user_state::{UserState, USER_STATE_SEED},
    },
};

pub fn handler(ctx: Context<ClaimStakingRewards>) -> Result<()> {
    let clock = Clock::get()?;

    let market = &mut ctx.accounts.lending_market;
    let pool = &mut ctx.accounts.staking_pool;
    let position = &mut ctx.accounts.staker_position;
    let user_state = &mut ctx.accounts.user_state;

    require!(
        market.staking_pool == pool.key(),
        ErrorCode::StakingPoolNotInitialized
    );
    require!(
        position.owner == ctx.accounts.user.key(),
        ErrorCode::Unauthorized
    );
    require!(!pool.staking_paused, ErrorCode::StakingPaused);

    user_state.update_all_accrued_interest(market, clock.unix_timestamp)?;
    settle_position_rewards(pool, position, clock.unix_timestamp)?;

    let rewards = position.pending_rewards;
    require!(rewards > 0, ErrorCode::NothingToClaim);

    // Verify vault has sufficient balance to cover all obligations
    let vault_balance = ctx.accounts.reward_vault.amount;
    let total_obligations = pool
        .total_staked
        .checked_add(position.pending_rewards)
        .ok_or(ErrorCode::MathOverflow)?;

    require!(
        vault_balance >= total_obligations,
        ErrorCode::InsufficientRewardVaultBalance
    );

    let seeds = &[VAULT_AUTHORITY_SEED, &[market.vault_authority_bump]];
    let signer_seeds = &[&seeds[..]];

    let transfer_accounts = Transfer {
        from: ctx.accounts.reward_vault.to_account_info(),
        to: ctx.accounts.user_loafcat_account.to_account_info(),
        authority: ctx.accounts.vault_authority.to_account_info(),
    };
    let token_program = ctx.accounts.token_program.to_account_info();
    token::transfer(
        CpiContext::new_with_signer(token_program, transfer_accounts, signer_seeds),
        rewards,
    )?;

    position.pending_rewards = 0;
    position.reward_debt = pool.reward_per_token_scaled;

    emit!(ClaimEvent {
        user: ctx.accounts.user.key(),
        rewards,
    });

    Ok(())
}

#[derive(Accounts)]
pub struct ClaimStakingRewards<'info> {
    #[account(
        mut,
        seeds = [LENDING_MARKET_SEED],
        bump = lending_market.bump
    )]
    pub lending_market: Account<'info, LendingMarket>,

    #[account(
        mut,
        seeds = [STAKING_POOL_SEED, lending_market.key().as_ref()],
        bump = staking_pool.bump
    )]
    pub staking_pool: Account<'info, StakingPool>,

    #[account(
        mut,
        seeds = [STAKER_POSITION_SEED, user.key().as_ref()],
        bump = staker_position.bump
    )]
    pub staker_position: Account<'info, StakerPosition>,

    #[account(
        mut,
        seeds = [USER_STATE_SEED, user.key().as_ref()],
        bump = user_state.bump
    )]
    pub user_state: Account<'info, UserState>,

    #[account(
        mut,
        address = lending_market.reward_vault
    )]
    pub reward_vault: Account<'info, TokenAccount>,

    #[account(
        seeds = [VAULT_AUTHORITY_SEED],
        bump = lending_market.vault_authority_bump
    )]
    /// CHECK: PDA authority
    pub vault_authority: UncheckedAccount<'info>,

    #[account(mut)]
    pub user_loafcat_account: Account<'info, TokenAccount>,

    #[account(mut)]
    pub user: Signer<'info>,

    pub token_program: Program<'info, Token>,
}

#[event]
pub struct ClaimEvent {
    pub user: Pubkey,
    pub rewards: u64,
}
