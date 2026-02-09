use anchor_lang::prelude::*;

use crate::{
    error::ErrorCode,
    state::{
        governance::{GovernanceConfig, Proposal, ProposalStatus, GOVERNANCE_CONFIG_SEED, PROPOSAL_SEED},
        lending_market::{LendingMarket, LENDING_MARKET_SEED},
        staker_position::StakerPosition,
        staking_pool::{StakingPool, STAKER_POSITION_SEED, STAKING_POOL_SEED},
    },
};

pub fn handler(
    ctx: Context<CreateProposal>,
    title: String,
    description: String,
) -> Result<()> {
    let governance = &mut ctx.accounts.governance_config;
    let staking_pool = &ctx.accounts.staking_pool;
    let proposal = &mut ctx.accounts.proposal;
    let clock = Clock::get()?;

    require!(governance.enabled, ErrorCode::GovernanceNotEnabled);
    require!(title.len() <= 64, ErrorCode::ProposalTitleTooLong);
    require!(description.len() <= 200, ErrorCode::ProposalDescriptionTooLong);

    // Check if proposer is admin or meets requirements
    let is_admin = ctx.accounts.proposer.key() == governance.authority;

    require!(is_admin, ErrorCode::Unauthorized);

    // Initialize proposal
    let proposal_id = governance.proposal_count;
    governance.proposal_count = governance.proposal_count.checked_add(1).ok_or(ErrorCode::MathOverflow)?;

    proposal.proposal_id = proposal_id;
    proposal.creator = ctx.accounts.proposer.key();

    // Store title and description
    let mut title_bytes = [0u8; 64];
    let title_len = title.len().min(64);
    title_bytes[..title_len].copy_from_slice(&title.as_bytes()[..title_len]);
    proposal.title = title_bytes;

    let mut desc_bytes = [0u8; 200];
    let desc_len = description.len().min(200);
    desc_bytes[..desc_len].copy_from_slice(&description.as_bytes()[..desc_len]);
    proposal.description = desc_bytes;

    proposal.status = ProposalStatus::Active;
    proposal.start_ts = clock.unix_timestamp;
    proposal.end_ts = clock.unix_timestamp
        .checked_add(governance.voting_duration_seconds)
        .ok_or(ErrorCode::MathOverflow)?;
    proposal.yes_votes = 0;
    proposal.no_votes = 0;
    proposal.total_voting_power_snapshot = staking_pool.total_voting_power;
    proposal.voter_count = 0;
    proposal.bump = ctx.bumps.proposal;

    msg!("Proposal created: #{}", proposal_id);
    msg!("Title: {}", title);
    msg!("Creator: {}", ctx.accounts.proposer.key());
    msg!("Voting ends: {}", proposal.end_ts);
    msg!("Total voting power snapshot: {}", proposal.total_voting_power_snapshot);

    Ok(())
}

#[derive(Accounts)]
#[instruction(title: String, description: String)]
pub struct CreateProposal<'info> {
    #[account(
        seeds = [LENDING_MARKET_SEED],
        bump = lending_market.bump,
    )]
    pub lending_market: Account<'info, LendingMarket>,

    #[account(
        mut,
        seeds = [GOVERNANCE_CONFIG_SEED, lending_market.key().as_ref()],
        bump = governance_config.bump,
    )]
    pub governance_config: Account<'info, GovernanceConfig>,

    #[account(
        seeds = [STAKING_POOL_SEED, lending_market.key().as_ref()],
        bump = staking_pool.bump,
    )]
    pub staking_pool: Account<'info, StakingPool>,

    /// CHECK: Optional - required only if proposer is not admin
    #[account(
        seeds = [STAKER_POSITION_SEED, proposer.key().as_ref()],
        bump,
    )]
    pub staker_position: Option<Account<'info, StakerPosition>>,

    #[account(
        init,
        payer = proposer,
        seeds = [PROPOSAL_SEED, governance_config.key().as_ref(), &governance_config.proposal_count.to_le_bytes()],
        bump,
        space = Proposal::LEN
    )]
    pub proposal: Account<'info, Proposal>,

    #[account(mut)]
    pub proposer: Signer<'info>,

    pub system_program: Program<'info, System>,
}
