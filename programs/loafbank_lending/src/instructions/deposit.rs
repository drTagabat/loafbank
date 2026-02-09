use crate::{
    error::ErrorCode,
    state::{
        lending_market::{DepositAsset, LendingMarket, LOAFCAT_SCALE, LENDING_MARKET_SEED},
        user_state::{UserState, USER_STATE_SEED},
    },
};
use anchor_lang::prelude::*;
use anchor_lang::system_program::{self, Transfer as SystemTransfer};
use anchor_spl::token::{self, Token, TokenAccount, Transfer as SplTransfer};

pub fn handler(ctx: Context<Deposit>, asset: DepositAsset, amount: u64) -> Result<()> {
    let market = &mut ctx.accounts.lending_market;
    let user_state = &mut ctx.accounts.user_state;
    let clock = Clock::get()?;

    require!(amount > 0, ErrorCode::InvalidAmount);
    if market.paused && asset != DepositAsset::Usdc {
        return err!(ErrorCode::MarketPaused);
    }

    // Update user's accrued interest before mutating balances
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

    let total_after = match asset {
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
            require_keys_eq!(
                user_account.owner,
                ctx.accounts.user.key(),
                ErrorCode::Unauthorized
            );

            let token_program = ctx
                .accounts
                .token_program
                .as_ref()
                .ok_or(ErrorCode::MissingRequiredAccount)?;

            let cpi_accounts = SplTransfer {
                from: user_account.to_account_info(),
                to: vault.to_account_info(),
                authority: ctx.accounts.user.to_account_info(),
            };
            let cpi_ctx = CpiContext::new(token_program.to_account_info(), cpi_accounts);
            token::transfer(cpi_ctx, amount)?;

            user_state.deposited_amount = user_state
                .deposited_amount
                .checked_add(amount)
                .ok_or(ErrorCode::MathOverflow)?;
            market.total_deposits = market
                .total_deposits
                .checked_add(amount)
                .ok_or(ErrorCode::MathOverflow)?;
            market.last_interest_update = clock.unix_timestamp;

            user_state.deposited_amount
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

            let cpi_accounts = SystemTransfer {
                from: ctx.accounts.user.to_account_info(),
                to: sol_vault.to_account_info(),
            };
            let cpi_ctx =
                CpiContext::new(ctx.accounts.system_program.to_account_info(), cpi_accounts);
            system_program::transfer(cpi_ctx, amount)?;

            user_state.sol_deposited_amount = user_state
                .sol_deposited_amount
                .checked_add(amount)
                .ok_or(ErrorCode::MathOverflow)?;
            market.total_sol_deposits = market
                .total_sol_deposits
                .checked_add(amount)
                .ok_or(ErrorCode::MathOverflow)?;

            msg!("SOL deposit: {} lamports", amount);

            user_state.sol_deposited_amount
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
            require_keys_eq!(
                user_account.owner,
                ctx.accounts.user.key(),
                ErrorCode::Unauthorized
            );

            let token_program = ctx
                .accounts
                .token_program
                .as_ref()
                .ok_or(ErrorCode::MissingRequiredAccount)?;

            let cpi_accounts = SplTransfer {
                from: user_account.to_account_info(),
                to: vault.to_account_info(),
                authority: ctx.accounts.user.to_account_info(),
            };
            let cpi_ctx = CpiContext::new(token_program.to_account_info(), cpi_accounts);
            token::transfer(cpi_ctx, amount)?;

            user_state.loafcat_deposited_amount = user_state
                .loafcat_deposited_amount
                .checked_add(amount)
                .ok_or(ErrorCode::MathOverflow)?;
            market.total_loafcat_deposits = market
                .total_loafcat_deposits
                .checked_add(amount)
                .ok_or(ErrorCode::MathOverflow)?;

            msg!("LOAFCAT deposit: {} tokens", amount / LOAFCAT_SCALE);

            user_state.loafcat_deposited_amount
        }
    };

    user_state.last_interest_update = clock.unix_timestamp;

    emit!(DepositEvent {
        user: ctx.accounts.user.key(),
        asset,
        amount,
        total_deposited: total_after,
    });

    Ok(())
}

#[derive(Accounts)]
pub struct Deposit<'info> {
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
pub struct DepositEvent {
    pub user: Pubkey,
    pub asset: DepositAsset,
    pub amount: u64,
    pub total_deposited: u64,
}
