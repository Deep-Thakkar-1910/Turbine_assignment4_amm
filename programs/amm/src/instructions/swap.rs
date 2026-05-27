use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{transfer_checked, Mint, TokenAccount, TokenInterface, TransferChecked},
};

use crate::curve::{Curve, LiquidityPair};
use crate::{error::AmmError, Config, CONFIG_SEED, TREASURY, TREASURY_FEE_PCT};

#[derive(Accounts)]
pub struct Swap<'info> {
    #[account(mut)]
    pub signer: Signer<'info>,

    #[account(
        seeds=[
          CONFIG_SEED,
          config.seed.to_le_bytes().as_ref(),
          mint_x.key().as_ref(),
          mint_y.key().as_ref()
        ],
        bump = config.config_bump,
    )]
    pub config: Account<'info, Config>,

    #[account(
        mint::token_program = token_program
    )]
    pub mint_x: InterfaceAccount<'info, Mint>,

    #[account(
        mint::token_program = token_program
    )]
    pub mint_y: InterfaceAccount<'info, Mint>,

    #[account(
        mut,
        associated_token::mint = mint_x,
        associated_token::authority = config
    )]
    pub vault_x: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(
        mut,
        associated_token::mint = mint_y,
        associated_token::authority = config
    )]
    pub vault_y: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(
        init_if_needed,
        payer = signer,
        associated_token::mint = mint_x,
        associated_token::authority = signer,
        associated_token::token_program = token_program
    )]
    pub user_ata_x: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(
        init_if_needed,
        payer = signer,
        associated_token::mint = mint_y,
        associated_token::authority = signer,
        associated_token::token_program = token_program
    )]
    pub user_ata_y: Box<InterfaceAccount<'info, TokenAccount>>,

    /// CHECK: validated by address constraint
    #[account(address = TREASURY)]
    pub treasury: UncheckedAccount<'info>,

    #[account(
        init_if_needed,
        payer = signer,
        associated_token::mint = mint_x,
        associated_token::authority = treasury,
        associated_token::token_program = token_program
    )]
    pub treasury_ata_x: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(
        init_if_needed,
        payer = signer,
        associated_token::mint = mint_y,
        associated_token::authority = treasury,
        associated_token::token_program = token_program
    )]
    pub treasury_ata_y: InterfaceAccount<'info, TokenAccount>,

    pub token_program: Interface<'info, TokenInterface>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

impl<'info> Swap<'info> {
    pub fn swap(&mut self, amount: u64, min_out: u64, is_x: bool) -> Result<()> {
        require!(!self.config.locked, AmmError::PoolLocked);
        require_gt!(amount, 0, AmmError::InvalidAmount);

        let pair = if is_x {
            LiquidityPair::X
        } else {
            LiquidityPair::Y
        };

        let mut curve = Curve::init(
            self.vault_x.amount,
            self.vault_y.amount,
            0,
            self.config.fee,
            None,
        )
        .map_err(AmmError::from)?;

        let result = curve.swap(amount, min_out, pair).map_err(AmmError::from)?;

        let treasury_fee = result
            .fees
            .checked_mul(TREASURY_FEE_PCT)
            .ok_or(AmmError::MathOverflow)?
            .checked_div(100)
            .ok_or(AmmError::MathOverflow)?;

        if is_x {
            self.transfer_in(result.in_amount, LiquidityPair::X)?;
            self.transfer_out(result.out_amount, LiquidityPair::Y)?;
            self.transfer_fee_to_treasury(treasury_fee, LiquidityPair::X)?;
        } else {
            self.transfer_in(result.in_amount, LiquidityPair::Y)?;
            self.transfer_out(result.out_amount, LiquidityPair::X)?;
            self.transfer_fee_to_treasury(treasury_fee, LiquidityPair::Y)?;
        }

        Ok(())
    }

    fn transfer_in(&self, amount: u64, pair: LiquidityPair) -> Result<()> {
        let (from, to, mint, decimals) = match pair {
            LiquidityPair::X => (
                self.user_ata_x.to_account_info(),
                self.vault_x.to_account_info(),
                self.mint_x.to_account_info(),
                self.mint_x.decimals,
            ),
            LiquidityPair::Y => (
                self.user_ata_y.to_account_info(),
                self.vault_y.to_account_info(),
                self.mint_y.to_account_info(),
                self.mint_y.decimals,
            ),
        };

        let transfer_accounts = TransferChecked {
            from,
            to,
            mint,
            authority: self.signer.to_account_info(),
        };

        let cpi_ctx = CpiContext::new(self.token_program.key(), transfer_accounts);
        transfer_checked(cpi_ctx, amount, decimals)
    }

    fn transfer_out(&self, amount: u64, pair: LiquidityPair) -> Result<()> {
        let (from, to, mint, decimals) = match pair {
            LiquidityPair::X => (
                self.vault_x.to_account_info(),
                self.user_ata_x.to_account_info(),
                self.mint_x.to_account_info(),
                self.mint_x.decimals,
            ),
            LiquidityPair::Y => (
                self.vault_y.to_account_info(),
                self.user_ata_y.to_account_info(),
                self.mint_y.to_account_info(),
                self.mint_y.decimals,
            ),
        };

        let transfer_accounts = TransferChecked {
            from,
            to,
            mint,
            authority: self.config.to_account_info(),
        };

        let seed_val = self.config.seed.to_le_bytes();
        let mint_x_val = self.config.mint_x.key();
        let mint_y_val = self.config.mint_y.key();
        let seeds = &[
            CONFIG_SEED,
            seed_val.as_ref(),
            mint_x_val.as_ref(),
            mint_y_val.as_ref(),
            &[self.config.config_bump],
        ];
        let signer_seeds = &[&seeds[..]];

        let cpi_ctx =
            CpiContext::new_with_signer(self.token_program.key(), transfer_accounts, signer_seeds);
        transfer_checked(cpi_ctx, amount, decimals)
    }

    fn transfer_fee_to_treasury(&self, amount: u64, pair: LiquidityPair) -> Result<()> {
        if amount == 0 {
            return Ok(());
        }

        let (from, to, mint, decimals) = match pair {
            LiquidityPair::X => (
                self.vault_x.to_account_info(),
                self.treasury_ata_x.to_account_info(),
                self.mint_x.to_account_info(),
                self.mint_x.decimals,
            ),
            LiquidityPair::Y => (
                self.vault_y.to_account_info(),
                self.treasury_ata_y.to_account_info(),
                self.mint_y.to_account_info(),
                self.mint_y.decimals,
            ),
        };

        let transfer_accounts = TransferChecked {
            from,
            to,
            mint,
            authority: self.config.to_account_info(),
        };

        let seed_val = self.config.seed.to_le_bytes();
        let mint_x_val = self.config.mint_x.key();
        let mint_y_val = self.config.mint_y.key();
        let seeds = &[
            CONFIG_SEED,
            seed_val.as_ref(),
            mint_x_val.as_ref(),
            mint_y_val.as_ref(),
            &[self.config.config_bump],
        ];
        let signer_seeds = &[&seeds[..]];

        let cpi_ctx =
            CpiContext::new_with_signer(self.token_program.key(), transfer_accounts, signer_seeds);
        transfer_checked(cpi_ctx, amount, decimals)
    }
}
