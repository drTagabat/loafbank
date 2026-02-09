use anchor_lang::prelude::*;

pub const GOVERNANCE_CONFIG_SEED: &[u8] = b"governance_config";
pub const PROPOSAL_SEED: &[u8] = b"proposal";
pub const VOTE_RECORD_SEED: &[u8] = b"vote_record";

#[account]
pub struct GovernanceConfig {
    /// Admin authority who can create proposals
    pub authority: Pubkey,
    /// Minimum staked amount required to create proposals (in addition to admin)
    pub min_stake_to_propose: u64,
    /// Minimum tier index required to create proposals (0-5)
    pub min_tier_to_propose: u8,
    /// Quorum percentage (in basis points, e.g., 2000 = 20%)
    pub quorum_bps: u16,
    /// Majority percentage (in basis points, e.g., 5000 = 50%)
    pub majority_bps: u16,
    /// Whale cap percentage (in basis points, e.g., 2000 = 20%)
    pub whale_cap_bps: u16,
    /// Voting duration in seconds (e.g., 5 days = 432000)
    pub voting_duration_seconds: i64,
    /// Total proposals created
    pub proposal_count: u64,
    /// Governance enabled
    pub enabled: bool,
    pub bump: u8,
}

impl GovernanceConfig {
    pub const LEN: usize = 8  // discriminator
        + 32  // authority
        + 8   // min_stake_to_propose
        + 1   // min_tier_to_propose
        + 2   // quorum_bps
        + 2   // majority_bps
        + 2   // whale_cap_bps
        + 8   // voting_duration_seconds
        + 8   // proposal_count
        + 1   // enabled
        + 1;  // bump

    pub fn default_config(authority: Pubkey, bump: u8) -> Self {
        Self {
            authority,
            min_stake_to_propose: 1_000_000 * 100_000_000, // 1M LOAFCAT (Tier 1+)
            min_tier_to_propose: 1, // Tier 1 or higher
            quorum_bps: 2_000, // 20%
            majority_bps: 5_000, // 50%
            whale_cap_bps: 2_000, // 20%
            voting_duration_seconds: 7 * 24 * 60 * 60, // 7 days
            proposal_count: 0,
            enabled: true,
            bump,
        }
    }

    pub fn can_create_proposal(&self, staked_amount: u64, tier_index: u8, is_admin: bool) -> bool {
        if !self.enabled {
            return false;
        }

        // Admin can always create proposals
        if is_admin {
            return true;
        }

        // Check tier and stake requirements
        tier_index >= self.min_tier_to_propose && staked_amount >= self.min_stake_to_propose
    }
}

#[account]
pub struct Proposal {
    /// Proposal ID (incremental)
    pub proposal_id: u64,
    /// Creator of the proposal
    pub creator: Pubkey,
    /// Title (max 64 chars, stored as 64 bytes)
    pub title: [u8; 64],
    /// Description (max 200 chars, stored as 200 bytes)
    pub description: [u8; 200],
    /// Proposal status
    pub status: ProposalStatus,
    /// Voting start timestamp
    pub start_ts: i64,
    /// Voting end timestamp
    pub end_ts: i64,
    /// YES votes (voting power)
    pub yes_votes: u128,
    /// NO votes (voting power)
    pub no_votes: u128,
    /// Total voting power snapshot (from StakingPool at creation time)
    pub total_voting_power_snapshot: u128,
    /// Total unique voters
    pub voter_count: u32,
    /// Bump seed
    pub bump: u8,
}

impl Proposal {
    pub const LEN: usize = 8    // discriminator
        + 8     // proposal_id
        + 32    // creator
        + 64    // title
        + 200   // description
        + 1     // status
        + 8     // start_ts
        + 8     // end_ts
        + 16    // yes_votes
        + 16    // no_votes
        + 16    // total_voting_power_snapshot
        + 4     // voter_count
        + 1;    // bump

    pub fn is_active(&self, now: i64) -> bool {
        matches!(self.status, ProposalStatus::Active)
            && now >= self.start_ts
            && now < self.end_ts
    }

    pub fn can_finalize(&self, now: i64) -> bool {
        matches!(self.status, ProposalStatus::Active) && now >= self.end_ts
    }

    pub fn total_votes(&self) -> u128 {
        self.yes_votes.saturating_add(self.no_votes)
    }

    pub fn check_quorum(&self, quorum_bps: u16) -> bool {
        if self.total_voting_power_snapshot == 0 {
            return false;
        }
        let required = (self.total_voting_power_snapshot as u128)
            .saturating_mul(quorum_bps as u128)
            .saturating_div(10_000);
        self.total_votes() >= required
    }

    pub fn check_majority(&self, majority_bps: u16) -> bool {
        let total = self.total_votes();
        if total == 0 {
            return false;
        }
        let required = total
            .saturating_mul(majority_bps as u128)
            .saturating_div(10_000);
        self.yes_votes > required
    }

    pub fn get_title(&self) -> String {
        String::from_utf8_lossy(&self.title)
            .trim_end_matches('\0')
            .to_string()
    }

    pub fn get_description(&self) -> String {
        String::from_utf8_lossy(&self.description)
            .trim_end_matches('\0')
            .to_string()
    }
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq)]
pub enum ProposalStatus {
    Active,
    Passed,
    Rejected,
    Cancelled,
    Executed,
}

#[account]
pub struct VoteRecord {
    /// Proposal being voted on
    pub proposal: Pubkey,
    /// Voter pubkey
    pub voter: Pubkey,
    /// Voting power used (after whale cap applied)
    pub voting_power_used: u128,
    /// Vote choice
    pub vote: VoteChoice,
    /// Timestamp of vote
    pub voted_at: i64,
    /// Bump seed
    pub bump: u8,
}

impl VoteRecord {
    pub const LEN: usize = 8   // discriminator
        + 32   // proposal
        + 32   // voter
        + 16   // voting_power_used
        + 1    // vote
        + 8    // voted_at
        + 1;   // bump
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq)]
pub enum VoteChoice {
    Yes,
    No,
}

impl VoteChoice {
    pub fn as_str(&self) -> &str {
        match self {
            VoteChoice::Yes => "YES",
            VoteChoice::No => "NO",
        }
    }
}
