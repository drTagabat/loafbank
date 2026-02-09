use crate::{
    error::ErrorCode,
    oracle::raydium::{
        get_loafcat_price_multihop, parse_raydium_v4_pool_layout, validate_multihop_pricing,
        validate_pool_depth_ratios,
    },
    state::lending_market::{
        LendingMarket, LOAFCAT_SCALE, SOL_SCALE, LENDING_MARKET_SEED,
    },
};
use anchor_lang::prelude::*;
use anchor_lang::solana_program::program_pack::Pack;
use anchor_spl::token::TokenAccount;
use anchor_spl::token::spl_token::state::Account as SplTokenAccount;

pub fn handler(ctx: Context<UpdateOracle>) -> Result<()> {
    let market = &mut ctx.accounts.lending_market;
    let clock = Clock::get()?;

    // First oracle update bootstraps pool addresses and is admin-gated.
    // Later updates must match configured pools exactly.
    if market.backup_loafcat_sol_pool == Pubkey::default() {
        require_keys_eq!(ctx.accounts.authority.key(), market.admin, ErrorCode::Unauthorized);
        market.backup_loafcat_sol_pool = ctx.accounts.loafcat_sol_amm_info.key();
    } else {
        require_keys_eq!(
            ctx.accounts.loafcat_sol_amm_info.key(),
            market.backup_loafcat_sol_pool,
            ErrorCode::InvalidParameter
        );
    }

    if market.sol_usdc_pool == Pubkey::default() {
        require_keys_eq!(ctx.accounts.authority.key(), market.admin, ErrorCode::Unauthorized);
        market.sol_usdc_pool = ctx.accounts.sol_usdc_amm_info.key();
    } else {
        require_keys_eq!(
            ctx.accounts.sol_usdc_amm_info.key(),
            market.sol_usdc_pool,
            ErrorCode::InvalidParameter
        );
    }

    let token_program_id = anchor_spl::token::spl_token::ID;
    require_keys_eq!(
        *ctx.accounts.loafcat_sol_coin_vault.owner,
        token_program_id,
        ErrorCode::InvalidParameter
    );
    require_keys_eq!(
        *ctx.accounts.loafcat_sol_sol_vault.owner,
        token_program_id,
        ErrorCode::InvalidParameter
    );
    require_keys_eq!(
        *ctx.accounts.sol_usdc_sol_vault.owner,
        token_program_id,
        ErrorCode::InvalidParameter
    );
    require_keys_eq!(
        *ctx.accounts.sol_usdc_usdc_vault.owner,
        token_program_id,
        ErrorCode::InvalidParameter
    );
    require_keys_eq!(
        *ctx.accounts.loafcat_sol_amm_info.owner,
        *ctx.accounts.sol_usdc_amm_info.owner,
        ErrorCode::InvalidParameter
    );

    let loafcat_pool_layout = {
        let amm_info = ctx.accounts.loafcat_sol_amm_info.to_account_info();
        let data = amm_info
            .try_borrow_data()
            .map_err(|_| ErrorCode::InvalidParameter)?;
        parse_raydium_v4_pool_layout(&data)?
    };
    let sol_usdc_pool_layout = {
        let amm_info = ctx.accounts.sol_usdc_amm_info.to_account_info();
        let data = amm_info
            .try_borrow_data()
            .map_err(|_| ErrorCode::InvalidParameter)?;
        parse_raydium_v4_pool_layout(&data)?
    };

    let (expected_loafcat_coin_mint, expected_loafcat_sol_mint) =
        if ctx.accounts.loafcat_sol_coin_vault.key() == loafcat_pool_layout.coin_vault
            && ctx.accounts.loafcat_sol_sol_vault.key() == loafcat_pool_layout.pc_vault
        {
            (loafcat_pool_layout.coin_mint, loafcat_pool_layout.pc_mint)
        } else if ctx.accounts.loafcat_sol_coin_vault.key() == loafcat_pool_layout.pc_vault
            && ctx.accounts.loafcat_sol_sol_vault.key() == loafcat_pool_layout.coin_vault
        {
            (loafcat_pool_layout.pc_mint, loafcat_pool_layout.coin_mint)
        } else {
            return err!(ErrorCode::InvalidParameter);
        };

    let (expected_sol_usdc_sol_mint, expected_sol_usdc_usdc_mint) =
        if ctx.accounts.sol_usdc_sol_vault.key() == sol_usdc_pool_layout.coin_vault
            && ctx.accounts.sol_usdc_usdc_vault.key() == sol_usdc_pool_layout.pc_vault
        {
            (sol_usdc_pool_layout.coin_mint, sol_usdc_pool_layout.pc_mint)
        } else if ctx.accounts.sol_usdc_sol_vault.key() == sol_usdc_pool_layout.pc_vault
            && ctx.accounts.sol_usdc_usdc_vault.key() == sol_usdc_pool_layout.coin_vault
        {
            (sol_usdc_pool_layout.pc_mint, sol_usdc_pool_layout.coin_mint)
        } else {
            return err!(ErrorCode::InvalidParameter);
        };

    // Get LOAFCAT/SOL pool balances
    let loafcat_coin_vault_info = ctx.accounts.loafcat_sol_coin_vault.to_account_info();
    let loafcat_sol_vault_info = ctx.accounts.loafcat_sol_sol_vault.to_account_info();

    let loafcat_coin_vault_state = SplTokenAccount::unpack(
        &loafcat_coin_vault_info
            .try_borrow_data()
            .map_err(|_| ErrorCode::InvalidParameter)?,
    )
    .map_err(|_| ErrorCode::InvalidParameter)?;
    let loafcat_sol_vault_state = SplTokenAccount::unpack(
        &loafcat_sol_vault_info
            .try_borrow_data()
            .map_err(|_| ErrorCode::InvalidParameter)?,
    )
    .map_err(|_| ErrorCode::InvalidParameter)?;

    // Get SOL/USDC pool balances
    let sol_usdc_sol_vault_info = ctx.accounts.sol_usdc_sol_vault.to_account_info();
    let sol_usdc_usdc_vault_info = ctx.accounts.sol_usdc_usdc_vault.to_account_info();

    let sol_usdc_sol_vault_state = SplTokenAccount::unpack(
        &sol_usdc_sol_vault_info
            .try_borrow_data()
            .map_err(|_| ErrorCode::InvalidParameter)?,
    )
    .map_err(|_| ErrorCode::InvalidParameter)?;
    let sol_usdc_usdc_vault_state = SplTokenAccount::unpack(
        &sol_usdc_usdc_vault_info
            .try_borrow_data()
            .map_err(|_| ErrorCode::InvalidParameter)?,
    )
    .map_err(|_| ErrorCode::InvalidParameter)?;

    // Extract balances
    let loafcat_coin_amount = loafcat_coin_vault_state.amount;
    let loafcat_sol_amount = loafcat_sol_vault_state.amount;
    let sol_usdc_sol_amount = sol_usdc_sol_vault_state.amount;
    let sol_usdc_usdc_amount = sol_usdc_usdc_vault_state.amount;
    require!(loafcat_coin_amount > 0, ErrorCode::InvalidPrice);
    require!(loafcat_sol_amount > 0, ErrorCode::InvalidPrice);
    require!(sol_usdc_sol_amount > 0, ErrorCode::InvalidPrice);
    require!(sol_usdc_usdc_amount > 0, ErrorCode::InvalidPrice);

    require!(
        loafcat_coin_vault_state.mint != loafcat_sol_vault_state.mint,
        ErrorCode::InvalidParameter
    );
    require!(
        sol_usdc_sol_vault_state.mint != sol_usdc_usdc_vault_state.mint,
        ErrorCode::InvalidParameter
    );
    require_keys_eq!(
        loafcat_sol_vault_state.mint,
        sol_usdc_sol_vault_state.mint,
        ErrorCode::InvalidParameter
    );
    require_keys_eq!(
        loafcat_coin_vault_state.mint,
        expected_loafcat_coin_mint,
        ErrorCode::InvalidParameter
    );
    require_keys_eq!(
        loafcat_sol_vault_state.mint,
        expected_loafcat_sol_mint,
        ErrorCode::InvalidParameter
    );
    require_keys_eq!(
        sol_usdc_sol_vault_state.mint,
        expected_sol_usdc_sol_mint,
        ErrorCode::InvalidParameter
    );
    require_keys_eq!(
        sol_usdc_usdc_vault_state.mint,
        expected_sol_usdc_usdc_mint,
        ErrorCode::InvalidParameter
    );
    require_keys_eq!(
        loafcat_coin_vault_state.mint,
        ctx.accounts.loafcat_vault.mint,
        ErrorCode::InvalidParameter
    );
    require_keys_eq!(
        sol_usdc_usdc_vault_state.mint,
        ctx.accounts.liquidity_vault.mint,
        ErrorCode::InvalidParameter
    );

    // Calculate SOL/USDC price first (will be used in multi-hop)
    let sol_usdc_price_u128 = (sol_usdc_usdc_amount as u128)
        .checked_mul(SOL_SCALE as u128)
        .ok_or(ErrorCode::MathOverflow)?
        .checked_div(sol_usdc_sol_amount as u128)
        .ok_or(ErrorCode::MathOverflow)?;
    let sol_usdc_price: u64 = sol_usdc_price_u128
        .try_into()
        .map_err(|_| ErrorCode::MathOverflow)?;

    // Calculate LOAFCAT price using multi-hop: LOAFCAT/SOL → SOL/USDC
    let current_price = get_loafcat_price_multihop(
        loafcat_coin_amount,
        loafcat_sol_amount,
        sol_usdc_sol_amount,
        sol_usdc_usdc_amount,
    )?;

    let loafcat_sol_price_u128 = (loafcat_sol_amount as u128)
        .checked_mul(LOAFCAT_SCALE as u128)
        .ok_or(ErrorCode::MathOverflow)?
        .checked_div(loafcat_coin_amount as u128)
        .ok_or(ErrorCode::MathOverflow)?;
    let loafcat_sol_price: u64 = loafcat_sol_price_u128
        .try_into()
        .map_err(|_| ErrorCode::MathOverflow)?;

    validate_multihop_pricing(
        loafcat_sol_price,
        sol_usdc_price,
        current_price,
        market.max_price_deviation_bps,
    )?;
    validate_pool_depth_ratios(
        loafcat_coin_amount,
        loafcat_sol_amount,
        sol_usdc_sol_amount,
        sol_usdc_usdc_amount,
        loafcat_sol_price,
        sol_usdc_price,
    )?;

    let loafcat_sol_liquidity = loafcat_coin_amount
        .checked_mul(current_price)
        .ok_or(ErrorCode::MathOverflow)?
        .checked_div(LOAFCAT_SCALE)
        .ok_or(ErrorCode::MathOverflow)?
        .checked_add(
            loafcat_sol_amount
                .checked_mul(sol_usdc_price)
                .ok_or(ErrorCode::MathOverflow)?
                .checked_div(SOL_SCALE)
                .ok_or(ErrorCode::MathOverflow)?,
        )
        .ok_or(ErrorCode::MathOverflow)?;
    let sol_usdc_liquidity = sol_usdc_usdc_amount
        .checked_add(
            sol_usdc_sol_amount
                .checked_mul(sol_usdc_price)
                .ok_or(ErrorCode::MathOverflow)?
                .checked_div(SOL_SCALE)
                .ok_or(ErrorCode::MathOverflow)?,
        )
        .ok_or(ErrorCode::MathOverflow)?;

    require!(
        loafcat_sol_liquidity >= market.min_pool_liquidity,
        ErrorCode::InsufficientPoolLiquidity
    );
    require!(
        sol_usdc_liquidity >= market.min_pool_liquidity,
        ErrorCode::InsufficientPoolLiquidity
    );

    if market.last_known_good_price > 0 {
        let deviation_bps = if current_price >= market.last_known_good_price {
            ((current_price as u128)
                .checked_sub(market.last_known_good_price as u128)
                .ok_or(ErrorCode::MathOverflow)?
                .checked_mul(10_000u128)
                .ok_or(ErrorCode::MathOverflow)?)
            .checked_div(market.last_known_good_price as u128)
            .ok_or(ErrorCode::MathOverflow)?
        } else {
            ((market.last_known_good_price as u128)
                .checked_sub(current_price as u128)
                .ok_or(ErrorCode::MathOverflow)?
                .checked_mul(10_000u128)
                .ok_or(ErrorCode::MathOverflow)?)
            .checked_div(market.last_known_good_price as u128)
            .ok_or(ErrorCode::MathOverflow)?
        };
        require!(
            deviation_bps <= market.max_price_deviation_bps as u128,
            ErrorCode::PriceDeviationError
        );
    }

    if market.last_known_good_sol_price > 0 {
        let deviation_bps = if sol_usdc_price >= market.last_known_good_sol_price {
            ((sol_usdc_price as u128)
                .checked_sub(market.last_known_good_sol_price as u128)
                .ok_or(ErrorCode::MathOverflow)?
                .checked_mul(10_000u128)
                .ok_or(ErrorCode::MathOverflow)?)
            .checked_div(market.last_known_good_sol_price as u128)
            .ok_or(ErrorCode::MathOverflow)?
        } else {
            ((market.last_known_good_sol_price as u128)
                .checked_sub(sol_usdc_price as u128)
                .ok_or(ErrorCode::MathOverflow)?
                .checked_mul(10_000u128)
                .ok_or(ErrorCode::MathOverflow)?)
            .checked_div(market.last_known_good_sol_price as u128)
            .ok_or(ErrorCode::MathOverflow)?
        };
        require!(
            deviation_bps <= market.max_price_deviation_bps as u128,
            ErrorCode::PriceDeviationError
        );
    }

    let old_price = market.last_known_good_price;
    let old_sol_price = market.last_known_good_sol_price;

    // Update both prices
    market.last_known_good_price = current_price;
    market.last_price_update = clock.unix_timestamp;
    market.last_known_good_sol_price = sol_usdc_price;
    market.last_sol_price_update = clock.unix_timestamp;

    emit!(PriceUpdateEvent {
        old_price,
        new_price: current_price,
        old_sol_price,
        new_sol_price: sol_usdc_price,
        timestamp: clock.unix_timestamp,
        loafcat_sol_coin_balance: loafcat_coin_amount,
        loafcat_sol_sol_balance: loafcat_sol_amount,
        sol_usdc_sol_balance: sol_usdc_sol_amount,
        sol_usdc_usdc_balance: sol_usdc_usdc_amount,
    });

    msg!(
        "Multi-hop oracle updated: LOAFCAT {} micro-USDC ({}→{}), SOL {} micro-USDC ({}→{}) (LOAFCAT/SOL: {}/{}, SOL/USDC: {}/{})",
        current_price, old_price, current_price,
        sol_usdc_price, old_sol_price, sol_usdc_price,
        loafcat_coin_amount, loafcat_sol_amount,
        sol_usdc_sol_amount, sol_usdc_usdc_amount
    );

    Ok(())
}

