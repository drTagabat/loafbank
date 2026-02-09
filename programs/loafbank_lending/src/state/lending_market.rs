use anchor_lang::prelude::*;

use core::convert::TryFrom;

use crate::error::ErrorCode;

pub const LENDING_MARKET_SEED: &[u8] = b"lending_market_v3";
pub const VAULT_AUTHORITY_SEED: &[u8] = b"vault_authority";
pub const USDC_DECIMALS: u32 = 6;
pub const LOAFCAT_DECIMALS: u32 = 8;
pub const SOL_DECIMALS: u32 = 9;
pub const USDC_SCALE: u64 = 1_000_000;
pub const LOAFCAT_SCALE: u64 = 100_000_000;
pub const SOL_SCALE: u64 = 1_000_000_000;

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq)]
pub enum DepositAsset {
    Usdc,
    Sol,
    Loafcat,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq)]
pub enum CollateralAsset {
    Loafcat,
    Sol,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq)]
pub enum SolVaultKind {
    Deposit,
    Collateral,
    Fee,
}

/// Collateral type for risk calculation
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CollateralType {
    LOAFCAT, // High volatility meme token - conservative ratios
    SOL,     // Less volatile - more efficient ratios
    Mixed,   // Multiple collateral types - use most conservative
}

/// Token type for APY calculation
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TokenType {
    USDC,
    SOL,
    LOAFCAT,
}

impl TokenType {
    pub fn from_asset(asset: DepositAsset) -> Self {
        match asset {
            DepositAsset::Usdc => TokenType::USDC,
            DepositAsset::Sol => TokenType::SOL,
            DepositAsset::Loafcat => TokenType::LOAFCAT,
        }
    }
}

#[account]
pub struct LendingMarket {
    // === ADMIN & GOVERNANCE ===
    pub admin: Pubkey,
    pub vault_authority: Pubkey,
    pub vault_authority_bump: u8,

    // === VAULTS ===
    pub liquidity_vault: Pubkey,      // USDC vault holding deposits
    pub collateral_vault: Pubkey,     // LOAFCAT vault holding collateral
    pub sol_vault: Pubkey,            // SOL vault holding SOL deposits
    pub sol_collateral_vault: Pubkey, // SOL vault holding SOL collateral
    pub sol_fee_vault: Pubkey,        // SOL fee vault (lamports, program-owned)
    pub loafcat_vault: Pubkey, // LOAFCAT vault holding LOAFCAT deposits (separate from collateral)
    pub fee_vault: Pubkey,     // LOAFCAT vault for protocol fees (treasury 30%)
    pub reward_vault: Pubkey,  // LOAFCAT vault for user rewards (staking 40%)
    pub buyback_vault: Pubkey, // LOAFCAT vault reserved for buyback (30%)
    pub reserve_vault: Pubkey, // USDC vault for protocol reserves
    pub staking_pool: Pubkey,  // PDA account that manages staking state
    pub staking_pool_bump: u8,

    // === PRICE ORACLE (DEX-BASED) ===
    pub loafcat_usdc_pool: Pubkey, // Primary: Orca LOAFCAT/USDC pool
    pub backup_loafcat_sol_pool: Pubkey, // Backup: Raydium LOAFCAT/SOL pool
    pub sol_usdc_pool: Pubkey,     // SOL/USDC price pool for SOL collateral

    // === PRICE SAFETY ===
    pub max_price_staleness_seconds: u64, // 300 = 5 minutes max
    pub max_price_deviation_bps: u16,     // 1000 = 10% max change per update
    pub min_pool_liquidity: u64,          // Minimum liquidity to trust price
    pub last_known_good_price: u64,       // Previous LOAFCAT price for validation
    pub last_price_update: i64,           // When LOAFCAT price was last fetched
    pub last_known_good_sol_price: u64,   // Previous SOL price for validation
    pub last_sol_price_update: i64,       // When SOL price was last fetched

    // === EMERGENCY CONTROLS ===
    pub emergency_mode: bool,        // Admin can override pricing
    pub emergency_price: u64,        // Manual price during emergency
    pub emergency_activated_at: i64, // When emergency started
    pub paused: bool,                // Pause all operations

