use anchor_lang::prelude::*;
use crate::state::lending_market::{LOAFCAT_DECIMALS, LOAFCAT_SCALE, SOL_SCALE, USDC_DECIMALS};

const RAYDIUM_V4_COIN_VAULT_OFFSET: usize = 336;
const RAYDIUM_V4_PC_VAULT_OFFSET: usize = 368;
const RAYDIUM_V4_COIN_MINT_OFFSET: usize = 400;
const RAYDIUM_V4_PC_MINT_OFFSET: usize = 432;
const RAYDIUM_V4_MIN_LAYOUT_LEN: usize = RAYDIUM_V4_PC_MINT_OFFSET + 32;

#[derive(Clone, Copy)]
pub struct RaydiumPoolLayout {
    pub coin_vault: Pubkey,
    pub pc_vault: Pubkey,
    pub coin_mint: Pubkey,
    pub pc_mint: Pubkey,
}

fn to_u128(value: u64) -> u128 {
    value as u128
}

fn read_pubkey(data: &[u8], offset: usize) -> Result<Pubkey> {
    let bytes: [u8; 32] = data
        .get(offset..offset + 32)
        .ok_or(crate::error::ErrorCode::InvalidParameter)?
        .try_into()
        .map_err(|_| crate::error::ErrorCode::InvalidParameter)?;
    Ok(Pubkey::new_from_array(bytes))
}

pub fn parse_raydium_v4_pool_layout(amm_data: &[u8]) -> Result<RaydiumPoolLayout> {
    require!(
        amm_data.len() >= RAYDIUM_V4_MIN_LAYOUT_LEN,
        crate::error::ErrorCode::InvalidParameter
    );

    Ok(RaydiumPoolLayout {
        coin_vault: read_pubkey(amm_data, RAYDIUM_V4_COIN_VAULT_OFFSET)?,
        pc_vault: read_pubkey(amm_data, RAYDIUM_V4_PC_VAULT_OFFSET)?,
        coin_mint: read_pubkey(amm_data, RAYDIUM_V4_COIN_MINT_OFFSET)?,
        pc_mint: read_pubkey(amm_data, RAYDIUM_V4_PC_MINT_OFFSET)?,
    })
}

/// Check if price data is too stale
pub fn validate_price_staleness(last_update: i64, max_staleness_seconds: u64) -> Result<()> {
    let current_time = Clock::get()?.unix_timestamp;
    let time_diff = (current_time - last_update).abs() as u64;

    require!(
        time_diff <= max_staleness_seconds,
        crate::error::ErrorCode::StalePriceError
    );

    Ok(())
}

/// Calculate LOAFCAT price in USDC using multi-hop: LOAFCAT/SOL → SOL/USDC
/// This is the recommended approach when no direct LOAFCAT/USDC pool exists
pub fn get_loafcat_price_multihop(
    loafcat_sol_coin_balance: u64, // LOAFCAT balance in LOAFCAT/SOL pool
    loafcat_sol_sol_balance: u64,  // SOL balance in LOAFCAT/SOL pool
    sol_usdc_sol_balance: u64,     // SOL balance in SOL/USDC pool
    sol_usdc_usdc_balance: u64,    // USDC balance in SOL/USDC pool
) -> Result<u64> {
    // Ensure we don't divide by zero
    require!(
        loafcat_sol_coin_balance > 0,
        crate::error::ErrorCode::InvalidPrice
    );
    require!(
        loafcat_sol_sol_balance > 0,
        crate::error::ErrorCode::InvalidPrice
    );
    require!(
        sol_usdc_sol_balance > 0,
        crate::error::ErrorCode::InvalidPrice
    );
    require!(
        sol_usdc_usdc_balance > 0,
        crate::error::ErrorCode::InvalidPrice
    );

    // Compute price directly: ((SOL in LOAFCAT pool) * (USDC in SOL/USDC pool) * 10^6)
    // divided by ((LOAFCAT in LOAFCAT pool) * (SOL in SOL/USDC pool))
    let scale_exponent = (LOAFCAT_DECIMALS as i32 - USDC_DECIMALS as i32 + 6) as u32;

    let numerator = to_u128(loafcat_sol_sol_balance)
        .checked_mul(to_u128(sol_usdc_usdc_balance))
        .ok_or(ProgramError::ArithmeticOverflow)?
        .checked_mul(10u128.pow(scale_exponent))
        .ok_or(ProgramError::ArithmeticOverflow)?;

    let denominator = to_u128(loafcat_sol_coin_balance)
        .checked_mul(to_u128(sol_usdc_sol_balance))
        .ok_or(ProgramError::ArithmeticOverflow)?;

    let loafcat_usdc_price_u128 = numerator
        .checked_div(denominator)
        .ok_or(ProgramError::ArithmeticOverflow)?;

    let loafcat_usdc_price: u64 = loafcat_usdc_price_u128
        .try_into()
        .map_err(|_| ProgramError::ArithmeticOverflow)?;

    Ok(loafcat_usdc_price)
}

