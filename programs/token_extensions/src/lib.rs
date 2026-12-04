pub mod constants;
pub mod error;
pub mod instructions;

use anchor_lang::prelude::*;

pub use constants::*;
pub use instructions::*;

declare_id!("PfaZukzyCSvKfZKdCfz9tj4kVC8t1WeXfQcJJSc1d9a");

#[program]
pub mod token_extensions {
    use super::*;

    pub fn create_token(
        ctx: Context<CreateToken>,
        name: String,
        symbol: String,
        uri: String,
        fee_basis_points: u16,
        max_fee: u64,
    ) -> Result<()> {
        handle_create_token(ctx, name, symbol, uri, fee_basis_points, max_fee)
    }

    pub fn mint_tokens(ctx: Context<MintTokens>, amount: u64) -> Result<()> {
        handle_mint_tokens(ctx, amount)
    }

    pub fn transfer_tokens(ctx: Context<TransferTokens>, amount: u64) -> Result<()> {
        handle_transfer_tokens(ctx, amount)
    }

    pub fn collect_fees(ctx: Context<CollectFees>) -> Result<()> {
        handle_collect_fees(ctx)
    }
}
