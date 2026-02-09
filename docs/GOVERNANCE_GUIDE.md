# LoafBank Governance System

## Overview

The LoafBank governance system allows staked $LOAFCAT holders to participate in platform decision-making through proposals and voting. Voting power is based on staked amount and tier multiplier, with whale protection caps to ensure fair governance.

## Key Features

- ✅ **Tier-Based Voting Power**: Higher tiers get voting power multipliers (1x - 6x)
- ✅ **Whale Protection**: No single wallet can control more than 20% of any vote
- ✅ **Quorum Requirements**: 20% of total voting power must participate
- ✅ **Majority Rule**: Over 50% of votes must approve for passage
- ✅ **Flexible Proposal Creation**: Admin + qualified stakers can create proposals

## Voting Power Calculation

```
Voting Power = Staked LOAFCAT × Tier Multiplier
```

### Tier Multipliers

| Tier | Staked Amount | Voting Multiplier | Example |
|------|---------------|-------------------|---------|
| 0 | 100K - 1M | 1.0x | 500K staked → 500K voting power |
| 1 | 1M - 100M | 2.0x | 5M staked → 10M voting power |
| 2 | 100M - 200M | 3.0x | 150M staked → 450M voting power |
| 3 | 200M - 500M | 4.0x | 300M staked → 1.2B voting power |
| 4 | 500M - 1B | 5.0x | 600M staked → 3B voting power |
| 5 | 1B+ | 6.0x | 2B staked → 12B voting power |

### Whale Cap Example

If total voting power in system = 10 billion:
- Maximum voting power per wallet = 2 billion (20%)
- Even if you have 5 billion raw voting power, it's capped at 2 billion

## Governance Parameters

### Default Configuration
- **Min Stake to Propose**: 1M LOAFCAT (Tier 1+)
- **Min Tier to Propose**: Tier 1 or higher
- **Quorum**: 20% of total voting power must participate
- **Majority**: >50% of votes must be YES
- **Whale Cap**: 20% maximum per wallet
- **Voting Duration**: 7 days

## How to Participate

### 1. Prerequisites

Before participating in governance, you must:
1. Stake $LOAFCAT tokens
2. Your voting power is calculated automatically based on your staked amount and tier

### 2. Creating a Proposal

**Who can create proposals:**
- Platform admin (always)
- Any staker with ≥1M LOAFCAT staked (Tier 1+)

**Command:**
```bash
# Using the script (recommended)
npm run create-proposal

# Or using CLI
anchor run create-proposal -- \
  --title "Your Proposal Title" \
  --description "Detailed description of your proposal"
```

**Proposal Requirements:**
- Title: Max 100 characters
- Description: Max 400 characters
- Must have active staker position (if not admin)

### 3. Voting on Proposals

**Command:**
```bash
# List all active proposals
npm run list-proposals

# Cast your vote
npm run vote -- --proposal-id 0 --vote yes
# or
npm run vote -- --proposal-id 0 --vote no
```

**Voting Rules:**
- Can only vote once per proposal
- Must have staked $LOAFCAT
- Vote is weighted by your voting power (with whale cap applied)
- Can vote anytime during the 7-day voting period

### 4. Finalizing Proposals

After the voting period ends, anyone can finalize the proposal:

```bash
npm run finalize-proposal -- --proposal-id 0
```

**Finalization Logic:**
- Checks if voting period has ended
- Calculates if quorum was reached (≥20% participation)
- Calculates if majority was reached (>50% YES votes)
- Updates proposal status to "Passed" or "Rejected"

## Proposal Status

| Status | Description |
|--------|-------------|
| **Active** | Currently accepting votes |
| **Passed** | Voting ended, quorum + majority reached |
| **Rejected** | Voting ended, failed quorum or majority |
| **Cancelled** | Cancelled by admin/creator |
| **Executed** | Proposal was implemented (future use) |

## Example Voting Scenarios

### Scenario 1: Successful Proposal

```
Total Voting Power: 10B
Quorum Required: 2B (20%)
Majority Required: >50%

Results:
- YES votes: 2.4B (60%)
- NO votes: 1.6B (40%)
- Total votes: 4B (40% participation)

✅ PASSED - Quorum met (4B > 2B) + Majority met (60% > 50%)
```

### Scenario 2: Failed Quorum

```
Total Voting Power: 10B
Quorum Required: 2B (20%)

Results:
- YES votes: 1.2B (80%)
- NO votes: 0.3B (20%)
- Total votes: 1.5B (15% participation)

❌ REJECTED - Quorum not met (1.5B < 2B)
```

### Scenario 3: Failed Majority

```
Total Voting Power: 10B
Quorum Required: 2B (20%)
Majority Required: >50%

Results:
- YES votes: 1.0B (40%)
- NO votes: 1.5B (60%)
- Total votes: 2.5B (25% participation)

❌ REJECTED - Quorum met but majority failed (40% < 50%)
```

## Development Scripts

### Initialize Governance (One-time setup)

