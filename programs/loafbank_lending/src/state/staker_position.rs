use anchor_lang::prelude::*;

use crate::{
    error::ErrorCode,
    state::staking_pool::{StakingPool, REWARD_SCALE},
};

#[account]
pub struct StakerPosition {
    pub owner: Pubkey,
    pub staked_amount: u64,
    pub pending_rewards: u64,
    pub reward_debt: u128,
    pub tier_index: u8,
    pub lending_boost_bps: u16,
    pub voting_power: u128,
    pub reward_multiplier_bps: u16,
    pub reward_weight: u128,
    pub last_reward_settlement_ts: i64,
    pub last_stake_ts: i64,
    pub last_admin_accrual_ts: i64,
    pub bump: u8,
}

impl StakerPosition {
    pub const LEN: usize = 8  // discriminator
        + 32  // owner
        + 8   // staked_amount
        + 8   // pending_rewards
        + 16  // reward_debt
        + 1   // tier_index
        + 2   // lending_boost_bps
        + 16  // voting_power
        + 2   // reward_multiplier_bps
        + 16  // reward_weight
        + 8   // last_reward_settlement_ts
        + 8   // last_stake_ts
        + 8   // last_admin_accrual_ts
        + 1; // bump

    pub fn settle_rewards(&mut self, pool: &StakingPool) -> Result<u64> {
        require!(
            self.reward_weight == 0 || pool.reward_per_token_scaled >= self.reward_debt,
            ErrorCode::MathOverflow
        );

        let delta = pool
            .reward_per_token_scaled
            .saturating_sub(self.reward_debt);

        if delta == 0 || self.reward_weight == 0 {
            self.reward_debt = pool.reward_per_token_scaled;
            self.last_reward_settlement_ts = pool.last_update_ts;
            return Ok(0);
        }

        let accrued = self
            .reward_weight
            .checked_mul(delta)
            .ok_or(ErrorCode::MathOverflow)?
            .checked_div(REWARD_SCALE)
            .ok_or(ErrorCode::MathOverflow)?;

        let accrued_u64: u64 = accrued.try_into().map_err(|_| ErrorCode::MathOverflow)?;

        if accrued_u64 > 0 {
            self.pending_rewards = self
                .pending_rewards
                .checked_add(accrued_u64)
                .ok_or(ErrorCode::MathOverflow)?;
        }

        self.reward_debt = pool.reward_per_token_scaled;
        self.last_reward_settlement_ts = pool.last_update_ts;

        Ok(accrued_u64)
    }

    pub fn sync_tier(&mut self, pool: &StakingPool) -> Result<()> {
        let index = pool.tier_for_amount(self.staked_amount);
        let tier = pool.tier_config(index);
        self.tier_index = index as u8;

        if self.staked_amount >= tier.min_amount {
            self.lending_boost_bps = tier.lending_boost_bps;
            self.voting_power = pool.voting_power_for(self.staked_amount, index)?;
            self.reward_multiplier_bps = tier.reward_multiplier_bps;
            self.reward_weight = (self.staked_amount as u128)
                .checked_mul(self.reward_multiplier_bps as u128)
                .ok_or(ErrorCode::MathOverflow)?
                .checked_div(10_000u128)
                .ok_or(ErrorCode::MathOverflow)?;
        } else {
            self.lending_boost_bps = 0;
            self.voting_power = 0;
            self.reward_multiplier_bps = 0;
            self.reward_weight = 0;
        }
        Ok(())
    }
}