    // === INTEREST RATE MODEL ===
    pub usdc_lending_apy_bps: u16, // 450 = 4.5% APY for USDC deposits
    pub sol_lending_apy_bps: u16,  // 400 = 4.0% APY for SOL deposits
    pub loafcat_lending_apy_bps: u16, // 500 = 5.0% APY for LOAFCAT deposits
    pub borrowing_apy_bps: u16,    // 550 = 5.5% APY (what borrowers pay)

    // === RISK MANAGEMENT - BY COLLATERAL TYPE ===
    // LOAFCAT collateral ratios (conservative for meme token volatility)
    pub loafcat_collateral_ratio_bps: u16, // 5000 = 500% (borrow only 20%)
    pub loafcat_liquidation_threshold_bps: u16, // 4500 = 450% (liquidation at 22.2%)

    // SOL collateral ratios (less volatile, more efficient)
    pub sol_collateral_ratio_bps: u16, // 1700 = 170% (borrow ~58.8%)
    pub sol_liquidation_threshold_bps: u16, // 1500 = 150% (liquidation at 66.7%)

    pub liquidation_bonus_bps: u16, // 200 = 2% (protocol bonus)
    pub partial_liquidation_percentage_bps: u16, // 2500 = 25% (partial liquidation)

    // === CORE ACCOUNTING ===
    pub total_deposits: u64,         // Total USDC deposited by lenders
    pub total_borrowed: u64,         // Total USDC borrowed by users
    pub total_sol_deposits: u64,     // Total SOL deposited by lenders
    pub total_loafcat_deposits: u64, // Total LOAFCAT deposited by lenders

    // === INTEREST TRACKING ===
    pub last_interest_update: i64, // Timestamp of last interest accrual
    pub global_borrow_index: u64,  // Compound interest index (starts at 1_000_000_000)
    pub total_protocol_earnings: u64, // Total earnings for protocol

    // === METADATA ===
    pub bump: u8,
}

impl LendingMarket {
    pub const LEN: usize = 8 + // discriminator
        32 + // admin
        32 + // vault_authority  
        1 +  // vault_authority_bump
        32 + // liquidity_vault
        32 + // collateral_vault
        32 + // sol_vault
        32 + // sol_collateral_vault
        32 + // sol_fee_vault
        32 + // loafcat_vault
        32 + // fee_vault
        32 + // reward_vault
        32 + // buyback_vault
        32 + // reserve_vault
        32 + // staking_pool
        1 +  // staking_pool_bump
        32 + // loafcat_usdc_pool
        32 + // backup_loafcat_sol_pool
        32 + // sol_usdc_pool
        8 +  // max_price_staleness_seconds
        2 +  // max_price_deviation_bps
        8 +  // min_pool_liquidity
        8 +  // last_known_good_price
        8 +  // last_price_update
        8 +  // last_known_good_sol_price
        8 +  // last_sol_price_update
        1 +  // emergency_mode
        8 +  // emergency_price
        8 +  // emergency_activated_at
        1 +  // paused
        2 +  // usdc_lending_apy_bps
        2 +  // sol_lending_apy_bps  
        2 +  // loafcat_lending_apy_bps
        2 +  // borrowing_apy_bps
        2 +  // loafcat_collateral_ratio_bps
        2 +  // loafcat_liquidation_threshold_bps  
        2 +  // sol_collateral_ratio_bps
        2 +  // sol_liquidation_threshold_bps
        2 +  // liquidation_bonus_bps
        2 +  // partial_liquidation_percentage_bps
        8 +  // total_deposits
        8 +  // total_borrowed
        8 +  // total_sol_deposits
        8 +  // total_loafcat_deposits
        8 +  // last_interest_update
        8 +  // global_borrow_index
        8 +  // total_protocol_earnings
        1; // bump

    /// Calculate compound interest for specific token type
    pub fn calculate_compound_interest_for_token(
        &self,
        principal: u64,
        time_elapsed: i64,
        token_type: TokenType,
    ) -> Result<u64> {
        self.calculate_compound_interest_with_boost(principal, time_elapsed, token_type, 0)
    }