```bash
# Set to devnet
solana config set --url devnet

# Initialize governance config
npx ts-node scripts/init-governance.ts
```

### Test Complete Governance Flow

```bash
# Run the test flow (create proposal + vote + check status)
npx ts-node scripts/test-governance-flow.ts
```

### List All Proposals

```bash
# View all proposals with voting stats
npx ts-node scripts/list-proposals.ts
```

## Technical Details

### Account Structures

#### GovernanceConfig PDA
```
Seeds: ["governance_config", lending_market]
```

Stores global governance parameters and proposal counter.

#### Proposal PDA
```
Seeds: ["proposal", governance_config, proposal_id (u64)]
```

Stores individual proposal data including votes and status.

#### VoteRecord PDA
```
Seeds: ["vote_record", proposal, voter]
```

Prevents double-voting by creating unique record per voter per proposal.

### Program Instructions

1. **initialize_governance** - Setup governance (admin only, one-time)
2. **create_proposal** - Create new proposal (admin or qualified staker)
3. **cast_vote** - Vote on active proposal (any staker)
4. **finalize_proposal** - Finalize after voting period (anyone)

## Security Features

### 1. Whale Protection
- Caps individual voting power at 20% of total
- Prevents single entity from controlling votes
- Applied automatically during vote casting

### 2. Double-Vote Prevention
- Uses PDA derivation with voter + proposal
- Account creation fails if already voted
- On-chain enforcement

### 3. Time-Based Validation
- Proposals have fixed start/end times
- Cannot vote after period ends
- Cannot finalize before period ends

### 4. Stake Requirements
- Must have active staker position
- Voting power calculated from on-chain data
- No self-reported values

## UI Integration Guide

### Fetching Proposals

```typescript
import { Program } from "@coral-xyz/anchor";

// Get all proposals
const proposals = await program.account.proposal.all();

// Get specific proposal
const [proposalPDA] = PublicKey.findProgramAddressSync(
  [
    Buffer.from("proposal"),
    governanceConfigPubkey.toBuffer(),
    new BN(proposalId).toArrayLike(Buffer, "le", 8),
  ],
  program.programId
);
const proposal = await program.account.proposal.fetch(proposalPDA);
```

### Display Voting Power

```typescript
// Fetch user's staker position
const [stakerPosition] = PublicKey.findProgramAddressSync(
  [Buffer.from("staker_position"), walletPubkey.toBuffer()],
  program.programId
);
const staker = await program.account.stakerPosition.fetch(stakerPosition);

// Display voting power
console.log("Your Voting Power:", staker.votingPower.toString());
console.log("Your Tier:", staker.tierIndex);
```

### Check If User Voted

```typescript
const [voteRecord] = PublicKey.findProgramAddressSync(
  [
    Buffer.from("vote_record"),
    proposalPubkey.toBuffer(),
    walletPubkey.toBuffer(),
  ],
  program.programId
);

try {
  const vote = await program.account.voteRecord.fetch(voteRecord);
  console.log("User voted:", Object.keys(vote.vote)[0]); // "yes" or "no"
} catch {
  console.log("User has not voted");
}
```

### Calculate Proposal Status

```typescript
const proposal = await program.account.proposal.fetch(proposalPDA);
const config = await program.account.governanceConfig.fetch(governanceConfigPDA);

// Check quorum
const totalVotes = proposal.yesVotes.add(proposal.noVotes);
const quorumRequired = proposal.totalVotingPowerSnapshot
  .mul(new BN(config.quorumBps))
  .div(new BN(10000));
const quorumMet = totalVotes.gte(quorumRequired);

// Check majority
const majorityRequired = totalVotes
  .mul(new BN(config.majorityBps))
  .div(new BN(10000));
const majorityMet = proposal.yesVotes.gt(majorityRequired);

// Check if can finalize
const now = Date.now() / 1000;
const votingEnded = now >= proposal.endTs.toNumber();
const canFinalize = votingEnded && proposal.status === "Active";

// Determine result
if (quorumMet && majorityMet) {
  console.log("Will PASS when finalized");
} else {
  console.log("Will be REJECTED when finalized");
}
```

## Troubleshooting

### "Insufficient stake to create proposal"
- You need at least 1M LOAFCAT staked (Tier 1+)
- Or be the platform admin

### "Already voted on this proposal"
- You can only vote once per proposal
- Your vote is already recorded

### "Proposal is not active"
- Voting period may have ended
- Proposal may have been finalized or cancelled

### "No voting power"
- You need to stake LOAFCAT first
- Run staking operations to get voting power

### "Voting period has ended"
- Cannot vote after the 7-day period
- Use finalize_proposal to close voting

## Next Steps

1. **Deploy to devnet**: Test the governance system
2. **Create test proposals**: Verify voting mechanics
3. **Test with multiple wallets**: Simulate real voting
4. **Upgrade to mainnet**: After thorough testing

## Resources

- [Staking Guide](./frontend-updates-staking.md)
- [Program Guide](../loafbank_program_guide.md)
- [Tokenomics](../LoafBank%20Tokenomics.pdf)
