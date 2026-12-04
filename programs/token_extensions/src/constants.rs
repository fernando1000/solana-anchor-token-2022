use anchor_lang::prelude::*;

#[constant]
pub const MINT_SEED: &[u8] = b"mint";

#[constant]
pub const DECIMALS: u8 = 6;

#[constant]
pub const MAX_FEE_BASIS_POINTS: u16 = 1_000;
