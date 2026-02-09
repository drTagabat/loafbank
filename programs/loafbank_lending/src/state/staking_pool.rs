use anchor_lang::prelude::*;

use crate::error::ErrorCode;

pub const STAKING_POOL_SEED: &[u8] = b"staking_pool";
pub const STAKER_POSITION_SEED: &[u8] = b"staker_position";
pub const REWARD_SCALE: u128 = 1_000_000_000_000;
pub const SECONDS_PER_YEAR: i64 = 365 * 24 * 60 * 60;
pub const SECONDS_PER_WEEK: i64 = 7 * 24 * 60 * 60;
pub const SECONDS_PER_DAY: i64 = 24 * 60 * 60;
pub const MAX_REWARD_PHASES: usize = 3;

#[account]
pub struct StakingPool {
    pub authority: Pubkey,
    pub staking_vault: Pubkey,
    pub total_staked: u64,
    pub reward_per_token_scaled: u128,
    pub pending_rewards: u64,
    pub total_rewards_issued: u128,
    pub last_update_ts: i64,
    pub base_staking_apy_bps: u16,
    pub real_yield_apy_bps: u16,
    pub total_reward_weight: u128,
    pub launch_ts: i64,
    pub current_phase_index: u8,
    pub phase_count: u8,
    pub staking_paused: bool,
    pub tiers: [TierConfig; 6],
    pub phases: [RewardPhase; MAX_REWARD_PHASES],
    pub fee_split: FeeSplit,
    pub total_voting_power: u128,
    pub bump: u8,
}

impl StakingPool {
    pub const LEN: usize = 8  // discriminator
        + 32  // authority
        + 32  // staking_vault
        + 8   // total_staked
        + 16  // reward_per_token_scaled
        + 8   // pending_rewards
        + 16  // total_rewards_issued
        + 8   // last_update_ts
        + 2   // base_staking_apy_bps
        + 2   // real_yield_apy_bps
        + 16  // total_reward_weight
        + 8   // launch_ts
        + 1   // current_phase_index
        + 1   // phase_count
        + 1   // staking_paused
        + (TierConfig::LEN * 6)
        + (RewardPhase::LEN * MAX_REWARD_PHASES)
        + FeeSplit::LEN
        + 16  // total_voting_power
        + 1; // bump

    pub fn distribute_rewards(&mut self, amount: u64) -> Result<()> {
        if amount == 0 && self.pending_rewards == 0 {
            return Ok(());
        }

        let total_rewards = self
            .pending_rewards
            .checked_add(amount)
            .ok_or(ErrorCode::MathOverflow)?;

        if total_rewards == 0 {
            return Ok(());
        }

        if self.total_reward_weight == 0 {
            self.pending_rewards = total_rewards;
            return Ok(());
        }

        self.total_rewards_issued = self
            .total_rewards_issued
            .checked_add(total_rewards as u128)
            .ok_or(ErrorCode::MathOverflow)?;

        let increment = (total_rewards as u128)
            .checked_mul(REWARD_SCALE)
            .ok_or(ErrorCode::MathOverflow)?
            .checked_div(self.total_reward_weight)
            .ok_or(ErrorCode::MathOverflow)?;

        self.reward_per_token_scaled = self
            .reward_per_token_scaled
            .checked_add(increment)
            .ok_or(ErrorCode::MathOverflow)?;
        self.pending_rewards = 0;

        Ok(())
    }

    pub fn tier_for_amount(&self, amount: u64) -> usize {
        let mut selected = 0usize;
        for (i, tier) in self.tiers.iter().enumerate() {
            if amount >= tier.min_amount {
                selected = i;
            } else {
                break;
            }
        }
        selected
    }

    pub fn tier_config(&self, index: usize) -> TierConfig {
        self.tiers
            .get(index)
            .copied()
            .unwrap_or(self.tiers[self.tiers.len() - 1])
    }

    pub fn voting_power_for(&self, amount: u64, tier_index: usize) -> Result<u128> {
        let tier = self.tier_config(tier_index);
        let value = (amount as u128)
            .checked_mul(tier.voting_multiplier_bps as u128)
            .ok_or(ErrorCode::MathOverflow)?
            .checked_div(10_000u128)
            .ok_or(ErrorCode::MathOverflow)?;
        Ok(value)
    }

