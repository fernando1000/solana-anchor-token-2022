use anchor_lang::{
    prelude::*,
    system_program::{create_account, CreateAccount},
};
use anchor_spl::{
    token_2022::spl_token_2022::{extension::ExtensionType, state::Mint},
    token_interface::{
        initialize_mint2, metadata_pointer_initialize,
        spl_token_metadata_interface::state::TokenMetadata, token_metadata_initialize,
        transfer_fee_initialize, InitializeMint2, MetadataPointerInitialize, Token2022,
        TokenMetadataInitialize, TransferFeeInitialize,
    },
};

use crate::{constants::*, error::TokenError};

#[derive(Accounts)]
pub struct CreateToken<'info> {
    #[account(mut)]
    pub creator: Signer<'info>,
    /// CHECK: created in the handler; the seeds pin its address.
    #[account(
        mut,
        seeds = [MINT_SEED, creator.key().as_ref()],
        bump,
    )]
    pub mint: UncheckedAccount<'info>,
    pub token_program: Program<'info, Token2022>,
    pub system_program: Program<'info, System>,
}

pub fn handle_create_token(
    ctx: Context<CreateToken>,
    name: String,
    symbol: String,
    uri: String,
    fee_basis_points: u16,
    max_fee: u64,
) -> Result<()> {
    require!(
        fee_basis_points <= MAX_FEE_BASIS_POINTS,
        TokenError::FeeTooHigh
    );

    let extensions = [
        ExtensionType::TransferFeeConfig,
        ExtensionType::MetadataPointer,
    ];
    let metadata = TokenMetadata {
        name: name.clone(),
        symbol: symbol.clone(),
        uri: uri.clone(),
        ..Default::default()
    };
    let space = ExtensionType::try_calculate_account_len::<Mint>(&extensions)?;
    let lamports = Rent::get()?.minimum_balance(space + metadata.tlv_size_of()?);

    let creator = ctx.accounts.creator.to_account_info();
    let mint = ctx.accounts.mint.to_account_info();
    let token_program = ctx.accounts.token_program.to_account_info();
    let token_program_id = token_program.key();

    let signer_seeds: &[&[&[u8]]] = &[&[MINT_SEED, creator.key.as_ref(), &[ctx.bumps.mint]]];
    let accounts = CreateAccount {
        from: creator.clone(),
        to: mint.clone(),
    };
    let system_program = ctx.accounts.system_program.key();
    let cpi_ctx = CpiContext::new_with_signer(system_program, accounts, signer_seeds);
    create_account(cpi_ctx, lamports, space as u64, &token_program_id)?;

    let accounts = TransferFeeInitialize {
        token_program_id: token_program.clone(),
        mint: mint.clone(),
    };
    let cpi_ctx = CpiContext::new(token_program_id, accounts);
    transfer_fee_initialize(
        cpi_ctx,
        Some(creator.key),
        Some(creator.key),
        fee_basis_points,
        max_fee,
    )?;

    let accounts = MetadataPointerInitialize {
        token_program_id: token_program.clone(),
        mint: mint.clone(),
    };
    let cpi_ctx = CpiContext::new(token_program_id, accounts);
    metadata_pointer_initialize(cpi_ctx, Some(creator.key()), Some(mint.key()))?;

    let accounts = InitializeMint2 { mint: mint.clone() };
    let cpi_ctx = CpiContext::new(token_program_id, accounts);
    initialize_mint2(cpi_ctx, DECIMALS, creator.key, None)?;

    let accounts = TokenMetadataInitialize {
        program_id: token_program,
        metadata: mint.clone(),
        update_authority: creator.clone(),
        mint_authority: creator,
        mint,
    };
    let cpi_ctx = CpiContext::new(token_program_id, accounts);
    token_metadata_initialize(cpi_ctx, name, symbol, uri)
}
