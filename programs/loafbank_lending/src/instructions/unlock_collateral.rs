use crate::{
    error::ErrorCode,
    state::{
        lending_market::{
            CollateralAsset, LendingMarket, LOAFCAT_SCALE, SOL_SCALE, LENDING_MARKET_SEED,
            VAULT_AUTHORITY_SEED,
        },
        user_state::{UserState, USER_STATE_SEED},
    },
};
use anchor_lang::prelude::*;
use anchor_spl::token::{self, Token, TokenAccount, Transfer};

pub fn handler(ctx: Context<UnlockCollateral>, asset: CollateralAsset, amount: u64) -> Result<()> {
    let market = &mut ctx.accounts.lending_market;
    let user_state = &mut ctx.accounts.user_state;
    let clock = Clock::get()?;

    require!(amount > 0, ErrorCode::InvalidAmount);
    require!(!market.paused, ErrorCode::MarketPaused);

    // Accrue interest before evaluating collateral sufficiency
    let time_elapsed = clock.unix_timestamp - user_state.last_interest_update;
    if time_elapsed > 0 {
        if user_state.borrowed_amount > 0 {
            let borrow_interest =
                market.calculate_borrow_interest(user_state.borrowed_amount, time_elapsed)?;
            user_state.borrowed_amount = user_state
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

        user_state.update_all_accrued_interest(&*market, clock.unix_timestamp)?;
    }

    let current_debt = user_state.borrowed_amount as u128;

    match asset {
        CollateralAsset::Loafcat => {
            require!(
                user_state.collateral_locked >= amount,
                ErrorCode::InsufficientCollateral
            );

            let collateral_vault = ctx
                .accounts
                .collateral_vault
                .as_ref()
                .ok_or(ErrorCode::MissingRequiredAccount)?;
            require_keys_eq!(
                collateral_vault.key(),
                market.collateral_vault,
                ErrorCode::InvalidParameter
            );

            let user_loafcat_account = ctx
                .accounts
                .user_loafcat_account
                .as_ref()
                .ok_or(ErrorCode::MissingRequiredAccount)?;
            let token_program = ctx
                .accounts
                .token_program
                .as_ref()
                .ok_or(ErrorCode::MissingRequiredAccount)?;

            require_keys_eq!(
                ctx.accounts.vault_authority.key(),
                market.vault_authority,
                ErrorCode::Unauthorized
            );

            if current_debt > 0 {
                ensure_collateral_sufficiency(
                    market,
                    user_state
                        .collateral_locked
                        .checked_sub(amount)
                        .ok_or(ErrorCode::MathOverflow)?,
                    user_state.sol_collateral_locked,
                    current_debt,
                )?;
            }

            let seeds: &[&[u8]] = &[VAULT_AUTHORITY_SEED, &[market.vault_authority_bump]];
            let signer = &[seeds];
            let cpi_accounts = Transfer {
                from: collateral_vault.to_account_info(),
                to: user_loafcat_account.to_account_info(),
                authority: ctx.accounts.vault_authority.to_account_info(),
            };
            let cpi_ctx =
                CpiContext::new_with_signer(token_program.to_account_info(), cpi_accounts, signer);
            token::transfer(cpi_ctx, amount)?;

            user_state.collateral_locked = user_state
                .collateral_locked
                .checked_sub(amount)
                .ok_or(ErrorCode::MathOverflow)?;
        }
        CollateralAsset::Sol => {
            require!(
                user_state.sol_collateral_locked >= amount,
                ErrorCode::InsufficientCollateral
            );

            let sol_collateral_vault = ctx
                .accounts
                .sol_collateral_vault
                .as_ref()
                .ok_or(ErrorCode::MissingRequiredAccount)?;
            require_keys_eq!(
                sol_collateral_vault.key(),
                market.sol_collateral_vault,
                ErrorCode::InvalidParameter
            );

            if current_debt > 0 {
                ensure_collateral_sufficiency(
                    market,
                    user_state.collateral_locked,
                    user_state
                        .sol_collateral_locked
                        .checked_sub(amount)
                        .ok_or(ErrorCode::MathOverflow)?,
                    current_debt,
                )?;
            }

            **sol_collateral_vault
                .to_account_info()
                .try_borrow_mut_lamports()? -= amount;
            **ctx
                .accounts
                .user
                .to_account_info()
                .try_borrow_mut_lamports()? += amount;

            user_state.sol_collateral_locked = user_state
                .sol_collateral_locked
                .checked_sub(amount)
                .ok_or(ErrorCode::MathOverflow)?;
        }
    }

    user_state.last_interest_update = clock.unix_timestamp;

    emit!(UnlockCollateralEvent {
        user: ctx.accounts.user.key(),
        asset,
        amount,
        remaining_loafcat_collateral: user_state.collateral_locked,
        remaining_sol_collateral: user_state.sol_collateral_locked,
    });

    Ok(())
}

fn ensure_collateral_sufficiency(
    market: &LendingMarket,
    remaining_loafcat: u64,
    remaining_sol: u64,
    current_debt: u128,
) -> Result<()> {
    let loafcat_price = if market.emergency_mode {
        market.emergency_price
    } else if market.last_known_good_price > 0 {
        market.last_known_good_price
    } else {
        return Err(ErrorCode::InvalidPrice.into());
    };
    let sol_price = market.get_sol_price()?;

    let loaf_val = (remaining_loafcat as u128)
        .checked_mul(loafcat_price as u128)
        .ok_or(ErrorCode::MathOverflow)?
        .checked_div(LOAFCAT_SCALE as u128)
        .ok_or(ErrorCode::MathOverflow)?;
    let sol_val = (remaining_sol as u128)
        .checked_mul(sol_price as u128)
        .ok_or(ErrorCode::MathOverflow)?
        .checked_div(SOL_SCALE as u128)
        .ok_or(ErrorCode::MathOverflow)?;

    require!(
        market.loafcat_liquidation_threshold_bps > 0 && market.sol_liquidation_threshold_bps > 0,
        ErrorCode::InvalidParameter
    );

    let supported = loaf_val
        .checked_mul(10_000u128)
        .ok_or(ErrorCode::MathOverflow)?
        .checked_div(market.loafcat_liquidation_threshold_bps as u128)
        .ok_or(ErrorCode::MathOverflow)?
        .checked_add(
            sol_val
                .checked_mul(10_000u128)
                .ok_or(ErrorCode::MathOverflow)?
                .checked_div(market.sol_liquidation_threshold_bps as u128)
                .ok_or(ErrorCode::MathOverflow)?,
        )
        .ok_or(ErrorCode::MathOverflow)?;

    require!(supported >= current_debt, ErrorCode::InsufficientCollateral);
    Ok(())
}

#[derive(Accounts)]
pub struct UnlockCollateral<'info> {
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

    #[account(mut)]
    pub user: Signer<'info>,

    #[account(mut)]
    pub collateral_vault: Option<Account<'info, TokenAccount>>,

    #[account(mut)]
    pub user_loafcat_account: Option<Account<'info, TokenAccount>>,

    #[account(mut)]
    pub sol_collateral_vault: Option<UncheckedAccount<'info>>,

    /// CHECK: PDA signer for SPL vaults
    #[account(
        seeds = [VAULT_AUTHORITY_SEED],
        bump = lending_market.vault_authority_bump
    )]
    pub vault_authority: UncheckedAccount<'info>,

    pub token_program: Option<Program<'info, Token>>,
}

#[event]
pub struct UnlockCollateralEvent {
    pub user: Pubkey,
    pub asset: CollateralAsset,
    pub amount: u64,
    pub remaining_loafcat_collateral: u64,
    pub remaining_sol_collateral: u64,
}