    pub fn calculate_compound_interest_with_boost(
        &self,
        principal: u64,
        time_elapsed: i64,
        token_type: TokenType,
        boost_bps: u16,
    ) -> Result<u64> {
        if time_elapsed <= 0 || principal == 0 {
            return Ok(0);
        }

        let base_rate = match token_type {
            TokenType::USDC => self.usdc_lending_apy_bps as u64,
            TokenType::SOL => self.sol_lending_apy_bps as u64,
            TokenType::LOAFCAT => self.loafcat_lending_apy_bps as u64,
        };

        let total_rate = base_rate + boost_bps as u64;
        let seconds_per_year = 365_u64 * 24 * 60 * 60;

        let principal_u128 = principal as u128;
        let total_rate_u128 = total_rate as u128;
        let time_elapsed_u128 = time_elapsed as u128;
        let denominator = 10_000u128
            .checked_mul(seconds_per_year as u128)
            .ok_or(ErrorCode::MathOverflow)?;

        let simple_interest_u128 = principal_u128
            .checked_mul(total_rate_u128)
            .ok_or(ErrorCode::MathOverflow)?
            .checked_mul(time_elapsed_u128)
            .ok_or(ErrorCode::MathOverflow)?
            .checked_div(denominator)
            .ok_or(ErrorCode::MathOverflow)?;

        let days_elapsed = time_elapsed / (24 * 60 * 60);
        if days_elapsed > 0 {
            let compound_bonus_u128 = simple_interest_u128
                .checked_mul(days_elapsed as u128)
                .ok_or(ErrorCode::MathOverflow)?
                .checked_div(10_000u128)
                .ok_or(ErrorCode::MathOverflow)?;

            let total_interest_u128 = simple_interest_u128
                .checked_add(compound_bonus_u128)
                .ok_or(ErrorCode::MathOverflow)?;

            Ok(u64::try_from(total_interest_u128).map_err(|_| ErrorCode::MathOverflow)?)
        } else {
            Ok(u64::try_from(simple_interest_u128).map_err(|_| ErrorCode::MathOverflow)?)
        }
    }

    /// Legacy function for backwards compatibility
    pub fn calculate_compound_interest(&self, principal: u64, time_elapsed: i64) -> Result<u64> {
        // Default to USDC for backwards compatibility
        self.calculate_compound_interest_with_boost(principal, time_elapsed, TokenType::USDC, 0)
    }

    pub fn calculate_borrow_interest(&self, principal: u64, time_elapsed: i64) -> Result<u64> {
        if time_elapsed <= 0 || principal == 0 {
            return Ok(0);
        }

        let seconds_per_year = 365_u64 * 24 * 60 * 60;
        let denominator = 10_000u128
            .checked_mul(seconds_per_year as u128)
            .ok_or(ErrorCode::MathOverflow)?;

        let interest_u128 = (principal as u128)
            .checked_mul(self.borrowing_apy_bps as u128)
            .ok_or(ErrorCode::MathOverflow)?
            .checked_mul(time_elapsed as u128)
            .ok_or(ErrorCode::MathOverflow)?
            .checked_div(denominator)
            .ok_or(ErrorCode::MathOverflow)?;

        Ok(u64::try_from(interest_u128).map_err(|_| ErrorCode::MathOverflow)?)
    }

    /// Get current SOL price with safety checks
    pub fn get_sol_price(&self) -> Result<u64> {
        // If in emergency mode, use emergency price for all assets
        if self.emergency_mode {
            // For now, return a hardcoded SOL emergency price (e.g., $100)
            // In production, this should be configurable per asset
            return Ok(100_000_000); // $100 with 6 decimals
        }

        // Use last known good SOL price if available
        if self.last_known_good_sol_price > 0 {
            // Check if price is not too stale
            let current_time = Clock::get()?.unix_timestamp;
            let time_diff = (current_time - self.last_sol_price_update).abs() as u64;

            if time_diff <= self.max_price_staleness_seconds {
                return Ok(self.last_known_good_sol_price);
            }
        }

        // If no good price available, fallback to emergency mode
        if self.last_known_good_sol_price > 0 {
            // Use 80% of last known price as emergency fallback
            Ok(self.last_known_good_sol_price * 80 / 100)
        } else {
            // Hardcoded fallback if no price history exists
            Ok(80_000_000) // $80 with 6 decimals
        }
    }

