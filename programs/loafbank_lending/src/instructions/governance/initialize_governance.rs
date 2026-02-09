use anchor_lang::prelude::*;

use crate::{
    error::ErrorCode,
    state::{
        governance::{GovernanceConfig, GOVERNANCE_CONFIG_SEED},
        lending_market::{LendingMarket, LENDING_MARKET_SEED},
    },
};

pub fn handler(ctx: Context<InitializeGovernance>) -> Result<()> {
    let market = &ctx.accounts.lending_market;
    let governance = &mut ctx.accounts.governance_config;
    let bump = ctx.bumps.governance_config;

    let config = GovernanceConfig::default_config(market.admin, bump);
    governance.authority = config.authority;
    governance.min_stake_to_propose = config.min_stake_to_propose;
    governance.min_tier_to_propose = config.min_tier_to_propose;
    governance.quorum_bps = config.quorum_bps;
    governance.majority_bps = config.majority_bps;
    governance.whale_cap_bps = config.whale_cap_bps;
    governance.voting_duration_seconds = config.voting_duration_seconds;
    governance.proposal_count = config.proposal_count;
    governance.enabled = config.enabled;
    governance.bump = config.bump;

    msg!("Governance initialized");
    msg!("Min stake to propose: {} LOAFCAT", governance.min_stake_to_propose / 100_000_000);
    msg!("Min tier to propose: {}", governance.min_tier_to_propose);
    msg!("Quorum: {}%", governance.quorum_bps / 100);
    msg!("Majority: {}%", governance.majority_bps / 100);
    msg!("Whale cap: {}%", governance.whale_cap_bps / 100);
    msg!("Voting duration: {} days", governance.voting_duration_seconds / 86400);

    Ok(())
}

#[derive(Accounts)]
pub struct InitializeGovernance<'info> {
    #[account(
        seeds = [LENDING_MARKET_SEED],
        bump = lending_market.bump,
        has_one = admin
    )]
    pub lending_market: Account<'info, LendingMarket>,

    #[account(
        init,
        payer = admin,
        seeds = [GOVERNANCE_CONFIG_SEED, lending_market.key().as_ref()],
        bump,
        space = GovernanceConfig::LEN
    )]
    pub governance_config: Account<'info, GovernanceConfig>,

    #[account(mut)]
    pub admin: Signer<'info>,

    pub system_program: Program<'info, System>,
}
