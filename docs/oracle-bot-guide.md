# Oracle Bot Guide (TypeScript) - Multi-Hop

## 1. Goal
Schedule a TypeScript service that calls `program.methods.updateOracle(...)` every 10–15 minutes with multi-hop Raydium AMM accounts (LOAFCAT/SOL → SOL/USDC) so the on-chain lending market stays in sync with current LOAFCAT price data.

## 2. Prerequisites
- Node.js ≥ 18 and `npm install` run inside the repo.
- Anchor workspace available (IDL + generated Typescript types).
- Wallet keypair (JSON) funded on the target cluster with enough SOL for transaction fees.
- Multi-hop pool account addresses:
  - LOAFCAT/SOL pool (AMM info, LOAFCAT vault, SOL vault)
  - SOL/USDC pool (AMM info, SOL vault, USDC vault)

## 3. Project Setup
Create a new bot entrypoint, e.g. `scripts/oracle-bot.ts`:
```ts
import { AnchorProvider, Program, Wallet, web3 } from "@coral-xyz/anchor";
import fs from "fs";
import path from "path";
import { LoafbankLending } from "../target/types/loafbank_lending";

const CLUSTER_URL = process.env.RPC_URL ?? "https://api.testnet.solana.com";
const WALLET_PATH = process.env.WALLET ?? path.resolve(process.env.HOME!, ".config/solana/admin_loafbank.json");
const PROGRAM_ID = new web3.PublicKey(process.env.PROGRAM_ID!);
const LENDING_MARKET = new web3.PublicKey(process.env.LENDING_MARKET!);

// LOAFCAT/SOL Pool
const LOAFCAT_SOL_AMM_INFO = new web3.PublicKey(process.env.LOAFCAT_SOL_AMM_INFO!);
const LOAFCAT_SOL_COIN_VAULT = new web3.PublicKey(process.env.LOAFCAT_SOL_COIN_VAULT!);
const LOAFCAT_SOL_SOL_VAULT = new web3.PublicKey(process.env.LOAFCAT_SOL_SOL_VAULT!);

// SOL/USDC Pool
const SOL_USDC_AMM_INFO = new web3.PublicKey(process.env.SOL_USDC_AMM_INFO!);
const SOL_USDC_SOL_VAULT = new web3.PublicKey(process.env.SOL_USDC_SOL_VAULT!);
const SOL_USDC_USDC_VAULT = new web3.PublicKey(process.env.SOL_USDC_USDC_VAULT!);

const INTERVAL_MS = Number(process.env.INTERVAL_MS ?? 10 * 60 * 1000); // default 10 minutes

function loadWallet(): Wallet {
  const secret = JSON.parse(fs.readFileSync(WALLET_PATH, "utf8"));
  const keypair = web3.Keypair.fromSecretKey(Uint8Array.from(secret));
  return new Wallet(keypair);
}

async function runOnce(program: Program<LoafbankLending>) {
  try {
    const txSig = await program.methods
      .updateOracle()
      .accounts({
        lendingMarket: LENDING_MARKET,
        loafcatSolAmmInfo: LOAFCAT_SOL_AMM_INFO,
        loafcatSolCoinVault: LOAFCAT_SOL_COIN_VAULT,
        loafcatSolSolVault: LOAFCAT_SOL_SOL_VAULT,
        solUsdcAmmInfo: SOL_USDC_AMM_INFO,
        solUsdcSolVault: SOL_USDC_SOL_VAULT,
        solUsdcUsdcVault: SOL_USDC_USDC_VAULT,
        authority: program.provider.wallet.publicKey,
      })
      .rpc();
    console.log(`[${new Date().toISOString()}] Multi-hop oracle updated: ${txSig}`);
  } catch (error) {
    console.error(`[${new Date().toISOString()}] Oracle update failed:`, error);
    
    // Handle specific multi-hop errors
    if (error.message?.includes('ImbalancedPool')) {
      console.warn('Pool imbalance detected - possible manipulation, skipping update');
    } else if (error.message?.includes('PriceCalculationError')) {
      console.warn('Multi-hop calculation failed - check pool states');
    } else if (error.message?.includes('InsufficientPoolLiquidity')) {
      console.warn('Insufficient liquidity in one or both pools');
    }
    
    throw error; // Re-throw to trigger retry logic if needed
  }
}

async function main() {
  const wallet = loadWallet();
  const provider = new AnchorProvider(new web3.Connection(CLUSTER_URL, "confirmed"), wallet, {});
  const idl = await Program.fetchIdl<LoafbankLending>(PROGRAM_ID, provider);
  if (!idl) throw new Error("IDL not found");
  const program = new Program(idl, PROGRAM_ID, provider);

  await runOnce(program);
  setInterval(() => {
    runOnce(program).catch((err) => console.error("update failed", err));
  }, INTERVAL_MS);
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
```

### Environment variables
Create a `.env` or export variables before running:
```
RPC_URL=https://api.mainnet-beta.solana.com
PROGRAM_ID=<your program pubkey>
LENDING_MARKET=<market account pubkey>

# LOAFCAT/SOL Pool
LOAFCAT_SOL_AMM_INFO=HWsaQKHEQFdD2WAsaEYxTtZKVFD51RnenFpciK4oUXHe
LOAFCAT_SOL_COIN_VAULT=Ek8ETLzDvj7jKEzJ8oehv3Noe3Hjo6Z4ugndj8MuNfs7
LOAFCAT_SOL_SOL_VAULT=4uQeVjSGeKd1fuqSreHwvxDFWdagjvmQJ5AW9Nmzv2B

# SOL/USDC Pool  
SOL_USDC_AMM_INFO=58oQChx4yWmvKdwLLZzBi4ChoCc2fqCUWBkwMihLYQo2
SOL_USDC_SOL_VAULT=DQyrAcCrDXQ7NeoqGgDCZwBvWDcYmFCjSb9JtteuvPpz
SOL_USDC_USDC_VAULT=HLmqeL62xR1QoZ1HKKbXRrdN1p3phKpxRMb2VVopvBBz

WALLET=/path/to/admin_loafbank.json
INTERVAL_MS=900000 # optional (15 min)
```

## 4. Run the bot
```
npm run ts-node -- scripts/oracle-bot.ts
```
(or compile into JS and run with node.)

Add logging/metrics as needed. The bot now includes enhanced error handling for multi-hop specific issues.

## 5. Deployment Tips
- Run the script under a process manager (pm2, systemd, Docker, etc.) to keep it alive.
- Monitor for multi-hop specific errors:
  - `PriceDeviationError`: Large price change detected, bot should back off and alert
  - `ImbalancedPool`: Pool manipulation detected, skip update and alert
  - `PriceCalculationError`: Multi-hop calculation failed, check pool states
  - `InsufficientPoolLiquidity`: One or both pools lack sufficient depth
- Rotate the wallet regularly and keep SOL balance topped up.
- Consider monitoring both LOAFCAT/SOL and SOL/USDC pool health separately.

## 6. Additional Monitoring
Since the bot now depends on two pools, consider adding health checks:
- Monitor LOAFCAT/SOL pool liquidity and balance
- Monitor SOL/USDC pool liquidity and balance  
- Alert if either pool becomes imbalanced (>95% of one token)
- Track price calculation accuracy by comparing intermediate steps
