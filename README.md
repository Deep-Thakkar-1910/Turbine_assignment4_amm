# AMM Program on Solana

A Solana program built with Anchor that implements an Automated Market Maker using the Constant Product (x \* y = k) curve. Liquidity providers deposit paired tokens into PDA-controlled vaults and receive LP tokens in return. Traders can swap between the two tokens with configurable fees, a portion of which is routed to a protocol treasury. An optional authority can lock the pool, update fees, or renounce control entirely to make the pool immutable.

---

## What's Inside

### Program Instructions

| Instruction                         | What it does                                                                                            |
| ----------------------------------- | ------------------------------------------------------------------------------------------------------- |
| `initialize(seed, fee, authority)`  | Creates the config PDA, LP mint, and two token vaults for the pair                                      |
| `deposit(amount, max_x, max_y)`     | Deposits tokens proportional to pool ratio (or at any ratio on first deposit), mints `amount` LP tokens |
| `withdraw(amount, min_x, min_y)`    | Burns `amount` LP tokens and returns proportional share of both pool tokens to the user                 |
| `swap(amount, min_out, is_x)`       | Swaps `amount` of token X (or Y) for the other token using CPMM curve, deducting fees                   |
| `lock_pool(locked)`                 | Authority locks or unlocks the pool, blocking deposits, withdrawals, and swaps while locked             |
| `update_fee(fee)`                   | Authority updates the swap fee (in basis points, max 10,000)                                            |
| `transfer_authority(new_authority)` | Authority transfers admin control to a new pubkey                                                       |
| `remove_authority()`                | Authority permanently renounces control, making the pool immutable                                      |

### Fee Model

- Swap fees are denominated in **basis points** (1 bp = 0.01%)
- Fees are deducted from the input amount before computing the output
- **5%** of the swap fee is routed to a protocol treasury; the remaining **95%** stays in the pool, benefiting LPs
- Fee is configurable by the pool authority (capped at 10,000 bp = 100%)

### Architecture

```mermaid
graph TD
    subgraph User
        Signer([Signer])
        UserATA_X[User ATA - mint_x]
        UserATA_Y[User ATA - mint_y]
        UserLP[User ATA - mint_lp]
    end

    subgraph Config PDA
        direction TB
        Config["Config PDA<br/><i>seeds: CONFIG + seed + mint_x + mint_y</i>"]
        ConfigFields["Config State<br/>seed: u64<br/>locked: bool<br/>authority: Option&lt;Pubkey&gt;<br/>mint_x: Pubkey<br/>mint_y: Pubkey<br/>fee: u16<br/>config_bump: u8<br/>lp_bump: u8"]
        Config --- ConfigFields
    end

    subgraph LP Mint
        MintLP["LP Mint PDA<br/><i>seeds: LP + config</i><br/>authority: config PDA"]
    end

    subgraph Vaults
        VaultX[Vault ATA - mint_x<br/><i>authority: config PDA</i>]
        VaultY[Vault ATA - mint_y<br/><i>authority: config PDA</i>]
    end

    subgraph Protocol Treasury
        TreasuryWallet([Treasury])
        TreasuryATA_X[Treasury ATA - mint_x]
        TreasuryATA_Y[Treasury ATA - mint_y]
    end

    Signer -->|"deposit: transfer mint_x"| UserATA_X
    UserATA_X -->|"transfer"| VaultX
    Signer -->|"deposit: transfer mint_y"| UserATA_Y
    UserATA_Y -->|"transfer"| VaultY
    Config -->|"deposit: mint LP tokens"| MintLP
    MintLP -->|"mint to"| UserLP

    UserLP -->|"withdraw: burn LP tokens"| MintLP
    VaultX -->|"withdraw: return mint_x"| UserATA_X
    VaultY -->|"withdraw: return mint_y"| UserATA_Y

    UserATA_X -->|"swap: send mint_x"| VaultX
    VaultY -->|"swap: receive mint_y"| UserATA_Y
    VaultX -.->|"swap: treasury fee"| TreasuryATA_X
    VaultY -.->|"swap: treasury fee"| TreasuryATA_Y
```

