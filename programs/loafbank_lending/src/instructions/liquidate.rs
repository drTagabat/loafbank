use anchor_lang::prelude::*;
use anchor_spl::token::{self, Token, TokenAccount, Transfer};

use crate::{
    error::ErrorCode,
    state::{
        lending_market::{
            LendingMarket, TokenType, LOAFCAT_SCALE, SOL_SCALE, LENDING_MARKET_SEED,
            VAULT_AUTHORITY_SEED,
        },
        staking_pool::{StakingPool, STAKING_POOL_SEED},
        user_state::{UserState, USER_STATE_SEED},
    },
};

/// Unified liquidation across LOAFCAT and SOL collateral.
/// - Determines eligibility using total collateral value (LOAFCAT + SOL) vs a conservative threshold.
/// - Applies liquidation bonus once to the total repay value.
/// - Seizes collateral pro-rata from both assets by current USDC value, with clamping to available amounts.
pub fn handler(
    ctx: Context<Liquidate>,
    max_repay_amount: u64,
    partial_liquidation: bool,
) -> Result<()> {
    let market = &mut ctx.accounts.lending_market;
    let borrower_state = &mut ctx.accounts.borrower_state;
    let _liquidator_state = &mut ctx.accounts.liquidator_state;
    let clock = Clock::get()?;

    require!(max_repay_amount > 0, ErrorCode::InvalidAmount);
    require!(!market.paused, ErrorCode::MarketPaused);

    // Prices (USDC with 6 decimals)
    let loafcat_price_usdc = if market.emergency_mode {
        market.emergency_price
    } else if market.last_known_good_price > 0 {
        market.last_known_good_price
    } else {
        return Err(ErrorCode::InvalidPrice.into());
    };
    let sol_price_usdc = market.get_sol_price()?;

    // Accrue borrow interest prior to liquidation
    let time_elapsed = clock.unix_timestamp - borrower_state.last_interest_update;
    if time_elapsed > 0 && borrower_state.borrowed_amount > 0 {
        let borrow_interest =
            market.calculate_borrow_interest(borrower_state.borrowed_amount, time_elapsed)?;
        borrower_state.borrowed_amount = borrower_state
            .borrowed_amount
            .checked_add(borrow_interest)
            .ok_or(ErrorCode::MathOverflow)?;
        market.total_borrowed = market
            .total_borrowed
            .checked_add(borrow_interest)
            .ok_or(ErrorCode::MathOverflow)?;
        market.total_protocol_earnings = market
            .total_protocol_earnings
            .checked_add(borrow_interest)
            .ok_or(ErrorCode::MathOverflow)?;
    }

    // Update user's deposit interests (view accounting)
    if time_elapsed > 0 && borrower_state.deposited_amount > 0 {
        let interest = market.calculate_compound_interest_with_boost(
            borrower_state.deposited_amount,
            time_elapsed,
            TokenType::USDC,
            borrower_state.staking_boost_bps,
        )?;
        borrower_state.usdc_accrued_interest = borrower_state
            .usdc_accrued_interest
            .checked_add(interest)
            .ok_or(ErrorCode::MathOverflow)?;
    }

    let total_borrowed = borrower_state.borrowed_amount;
    require!(total_borrowed > 0, ErrorCode::NothingToRepay);

    // Collateral values in USDC
    let loafcat_collateral_value_usdc = borrower_state
        .collateral_locked
        .checked_mul(loafcat_price_usdc)
        .ok_or(ErrorCode::MathOverflow)?
        .checked_div(LOAFCAT_SCALE)
        .ok_or(ErrorCode::MathOverflow)?; // LOAFCAT has 8 decimals
    let sol_collateral_value_usdc = borrower_state
        .sol_collateral_locked
        .checked_mul(sol_price_usdc)
        .ok_or(ErrorCode::MathOverflow)?
        .checked_div(SOL_SCALE)
        .ok_or(ErrorCode::MathOverflow)?; // SOL has 9 decimals
    let total_collateral_value_usdc = loafcat_collateral_value_usdc
        .checked_add(sol_collateral_value_usdc)
        .ok_or(ErrorCode::MathOverflow)?;

    // Risk-weighted effective supported debt using per-asset liquidation thresholds
    // Effective = V_loaf * 10_000 / LT_loaf + V_sol * 10_000 / LT_sol
    require!(
        market.loafcat_liquidation_threshold_bps > 0,
        ErrorCode::InvalidParameter
    );
    require!(
        market.sol_liquidation_threshold_bps > 0,
        ErrorCode::InvalidParameter
    );

    let loaf_supported_u128 = (loafcat_collateral_value_usdc as u128)
        .checked_mul(10_000u128)
        .ok_or(ErrorCode::MathOverflow)?
        .checked_div(market.loafcat_liquidation_threshold_bps as u128)
        .ok_or(ErrorCode::MathOverflow)?;
    let sol_supported_u128 = (sol_collateral_value_usdc as u128)
        .checked_mul(10_000u128)
        .ok_or(ErrorCode::MathOverflow)?
        .checked_div(market.sol_liquidation_threshold_bps as u128)
        .ok_or(ErrorCode::MathOverflow)?;
    let effective_supported_debt_u128 = loaf_supported_u128
        .checked_add(sol_supported_u128)
        .ok_or(ErrorCode::MathOverflow)?;

    // Liquidate if Effective < Debt
    require!(
        effective_supported_debt_u128 < total_borrowed as u128,
        ErrorCode::InsufficientCollateral
    );

    // Report a health-like metric in bps for observability: health_bps = Effective / Debt * 10_000
    let borrower_health_ratio_bps = ((effective_supported_debt_u128
        .checked_mul(10_000u128)
        .ok_or(ErrorCode::MathOverflow)?)
    .checked_div(total_borrowed as u128)
    .ok_or(ErrorCode::MathOverflow)?) as u64;

    // Determine repay amount
    let repay_amount = if partial_liquidation {
        let partial_cap = (total_borrowed
            .checked_mul(market.partial_liquidation_percentage_bps as u64)
            .ok_or(ErrorCode::MathOverflow)?)
        .checked_div(10_000)
        .ok_or(ErrorCode::MathOverflow)?;
        max_repay_amount.min(partial_cap)
    } else {
        max_repay_amount.min(total_borrowed)
    };

    // Apply liquidation bonus once to the total repay value
    let bonus_value_usdc = (repay_amount
        .checked_mul(market.liquidation_bonus_bps as u64)
        .ok_or(ErrorCode::MathOverflow)?)
    .checked_div(10_000)
    .ok_or(ErrorCode::MathOverflow)?;
    let total_seize_value_usdc = repay_amount
        .checked_add(bonus_value_usdc)
        .ok_or(ErrorCode::MathOverflow)?;

    // Pro-rata allocation between LOAFCAT and SOL based on current USDC value
    let loaf_weight = loafcat_collateral_value_usdc as u128;
    let sol_weight = sol_collateral_value_usdc as u128;
    let total_weight = loaf_weight + sol_weight;

    let mut loaf_usdc_target = 0u64;
    let mut sol_usdc_target = 0u64;
    if total_weight > 0 {
        let loaf_part = ((total_seize_value_usdc as u128) * loaf_weight) / total_weight;
        let sol_part = (total_seize_value_usdc as u128).saturating_sub(loaf_part);
        loaf_usdc_target = loaf_part as u64;
        sol_usdc_target = sol_part as u64;
    }

    // Convert targets to token units
    let mut loaf_tokens_to_seize = if loafcat_price_usdc > 0 {
        (loaf_usdc_target
            .checked_mul(LOAFCAT_SCALE)
            .ok_or(ErrorCode::MathOverflow)?)
        .checked_div(loafcat_price_usdc)
        .ok_or(ErrorCode::MathOverflow)?
    } else {
        0
    };
    let mut sol_lamports_to_seize = if sol_price_usdc > 0 {
        (sol_usdc_target
            .checked_mul(SOL_SCALE)
            .ok_or(ErrorCode::MathOverflow)?)
        .checked_div(sol_price_usdc)
        .ok_or(ErrorCode::MathOverflow)?
    } else {
        0
    };

    // Clamp to available collateral
    let available_loaf_tokens = borrower_state.collateral_locked;
    let available_sol_lamports = borrower_state.sol_collateral_locked;
    if loaf_tokens_to_seize > available_loaf_tokens {
        let deficit_tokens = loaf_tokens_to_seize - available_loaf_tokens;
        loaf_tokens_to_seize = available_loaf_tokens;
        // Reassign deficit to SOL by converting to USDC then to SOL
        let deficit_usdc = (deficit_tokens
            .checked_mul(loafcat_price_usdc)
            .ok_or(ErrorCode::MathOverflow)?)
        .checked_div(LOAFCAT_SCALE)
        .ok_or(ErrorCode::MathOverflow)?;
        let extra_sol = if sol_price_usdc > 0 {
            (deficit_usdc
                .checked_mul(SOL_SCALE)
                .ok_or(ErrorCode::MathOverflow)?)
            .checked_div(sol_price_usdc)
            .ok_or(ErrorCode::MathOverflow)?
        } else {
            0
        };
        sol_lamports_to_seize = sol_lamports_to_seize.saturating_add(extra_sol);
    }
    if sol_lamports_to_seize > available_sol_lamports {
        let deficit_lamports = sol_lamports_to_seize - available_sol_lamports;
        sol_lamports_to_seize = available_sol_lamports;
        // Reassign deficit to LOAFCAT
        let deficit_usdc = (deficit_lamports
            .checked_mul(sol_price_usdc)
            .ok_or(ErrorCode::MathOverflow)?)
        .checked_div(SOL_SCALE)
        .ok_or(ErrorCode::MathOverflow)?;
        let extra_loaf = if loafcat_price_usdc > 0 {
            (deficit_usdc
                .checked_mul(LOAFCAT_SCALE)
                .ok_or(ErrorCode::MathOverflow)?)
            .checked_div(loafcat_price_usdc)
            .ok_or(ErrorCode::MathOverflow)?
        } else {
            0
        };
        loaf_tokens_to_seize = loaf_tokens_to_seize
            .saturating_add(extra_loaf)
            .min(available_loaf_tokens);
    }

    // Determine actual value seized to split between base repayment and protocol bonus
    let loaf_value_usdc_actual = if loaf_tokens_to_seize > 0 {
        (loaf_tokens_to_seize as u128)
            .checked_mul(loafcat_price_usdc as u128)
            .ok_or(ErrorCode::MathOverflow)?
            .checked_div(LOAFCAT_SCALE as u128)
            .ok_or(ErrorCode::MathOverflow)? as u64
    } else {
        0
    };
    let sol_value_usdc_actual = if sol_lamports_to_seize > 0 {
        (sol_lamports_to_seize as u128)
            .checked_mul(sol_price_usdc as u128)
            .ok_or(ErrorCode::MathOverflow)?
            .checked_div(SOL_SCALE as u128)
            .ok_or(ErrorCode::MathOverflow)? as u64
    } else {
        0
    };
    let actual_total_value_usdc = loaf_value_usdc_actual
        .checked_add(sol_value_usdc_actual)
        .ok_or(ErrorCode::MathOverflow)?;

    let repay_value_covered = repay_amount.min(actual_total_value_usdc);

    let mut loaf_base_value_usdc = if actual_total_value_usdc > 0 && repay_value_covered > 0 {
        ((loaf_value_usdc_actual as u128)
            .checked_mul(repay_value_covered as u128)
            .ok_or(ErrorCode::MathOverflow)?
            .checked_div(actual_total_value_usdc as u128)
            .ok_or(ErrorCode::MathOverflow)?) as u64
    } else {
        0
    };
    loaf_base_value_usdc = loaf_base_value_usdc
        .min(loaf_value_usdc_actual)
        .min(repay_value_covered);

    let mut sol_base_value_usdc = repay_value_covered.saturating_sub(loaf_base_value_usdc);
    if sol_base_value_usdc > sol_value_usdc_actual {
        let excess = sol_base_value_usdc - sol_value_usdc_actual;
        sol_base_value_usdc = sol_value_usdc_actual;
        loaf_base_value_usdc = loaf_base_value_usdc.saturating_add(
            excess.min(loaf_value_usdc_actual.saturating_sub(loaf_base_value_usdc)),
        );
    }

    let base_value_sum = loaf_base_value_usdc
        .checked_add(sol_base_value_usdc)
        .ok_or(ErrorCode::MathOverflow)?;
    let mut remaining_base = repay_value_covered.saturating_sub(base_value_sum);
    if remaining_base > 0 {
        if loaf_value_usdc_actual > loaf_base_value_usdc {
            let add = remaining_base.min(loaf_value_usdc_actual - loaf_base_value_usdc);
            loaf_base_value_usdc = loaf_base_value_usdc
                .checked_add(add)
                .ok_or(ErrorCode::MathOverflow)?;
            remaining_base = remaining_base.saturating_sub(add);
        }
        if remaining_base > 0 && sol_value_usdc_actual > sol_base_value_usdc {
            let add = remaining_base.min(sol_value_usdc_actual - sol_base_value_usdc);
            sol_base_value_usdc = sol_base_value_usdc
                .checked_add(add)
                .ok_or(ErrorCode::MathOverflow)?;
            remaining_base = remaining_base.saturating_sub(add);
        }
    }

    let loaf_base_tokens = if loafcat_price_usdc > 0 && loaf_base_value_usdc > 0 {
        (loaf_base_value_usdc as u128)
            .checked_mul(LOAFCAT_SCALE as u128)
            .ok_or(ErrorCode::MathOverflow)?
            .checked_div(loafcat_price_usdc as u128)
            .ok_or(ErrorCode::MathOverflow)? as u64
    } else {
        0
    }
    .min(loaf_tokens_to_seize);
    let sol_base_lamports = if sol_price_usdc > 0 && sol_base_value_usdc > 0 {
        (sol_base_value_usdc as u128)
            .checked_mul(SOL_SCALE as u128)
            .ok_or(ErrorCode::MathOverflow)?
            .checked_div(sol_price_usdc as u128)
            .ok_or(ErrorCode::MathOverflow)? as u64
    } else {
        0
    }
    .min(sol_lamports_to_seize);

    let loaf_bonus_tokens = loaf_tokens_to_seize.saturating_sub(loaf_base_tokens);
    let sol_bonus_lamports = sol_lamports_to_seize.saturating_sub(sol_base_lamports);

    let loaf_bonus_value_usdc = if loaf_bonus_tokens > 0 {
        (loaf_bonus_tokens as u128)
            .checked_mul(loafcat_price_usdc as u128)
            .ok_or(ErrorCode::MathOverflow)?
            .checked_div(LOAFCAT_SCALE as u128)
            .ok_or(ErrorCode::MathOverflow)? as u64
    } else {
        0
    };
    let sol_bonus_value_usdc = if sol_bonus_lamports > 0 {
        (sol_bonus_lamports as u128)
            .checked_mul(sol_price_usdc as u128)
            .ok_or(ErrorCode::MathOverflow)?
            .checked_div(SOL_SCALE as u128)
            .ok_or(ErrorCode::MathOverflow)? as u64
    } else {
        0
    };
    let protocol_bonus_usdc = loaf_bonus_value_usdc
        .checked_add(sol_bonus_value_usdc)
        .ok_or(ErrorCode::MathOverflow)?;

    // Transfer USDC from liquidator to liquidity vault (repayment)
    let repay_cpi_accounts = Transfer {
        from: ctx.accounts.liquidator_usdc_account.to_account_info(),
        to: ctx.accounts.liquidity_vault.to_account_info(),
        authority: ctx.accounts.liquidator.to_account_info(),
    };
    let token_program = ctx.accounts.token_program.to_account_info();
    let cpi_ctx = CpiContext::new(token_program, repay_cpi_accounts);
    token::transfer(cpi_ctx, repay_amount)?;

    let seeds = &[VAULT_AUTHORITY_SEED, &[market.vault_authority_bump]];
    let signer_seeds = &[&seeds[..]];

    if loaf_base_tokens > 0 {
        let cpi_accounts = Transfer {
            from: ctx.accounts.collateral_vault.to_account_info(),
            to: ctx.accounts.liquidator_loafcat_account.to_account_info(),
            authority: ctx.accounts.vault_authority.to_account_info(),
        };
        let token_program = ctx.accounts.token_program.to_account_info();
        let cpi_ctx =
            CpiContext::new_with_signer(token_program.clone(), cpi_accounts, signer_seeds);
        token::transfer(cpi_ctx, loaf_base_tokens)?;
    }

    if loaf_bonus_tokens > 0 {
        let reward_bonus_tokens = (loaf_bonus_tokens as u128)
            .checked_mul(4_000u128)
            .ok_or(ErrorCode::MathOverflow)?
            .checked_div(10_000u128)
            .ok_or(ErrorCode::MathOverflow)? as u64;
        let treasury_bonus_tokens = loaf_bonus_tokens
            .checked_sub(reward_bonus_tokens)
            .ok_or(ErrorCode::MathOverflow)?;

        if reward_bonus_tokens > 0 {
            require!(
                market.staking_pool == ctx.accounts.staking_pool.key(),
                ErrorCode::StakingPoolNotInitialized
            );
            ctx.accounts
                .staking_pool
                .distribute_rewards(reward_bonus_tokens)?;

            let cpi_accounts = Transfer {
                from: ctx.accounts.collateral_vault.to_account_info(),
                to: ctx.accounts.reward_vault.to_account_info(),
                authority: ctx.accounts.vault_authority.to_account_info(),
            };
            let token_program = ctx.accounts.token_program.to_account_info();
            let cpi_ctx =
                CpiContext::new_with_signer(token_program.clone(), cpi_accounts, signer_seeds);
            token::transfer(cpi_ctx, reward_bonus_tokens)?;
        }

        if treasury_bonus_tokens > 0 {
            let cpi_accounts = Transfer {
                from: ctx.accounts.collateral_vault.to_account_info(),
                to: ctx.accounts.fee_vault.to_account_info(),
                authority: ctx.accounts.vault_authority.to_account_info(),
            };
            let token_program = ctx.accounts.token_program.to_account_info();
            let cpi_ctx = CpiContext::new_with_signer(token_program, cpi_accounts, signer_seeds);
            token::transfer(cpi_ctx, treasury_bonus_tokens)?;
        }
    }

    let total_sol_to_seize = sol_base_lamports
        .checked_add(sol_bonus_lamports)
        .ok_or(ErrorCode::MathOverflow)?;
    if total_sol_to_seize > 0 {
        **ctx
            .accounts
            .sol_collateral_vault
            .to_account_info()
            .try_borrow_mut_lamports()? -= total_sol_to_seize;
    }
    if sol_base_lamports > 0 {
        **ctx
            .accounts
            .liquidator
            .to_account_info()
            .try_borrow_mut_lamports()? += sol_base_lamports;
    }
    if sol_bonus_lamports > 0 {
        **ctx
            .accounts
            .sol_fee_vault
            .to_account_info()
            .try_borrow_mut_lamports()? += sol_bonus_lamports;
    }

    // Update borrower state
    borrower_state.borrowed_amount = borrower_state
        .borrowed_amount
        .checked_sub(repay_amount)
        .ok_or(ErrorCode::MathOverflow)?;
    if loaf_tokens_to_seize > 0 {
        borrower_state.collateral_locked = borrower_state
            .collateral_locked
            .checked_sub(loaf_tokens_to_seize)
            .ok_or(ErrorCode::MathOverflow)?;
    }
    if sol_lamports_to_seize > 0 {
        borrower_state.sol_collateral_locked = borrower_state
            .sol_collateral_locked
            .checked_sub(sol_lamports_to_seize)
            .ok_or(ErrorCode::MathOverflow)?;
    }
    borrower_state.last_interest_update = clock.unix_timestamp;

    // Update market accounting
    market.total_borrowed = market
        .total_borrowed
        .checked_sub(repay_amount)
        .ok_or(ErrorCode::MathOverflow)?;
    market.total_protocol_earnings = market
        .total_protocol_earnings
        .checked_add(protocol_bonus_usdc)
        .ok_or(ErrorCode::MathOverflow)?;

    emit!(LiquidationUnifiedEvent {
        liquidator: ctx.accounts.liquidator.key(),
        borrower: ctx.accounts.borrower.key(),
        repay_amount,
        liquidation_bonus_usdc: bonus_value_usdc,
        protocol_fee_usdc: protocol_bonus_usdc,
        seized_loafcat: loaf_tokens_to_seize,
        seized_sol_lamports: sol_lamports_to_seize,
        borrower_health_ratio_bps,
        partial_liquidation,
    });

    Ok(())
}

