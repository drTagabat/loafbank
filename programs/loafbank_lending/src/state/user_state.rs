use anchor_lang::prelude::*;

pub const USER_STATE_SEED: &[u8] = b"user_state";

#[account]
pub struct UserState {
    pub owner: Pubkey,
    pub deposited_amount: u64, // USDC deposited
    pub borrowed_amount: u64,
    pub collateral_locked: u64,     // LOAFCAT collateral locked
    pub sol_collateral_locked: u64, // SOL collateral locked
    pub loafcat_fee_paid: u64,
    pub sol_fee_paid: u64,
    pub last_interest_update: i64,  // For calculating accrued interest
    pub usdc_accrued_interest: u64, // Earned interest on USDC deposits
    pub sol_accrued_interest: u64,  // Earned interest on SOL deposits
    pub loafcat_accrued_interest: u64, // Earned interest on LOAFCAT deposits
    pub sol_deposited_amount: u64,  // SOL deposited
    pub loafcat_deposited_amount: u64, // LOAFCAT deposited (separate from collateral)
    pub bump: u8,
    pub staking_boost_bps: u16, // Tier-based boost applied to deposit APYs
}

impl UserState {
    pub const LEN: usize = 8 + // discriminator
        32 + // owner
        8 +  // deposited_amount
        8 +  // borrowed_amount
        8 +  // collateral_locked
        8 +  // sol_collateral_locked
        8 +  // loafcat_fee_paid
        8 +  // sol_fee_paid
        8 +  // last_interest_update
        8 +  // usdc_accrued_interest
        8 +  // sol_accrued_interest
        8 +  // loafcat_accrued_interest
        8 +  // sol_deposited_amount
        8 +  // loafcat_deposited_amount
        1 +  // bump
        2; // staking_boost_bps

    /// Update accrued interest for all deposit types (USDC, SOL, LOAFCAT)
    pub fn update_all_accrued_interest(
        &mut self,
        market: &crate::state::lending_market::LendingMarket,
        current_timestamp: i64,
    ) -> Result<()> {
        let time_elapsed = current_timestamp - self.last_interest_update;

        if time_elapsed > 0 {
            // Update USDC interest
            if self.deposited_amount > 0 {
                let interest = market.calculate_compound_interest_with_boost(
                    self.deposited_amount,
                    time_elapsed,
                    crate::state::lending_market::TokenType::USDC,
                    self.staking_boost_bps,
                )?;
                self.usdc_accrued_interest += interest;
            }

            // Update SOL interest
            if self.sol_deposited_amount > 0 {
                let sol_interest = market.calculate_compound_interest_with_boost(
                    self.sol_deposited_amount,
                    time_elapsed,
                    crate::state::lending_market::TokenType::SOL,
                    self.staking_boost_bps,
                )?;
                self.sol_accrued_interest += sol_interest;
            }

            // Update LOAFCAT interest
            if self.loafcat_deposited_amount > 0 {
                let loafcat_interest = market.calculate_compound_interest_with_boost(
                    self.loafcat_deposited_amount,
                    time_elapsed,
                    crate::state::lending_market::TokenType::LOAFCAT,
                    self.staking_boost_bps,
                )?;
                self.loafcat_accrued_interest += loafcat_interest;
            }
        }

        Ok(())
    }
}
