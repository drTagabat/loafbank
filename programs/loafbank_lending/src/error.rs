use anchor_lang::prelude::*;

#[error_code]
pub enum ErrorCode {
    #[msg("Amount must be greater than 0")]
    InvalidAmount,
    #[msg("Insufficient balance")]
    InsufficientBalance,
    #[msg("Math overflow")]
    MathOverflow,
    #[msg("Insufficient liquidity in vault")]
    InsufficientLiquidity,
    #[msg("Market is paused")]
    MarketPaused,
    #[msg("Emergency mode is active")]
    EmergencyMode,
    #[msg("Insufficient collateral")]
    InsufficientCollateral,
    #[msg("Nothing to repay")]
    NothingToRepay,
    #[msg("Invalid price from oracle")]
    InvalidPrice,
    #[msg("Price is too stale")]
    StalePriceError,
    #[msg("Price deviation too high")]
    PriceDeviationError,
    #[msg("Insufficient pool liquidity")]
    InsufficientPoolLiquidity,
    #[msg("Unauthorized access")]
    Unauthorized,
    #[msg("Invalid parameter")]
    InvalidParameter,
    #[msg("Insufficient funds for withdrawal")]
    InsufficientFunds,
    #[msg("Staking pool already initialized")]
    StakingPoolAlreadyInitialized,
    #[msg("Invalid staking vault")]
    InvalidStakingVault,
    #[msg("Insufficient stake to perform this action")]
    InsufficientStake,
    #[msg("Nothing to claim")]
    NothingToClaim,
    #[msg("Staking pool not initialized")]
    StakingPoolNotInitialized,
    #[msg("No rewards available to compound")]
    NothingToCompound,
    #[msg("Reward vault does not have sufficient balance for this operation")]
    InsufficientRewardVaultBalance,
    #[msg("Staking actions are currently paused")]
    StakingPaused,
    #[msg("Required account not provided for requested asset")]
    MissingRequiredAccount,
    #[msg("Rewards already accrued recently for this position")]
    RewardsRecentlyAccrued,
    #[msg("Price calculation error in multi-hop oracle")]
    PriceCalculationError,
    #[msg("Pool is imbalanced, potential manipulation detected")]
    ImbalancedPool,
    // Governance errors
    #[msg("Governance is not enabled")]
    GovernanceNotEnabled,
    #[msg("Insufficient stake to create proposal")]
    InsufficientStakeToPropose,
    #[msg("Insufficient tier to create proposal")]
    InsufficientTierToPropose,
    #[msg("Proposal is not active")]
    ProposalNotActive,
    #[msg("Already voted on this proposal")]
    AlreadyVoted,
    #[msg("Voting period has ended")]
    VotingPeriodEnded,
    #[msg("Voting period has not ended yet")]
    VotingPeriodNotEnded,
    #[msg("Quorum not reached")]
    QuorumNotReached,
    #[msg("Proposal did not pass")]
    ProposalNotPassed,
    #[msg("Invalid proposal status")]
    InvalidProposalStatus,
    #[msg("Proposal title too long")]
    ProposalTitleTooLong,
    #[msg("Proposal description too long")]
    ProposalDescriptionTooLong,
    #[msg("No voting power")]
    NoVotingPower,
    #[msg("Cannot vote: staked after proposal was created")]
    StakedAfterProposalCreated,
    #[msg("This instruction is disabled for audit safety")]
    InstructionDisabled,
}
