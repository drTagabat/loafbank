# LoafBank User Instruction Guide

This guide describes the non-admin instructions exposed by the `loafbank_lending` program that end users, depositors, borrowers, liquidators, and stakers can call. Amount arguments are expressed in the smallest unit for each token (lamports for SOL, 6-decimal base units for USDC/LOAFCAT). Examples assume you are using the Anchor JavaScript client (`@coral-xyz/anchor`) and already derived the PDAs referenced below.

## Account Setup

### `initializeUserState`
Purpose: create the PDA that tracks deposits, borrows, collateral, and accrued interest for a wallet.

Accounts: `userState (writable, PDA)`, `user (signer)`, `systemProgram`.

```ts
await program.methods
  .initializeUserState()
  .accounts({
    userState,
    user: wallet.publicKey,
    systemProgram: SystemProgram.programId,
  })
  .rpc();
```

## Liquidity Management

### `deposit`
Purpose: deposit liquidity for USDC, SOL, or LOAFCAT by specifying the `asset` enum variant.

Accounts: `lendingMarket (writable)`, `userState (writable)`, `user (signer)`, plus asset-specific accounts:
- USDC — `liquidityVault (writable)`, `userUsdcAccount (writable)`, `tokenProgram`, `systemProgram`
- SOL — `solVault (writable)`, `systemProgram`
- LOAFCAT — `loafcatVault (writable)`, `userLoafcatAccount (writable)`, `tokenProgram`, `systemProgram`

Provide `null` for the unused asset accounts when calling from the client.

```ts
// Deposit 1 USDC
await program.methods
  .deposit({ usdc: {} }, new BN(1_000_000))
  .accounts({
    lendingMarket,
    userState,
    liquidityVault,
    userUsdcAccount,
    user: wallet.publicKey,
    loafcatVault: null,
    userLoafcatAccount: null,
    solVault: null,
    tokenProgram: TOKEN_PROGRAM_ID,
    systemProgram: SystemProgram.programId,
  })
  .rpc();

// Deposit 1 SOL
await program.methods
  .deposit({ sol: {} }, new BN(LAMPORTS_PER_SOL))
  .accounts({
    lendingMarket,
    userState,
    solVault,
    user: wallet.publicKey,
    liquidityVault: null,
    userUsdcAccount: null,
    loafcatVault: null,
    userLoafcatAccount: null,
    tokenProgram: null,
    systemProgram: SystemProgram.programId,
  })
  .rpc();

// Deposit 5,000 LOAFCAT (6 decimals)
await program.methods
  .deposit({ loafcat: {} }, new BN(5_000 * 1_000_000))
  .accounts({
    lendingMarket,
    userState,
    loafcatVault,
    userLoafcatAccount,
    user: wallet.publicKey,
    liquidityVault: null,
    userUsdcAccount: null,
    solVault: null,
    tokenProgram: TOKEN_PROGRAM_ID,
    systemProgram: SystemProgram.programId,
  })
  .rpc();
```

### `withdraw`
Purpose: withdraw any deposited asset (USDC, SOL, LOAFCAT) while prioritising accrued interest.

Accounts: `lendingMarket (writable)`, `userState (writable)`, `vaultAuthority (PDA)`, `user (signer)`, plus asset-specific accounts:
- USDC — `liquidityVault (writable)`, `userUsdcAccount (writable)`, `tokenProgram`, `systemProgram`
- SOL — `solVault (writable)`, `systemProgram`
- LOAFCAT — `loafcatVault (writable)`, `userLoafcatAccount (writable)`, `tokenProgram`, `systemProgram`

Provide `null` for unused accounts when calling from Anchor TS.

```ts
// Withdraw 0.5 USDC
await program.methods
  .withdraw({ usdc: {} }, new BN(500_000))
  .accounts({
    lendingMarket,
    userState,
    vaultAuthority,
    liquidityVault,
    userUsdcAccount,
    user: wallet.publicKey,
    loafcatVault: null,
    userLoafcatAccount: null,
    solVault: null,
    tokenProgram: TOKEN_PROGRAM_ID,
    systemProgram: SystemProgram.programId,
  })
  .rpc();

// Withdraw 0.25 SOL
await program.methods
  .withdraw({ sol: {} }, new BN(LAMPORTS_PER_SOL / 4))
  .accounts({
    lendingMarket,
    userState,
    vaultAuthority,
    solVault,
    user: wallet.publicKey,
    liquidityVault: null,
    userUsdcAccount: null,
    loafcatVault: null,
    userLoafcatAccount: null,
    tokenProgram: null,
    systemProgram: SystemProgram.programId,
  })
  .rpc();

// Withdraw 5,000 LOAFCAT
await program.methods
  .withdraw({ loafcat: {} }, new BN(5_000 * 1_000_000))
  .accounts({
    lendingMarket,
    userState,
    vaultAuthority,
    loafcatVault,
    userLoafcatAccount,
    user: wallet.publicKey,
    liquidityVault: null,
    userUsdcAccount: null,
    solVault: null,
    tokenProgram: TOKEN_PROGRAM_ID,
    systemProgram: SystemProgram.programId,
  })
  .rpc();
```