    pub fn reward_scale() -> u128 {
        REWARD_SCALE
    }

    pub fn phase_start_ts(&self, index: usize) -> i64 {
        let mut start = self.launch_ts;
        for (idx, phase) in self.phases.iter().enumerate() {
            if idx == index {
                return start;
            }
            start = start
                .checked_add(phase.duration_seconds)
                .unwrap_or(i64::MAX);
        }
        start
    }

    pub fn active_phase_bounds(&self, timestamp: i64) -> Option<(usize, i64, i64)> {
        if self.phase_count == 0 {
            return None;
        }

        let mut start = self.launch_ts;
        for (idx, phase) in self
            .phases
            .iter()
            .enumerate()
            .take(self.phase_count as usize)
        {
            let end = if phase.duration_seconds == 0 {
                i64::MAX
            } else {
                start.saturating_add(phase.duration_seconds)
            };

            if timestamp < end {
                return Some((idx, start, end));
            }

            start = end;
        }

        None
    }

    pub fn current_lockup(&self, now: i64) -> i64 {
        if let Some((index, _, _)) = self.active_phase_bounds(now) {
            return self
                .phases
                .get(index)
                .map(|phase| phase.lockup_seconds)
                .unwrap_or(0)
                .max(0);
        }
        0
    }

    pub fn update_global_rewards(&mut self, now: i64) -> Result<()> {
        if now <= self.last_update_ts {
            return Ok(());
        }

        if self.total_reward_weight == 0 {
            self.last_update_ts = now;
            return Ok(());
        }

        let mut cursor = self.last_update_ts;

        while cursor < now {
            let (phase_index, phase_start, phase_end) = match self.active_phase_bounds(cursor) {
                Some(bounds) => bounds,
                None => {
                    let elapsed = now.saturating_sub(cursor);
                    self.apply_real_yield_rewards(elapsed)?;
                    cursor = now;
                    break;
                }
            };

            let interval_end = now.min(phase_end);
            if interval_end <= cursor {
                break;
            }

            let elapsed_until_interval_end = interval_end.saturating_sub(phase_start);
            let total_target_until_end =
                self.phases[phase_index].target_distribution(elapsed_until_interval_end)?;

            let already_distributed = self.phases[phase_index].distributed as u128;
            if total_target_until_end <= already_distributed {
                cursor = interval_end;
                continue;
            }

            let additional = total_target_until_end
                .checked_sub(already_distributed)
                .ok_or(ErrorCode::MathOverflow)?;

            if additional > 0 {
                let additional_u64: u64 =
                    additional.try_into().map_err(|_| ErrorCode::MathOverflow)?;
                self.apply_phase_distribution(phase_index, additional_u64)?;
            }

            cursor = interval_end;

            if interval_end >= phase_end {
                self.current_phase_index = (phase_index + 1) as u8;
            }
        }

        self.last_update_ts = now;

        Ok(())
    }

    fn apply_real_yield_rewards(&mut self, elapsed_seconds: i64) -> Result<()> {
        if elapsed_seconds <= 0 || self.real_yield_apy_bps == 0 {
            return Ok(());
        }

        let elapsed = elapsed_seconds as u128;
        let rate_bps = self.real_yield_apy_bps as u128;

        let annualized = self
            .total_reward_weight
            .checked_mul(rate_bps)
            .ok_or(ErrorCode::MathOverflow)?
            .checked_div(10_000u128)
            .ok_or(ErrorCode::MathOverflow)?;

        let reward = annualized
            .checked_mul(elapsed)
            .ok_or(ErrorCode::MathOverflow)?
            .checked_div(SECONDS_PER_YEAR as u128)
            .ok_or(ErrorCode::MathOverflow)?;

        if reward == 0 {
            return Ok(());
        }

        let increment = reward
            .checked_mul(REWARD_SCALE)
            .ok_or(ErrorCode::MathOverflow)?
            .checked_div(self.total_reward_weight)
            .ok_or(ErrorCode::MathOverflow)?;

        self.reward_per_token_scaled = self
            .reward_per_token_scaled
            .checked_add(increment)
            .ok_or(ErrorCode::MathOverflow)?;

        self.total_rewards_issued = self
            .total_rewards_issued
            .checked_add(reward)
            .ok_or(ErrorCode::MathOverflow)?;

        Ok(())
    }

