use anchor_lang::prelude::*;

use crate::{
    error::ErrorCode,
    state::{
        governance::{
            GovernanceConfig, Proposal, ProposalStatus, GOVERNANCE_CONFIG_SEED, PROPOSAL_SEED,
        },
        lending_market::{LendingMarket, LENDING_MARKET_SEED},
    },
};

pub fn handler(ctx: Context<FinalizeProposal>) -> Result<()> {
    let governance = &ctx.accounts.governance_config;
    let proposal = &mut ctx.accounts.proposal;
    let clock = Clock::get()?;

    // Validate proposal can be finalized
    require!(
        proposal.can_finalize(clock.unix_timestamp),
        ErrorCode::VotingPeriodNotEnded
    );

    // Check quorum
    let quorum_reached = proposal.check_quorum(governance.quorum_bps);
    let majority_reached = proposal.check_majority(governance.majority_bps);

    // Determine final status
    if quorum_reached && majority_reached {
        proposal.status = ProposalStatus::Passed;
        msg!("✅ Proposal #{} PASSED", proposal.proposal_id);
    } else {
        proposal.status = ProposalStatus::Rejected;
        if !quorum_reached {
            msg!("❌ Proposal #{} REJECTED - Quorum not reached", proposal.proposal_id);
        } else {
            msg!("❌ Proposal #{} REJECTED - Majority not reached", proposal.proposal_id);
        }
    }

    // Log final stats
    msg!("Title: {}", proposal.get_title());
    msg!("Total votes: {}", proposal.total_votes());
    msg!("YES votes: {} ({:.2}%)",
        proposal.yes_votes,
        (proposal.yes_votes as f64 / proposal.total_votes() as f64) * 100.0
    );
    msg!("NO votes: {} ({:.2}%)",
        proposal.no_votes,
        (proposal.no_votes as f64 / proposal.total_votes() as f64) * 100.0
    );
    msg!("Voter count: {}", proposal.voter_count);
    msg!(
        "Quorum: {} (required: {}%)",
        if quorum_reached { "✅" } else { "❌" },
        governance.quorum_bps / 100
    );
    msg!(
        "Majority: {} (required: >{}%)",
        if majority_reached { "✅" } else { "❌" },
        governance.majority_bps / 100
    );

    Ok(())
}

#[derive(Accounts)]
pub struct FinalizeProposal<'info> {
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

    /// Anyone can call finalize after voting period ends
    pub caller: Signer<'info>,
}
