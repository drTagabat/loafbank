use crate::oracle::raydium::*;
use crate::state::lending_market::{LOAFCAT_SCALE, SOL_SCALE};
use anchor_lang::prelude::*;

/// Price oracle with safety checks and fallback mechanisms for multi-hop pricing
pub struct PriceOracle;

impl PriceOracle {
    /// Get current LOAFCAT price with all safety validations using multi-hop
    pub fn get_validated_multihop_price(
        loafcat_sol_coin_balance: u64,
        loafcat_sol_sol_balance: u64,
        sol_usdc_sol_balance: u64,
        sol_usdc_usdc_balance: u64,
        last_known_good_price: u64,
        last_price_update: i64,
        max_price_deviation_bps: u16,
        max_staleness_seconds: u64,
        emergency_mode: bool,
        emergency_price: u64,
    ) -> Result<u64> {
        // If in emergency mode, use emergency price
        if emergency_mode {
            return Ok(emergency_price);
        }

        // Get current price from multi-hop calculation
        let current_price = get_loafcat_price_multihop(
            loafcat_sol_coin_balance,
            loafcat_sol_sol_balance,
            sol_usdc_sol_balance,
            sol_usdc_usdc_balance,
        )?;

        // Validate price deviation if we have a previous price
        // Check staleness of our own price data
        if last_price_update > 0 {
            validate_price_staleness(last_price_update, max_staleness_seconds)?;
        }

        // Additional multi-hop validation
        let loafcat_sol_price = loafcat_sol_sol_balance
            .checked_mul(LOAFCAT_SCALE)
            .ok_or(ProgramError::ArithmeticOverflow)?
            .checked_div(loafcat_sol_coin_balance)
            .ok_or(ProgramError::ArithmeticOverflow)?;

        let sol_usdc_price = sol_usdc_usdc_balance
            .checked_mul(SOL_SCALE)
            .ok_or(ProgramError::ArithmeticOverflow)?
            .checked_div(sol_usdc_sol_balance)
            .ok_or(ProgramError::ArithmeticOverflow)?;

        validate_multihop_pricing(
            loafcat_sol_price,
            sol_usdc_price,
            current_price,
            max_price_deviation_bps,
        )?;

        validate_pool_depth_ratios(
            loafcat_sol_coin_balance,
            loafcat_sol_sol_balance,
            sol_usdc_sol_balance,
            sol_usdc_usdc_balance,
            loafcat_sol_price,
            sol_usdc_price,
        )?;

        Ok(current_price)
    }

    /// Update market with new price data
    pub fn update_market_price(
        market: &mut crate::state::lending_market::LendingMarket,
        new_price: u64,
    ) -> Result<()> {
        let clock = Clock::get()?;

        market.last_known_good_price = new_price;
        market.last_price_update = clock.unix_timestamp;

        // If price looks good, disable emergency mode
        if market.emergency_mode && new_price > 0 {
            msg!("Price oracle recovered, disabling emergency mode");
            market.emergency_mode = false;
        }

        Ok(())
    }

    /// Activate emergency mode with fallback price
    pub fn activate_emergency_mode(
        market: &mut crate::state::lending_market::LendingMarket,
        emergency_price: u64,
    ) -> Result<()> {
        let clock = Clock::get()?;

        market.emergency_mode = true;
        market.emergency_price = emergency_price;
        market.emergency_activated_at = clock.unix_timestamp;

        // Also set last_known_good_price so borrowing functions can use it
        market.last_known_good_price = emergency_price;
        market.last_price_update = clock.unix_timestamp;

        msg!(
            "Emergency mode activated with price: {} micro-USDC",
            emergency_price
        );

        Ok(())
    }
}

/// Emergency price calculation based on recent historical data
pub fn calculate_emergency_price(last_known_good_price: u64) -> u64 {
    // Use 80% of last known good price as conservative emergency price
    // This protects against liquidations during oracle outages
    last_known_good_price.saturating_mul(80).saturating_div(100)
}