## Collateral Management

### `lockCollateral`
Purpose: move LOAFCAT or SOL into protocol-controlled collateral vaults while accounting for protocol fees.

Accounts: `lendingMarket (writable)`, `userState (writable)`, `user (signer)`, плюс залежно від активу:
- LOAFCAT — `stakingPool (writable)`, `collateralVault (writable)`, `feeVault (writable)`, `rewardVault (writable)`, `buybackVault (writable)`, `userLoafcatAccount (writable)`, `tokenProgram`, `systemProgram`
- SOL — `solCollateralVault (writable)`, `solFeeVault (writable)`, `systemProgram`

```ts
// Lock 1,000 LOAFCAT
await program.methods
  .lockCollateral({ loafcat: {} }, new BN(1_000 * 1_000_000))
  .accounts({
    lendingMarket,
    userState,
    user: wallet.publicKey,
    stakingPool,
    collateralVault,
    feeVault,
    rewardVault,
    buybackVault,
    userLoafcatAccount,
    solCollateralVault: null,
    solFeeVault: null,
    tokenProgram: TOKEN_PROGRAM_ID,
    systemProgram: SystemProgram.programId,
  })
  .rpc();

// Lock 0.5 SOL
await program.methods
  .lockCollateral({ sol: {} }, new BN(LAMPORTS_PER_SOL / 2))
  .accounts({
    lendingMarket,
    userState,
    user: wallet.publicKey,
    stakingPool: null,
    collateralVault: null,
    feeVault: null,
    rewardVault: null,
    buybackVault: null,
    userLoafcatAccount: null,
    solCollateralVault,
    solFeeVault,
    tokenProgram: null,
    systemProgram: SystemProgram.programId,
  })
  .rpc();
```

### `unlockCollateral`
Purpose: return LOAFCAT or SOL back to the user once the position remains healthy (or debt is zero).

Accounts: `lendingMarket (writable)`, `userState (writable)`, `user (signer)`, `vaultAuthority (PDA)`, плюс залежно від активу:
- LOAFCAT — `collateralVault (writable)`, `userLoafcatAccount (writable)`, `tokenProgram`
- SOL — `solCollateralVault (writable)`

```ts
// Unlock 400 LOAFCAT
await program.methods
  .unlockCollateral({ loafcat: {} }, new BN(400 * 1_000_000))
  .accounts({
    lendingMarket,
    userState,
    user: wallet.publicKey,
    vaultAuthority,
    collateralVault,
    userLoafcatAccount,
    solCollateralVault: null,
    tokenProgram: TOKEN_PROGRAM_ID,
  })
  .rpc();

// Unlock 0.25 SOL
await program.methods
  .unlockCollateral({ sol: {} }, new BN(LAMPORTS_PER_SOL / 4))
  .accounts({
    lendingMarket,
    userState,
    user: wallet.publicKey,
    vaultAuthority,
    collateralVault: null,
    userLoafcatAccount: null,
    solCollateralVault,
    tokenProgram: null,
  })
  .rpc();
```

```ts
await program.methods
  .unlockSolCollateral(new BN(LAMPORTS_PER_SOL / 4))
  .accounts({
    lendingMarket,
    userState,
    solCollateralVault,
    user: wallet.publicKey,
  })
  .rpc();
```

## Borrowing Lifecycle

### `borrow`
Purpose: borrow USDC against deposited collateral while updating interest indexes.

Accounts: `lendingMarket (writable)`, `userState (writable)`, `vaultAuthority (PDA)`, `liquidityVault (writable)`, `userUsdcAccount (writable)`, `user (signer)`, `tokenProgram`.

```ts
await program.methods
  .borrow(new BN(2_000 * 1_000_000))
  .accounts({
    lendingMarket,
    userState,
    vaultAuthority,
    liquidityVault,
    userUsdcAccount,
    user: wallet.publicKey,
    tokenProgram: TOKEN_PROGRAM_ID,
  })
  .rpc();
```

### `repay`
Purpose: repay outstanding USDC debt (principal plus accrued interest).

Accounts: `lendingMarket (writable)`, `userState (writable)`, `liquidityVault (writable)`, `userUsdcAccount (writable)`, `user (signer)`, `tokenProgram`.

```ts
await program.methods
  .repay(new BN(1_000 * 1_000_000))
  .accounts({
    lendingMarket,
    userState,
    liquidityVault,
    userUsdcAccount,
    user: wallet.publicKey,
    tokenProgram: TOKEN_PROGRAM_ID,
  })
  .rpc();
```

## Risk and Liquidations

### `checkLiquidation`
Purpose: anyone can recompute a user's health factor and emit liquidation events if needed.

Accounts: `lendingMarket`, `borrowerState`, `borrower`, `caller (signer)`.

```ts
await program.methods
  .checkLiquidation()
  .accounts({
    lendingMarket,
    borrowerState,
    borrower: borrowerPublicKey,
    caller: wallet.publicKey,
  })
  .rpc();
```

