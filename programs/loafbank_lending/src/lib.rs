use anchor_lang::prelude::*;

declare_id!("53ipEAGTwFqznutD4MKmwhkszMZK6nFBSoTQeXw2iuJz");
mod error;
mod instructions;
mod oracle;
mod state;

pub use error::*;
pub use instructions::*;
pub use state::*;

#[program]
pub mod loafbank_lending {
    use super::*;

    pub fn initialize_market(ctx: Context<InitializeMarket>) -> Result<()> {
        instructions::initialize_market::handler(ctx)
    }

    pub fn initialize_user_state(ctx: Context<InitializeUserState>) -> Result<()> {
        instructions::initialize_user::handler(ctx)
    }

    pub fn deposit(ctx: Context<Deposit>, asset: DepositAsset, amount: u64) -> Result<()> {
        instructions::deposit::handler(ctx, asset, amount)
    }

    pub fn withdraw(ctx: Context<Withdraw>, asset: DepositAsset, amount: u64) -> Result<()> {
        instructions::withdraw::handler(ctx, asset, amount)
    }

    pub fn lock_loaf_collateral(ctx: Context<LockLoafCollateral>, amount: u64) -> Result<()> {
        instructions::lock_loaf_collateral::handler(ctx, amount)
    }

    pub fn lock_sol_collateral(ctx: Context<LockSolCollateral>, amount: u64) -> Result<()> {
        instructions::lock_sol_collateral::handler(ctx, amount)
    }

    pub fn unlock_collateral(
        ctx: Context<UnlockCollateral>,
        asset: CollateralAsset,
        amount: u64,
    ) -> Result<()> {
        instructions::unlock_collateral::handler(ctx, asset, amount)
    }

    pub fn borrow(ctx: Context<Borrow>, amount: u64) -> Result<()> {
        instructions::borrow::handler(ctx, amount)
    }

    pub fn repay(ctx: Context<Repay>, amount: u64) -> Result<()> {
        instructions::repay::handler(ctx, amount)
    }

    pub fn update_oracle(ctx: Context<UpdateOracle>) -> Result<()> {
        instructions::update_oracle::handler(ctx)
    }

    /// Liquidation that considers both LOAFCAT and SOL collateral.
    pub fn liquidate(
        ctx: Context<Liquidate>,
        max_repay_amount: u64,
        partial_liquidation: bool,
    ) -> Result<()> {
        instructions::liquidate::handler(ctx, max_repay_amount, partial_liquidation)
    }

    pub fn check_liquidation(ctx: Context<CheckLiquidation>) -> Result<()> {
        instructions::check_liquidation::handler(ctx)
    }

    pub fn set_emergency_mode(
        ctx: Context<SetEmergencyMode>,
        enable: bool,
        emergency_price: Option<u64>,
    ) -> Result<()> {
        instructions::set_emergency_mode::handler(ctx, enable, emergency_price)
    }

    pub fn update_all_accrued_interest(ctx: Context<UpdateAllAccruedInterest>) -> Result<()> {
        instructions::update_all_accrued_interest::handler(ctx)
    }

    /// Update LOAFCAT collateral ratios
    // pub fn update_loafcat_ratios(
    //     ctx: Context<UpdateRiskParameters>,
    //     collateral_ratio_bps: u16,
    //     liquidation_threshold_bps: u16,
    // ) -> Result<()> {
    //     instructions::update_risk_parameters::update_loafcat_ratios(
    //         ctx,
    //         collateral_ratio_bps,
    //         liquidation_threshold_bps,
    //     )
    // }

    // /// Update SOL collateral ratios
    // pub fn update_sol_ratios(
    //     ctx: Context<UpdateRiskParameters>,
    //     collateral_ratio_bps: u16,
    //     liquidation_threshold_bps: u16,
    // ) -> Result<()> {
    //     instructions::update_risk_parameters::update_sol_ratios(
    //         ctx,
    //         collateral_ratio_bps,
    //         liquidation_threshold_bps,
    //     )
    // }