#[derive(Accounts)]
pub struct Liquidate<'info> {
    #[account(
        mut,
        seeds = [LENDING_MARKET_SEED],
        bump = lending_market.bump
    )]
    pub lending_market: Account<'info, LendingMarket>,

    #[account(
        mut,
        seeds = [USER_STATE_SEED, borrower.key().as_ref()],
        bump = borrower_state.bump
    )]
    pub borrower_state: Account<'info, UserState>,

    #[account(
        mut,
        seeds = [USER_STATE_SEED, liquidator.key().as_ref()],
        bump = liquidator_state.bump
    )]
    pub liquidator_state: Account<'info, UserState>,

    /// CHECK: PDA vault authority
    #[account(
        seeds = [VAULT_AUTHORITY_SEED],
        bump = lending_market.vault_authority_bump
    )]
    pub vault_authority: UncheckedAccount<'info>,

    // USDC liquidity vault
    #[account(
        mut,
        address = lending_market.liquidity_vault
    )]
    pub liquidity_vault: Box<Account<'info, TokenAccount>>,

    // LOAFCAT collateral vault (SPL)
    #[account(
        mut,
        address = lending_market.collateral_vault
    )]
    pub collateral_vault: Box<Account<'info, TokenAccount>>,

    #[account(
        mut,
        address = lending_market.reward_vault
    )]
    pub reward_vault: Box<Account<'info, TokenAccount>>,

    #[account(
        mut,
        seeds = [STAKING_POOL_SEED, lending_market.key().as_ref()],
        bump = staking_pool.bump
    )]
    pub staking_pool: Box<Account<'info, StakingPool>>,

    #[account(
        mut,
        address = lending_market.fee_vault
    )]
    pub fee_vault: Box<Account<'info, TokenAccount>>,

    // SOL collateral vault (system account)
    /// CHECK: program-owned SOL collateral vault
    #[account(
        mut,
        address = lending_market.sol_collateral_vault
    )]
    pub sol_collateral_vault: UncheckedAccount<'info>,

    /// CHECK: program-owned SOL fee vault
    #[account(
        mut,
        address = lending_market.sol_fee_vault
    )]
    pub sol_fee_vault: UncheckedAccount<'info>,

    // Liquidator accounts
    #[account(mut)]
    pub liquidator_usdc_account: Box<Account<'info, TokenAccount>>,
    #[account(mut)]
    pub liquidator_loafcat_account: Box<Account<'info, TokenAccount>>,

    /// CHECK: Borrower account (validated via borrower_state)
    pub borrower: UncheckedAccount<'info>,

    #[account(mut)]
    pub liquidator: Signer<'info>,

    pub token_program: Program<'info, Token>,
}

#[event]
pub struct LiquidationUnifiedEvent {
    pub liquidator: Pubkey,
    pub borrower: Pubkey,
    pub repay_amount: u64,
    pub liquidation_bonus_usdc: u64,
    pub protocol_fee_usdc: u64,
    pub seized_loafcat: u64,
    pub seized_sol_lamports: u64,
    pub borrower_health_ratio_bps: u64,
    pub partial_liquidation: bool,
}