    /// Update SOL price data
    pub fn update_sol_price(&mut self, new_price: u64) -> Result<()> {
        let clock = Clock::get()?;

        // Validate price deviation if we have a previous price
        if self.last_known_good_sol_price > 0 {
            let deviation = if new_price > self.last_known_good_sol_price {
                ((new_price - self.last_known_good_sol_price) * 10_000)
                    / self.last_known_good_sol_price
            } else {
                ((self.last_known_good_sol_price - new_price) * 10_000)
                    / self.last_known_good_sol_price
            };

            require!(
                deviation <= self.max_price_deviation_bps as u64,
                crate::error::ErrorCode::PriceDeviationError
            );
        }

        self.last_known_good_sol_price = new_price;
        self.last_sol_price_update = clock.unix_timestamp;

        Ok(())
    }

    /// Calculate total collateral value from both LOAFCAT and SOL collateral
    pub fn calculate_total_collateral_value(
        &self,
        user_state: &crate::state::user_state::UserState,
    ) -> Result<u64> {
        let loafcat_price = if self.emergency_mode {
            self.emergency_price
        } else if self.last_known_good_price > 0 {
            self.last_known_good_price
        } else {
            return Err(crate::error::ErrorCode::InvalidPrice.into());
        };

        let sol_price = self.get_sol_price()?;

        // Calculate LOAFCAT collateral value (LOAFCAT has 8 decimals, price has 6)
        let loafcat_collateral_value = user_state
            .collateral_locked
            .checked_mul(loafcat_price)
            .ok_or(crate::error::ErrorCode::MathOverflow)?
            .checked_div(LOAFCAT_SCALE)
            .ok_or(crate::error::ErrorCode::MathOverflow)?;

        // Calculate SOL collateral value (SOL has 9 decimals, price has 6 decimals)
        let sol_collateral_value = user_state
            .sol_collateral_locked
            .checked_mul(sol_price)
            .ok_or(crate::error::ErrorCode::MathOverflow)?
            .checked_div(SOL_SCALE)
            .ok_or(crate::error::ErrorCode::MathOverflow)?;

        // Return total collateral value in USDC (6 decimals)
        loafcat_collateral_value
            .checked_add(sol_collateral_value)
            .ok_or(crate::error::ErrorCode::MathOverflow.into())
    }

    /// Determine collateral type based on user's collateral composition
    pub fn determine_collateral_type(
        sol_collateral: u64,
        loafcat_collateral: u64,
    ) -> CollateralType {
        if sol_collateral > 0 && loafcat_collateral > 0 {
            CollateralType::Mixed // Both types present - use conservative approach
        } else if sol_collateral > 0 {
            CollateralType::SOL // Only SOL collateral
        } else {
            CollateralType::LOAFCAT // Only LOAFCAT or no collateral
        }
    }

    /// Calculate required collateral based on collateral type
    pub fn calculate_required_collateral_by_type(
        &self,
        debt_amount: u64,
        collateral_type: CollateralType,
    ) -> Result<u64> {
        let ratio_bps = match collateral_type {
            CollateralType::LOAFCAT => self.loafcat_collateral_ratio_bps,
            CollateralType::SOL => self.sol_collateral_ratio_bps,
            CollateralType::Mixed => {
                // For mixed collateral, use most conservative (LOAFCAT) ratio
                self.loafcat_collateral_ratio_bps
            }
        };

        debt_amount
            .checked_mul(ratio_bps as u64)
            .ok_or(crate::error::ErrorCode::MathOverflow)?
            .checked_div(10_000)
            .ok_or(crate::error::ErrorCode::MathOverflow.into())
    }

    /// Calculate liquidation threshold based on collateral type
    pub fn calculate_liquidation_threshold_by_type(
        &self,
        debt_amount: u64,
        collateral_type: CollateralType,
    ) -> Result<u64> {
        let threshold_bps = match collateral_type {
            CollateralType::LOAFCAT => self.loafcat_liquidation_threshold_bps,
            CollateralType::SOL => self.sol_liquidation_threshold_bps,
            CollateralType::Mixed => {
                // For mixed collateral, use most conservative threshold
                self.loafcat_liquidation_threshold_bps
            }
        };

        debt_amount
            .checked_mul(threshold_bps as u64)
            .ok_or(crate::error::ErrorCode::MathOverflow)?
            .checked_div(10_000)
            .ok_or(crate::error::ErrorCode::MathOverflow.into())
    }
}
