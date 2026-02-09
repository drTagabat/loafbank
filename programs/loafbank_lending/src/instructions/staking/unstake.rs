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

const BASE_WITHDRAW_FEE_BPS: u64 = 200; // 2%
const EARLY_EXIT_ADDITIONAL_FEE_BPS: u64 = 200; // +2% if position younger than 30 days
const EARLY_EXIT_WINDOW_SECONDS: i64 = 30 * 24 * 60 * 60;

pub fn handler(ctx: Context<UnstakeLoafcat>, amount: u64) -> Result<()> {
    require!(amount > 0, ErrorCode::InvalidAmount);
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
    require!(
        amount <= position.staked_amount,
        ErrorCode::InsufficientStake
    );

    require!(!pool.staking_paused, ErrorCode::StakingPaused);

    user_state.update_all_accrued_interest(market, clock.unix_timestamp)?;
    settle_position_rewards(pool, position, clock.unix_timestamp)?;

    let previous_voting_power = position.voting_power;
    let previous_reward_weight = position.reward_weight;
    let previous_last_stake_ts = position.last_stake_ts;

    // Calculate fee BEFORE updating accounting
    let stake_age = clock.unix_timestamp.saturating_sub(previous_last_stake_ts);
    let mut fee_bps = BASE_WITHDRAW_FEE_BPS;
    if stake_age < EARLY_EXIT_WINDOW_SECONDS {
        fee_bps = fee_bps
            .checked_add(EARLY_EXIT_ADDITIONAL_FEE_BPS)
            .ok_or(ErrorCode::MathOverflow)?;
    }

    let fee = (amount as u128)
        .checked_mul(fee_bps as u128)
        .ok_or(ErrorCode::MathOverflow)?
        .checked_div(10_000u128)
        .ok_or(ErrorCode::MathOverflow)? as u64;
    let net_principal = amount.checked_sub(fee).ok_or(ErrorCode::MathOverflow)?;

    // Update accounting with the FULL amount (user loses their full staked amount)
    // but total_staked only decreases by net_principal since fee stays in vault
    position.staked_amount = position
        .staked_amount
        .checked_sub(amount)
        .ok_or(ErrorCode::MathOverflow)?;
    pool.total_staked = pool
        .total_staked
        .checked_sub(net_principal)
        .ok_or(ErrorCode::MathOverflow)?;

    position.sync_tier(pool)?;
    pool.total_voting_power = pool
        .total_voting_power
        .checked_sub(previous_voting_power)
        .ok_or(ErrorCode::MathOverflow)?
        .checked_add(position.voting_power)
        .ok_or(ErrorCode::MathOverflow)?;
    pool.total_reward_weight = pool
        .total_reward_weight
        .checked_sub(previous_reward_weight)
        .ok_or(ErrorCode::MathOverflow)?
        .checked_add(position.reward_weight)
        .ok_or(ErrorCode::MathOverflow)?;

    position.reward_debt = pool.reward_per_token_scaled;
    user_state.staking_boost_bps = position.lending_boost_bps;

    // Verify vault has sufficient balance for withdrawal
    let vault_balance = ctx.accounts.reward_vault.amount;
    let total_needed = net_principal
        .checked_add(position.pending_rewards)
        .ok_or(ErrorCode::MathOverflow)?;

    require!(
        vault_balance >= total_needed,
        ErrorCode::InsufficientRewardVaultBalance
    );

    // Transfer principal back to user
    let seeds = &[VAULT_AUTHORITY_SEED, &[market.vault_authority_bump]];
    let signer_seeds = &[&seeds[..]];

    let transfer_accounts = Transfer {
        from: ctx.accounts.reward_vault.to_account_info(),
        to: ctx.accounts.user_loafcat_account.to_account_info(),
        authority: ctx.accounts.vault_authority.to_account_info(),
    };
    let token_program = ctx.accounts.token_program.to_account_info();
    token::transfer(
        CpiContext::new_with_signer(token_program.clone(), transfer_accounts, signer_seeds),
        net_principal,
    )?;

    // Pay out accumulated rewards
    let rewards = position.pending_rewards;
    if rewards > 0 {
        let reward_accounts = Transfer {
            from: ctx.accounts.reward_vault.to_account_info(),
            to: ctx.accounts.user_loafcat_account.to_account_info(),
            authority: ctx.accounts.vault_authority.to_account_info(),
        };
        token::transfer(
            CpiContext::new_with_signer(token_program, reward_accounts, signer_seeds),
            rewards,
        )?;
        position.pending_rewards = 0;
    }

    if position.staked_amount == 0 {
        position.last_stake_ts = 0;
        position.last_admin_accrual_ts = 0;
        position.reward_debt = 0;
    }

    emit!(UnstakeEvent {
        user: ctx.accounts.user.key(),
        amount,
        remaining_stake: position.staked_amount,
        rewards_paid: rewards,
        fee_bps: fee_bps as u16,
        fee_charged: fee,
        net_principal,
    });

    Ok(())
}

#[derive(Accounts)]
pub struct UnstakeLoafcat<'info> {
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
    /// CHECK: PDA authority for vaults
    pub vault_authority: UncheckedAccount<'info>,

    #[account(mut)]
    pub user_loafcat_account: Account<'info, TokenAccount>,

    #[account(mut)]
    pub user: Signer<'info>,

    pub token_program: Program<'info, Token>,
}

#[event]
pub struct UnstakeEvent {
    pub user: Pubkey,
    pub amount: u64,
    pub remaining_stake: u64,
    pub rewards_paid: u64,
    pub fee_bps: u16,
    pub fee_charged: u64,
    pub net_principal: u64,
}
