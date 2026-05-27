use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken, token_interface::{Mint, TokenAccount, TokenInterface,TransferChecked,transfer_checked, mint_to_checked, MintToChecked}
};

use crate::curve::Curve;
use crate::{CONFIG_SEED, Config, MINT_LP, curve::LiquidityPair, error::AmmError};

#[derive(Accounts)]
pub struct Deposit<'info> {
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
      seeds = [MINT_LP,config.key().as_ref()],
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
        mut,
        associated_token::mint = mint_x,
        associated_token::authority = signer
    )]
    pub user_ata_x: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(
        mut,
        associated_token::mint = mint_y,
        associated_token::authority = signer
    )]
    pub user_ata_y: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(
        init_if_needed,
        payer = signer,
        associated_token::mint = mint_lp,
        associated_token::authority = signer,
        associated_token::token_program = token_program
    )]
    pub user_lp: Box<InterfaceAccount<'info, TokenAccount>>,

    pub token_program: Interface<'info, TokenInterface>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

impl<'info> Deposit<'info> {

    pub fn deposit(&mut self, amount: u64, max_x: u64, max_y: u64) ->Result<()> {
        require!(!self.config.locked, AmmError::PoolLocked);
        require_gt!(amount,0, AmmError::InvalidAmount);

        let (x,y) =  if self.mint_lp.supply == 0 && self.vault_x.amount == 0 && self.vault_y.amount == 0 {
            (max_x,max_y)
        } else {
            let precision = 10u32.pow(self.mint_lp.decimals as u32);
            let amounts = Curve::deposit(self.vault_x.amount, self.vault_y.amount, self.mint_lp.supply, amount, precision).map_err(AmmError::from)?;

            require!(amounts.X <= max_x && amounts.Y <= max_y, AmmError::SlippageExceeded);

            (amounts.X,amounts.Y)

        };

        self.deposit_tokens(x, LiquidityPair::X)?;
        self.deposit_tokens(y, LiquidityPair::Y)?;
        self.mint_lp_tokens(amount)
    }

    fn deposit_tokens(&self, amount: u64, pair: LiquidityPair) -> Result<()> {

        let (from,to, mint, decimals) = match pair {
                LiquidityPair::X=> (self.user_ata_x.to_account_info(),self.vault_x.to_account_info(), self.mint_x.to_account_info(), self.mint_x.decimals),
                LiquidityPair::Y=> (self.user_ata_y.to_account_info(),self.vault_y.to_account_info(), self.mint_y.to_account_info(), self.mint_y.decimals)
        };

        let tranfer_accounts = TransferChecked{
            from,
            to,
            mint,
            authority: self.signer.to_account_info(),
        };

        let cpi_ctx = CpiContext::new(self.token_program.key(), tranfer_accounts);

        transfer_checked(cpi_ctx, amount, decimals)
    }
    
    fn mint_lp_tokens(&self, amount: u64) -> Result<()> {
        let mint_accounts = MintToChecked{
            mint:self.mint_lp.to_account_info(),
            to: self.user_lp.to_account_info(),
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

        let cpi_ctx = CpiContext::new_with_signer(self.token_program.key(), mint_accounts, signer_seeds);

        mint_to_checked(cpi_ctx, amount, self.mint_lp.decimals)

    }
}
