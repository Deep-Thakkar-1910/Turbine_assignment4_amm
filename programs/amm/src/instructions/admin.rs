use anchor_lang::prelude::*;
use anchor_spl::token_2022::spl_token_2022::extension::transfer_fee::MAX_FEE_BASIS_POINTS;

use crate::{error::AmmError, Config};

#[derive(Accounts)]
pub struct UpdateConfig<'info> {
    pub authority: Signer<'info>,

    #[account(
        mut,
        constraint = config.authority.is_some() @ AmmError::NoAuthority,
        constraint = config.authority.unwrap() == authority.key() @ AmmError::Unauthorized,
    )]
    pub config: Account<'info, Config>,
}

impl<'info> UpdateConfig<'info> {
    pub fn lock_pool(&mut self, locked: bool) -> Result<()> {
        self.config.locked = locked;
        Ok(())
    }

    pub fn update_fee(&mut self, fee: u16) -> Result<()> {
        require!(fee <= MAX_FEE_BASIS_POINTS, AmmError::InvalidFee);
        self.config.fee = fee;
        Ok(())
    }

    pub fn transfer_authority(&mut self, new_authority: Pubkey) -> Result<()> {
        self.config.authority = Some(new_authority);
        Ok(())
    }

    pub fn remove_authority(&mut self) -> Result<()> {
        self.config.authority = None;
        Ok(())
    }
}
