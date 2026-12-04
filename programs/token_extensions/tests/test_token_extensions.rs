use {
    anchor_lang::{
        error::ErrorCode, prelude::Pubkey, solana_program::instruction::Instruction,
        system_program, InstructionData, ToAccountMetas,
    },
    anchor_spl::{
        associated_token,
        token_2022::{
            self,
            spl_token_2022::{
                extension::{
                    transfer_fee::{TransferFeeAmount, TransferFeeConfig},
                    BaseStateWithExtensions, StateWithExtensions,
                },
                state::{Account, Mint},
            },
        },
        token_interface::spl_token_metadata_interface::state::TokenMetadata,
    },
    litesvm::{types::TransactionResult, LiteSVM},
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
    token_extensions::{accounts, error::TokenError, instruction, MINT_SEED},
};

const ONE_SOL: u64 = 1_000_000_000;

// With 6 decimals, one token is 10^6 base units.
const ONE_TOKEN: u64 = 10u64.pow(6);

const NAME: &str = "Lesson Coin";
const SYMBOL: &str = "LSC";
const URI: &str = "https://example.com/lesson-coin.json";

// A fresh runtime with our program loaded, and two funded wallets: Alice and Bob.
// LiteSVM already ships Token-2022 and the Associated Token Program.
fn setup() -> (LiteSVM, Keypair, Keypair) {
    let mut svm = LiteSVM::new();
    let program = include_bytes!(concat!(
        env!("CARGO_TARGET_TMPDIR"),
        "/../deploy/token_extensions.so"
    ));
    svm.add_program(token_extensions::id(), program).unwrap();
    let alice = Keypair::new();
    let bob = Keypair::new();
    svm.airdrop(&alice.pubkey(), 10 * ONE_SOL).unwrap();
    svm.airdrop(&bob.pubkey(), 10 * ONE_SOL).unwrap();
    (svm, alice, bob)
}

// Same seeds as the program.
fn mint_pda(creator: &Pubkey) -> Pubkey {
    let seeds: &[&[u8]] = &[MINT_SEED, creator.as_ref()];
    Pubkey::find_program_address(seeds, &token_extensions::id()).0
}

// The ATA is a PDA of the Associated Token Program: wallet, Token-2022, mint.
fn ata(owner: &Pubkey, mint: &Pubkey) -> Pubkey {
    let seeds: &[&[u8]] = &[owner.as_ref(), token_2022::ID.as_ref(), mint.as_ref()];
    Pubkey::find_program_address(seeds, &associated_token::ID).0
}

fn send(
    svm: &mut LiteSVM,
    signer: &Keypair,
    data: impl InstructionData,
    accounts: impl ToAccountMetas,
) -> TransactionResult {
    let ix = Instruction::new_with_bytes(
        token_extensions::id(),
        &data.data(),
        accounts.to_account_metas(None),
    );
    svm.expire_blockhash();
    let blockhash = svm.latest_blockhash();
    let msg = Message::new_with_blockhash(&[ix], Some(&signer.pubkey()), &blockhash);
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[signer]).unwrap();
    svm.send_transaction(tx)
}

fn create_token(
    svm: &mut LiteSVM,
    creator: &Keypair,
    fee_basis_points: u16,
    max_fee: u64,
) -> TransactionResult {
    let accounts = accounts::CreateToken {
        creator: creator.pubkey(),
        mint: mint_pda(&creator.pubkey()),
        token_program: token_2022::ID,
        system_program: system_program::ID,
    };
    let data = instruction::CreateToken {
        name: NAME.to_string(),
        symbol: SYMBOL.to_string(),
        uri: URI.to_string(),
        fee_basis_points,
        max_fee,
    };
    send(svm, creator, data, accounts)
}

fn mint_tokens(
    svm: &mut LiteSVM,
    creator: &Keypair,
    mint: &Pubkey,
    recipient: &Pubkey,
    amount: u64,
) -> TransactionResult {
    let accounts = accounts::MintTokens {
        creator: creator.pubkey(),
        mint: *mint,
        recipient: *recipient,
        recipient_ata: ata(recipient, mint),
        token_program: token_2022::ID,
        associated_token_program: associated_token::ID,
        system_program: system_program::ID,
    };
    send(svm, creator, instruction::MintTokens { amount }, accounts)
}