    // /// Update liquidation parameters
    // pub fn update_liquidation_parameters(
    //     ctx: Context<UpdateRiskParameters>,
    //     liquidation_bonus_bps: u16,
    //     partial_liquidation_percentage_bps: u16,
    // ) -> Result<()> {
    //     instructions::update_risk_parameters::update_liquidation_parameters(
    //         ctx,
    //         liquidation_bonus_bps,
    //         partial_liquidation_percentage_bps,
    //     )
    // }

    /// Update borrowing APY rate
    pub fn update_borrowing_apy(ctx: Context<UpdateAPY>, new_apy_bps: u16) -> Result<()> {
        instructions::update_individual_apy::update_borrowing_apy(ctx, new_apy_bps)
    }

    /// Update all lending APY rates at once
    pub fn update_all_lending_apy(
        ctx: Context<UpdateAPY>,
        usdc_apy_bps: u16,
        sol_apy_bps: u16,
        loafcat_apy_bps: u16,
    ) -> Result<()> {
        instructions::update_individual_apy::update_all_lending_apy(
            ctx,
            usdc_apy_bps,
            sol_apy_bps,
            loafcat_apy_bps,
        )
    }

    /// Get current APY rates
    /// Admin: withdraw LOAFCAT fees from SPL fee vault
    pub fn withdraw_loafcat_fees(ctx: Context<WithdrawLoafcatFees>, amount: u64) -> Result<()> {
        instructions::admin_withdraw_fees::withdraw_loafcat_fees(ctx, amount)
    }

    /// Admin: withdraw SOL fees (lamports) from SOL fee vault
    pub fn withdraw_sol_fees(ctx: Context<WithdrawSolFees>, amount: u64) -> Result<()> {
        instructions::admin_withdraw_fees::withdraw_sol_fees(ctx, amount)
    }

    pub fn initialize_staking_pool(ctx: Context<InitializeStakingPool>) -> Result<()> {
        instructions::initialize_pool::handler(ctx)
    }

    pub fn stake_loafcat(ctx: Context<StakeLoafcat>, amount: u64) -> Result<()> {
        instructions::stake::handler(ctx, amount)
    }

    pub fn unstake_loafcat(ctx: Context<UnstakeLoafcat>, amount: u64) -> Result<()> {
        instructions::unstake::handler(ctx, amount)
    }

    pub fn claim_staking_rewards(ctx: Context<ClaimStakingRewards>) -> Result<()> {
        instructions::claim::handler(ctx)
    }

    pub fn accrue_staking_rewards(ctx: Context<AccrueStakingRewards>) -> Result<()> {
        instructions::accrue_rewards::handler(ctx)
    }

    pub fn compound_staking_rewards(ctx: Context<CompoundStakingRewards>) -> Result<()> {
        instructions::compound::handler(ctx)
    }

    pub fn update_staking_config(
        ctx: Context<UpdateStakingConfig>,
        base_staking_apy_bps: u16,
        real_yield_apy_bps: u16,
        tiers: [crate::state::staking_pool::TierConfig; 6],
        phases: [crate::state::staking_pool::RewardPhaseInput;
            crate::state::staking_pool::MAX_REWARD_PHASES],
        launch_ts: i64,
    ) -> Result<()> {
        instructions::update_config::handler(
            ctx,
            base_staking_apy_bps,
            real_yield_apy_bps,
            tiers,
            phases,
            launch_ts,
        )
    }

    pub fn set_staking_pause(ctx: Context<SetStakingPause>, paused: bool) -> Result<()> {
        instructions::set_pause::handler(ctx, paused)
    }

    pub fn initialize_governance(ctx: Context<InitializeGovernance>) -> Result<()> {
        instructions::initialize_governance::handler(ctx)
    }

    pub fn create_proposal(
        ctx: Context<CreateProposal>,
        title: String,
        description: String,
    ) -> Result<()> {
        instructions::create_proposal::handler(ctx, title, description)
    }

    pub fn cast_vote(ctx: Context<CastVote>, vote: VoteChoice) -> Result<()> {
        instructions::cast_vote::handler(ctx, vote)
    }

    pub fn finalize_proposal(ctx: Context<FinalizeProposal>) -> Result<()> {
        instructions::finalize_proposal::handler(ctx)
    }
}
