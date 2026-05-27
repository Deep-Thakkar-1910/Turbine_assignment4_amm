use anchor_lang::prelude::*;

#[constant]
pub const MINT_LP: &[u8] = b"LP";

#[constant]
pub const CONFIG_SEED: &[u8] = b"CONFIG";

pub const TREASURY: Pubkey = Pubkey::new_from_array([0; 32]);

pub const TREASURY_FEE_PCT: u64 = 5;
