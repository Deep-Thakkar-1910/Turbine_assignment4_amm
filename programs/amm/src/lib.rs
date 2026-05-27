pub mod constants;
pub mod curve;
pub mod error;
pub mod instructions;
pub mod state;

use anchor_lang::prelude::*;

pub use constants::*;
pub use instructions::*;
pub use state::*;

declare_id!("59z3TrJshpkHT1V1bvtLMvme4X4WwFNTZF2eXVEPU6BZ");

#[program]
pub mod amm {
    use super::*;

    pub fn initialize(
        ctx: Context<Initialize>,
        seed: u64,
        fee: u16,
        authority: Option<Pubkey>,
    ) -> Result<()> {
        ctx.accounts.initialize(seed, fee, authority, ctx.bumps)
    }

    pub fn deposit(ctx: Context<Deposit>, amount: u64, max_x: u64, max_y: u64) -> Result<()> {
        ctx.accounts.deposit(amount, max_x, max_y)
    }

    pub fn withdraw(ctx: Context<Withdraw>, amount: u64, min_x: u64, min_y: u64) -> Result<()> {
        ctx.accounts.withdraw(amount, min_x, min_y)
    }

    pub fn swap(ctx: Context<Swap>, amount: u64, min_out: u64, is_x: bool) -> Result<()> {
        ctx.accounts.swap(amount, min_out, is_x)
    }

    pub fn lock_pool(ctx: Context<UpdateConfig>, locked: bool) -> Result<()> {
        ctx.accounts.lock_pool(locked)
    }

    pub fn update_fee(ctx: Context<UpdateConfig>, fee: u16) -> Result<()> {
        ctx.accounts.update_fee(fee)
    }

    pub fn transfer_authority(ctx: Context<UpdateConfig>, new_authority: Pubkey) -> Result<()> {
        ctx.accounts.transfer_authority(new_authority)
    }

    pub fn remove_authority(ctx: Context<UpdateConfig>) -> Result<()> {
        ctx.accounts.remove_authority()
    }
}
