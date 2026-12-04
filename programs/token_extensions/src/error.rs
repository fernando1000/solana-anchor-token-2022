use anchor_lang::prelude::*;

#[error_code]
pub enum TokenError {
    #[msg("The transfer fee can be at most 1000 basis points (10%)")]
    FeeTooHigh,
    #[msg("Amount must be greater than zero")]
    ZeroAmount,
}
