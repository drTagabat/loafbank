use anchor_lang::prelude::*;

use crate::{
    error::ErrorCode,
    state::{
        governance::{
            GovernanceConfig, Proposal, ProposalStatus, VoteChoice, VoteRecord,
            GOVERNANCE_CONFIG_SEED, PROPOSAL_SEED, VOTE_RECORD_SEED,
        },
        lending_market::{LendingMarket, LENDING_MARKET_SEED},
        staker_position::StakerPosition,
        staking_pool::STAKER_POSITION_SEED,
    },
};

pub fn handler(ctx: Context<CastVote>, vote_choice: VoteChoice) -> Result<()> {
    let governance = &ctx.accounts.governance_config;
    let proposal = &mut ctx.accounts.proposal;
    let staker = &ctx.accounts.staker_position;
    let vote_record = &mut ctx.accounts.vote_record;
    let clock = Clock::get()?;

    // Validate governance and proposal status
    require!(governance.enabled, ErrorCode::GovernanceNotEnabled);
    require!(
        proposal.status == ProposalStatus::Active,
        ErrorCode::ProposalNotActive
    );
    require!(proposal.is_active(clock.unix_timestamp), ErrorCode::VotingPeriodEnded);

    // Validate voter has voting power
    require!(staker.voting_power > 0, ErrorCode::NoVotingPower);

    // Snapshot check: voter must have staked before proposal creation
    require!(
        staker.last_stake_ts <= proposal.start_ts,
        ErrorCode::StakedAfterProposalCreated
    );

    // Calculate voting power with whale cap
    let raw_voting_power = staker.voting_power;
    let max_allowed = (proposal.total_voting_power_snapshot as u128)
        .saturating_mul(governance.whale_cap_bps as u128)
        .saturating_div(10_000);
    let capped_voting_power = raw_voting_power.min(max_allowed);

    // Apply vote
    match vote_choice {
        VoteChoice::Yes => {
            proposal.yes_votes = proposal
                .yes_votes
                .checked_add(capped_voting_power)
                .ok_or(ErrorCode::MathOverflow)?;
        }
        VoteChoice::No => {
            proposal.no_votes = proposal
                .no_votes
                .checked_add(capped_voting_power)
                .ok_or(ErrorCode::MathOverflow)?;
        }
    }

    proposal.voter_count = proposal.voter_count.checked_add(1).ok_or(ErrorCode::MathOverflow)?;

    // Record the vote
    vote_record.proposal = proposal.key();
    vote_record.voter = ctx.accounts.voter.key();
    vote_record.voting_power_used = capped_voting_power;
    vote_record.vote = vote_choice;
    vote_record.voted_at = clock.unix_timestamp;
    vote_record.bump = ctx.bumps.vote_record;

    msg!("Vote cast on proposal #{}", proposal.proposal_id);
    msg!("Voter: {}", ctx.accounts.voter.key());
    msg!("Vote: {}", vote_choice.as_str());
    msg!("Voting power used: {} (raw: {})", capped_voting_power, raw_voting_power);
    if capped_voting_power < raw_voting_power {
        msg!("Whale cap applied: {} -> {}", raw_voting_power, capped_voting_power);
    }
    msg!("Current tally - YES: {}, NO: {}", proposal.yes_votes, proposal.no_votes);

    Ok(())
}

#[derive(Accounts)]
pub struct CastVote<'info> {
    #[account(
        seeds = [LENDING_MARKET_SEED],
        bump = lending_market.bump,
    )]
    pub lending_market: Account<'info, LendingMarket>,

    #[account(
        seeds = [GOVERNANCE_CONFIG_SEED, lending_market.key().as_ref()],
        bump = governance_config.bump,
    )]
    pub governance_config: Account<'info, GovernanceConfig>,

    #[account(
        mut,
        seeds = [PROPOSAL_SEED, governance_config.key().as_ref(), &proposal.proposal_id.to_le_bytes()],
        bump = proposal.bump,
    )]
    pub proposal: Account<'info, Proposal>,

    #[account(
        seeds = [STAKER_POSITION_SEED, voter.key().as_ref()],
        bump = staker_position.bump,
    )]
    pub staker_position: Account<'info, StakerPosition>,

    #[account(
        init,
        payer = voter,
        seeds = [VOTE_RECORD_SEED, proposal.key().as_ref(), voter.key().as_ref()],
        bump,
        space = VoteRecord::LEN
    )]
    pub vote_record: Account<'info, VoteRecord>,

    #[account(mut)]
    pub voter: Signer<'info>,

    pub system_program: Program<'info, System>,
}