fn transfer_tokens(
    svm: &mut LiteSVM,
    sender: &Keypair,
    mint: &Pubkey,
    recipient: &Pubkey,
    amount: u64,
) -> TransactionResult {
    let accounts = accounts::TransferTokens {
        sender: sender.pubkey(),
        mint: *mint,
        sender_ata: ata(&sender.pubkey(), mint),
        recipient: *recipient,
        recipient_ata: ata(recipient, mint),
        token_program: token_2022::ID,
        associated_token_program: associated_token::ID,
        system_program: system_program::ID,
    };
    send(
        svm,
        sender,
        instruction::TransferTokens { amount },
        accounts,
    )
}

fn collect_fees(
    svm: &mut LiteSVM,
    creator: &Keypair,
    mint: &Pubkey,
    source_ata: &Pubkey,
) -> TransactionResult {
    let accounts = accounts::CollectFees {
        creator: creator.pubkey(),
        mint: *mint,
        source_ata: *source_ata,
        creator_ata: ata(&creator.pubkey(), mint),
        token_program: token_2022::ID,
    };
    send(svm, creator, instruction::CollectFees {}, accounts)
}

// The mint's decimals, read from the base layout.
fn decimals(svm: &LiteSVM, mint: &Pubkey) -> u8 {
    let account = svm.get_account(mint).unwrap();
    StateWithExtensions::<Mint>::unpack(&account.data)
        .unwrap()
        .base
        .decimals
}

// The fee in basis points and the maximum fee, read from the TransferFeeConfig extension.
fn fee_config(svm: &LiteSVM, mint: &Pubkey) -> (u16, u64) {
    let account = svm.get_account(mint).unwrap();
    let state = StateWithExtensions::<Mint>::unpack(&account.data).unwrap();
    let fee = state
        .get_extension::<TransferFeeConfig>()
        .unwrap()
        .newer_transfer_fee;
    (fee.transfer_fee_basis_points.into(), fee.maximum_fee.into())
}

// Name, symbol and URI, read from the TokenMetadata extension inside the mint.
fn metadata(svm: &LiteSVM, mint: &Pubkey) -> TokenMetadata {
    let account = svm.get_account(mint).unwrap();
    let state = StateWithExtensions::<Mint>::unpack(&account.data).unwrap();
    state.get_variable_len_extension::<TokenMetadata>().unwrap()
}

// The balance of a token account: what its owner can spend.
fn balance(svm: &LiteSVM, token_account: &Pubkey) -> u64 {
    let account = svm.get_account(token_account).unwrap();
    StateWithExtensions::<Account>::unpack(&account.data)
        .unwrap()
        .base
        .amount
}

// The fees withheld in a token account, waiting to be collected.
fn withheld(svm: &LiteSVM, token_account: &Pubkey) -> u64 {
    let account = svm.get_account(token_account).unwrap();
    let state = StateWithExtensions::<Account>::unpack(&account.data).unwrap();
    state
        .get_extension::<TransferFeeAmount>()
        .unwrap()
        .withheld_amount
        .into()
}

fn assert_error(result: TransactionResult, error: impl Into<u32>) {
    let logs = result.unwrap_err().meta.logs.join("\n");
    let number = format!("Error Number: {}.", error.into());
    assert!(logs.contains(&number), "expected {number}\n{logs}");
}

fn assert_logs_contain(result: TransactionResult, text: &str) {
    let logs = result.unwrap_err().meta.logs.join("\n");
    assert!(logs.contains(text), "expected {text:?}\n{logs}");
}