    fn apply_phase_distribution(&mut self, phase_index: usize, amount: u64) -> Result<()> {
        if amount == 0 {
            return Ok(());
        }

        let phase = self
            .phases
            .get_mut(phase_index)
            .ok_or(ErrorCode::InvalidParameter)?;

        if phase.distributed >= phase.allocation {
            return Ok(());
        }

        let remaining = phase.allocation.saturating_sub(phase.distributed);
        let applied = remaining.min(amount);

        phase.distributed = phase
            .distributed
            .checked_add(applied)
            .ok_or(ErrorCode::MathOverflow)?;

        let increment = (applied as u128)
            .checked_mul(REWARD_SCALE)
            .ok_or(ErrorCode::MathOverflow)?
            .checked_div(self.total_reward_weight)
            .ok_or(ErrorCode::MathOverflow)?;

        self.reward_per_token_scaled = self
            .reward_per_token_scaled
            .checked_add(increment)
            .ok_or(ErrorCode::MathOverflow)?;

        self.total_rewards_issued = self
            .total_rewards_issued
            .checked_add(applied as u128)
            .ok_or(ErrorCode::MathOverflow)?;

        if phase.distributed >= phase.allocation {
            self.current_phase_index = (phase_index + 1) as u8;
        }

        if amount > applied {
            self.pending_rewards = self
                .pending_rewards
                .checked_add(amount - applied)
                .ok_or(ErrorCode::MathOverflow)?;
        }

        Ok(())
    }
}

#[derive(Clone, Copy, AnchorSerialize, AnchorDeserialize, Default)]
pub struct TierConfig {
    pub min_amount: u64,
    pub max_amount: u64,
    pub lending_boost_bps: u16,
    pub voting_multiplier_bps: u16,
    pub reward_multiplier_bps: u16,
}

impl TierConfig {
    pub const LEN: usize = 8 + 8 + 2 + 2 + 2;
}

#[derive(Clone, Copy, AnchorSerialize, AnchorDeserialize, Default)]
pub struct RewardPhase {
    pub allocation: u64,
    pub distributed: u64,
    pub duration_seconds: i64,
    pub lockup_seconds: i64,
    pub apy_floor_bps: u16,
    pub apy_ceiling_bps: u16,
}

impl RewardPhase {
    pub const LEN: usize = 8 + 8 + 8 + 8 + 2 + 2;

    pub fn target_distribution(&self, elapsed_seconds: i64) -> Result<u128> {
        if self.duration_seconds == 0 {
            return Ok(self.allocation as u128);
        }

        let elapsed = elapsed_seconds.clamp(0, self.duration_seconds) as u128;
        let allocation = self.allocation as u128;
        let duration = self.duration_seconds as u128;

        let total = allocation
            .checked_mul(elapsed)
            .ok_or(ErrorCode::MathOverflow)?
            .checked_div(duration)
            .ok_or(ErrorCode::MathOverflow)?;

        Ok(total)
    }
}

#[derive(Clone, Copy, AnchorSerialize, AnchorDeserialize, Default)]
pub struct RewardPhaseInput {
    pub allocation: u64,
    pub duration_seconds: i64,
    pub lockup_seconds: i64,
    pub apy_floor_bps: u16,
    pub apy_ceiling_bps: u16,
}

impl From<RewardPhaseInput> for RewardPhase {
    fn from(value: RewardPhaseInput) -> Self {
        Self {
            allocation: value.allocation,
            distributed: 0,
            duration_seconds: value.duration_seconds,
            lockup_seconds: value.lockup_seconds,
            apy_floor_bps: value.apy_floor_bps,
            apy_ceiling_bps: value.apy_ceiling_bps,
        }
    }
}

#[derive(Clone, Copy, AnchorSerialize, AnchorDeserialize, Default)]
pub struct FeeSplit {
    pub staking_bps: u16,
    pub buyback_bps: u16,
    pub treasury_bps: u16,
}

impl FeeSplit {
    pub const LEN: usize = 2 + 2 + 2;

    pub fn default_split() -> Self {
        Self {
            staking_bps: 4_000,
            buyback_bps: 3_000,
            treasury_bps: 3_000,
        }
    }
}
