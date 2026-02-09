use crate::{
    error::ErrorCode,
    state::{
        lending_market::{DepositAsset, LendingMarket, LENDING_MARKET_SEED, VAULT_AUTHORITY_SEED},
        user_state::{UserState, USER_STATE_SEED},
    },
};
use anchor_lang::prelude::*;
use anchor_lang::system_program;
use anchor_spl::token::{self, Token, TokenAccount, Transfer as SplTransfer};

pub fn handler(ctx: Context<Withdraw>, asset: DepositAsset, amount: u64) -> Result<()> {
    let market = &mut ctx.accounts.lending_market;
    let user_state = &mut ctx.accounts.user_state;
    let clock = Clock::get()?;

    require!(amount > 0, ErrorCode::InvalidAmount);
    if market.paused && asset != DepositAsset::Usdc {
        return err!(ErrorCode::MarketPaused);
    }

    // Accrue interest before modifying state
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

    // Determine balances per asset
    let (principal_balance, interest_balance, vault_amount) = match asset {
        DepositAsset::Usdc => (
            user_state.deposited_amount,
            user_state.usdc_accrued_interest,
            ctx.accounts
                .liquidity_vault
                .as_ref()
                .map(|vault| vault.amount)
                .unwrap_or_default(),
        ),
        DepositAsset::Sol => (
            user_state.sol_deposited_amount,
            user_state.sol_accrued_interest,
            ctx.accounts
                .sol_vault
                .as_ref()
                .map(|vault| vault.lamports())
                .unwrap_or_default(),
        ),
        DepositAsset::Loafcat => (
            user_state.loafcat_deposited_amount,
            user_state.loafcat_accrued_interest,
            ctx.accounts
                .loafcat_vault
                .as_ref()
                .map(|vault| vault.amount)
                .unwrap_or_default(),
        ),
    };

    let total_available = principal_balance
        .checked_add(interest_balance)
        .ok_or(ErrorCode::MathOverflow)?;
    require!(amount <= total_available, ErrorCode::InsufficientFunds);
    require!(amount <= vault_amount, ErrorCode::InsufficientLiquidity);

    let (interest_taken, principal_taken) = if amount <= interest_balance {
        (amount, 0)
    } else {
        (interest_balance, amount - interest_balance)
    };

    match asset {
        DepositAsset::Usdc => {
            let vault = ctx
                .accounts
                .liquidity_vault
                .as_ref()
                .ok_or(ErrorCode::MissingRequiredAccount)?;
            require_keys_eq!(
                vault.key(),
                market.liquidity_vault,
                ErrorCode::InvalidParameter
            );

            let user_account = ctx
                .accounts
                .user_usdc_account
                .as_ref()
                .ok_or(ErrorCode::MissingRequiredAccount)?;
            let token_program = ctx
                .accounts
                .token_program
                .as_ref()
                .ok_or(ErrorCode::MissingRequiredAccount)?;

            let seeds = &[VAULT_AUTHORITY_SEED, &[market.vault_authority_bump]];
            let signer_seeds = &[&seeds[..]];
            let cpi_accounts = SplTransfer {
                from: vault.to_account_info(),
                to: user_account.to_account_info(),
                authority: ctx.accounts.vault_authority.to_account_info(),
            };
            let cpi_ctx = CpiContext::new_with_signer(
                token_program.to_account_info(),
                cpi_accounts,
                signer_seeds,
            );
            token::transfer(cpi_ctx, amount)?;

            user_state.deposited_amount = user_state
                .deposited_amount
                .checked_sub(principal_taken)
                .ok_or(ErrorCode::MathOverflow)?;
            user_state.usdc_accrued_interest = user_state
                .usdc_accrued_interest
                .checked_sub(interest_taken)
                .ok_or(ErrorCode::MathOverflow)?;
            market.total_deposits = market
                .total_deposits
                .checked_sub(principal_taken)
                .ok_or(ErrorCode::MathOverflow)?;
            market.last_interest_update = clock.unix_timestamp;
        }
        DepositAsset::Sol => {
            let sol_vault = ctx
                .accounts
                .sol_vault
                .as_ref()
                .ok_or(ErrorCode::MissingRequiredAccount)?;
            require_keys_eq!(
                sol_vault.key(),
                market.sol_vault,
                ErrorCode::InvalidParameter
            );

            **sol_vault.try_borrow_mut_lamports()? = sol_vault
                .lamports()
                .checked_sub(amount)
                .ok_or(ErrorCode::InsufficientLiquidity)?;
            **ctx.accounts.user.try_borrow_mut_lamports()? = ctx
                .accounts
                .user
                .lamports()
                .checked_add(amount)
                .ok_or(ErrorCode::MathOverflow)?;

            user_state.sol_deposited_amount = user_state
                .sol_deposited_amount
                .checked_sub(principal_taken)
                .ok_or(ErrorCode::MathOverflow)?;
            user_state.sol_accrued_interest = user_state
                .sol_accrued_interest
                .checked_sub(interest_taken)
                .ok_or(ErrorCode::MathOverflow)?;
            market.total_sol_deposits = market
                .total_sol_deposits
                .checked_sub(principal_taken)
                .ok_or(ErrorCode::MathOverflow)?;
        }
        DepositAsset::Loafcat => {
            let vault = ctx
                .accounts
                .loafcat_vault
                .as_ref()
                .ok_or(ErrorCode::MissingRequiredAccount)?;
            require_keys_eq!(
                vault.key(),
                market.loafcat_vault,
                ErrorCode::InvalidParameter
            );

            let user_account = ctx
                .accounts
                .user_loafcat_account
                .as_ref()
                .ok_or(ErrorCode::MissingRequiredAccount)?;
            let token_program = ctx
                .accounts
                .token_program
                .as_ref()
                .ok_or(ErrorCode::MissingRequiredAccount)?;

            let seeds = &[VAULT_AUTHORITY_SEED, &[market.vault_authority_bump]];
            let signer_seeds = &[&seeds[..]];
            let cpi_accounts = SplTransfer {
                from: vault.to_account_info(),
                to: user_account.to_account_info(),
                authority: ctx.accounts.vault_authority.to_account_info(),
            };
            let cpi_ctx = CpiContext::new_with_signer(
                token_program.to_account_info(),
                cpi_accounts,
                signer_seeds,
            );
            token::transfer(cpi_ctx, amount)?;

            user_state.loafcat_deposited_amount = user_state
                .loafcat_deposited_amount
                .checked_sub(principal_taken)
                .ok_or(ErrorCode::MathOverflow)?;
            user_state.loafcat_accrued_interest = user_state
                .loafcat_accrued_interest
                .checked_sub(interest_taken)
                .ok_or(ErrorCode::MathOverflow)?;
            market.total_loafcat_deposits = market
                .total_loafcat_deposits
                .checked_sub(principal_taken)
                .ok_or(ErrorCode::MathOverflow)?;
        }
    }

    user_state.last_interest_update = clock.unix_timestamp;
    market.last_interest_update = clock.unix_timestamp;

    emit!(WithdrawEvent {
        user: ctx.accounts.user.key(),
        asset,
        amount,
        amount_from_principal: principal_taken,
        amount_from_interest: interest_taken,
    });

    Ok(())
}

#[derive(Accounts)]
pub struct Withdraw<'info> {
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

    /// CHECK: PDA signer for SPL vaults
    #[account(
        seeds = [VAULT_AUTHORITY_SEED],
        bump = lending_market.vault_authority_bump
    )]
    pub vault_authority: UncheckedAccount<'info>,

    #[account(mut)]
    pub user: Signer<'info>,

    #[account(mut)]
    pub liquidity_vault: Option<Account<'info, TokenAccount>>,

    #[account(mut)]
    pub loafcat_vault: Option<Account<'info, TokenAccount>>,

    #[account(mut)]
    pub user_usdc_account: Option<Account<'info, TokenAccount>>,

    #[account(mut)]
    pub user_loafcat_account: Option<Account<'info, TokenAccount>>,

    #[account(mut)]
    pub sol_vault: Option<UncheckedAccount<'info>>,

    pub token_program: Option<Program<'info, Token>>,
    pub system_program: Program<'info, System>,
}

#[event]
pub struct WithdrawEvent {
    pub user: Pubkey,
    pub asset: DepositAsset,
    pub amount: u64,
    pub amount_from_principal: u64,
    pub amount_from_interest: u64,
}