/// Validate that multi-hop pricing makes sense by checking intermediate steps
pub fn validate_multihop_pricing(
    loafcat_sol_price: u64,
    sol_usdc_price: u64,
    final_price: u64,
    max_deviation_bps: u16,
) -> Result<()> {
    // Recalculate final price from intermediate steps
    let calculated_price = loafcat_sol_price
        .checked_mul(sol_usdc_price)
        .ok_or(ProgramError::ArithmeticOverflow)?
        .checked_div(SOL_SCALE) // Convert lamports to SOL units
        .ok_or(ProgramError::ArithmeticOverflow)?;

    // Allow bounded difference to account for integer rounding across both paths.
    if final_price > 0 {
        let diff = if calculated_price >= final_price {
            calculated_price
                .checked_sub(final_price)
                .ok_or(ProgramError::ArithmeticOverflow)?
        } else {
            final_price
                .checked_sub(calculated_price)
                .ok_or(ProgramError::ArithmeticOverflow)?
        };
        let deviation_bps = (diff as u128)
            .checked_mul(10_000u128)
            .ok_or(ProgramError::ArithmeticOverflow)?
            .checked_div(final_price as u128)
            .ok_or(ProgramError::ArithmeticOverflow)?;
        require!(
            deviation_bps <= max_deviation_bps as u128,
            crate::error::ErrorCode::PriceCalculationError
        );
    }

    // Validate individual step prices are reasonable
    // LOAFCAT/SOL: expect between 0.000001 SOL and 0.1 SOL per LOAFCAT
    require!(
        loafcat_sol_price >= 1 && loafcat_sol_price <= 100_000_000,
        crate::error::ErrorCode::InvalidPrice
    );

    // SOL/USDC: expect between $1 and $10000 per SOL (micro-USDC precision)
    require!(
        sol_usdc_price >= 1_000_000 && sol_usdc_price <= 10_000_000_000,
        crate::error::ErrorCode::InvalidPrice
    );

    Ok(())
}

/// Validate pool depth ratios to detect potential manipulation
pub fn validate_pool_depth_ratios(
    loafcat_sol_coin_balance: u64,
    loafcat_sol_sol_balance: u64,
    sol_usdc_sol_balance: u64,
    sol_usdc_usdc_balance: u64,
    loafcat_sol_price: u64,
    sol_usdc_price: u64,
) -> Result<()> {
    // Calculate pool values to ensure they're balanced
    let loafcat_pool_total_sol_value = loafcat_sol_sol_balance
        .checked_add(
            loafcat_sol_coin_balance
                .checked_mul(loafcat_sol_price)
                .ok_or(ProgramError::ArithmeticOverflow)?
                .checked_div(LOAFCAT_SCALE)
                .ok_or(ProgramError::ArithmeticOverflow)?,
        )
        .ok_or(ProgramError::ArithmeticOverflow)?;

    let sol_pool_total_usdc_value = sol_usdc_usdc_balance
        .checked_add(
            sol_usdc_sol_balance
                .checked_mul(sol_usdc_price)
                .ok_or(ProgramError::ArithmeticOverflow)?
                .checked_div(SOL_SCALE)
                .ok_or(ProgramError::ArithmeticOverflow)?,
        )
        .ok_or(ProgramError::ArithmeticOverflow)?;

    // Ensure pools have reasonable balance (neither side should be >95% of total value)
    let loafcat_side_percentage = loafcat_sol_coin_balance
        .checked_mul(loafcat_sol_price)
        .ok_or(ProgramError::ArithmeticOverflow)?
        .checked_div(LOAFCAT_SCALE)
        .ok_or(ProgramError::ArithmeticOverflow)?
        .checked_mul(10000)
        .ok_or(ProgramError::ArithmeticOverflow)?
        .checked_div(loafcat_pool_total_sol_value)
        .ok_or(ProgramError::ArithmeticOverflow)?;

    let sol_side_percentage = sol_usdc_sol_balance
        .checked_mul(sol_usdc_price)
        .ok_or(ProgramError::ArithmeticOverflow)?
        .checked_div(SOL_SCALE)
        .ok_or(ProgramError::ArithmeticOverflow)?
        .checked_mul(10000)
        .ok_or(ProgramError::ArithmeticOverflow)?
        .checked_div(sol_pool_total_usdc_value)
        .ok_or(ProgramError::ArithmeticOverflow)?;

    // Neither side should exceed 95% of pool value (9500 basis points)
    require!(
        loafcat_side_percentage <= 9500 && loafcat_side_percentage >= 500,
        crate::error::ErrorCode::ImbalancedPool
    );
    require!(
        sol_side_percentage <= 9500 && sol_side_percentage >= 500,
        crate::error::ErrorCode::ImbalancedPool
    );

    Ok(())
}
