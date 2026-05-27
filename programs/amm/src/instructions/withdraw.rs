use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{
        burn_checked, transfer_checked, BurnChecked, Mint, TokenAccount, TokenInterface,
        TransferChecked,
    },
};

use crate::curve::{Curve, LiquidityPair};
use crate::{error::AmmError, Config, CONFIG_SEED, MINT_LP};

#[derive(Accounts)]
pub struct Withdraw<'info> {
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
        mint::token_program = token_program
    )]
    #[account(
      mut,
      seeds = [MINT_LP, config.key().as_ref()],
      bump = config.lp_bump
    )]
    pub mint_lp: InterfaceAccount<'info, Mint>,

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

    #[account(
        mut,
        associated_token::mint = mint_lp,
        associated_token::authority = signer,
    )]
    pub user_lp: Box<InterfaceAccount<'info, TokenAccount>>,

    pub token_program: Interface<'info, TokenInterface>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

impl<'info> Withdraw<'info> {
    pub fn withdraw(&mut self, amount: u64, min_x: u64, min_y: u64) -> Result<()> {
        require!(!self.config.locked, AmmError::PoolLocked);
        require_gt!(amount, 0, AmmError::InvalidAmount);

        let precision = 10u32.pow(self.mint_lp.decimals as u32);
        let amounts = Curve::withdraw(
            self.vault_x.amount,
            self.vault_y.amount,
            self.mint_lp.supply,
            amount,
            precision,
        )
        .map_err(AmmError::from)?;

        require!(
            amounts.X >= min_x && amounts.Y >= min_y,
            AmmError::SlippageExceeded
        );

        self.burn_lp_tokens(amount)?;
        self.withdraw_tokens(amounts.X, LiquidityPair::X)?;
        self.withdraw_tokens(amounts.Y, LiquidityPair::Y)
    }

    fn burn_lp_tokens(&self, amount: u64) -> Result<()> {
        let burn_accounts = BurnChecked {
            mint: self.mint_lp.to_account_info(),
            from: self.user_lp.to_account_info(),
            authority: self.signer.to_account_info(),
        };

        let cpi_ctx = CpiContext::new(self.token_program.key(), burn_accounts);

        burn_checked(cpi_ctx, amount, self.mint_lp.decimals)
    }

    fn withdraw_tokens(&self, amount: u64, pair: LiquidityPair) -> Result<()> {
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
}
