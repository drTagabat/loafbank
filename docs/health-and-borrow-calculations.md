# Frontend: Health Factor and Borrow Limit

This note explains how to compute a user’s health factor and the maximum borrow limit in the UI, matching the on‑chain program logic after the unified/liquidation updates.

## Inputs and Units
- Prices (USDC 6 dp):
  - `price_loaf` — LOAFCAT price in micro‑USDC
  - `price_sol` — SOL price in micro‑USDC
- Collateral amounts:
  - `collateral_loaf` — LOAFCAT tokens (6 dp)
  - `collateral_sol_lamports` — SOL lamports (9 dp)
- Debt:
  - `debt_usdc` — user_state.borrowed_amount (micro‑USDC)
- Risk thresholds (basis points):
  - `LT_loaf` = `market.loafcat_liquidation_threshold_bps`
  - `LT_sol`  = `market.sol_liquidation_threshold_bps`
- Note on BPS: base is 10,000 (100% = 10,000). If your deployment raised limits (e.g., 45,000 for 450%), fetch values from on‑chain and use as provided.

## Convert Collateral to USDC Value
- LOAFCAT value (USDC 6 dp):
  - `V_loaf = (collateral_loaf * price_loaf) / 1_000_000`
- SOL value (USDC 6 dp):
  - `V_sol = (collateral_sol_lamports * price_sol) / 1_000_000_000`

## Risk‑Weighted Health
- Effective supported debt (USDC 6 dp):
  - `Effective = V_loaf * 10_000 / LT_loaf + V_sol * 10_000 / LT_sol`
- Health factor (unitless):
  - `HF = Effective / debt_usdc`
- Health bps (for display):
  - `health_bps = HF * 10_000 = (Effective * 10_000) / debt_usdc`
- Liquidation condition:
  - liquidatable if `HF < 1.0` (equivalently `health_bps < 10_000`)

## Borrow Limit (what the program enforces)
- With current collateral, the maximum total debt allowed by the program uses the same risk‑weighted metric:
  - `max_borrow_usdc = Effective`
- Borrow gating (on new borrow `x`):
  - allowed only if `debt_usdc + x <= Effective`
- If you prefer a more conservative UI preview, you may additionally support CR‑based guidance:
  - `CR_loaf = market.loafcat_collateral_factor_bps`
  - `CR_sol  = market.sol_collateral_factor_bps`
  - `max_borrow_cr = V_loaf * 10_000 / CR_loaf + V_sol * 10_000 / CR_sol`
  - The on‑chain program currently gates by liquidation thresholds (LT), not CR.

## Example
- Assume prices: `price_loaf = 0.01 USDC` (10_000 micro‑USDC), `price_sol = 100 USDC` (100_000_000 micro‑USDC)
- Collateral: `collateral_loaf = 100 * 1e6`, `collateral_sol_lamports = 1 * 1e9`
- Values: `V_loaf = 1 USDC`, `V_sol = 100 USDC`
- Thresholds: `LT_loaf = 4500`, `LT_sol = 1500`
- Effective: `1 * (10_000/4500) + 100 * (10_000/1500) ≈ 2.2222 + 666.6667 ≈ 668.8889 USDC`
- If current debt is `300 USDC`:
  - `HF = 668.8889 / 300 ≈ 2.23` → healthy (health_bps ≈ 22,300)
  - Remaining borrow headroom ≈ `368.8889 USDC`

## TypeScript Helpers
```ts
// All values are BigInt (micro‑USDC/micro‑token units) to avoid rounding issues
export function toUSDCFromLoaf(loaf: bigint, priceLoaf: bigint): bigint {
  return (loaf * priceLoaf) / 1_000_000n;
}
export function toUSDCFromLamports(lamports: bigint, priceSol: bigint): bigint {
  return (lamports * priceSol) / 1_000_000_000n;
}

export function effectiveSupportedDebt(
  Vloaf: bigint,
  Vsol: bigint,
  LTloaf: bigint,
  LTsol: bigint,
): bigint {
  // Effective = V_loaf*10_000/LT_loaf + V_sol*10_000/LT_sol
  const partLoaf = (Vloaf * 10_000n) / LTloaf;
  const partSol  = (Vsol  * 10_000n) / LTsol;
  return partLoaf + partSol;
}

export function healthBps(effective: bigint, debt: bigint): bigint {
  if (debt === 0n) return 99_999n; // treat as max
  return (effective * 10_000n) / debt;
}

// Max total borrow allowed (program gating)
export function maxBorrowUsdc(
  loaf: bigint,
  lamports: bigint,
  priceLoaf: bigint,
  priceSol: bigint,
  LTloaf: bigint,
  LTsol: bigint,
): bigint {
  const Vloaf = toUSDCFromLoaf(loaf, priceLoaf);
  const Vsol  = toUSDCFromLamports(lamports, priceSol);
  return effectiveSupportedDebt(Vloaf, Vsol, LTloaf, LTsol);
}
```

## Notes
- Always fetch `LT_*` from on‑chain market; deployments may allow values >10,000 (e.g., 45,000 for 450%).
- Keep decimals straight: USDC/LOAF = 6 dp, SOL = 9 dp (lamports). Use BigInt where possible in the UI.
- The unified liquidation and borrow gating both use the LT‑based risk‑weighted metric described above.