### CPMM Curve

The pool uses the **Constant Product Market Maker** formula:

```
x * y = k
```

Where `x` and `y` are the vault reserves. When a user swaps `dx` of token X:

1. Fee is deducted: `dx_after_fee = dx - (dx * fee_bps / 10,000)`
2. New Y reserve is computed: `y_new = k / (x + dx_after_fee)`
3. Output amount: `dy = y - y_new`
4. Treasury receives `5%` of the fee from the vault, rest stays in the pool

All arithmetic uses `u128` intermediates with checked math to prevent overflow.

### Error Codes

| Error                 | When it triggers                                             |
| --------------------- | ------------------------------------------------------------ |
| `PoolLocked`          | Deposit, withdraw, or swap attempted on a locked pool        |
| `InvalidAmount`       | Zero amount provided for deposit, swap, or curve calculation |
| `InvalidFee`          | Fee exceeds 10,000 basis points (100%)                       |
| `Unauthorized`        | Signer is not the configured pool authority                  |
| `NoAuthority`         | Admin action attempted on a pool with no authority set       |
| `SlippageExceeded`    | Result falls outside the caller's min/max slippage bounds    |
| `NoLiquidity`         | Operation requires liquidity but the pool is empty           |
| `InsufficientBalance` | Withdrawal amount exceeds available balance                  |
| `InvalidPrecision`    | Curve precision parameter overflows during exponentiation    |
| `MathOverflow`        | Arithmetic overflow or underflow during curve calculation    |

---

## Tech Stack