#[derive(Accounts)]
pub struct UpdateOracle<'info> {
    #[account(
        mut,
        seeds = [LENDING_MARKET_SEED],
        bump = lending_market.bump
    )]
    pub lending_market: Account<'info, LendingMarket>,

    /// CHECK: LOAFCAT/SOL pool AMM info
    pub loafcat_sol_amm_info: UncheckedAccount<'info>,

    /// CHECK: LOAFCAT token vault in LOAFCAT/SOL pool
    pub loafcat_sol_coin_vault: UncheckedAccount<'info>,

    /// CHECK: SOL token vault in LOAFCAT/SOL pool
    pub loafcat_sol_sol_vault: UncheckedAccount<'info>,

    /// CHECK: SOL/USDC pool AMM info
    pub sol_usdc_amm_info: UncheckedAccount<'info>,

    /// CHECK: SOL token vault in SOL/USDC pool
    pub sol_usdc_sol_vault: UncheckedAccount<'info>,

    /// CHECK: USDC token vault in SOL/USDC pool
    pub sol_usdc_usdc_vault: UncheckedAccount<'info>,

    #[account(address = lending_market.loafcat_vault)]
    pub loafcat_vault: Account<'info, TokenAccount>,

    #[account(address = lending_market.liquidity_vault)]
    pub liquidity_vault: Account<'info, TokenAccount>,

    /// Authority that can update oracle (could be admin or anyone for public updates)
    pub authority: Signer<'info>,
}

#[event]
pub struct PriceUpdateEvent {
    pub old_price: u64,     // Previous LOAFCAT price
    pub new_price: u64,     // New LOAFCAT price
    pub old_sol_price: u64, // Previous SOL price
    pub new_sol_price: u64, // New SOL price
    pub timestamp: i64,
    pub loafcat_sol_coin_balance: u64,
    pub loafcat_sol_sol_balance: u64,
    pub sol_usdc_sol_balance: u64,
    pub sol_usdc_usdc_balance: u64,
}
