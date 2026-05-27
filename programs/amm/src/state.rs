use anchor_lang::prelude::*;

#[account()]
pub struct Config {
    pub seed: u64,
    pub locked: bool,
    pub authority: Option<Pubkey>,
    pub mint_x: Pubkey,
    pub mint_y: Pubkey,
    pub fee: u16,
    pub config_bump: u8,
    pub lp_bump: u8,
}

impl Space for Config {
    const INIT_SPACE: usize = 8 + 1 + 8 + 1 + (32 * 3) + 2 + 1 + 1;
}