### `liquidate`
Purpose: allow a liquidator to repay part of a borrower's USDC debt in exchange for their LOAFCAT collateral.

Accounts: `lendingMarket (writable)`, `borrowerState (writable)`, `liquidatorState (writable)`, `vaultAuthority (PDA)`, `liquidityVault (writable)`, `collateralVault (writable)`, `feeVault (writable)`, `rewardVault (writable)`, `buybackVault (writable)`, `stakingPool (writable)`, `liquidatorUsdcAccount (writable)`, `liquidatorLoafcatAccount (writable)`, `borrower`, `liquidator (signer)`, `tokenProgram`.

```ts
await program.methods
  .liquidate(new BN(500 * 1_000_000), false) // repay 500 USDC, full liquidation flag = false
  .accounts({
    lendingMarket,
    borrowerState,
    liquidatorState,
    vaultAuthority,
    liquidityVault,
    collateralVault,
    feeVault,
    rewardVault,
    buybackVault,
    stakingPool,
    liquidatorUsdcAccount,
    liquidatorLoafcatAccount,
    borrower: borrowerPublicKey,
    liquidator: wallet.publicKey,
    tokenProgram: TOKEN_PROGRAM_ID,
  })
  .rpc();
```

## Staking Workflow

### `stakeLoafcat`
Purpose: move LOAFCAT into the staking pool, creating the staker position if needed and updating voting power.

Accounts: `lendingMarket (writable)`, `stakingPool (writable)`, `stakerPosition (writable PDA)`, `userState (writable)`, `rewardVault (writable)`, `userLoafcatAccount (writable)`, `user (signer)`, `tokenProgram`, `systemProgram`.

```ts
await program.methods
  .stakeLoafcat(new BN(3_000 * 1_000_000))
  .accounts({
    lendingMarket,
    stakingPool,
    stakerPosition,
    userState,
    rewardVault,
    userLoafcatAccount,
    user: wallet.publicKey,
    tokenProgram: TOKEN_PROGRAM_ID,
    systemProgram: SystemProgram.programId,
  })
  .rpc();
```

### `unstakeLoafcat`
Purpose: withdraw staked LOAFCAT and any pending rewards back to the user wallet.

Accounts: `lendingMarket (writable)`, `stakingPool (writable)`, `stakerPosition (writable)`, `userState (writable)`, `rewardVault (writable)`, `vaultAuthority (PDA)`, `userLoafcatAccount (writable)`, `user (signer)`, `tokenProgram`.

```ts
await program.methods
  .unstakeLoafcat(new BN(1_500 * 1_000_000))
  .accounts({
    lendingMarket,
    stakingPool,
    stakerPosition,
    userState,
    rewardVault,
    vaultAuthority,
    userLoafcatAccount,
    user: wallet.publicKey,
    tokenProgram: TOKEN_PROGRAM_ID,
  })
  .rpc();
```

### `claimStakingRewards`
Purpose: claim only the accumulated LOAFCAT rewards while leaving the principal staked.

Accounts: `lendingMarket (writable)`, `stakingPool (writable)`, `stakerPosition (writable)`, `userState (writable)`, `rewardVault (writable)`, `vaultAuthority (PDA)`, `userLoafcatAccount (writable)`, `user (signer)`, `tokenProgram`.

```ts
await program.methods
  .claimStakingRewards()
  .accounts({
    lendingMarket,
    stakingPool,
    stakerPosition,
    userState,
    rewardVault,
    vaultAuthority,
    userLoafcatAccount,
    user: wallet.publicKey,
    tokenProgram: TOKEN_PROGRAM_ID,
  })
  .rpc();
```

### `compoundStakingRewards`
Purpose: convert pending rewards into additional staked principal without moving tokens back to the wallet.

Accounts: `lendingMarket (writable)`, `stakingPool (writable)`, `stakerPosition (writable)`, `userState (writable)`, `rewardVault (writable)`, `vaultAuthority (PDA)`, `userLoafcatAccount (writable)`, `user (signer)`, `tokenProgram`.

```ts
await program.methods
  .compoundStakingRewards()
  .accounts({
    lendingMarket,
    stakingPool,
    stakerPosition,
    userState,
    rewardVault,
    vaultAuthority,
    userLoafcatAccount,
    user: wallet.publicKey,
    tokenProgram: TOKEN_PROGRAM_ID,
  })
  .rpc();
```

## Tips for Integrators
- Derive PDAs exactly as the on-chain program expects (`userState`: `["user_state", userPubkey]`, `vaultAuthority`: `["vault_authority"]`, etc.).
- Always refresh on-chain data (interest indexes, oracle values) before simulating health checks or repayments; the instructions internally accrue interest but your UI should surface expected balances.
- Amounts for token instructions must include decimals. Use `BN` to avoid floating point issues in JavaScript/TypeScript.
- When batching operations, add instructions to a single transaction in the order: initialize → deposit collateral/liquidity → borrow → stake/claim, to avoid temporary health factor breaches.