#[test]
fn create_transfer_and_collect() {
    let (mut svm, alice, bob) = setup();
    let mint = mint_pda(&alice.pubkey());

    create_token(&mut svm, &alice, 100, 5 * ONE_TOKEN).unwrap();
    assert_eq!(decimals(&svm, &mint), 6);
    assert_eq!(fee_config(&svm, &mint), (100, 5 * ONE_TOKEN));
    let metadata = metadata(&svm, &mint);
    assert_eq!(metadata.name, NAME);
    assert_eq!(metadata.symbol, SYMBOL);
    assert_eq!(metadata.uri, URI);

    mint_tokens(&mut svm, &alice, &mint, &alice.pubkey(), 1_000 * ONE_TOKEN).unwrap();
    transfer_tokens(&mut svm, &alice, &mint, &bob.pubkey(), 100 * ONE_TOKEN).unwrap();
    let bob_ata = ata(&bob.pubkey(), &mint);
    assert_eq!(balance(&svm, &bob_ata), 99 * ONE_TOKEN);
    assert_eq!(withheld(&svm, &bob_ata), ONE_TOKEN);

    collect_fees(&mut svm, &alice, &mint, &bob_ata).unwrap();
    assert_eq!(withheld(&svm, &bob_ata), 0);
    assert_eq!(balance(&svm, &ata(&alice.pubkey(), &mint)), 901 * ONE_TOKEN);
}

#[test]
fn fee_over_ten_percent_fails() {
    let (mut svm, alice, _) = setup();

    let result = create_token(&mut svm, &alice, 1_001, 5 * ONE_TOKEN);

    assert_error(result, TokenError::FeeTooHigh);
    assert!(svm.get_account(&mint_pda(&alice.pubkey())).is_none());
}

#[test]
fn bob_cannot_collect_alices_fees() {
    let (mut svm, alice, bob) = setup();
    let mint = mint_pda(&alice.pubkey());
    create_token(&mut svm, &alice, 100, 5 * ONE_TOKEN).unwrap();
    mint_tokens(&mut svm, &alice, &mint, &bob.pubkey(), 1_000 * ONE_TOKEN).unwrap();
    transfer_tokens(&mut svm, &bob, &mint, &alice.pubkey(), 100 * ONE_TOKEN).unwrap();
    let alice_ata = ata(&alice.pubkey(), &mint);

    let result = collect_fees(&mut svm, &bob, &mint, &alice_ata);

    assert_error(result, ErrorCode::ConstraintSeeds);
    assert_eq!(withheld(&svm, &alice_ata), ONE_TOKEN);
}

#[test]
fn transferring_zero_fails() {
    let (mut svm, alice, bob) = setup();
    let mint = mint_pda(&alice.pubkey());
    create_token(&mut svm, &alice, 100, 5 * ONE_TOKEN).unwrap();
    mint_tokens(&mut svm, &alice, &mint, &alice.pubkey(), 1_000 * ONE_TOKEN).unwrap();

    let result = transfer_tokens(&mut svm, &alice, &mint, &bob.pubkey(), 0);

    assert_error(result, TokenError::ZeroAmount);
}

#[test]
fn bob_cannot_send_more_than_he_holds() {
    let (mut svm, alice, bob) = setup();
    let mint = mint_pda(&alice.pubkey());
    create_token(&mut svm, &alice, 100, 5 * ONE_TOKEN).unwrap();
    mint_tokens(&mut svm, &alice, &mint, &bob.pubkey(), 50 * ONE_TOKEN).unwrap();

    let result = transfer_tokens(&mut svm, &bob, &mint, &alice.pubkey(), 51 * ONE_TOKEN);

    assert_logs_contain(result, "insufficient funds");
    assert_eq!(balance(&svm, &ata(&bob.pubkey(), &mint)), 50 * ONE_TOKEN);
}

#[test]
fn the_fee_is_capped_at_the_maximum() {
    let (mut svm, alice, bob) = setup();
    let mint = mint_pda(&alice.pubkey());
    create_token(&mut svm, &alice, 100, 5 * ONE_TOKEN).unwrap();
    mint_tokens(&mut svm, &alice, &mint, &alice.pubkey(), 1_000 * ONE_TOKEN).unwrap();

    transfer_tokens(&mut svm, &alice, &mint, &bob.pubkey(), 1_000 * ONE_TOKEN).unwrap();

    let bob_ata = ata(&bob.pubkey(), &mint);
    assert_eq!(withheld(&svm, &bob_ata), 5 * ONE_TOKEN);
    assert_eq!(balance(&svm, &bob_ata), 995 * ONE_TOKEN);
}
