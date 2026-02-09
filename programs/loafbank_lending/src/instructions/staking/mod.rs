pub mod accrue_rewards;
pub mod claim;
pub mod compound;
pub mod initialize_pool;
pub mod set_pause;
pub mod stake;
pub mod unstake;
pub mod update_config;

use anchor_lang::prelude::*;
use crate::{
    error::ErrorCode,
    state::{staker_position::StakerPosition, staking_pool::StakingPool},
};

pub fn settle_position_rewards(
    pool: &mut StakingPool,
    position: &mut StakerPosition,
    now: i64,
) -> Result<u64> {
    pool.update_global_rewards(now)?;
    let reward = position.settle_rewards(pool)?;
    require!(
        position.reward_debt == pool.reward_per_token_scaled,
        ErrorCode::MathOverflow
    );
    Ok(reward)
}

pub use accrue_rewards::*;
pub use claim::*;
pub use compound::*;
pub use initialize_pool::*;
pub use set_pause::*;
pub use stake::*;
pub use unstake::*;
pub use update_config::*;
