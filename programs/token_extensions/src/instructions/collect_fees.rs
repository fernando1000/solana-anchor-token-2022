use anchor_lang::prelude::*;
use anchor_spl::token_interface::{
    withdraw_withheld_tokens_from_accounts, Mint, TokenAccount, TokenInterface,
    WithdrawWithheldTokensFromAccounts,
};

use crate::constants::*;

#[derive(Accounts)]
pub struct CollectFees<'info> {
    pub creator: Signer<'info>,
    #[account(
        seeds = [MINT_SEED, creator.key().as_ref()],
        bump,
        mint::token_program = token_program,
    )]
    pub mint: InterfaceAccount<'info, Mint>,
    #[account(
        mut,
        token::mint = mint,
        token::token_program = token_program,
    )]
    pub source_ata: InterfaceAccount<'info, TokenAccount>,
    #[account(
        mut,
        associated_token::mint = mint,
        associated_token::authority = creator,
        associated_token::token_program = token_program,
    )]
    pub creator_ata: InterfaceAccount<'info, TokenAccount>,
    pub token_program: Interface<'info, TokenInterface>,
}

pub fn handle_collect_fees(ctx: Context<CollectFees>) -> Result<()> {
    let cpi_accounts = WithdrawWithheldTokensFromAccounts {
        token_program_id: ctx.accounts.token_program.to_account_info(),
        mint: ctx.accounts.mint.to_account_info(),
        destination: ctx.accounts.creator_ata.to_account_info(),
        authority: ctx.accounts.creator.to_account_info(),
    };
    let cpi_ctx = CpiContext::new(ctx.accounts.token_program.key(), cpi_accounts);
    let sources = vec![ctx.accounts.source_ata.to_account_info()];
    withdraw_withheld_tokens_from_accounts(cpi_ctx, sources)
}