- **Language** - Rust (toolchain `1.89.0`)
- **Framework** - [Anchor](https://www.anchor-lang.com/) v1.0.2
- **Token Support** - SPL Token / Token-2022 via `anchor-spl`
- **Curve** - Custom CPMM implementation with fee splitting
- **Testing** - [LiteSVM](https://github.com/LiteSVM/litesvm)
- **Network** - Localnet

---

## Prerequisites

1. **Rust** installed via [rustup](https://rustup.rs/) (toolchain 1.89.0 is pinned in `rust-toolchain.toml`)
2. **Solana CLI** installed (v2.x):
   ```bash
   sh -c "$(curl -sSfL https://release.anza.xyz/stable/install)"
   ```
3. **Anchor CLI** installed (v1.0.0+):
   ```bash
   cargo install --git https://github.com/coral-xyz/anchor avm --force
   avm install latest
   avm use latest
   ```
4. **Node.js** installed (for Anchor workspace tooling)
5. A Solana keypair at the default path:
   ```
   ~/.config/solana/id.json
   ```

---

## Getting Started

```bash
# Clone the repo
git clone <repo-url> amm
cd amm

# Install JS dependencies
npm install

# Build the program
anchor build

# Run tests
anchor test
```

---

## Tests

Tests are written in Rust using LiteSVM for fast local execution without spinning up a validator.

### Initialize

| Test              | What it verifies                                                                                          |
| ----------------- | --------------------------------------------------------------------------------------------------------- |
| `test_initialize` | Config PDA stores correct seed, fee, authority, and mints; vaults and LP mint are created. LP supply is 0 |

### Deposit

| Test                          | What it verifies                                                                             |
| ----------------------------- | -------------------------------------------------------------------------------------------- |
| `test_deposit`                | First deposit seeds the pool with 1:1 tokens, mints LP tokens, vaults hold deposited amounts |
| `test_deposit_slippage_fails` | Second deposit with `max_x`/`max_y` set too low fails with `SlippageExceeded`                |

### Swap

| Test                                           | What it verifies                                                                                                    |
| ---------------------------------------------- | ------------------------------------------------------------------------------------------------------------------- |
| `test_swap_x_for_y`                            | Swaps 1M token X for Y: vault X increases, vault Y decreases, user receives Y, treasury gets 500 (5% of 10,000 fee) |
| `test_swap_slippage_fails`                     | Swap with `min_out = u64::MAX` fails with `SlippageExceeded`                                                        |
| `test_swap_y_for_x_treasury`                   | Swaps Y for X: treasury receives fee in token Y, treasury X account stays empty                                     |
| `test_treasury_accumulates_across_swaps`       | Three consecutive swaps accumulate 1,500 total in treasury (500 per swap)                                           |
| `test_vault_balance_accounts_for_treasury_fee` | After swap, vault net increase = `in_amount - treasury_fee` (1,000,000 - 500 = 999,500)                             |

### Withdraw

| Test                           | What it verifies                                                                           |
| ------------------------------ | ------------------------------------------------------------------------------------------ |
| `test_withdraw_full`           | Burns all LP tokens, drains both vaults to 0, returns full deposit to user                 |
| `test_withdraw_partial`        | Burns half the LP tokens, vaults retain remaining liquidity, LP supply decreases correctly |
| `test_withdraw_slippage_fails` | Withdraw with `min_x`/`min_y = u64::MAX` fails with `SlippageExceeded`                     |

### Admin

| Test                                   | What it verifies                                                                                        |
| -------------------------------------- | ------------------------------------------------------------------------------------------------------- |
| `test_lock_unlock_pool`                | Authority locks pool, deposit fails with `PoolLocked`, authority unlocks, config reflects state changes |
| `test_update_fee`                      | Authority updates fee to 500 bp, config reflects new fee                                                |
| `test_transfer_authority`              | Authority transfers to new keypair, new authority can lock the pool                                     |
| `test_remove_authority`                | Authority is removed, config shows `None`                                                               |
| `test_lock_pool_wrong_authority`       | Non-authority signer fails with `Unauthorized`                                                          |
| `test_update_fee_exceeds_max`          | Fee > 10,000 bp fails with `InvalidFee`                                                                 |
| `test_transfer_authority_wrong_signer` | Non-authority signer fails with `Unauthorized`                                                          |
| `test_admin_after_authority_removed`   | After authority removal, even the original signer fails with `NoAuthority`                              |

### Running Tests

```bash
anchor test
```

---

## Project Structure

```
amm/
├── programs/amm/
│   ├── src/
│   │   ├── lib.rs              # Program entrypoint
│   │   ├── state.rs            # Config account definition
│   │   ├── constants.rs        # PDA seeds, treasury address, treasury
│   │   ├── error.rs            # Custom error codes and CurveError mapping
│   │   ├── curve/
│   │   │   ├── mod.rs
│   │   │   └── cpmm.rs         # Constant product curve
│   │   └── instructions/
│   │       ├── mod.rs
│   │       ├── initialize.rs   # Pool creation with vaults and LP mint
│   │       ├── deposit.rs      # Proportional token deposit and LP minting
│   │       ├── withdraw.rs     # LP burn and proportional token withdrawal
│   │       ├── swap.rs         # Token swap with fee and collection
│   │       └── admin.rs        # Admin Actions
│   └── tests/
│       ├── tests.rs            # Test setup, helpers, and shared utilities
│       └── ix_handlers/
│           ├── mod.rs
│           ├── init.rs         # Initialize tests
│           ├── deposit.rs      # Deposit tests
│           ├── swap.rs         # Swap and treasury fee tests
│           ├── withdraw.rs     # Withdraw tests
│           └── admin.rs        # Admin and access control tests
├── Anchor.toml
├── Cargo.toml
├── package.json
├── rust-toolchain.toml
└── README.md
```

---

## Program ID

```
59z3TrJshpkHT1V1bvtLMvme4X4WwFNTZF2eXVEPU6BZ
```
