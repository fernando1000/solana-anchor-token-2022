# Token-2022 Extensions on Solana: Metadata and Transfer Fees (Anchor + Rust)

A Solana token with its name, symbol and logo stored inside the mint, and a fee on every transfer. Built on the **Token-2022** (Token Extensions) program with **Anchor 1.2.2** and **Rust**, tested with **LiteSVM**, deployed to **devnet**, and driven by a short script with a **Codama**-generated client and **@solana/kit**.

![Demo: Phantom shows Lesson Coin with its logo and 1,000 LSC, sends 100 LSC to a second account, and the second account receives 99 LSC](docs/demo.gif)

**Full video tutorial on YouTube (21 min):** https://youtu.be/qOt-TZW0bfc

---

## What it does

| Instruction       | What happens on-chain |
|-------------------|-----------------------|
| `create_token`    | Creates a Token-2022 mint at a PDA derived from the creator's wallet, with three extensions: transfer fee config, metadata pointer and token metadata (name, symbol, URI). 6 decimals; the creator is the mint authority. Fails if the fee is over 1000 basis points (10%). |
| `mint_tokens`     | Mints tokens to a recipient's associated token account, creating it if needed. Only the creator can mint. |
| `transfer_tokens` | Sends tokens with `transfer_checked`. Token-2022 holds back the fee in the recipient's account (withheld). |
| `collect_fees`    | Moves the withheld fees from a holder's account to the creator's account. Only the withdraw authority (the creator) can do it. |

Program ID on devnet: `PfaZukzyCSvKfZKdCfz9tj4kVC8t1WeXfQcJJSc1d9a`
Demo token (Lesson Coin, LSC, 1% fee, maximum 5 LSC): [`4i3iq4xKYyWFdXFyJrbYiQxBSrywZWeD8CzRwqdrGrwZ`](https://explorer.solana.com/address/4i3iq4xKYyWFdXFyJrbYiQxBSrywZWeD8CzRwqdrGrwZ?cluster=devnet)

## How it works: extensions live in the mint

Token-2022 keeps the same mint layout as the original Token Program and appends **extensions** after it. They are chosen when the mint is created, and each one is initialized **before** `initialize_mint2`. The metadata needs no Metaplex: the metadata pointer points at the mint itself, and the name, symbol and URI are stored right there.

Anchor's `init` constraint has no transfer fee extension, so `create_token` creates the mint by hand, in the order Token-2022 requires:

1. `create_account` (CPI to the System Program, signed by the mint PDA)
2. `transfer_fee_initialize`
3. `metadata_pointer_initialize`
4. `initialize_mint2`
5. `token_metadata_initialize`

The space and the rent are not the same size:

```rust
let extensions = [
    ExtensionType::TransferFeeConfig,
    ExtensionType::MetadataPointer,
];
let space = ExtensionType::try_calculate_account_len::<Mint>(&extensions)?;
let lamports = Rent::get()?.minimum_balance(space + metadata.tlv_size_of()?);
```

The account is created with space for the **fixed-size** extensions only, because `initialize_mint2` checks the account size against them. If the variable-size metadata is included, it fails with `invalid account data for instruction`. `token_metadata_initialize` grows the account afterwards, so the rent is paid up front for the **final** size.

The other instructions use `token_interface` (`InterfaceAccount<Mint>`, `InterfaceAccount<TokenAccount>`, `Interface<TokenInterface>`), so the same code accepts both Token and Token-2022. With a transfer fee, Token-2022 requires `transfer_checked`, which also takes the decimals.

[`create_token.rs`](programs/token_extensions/src/instructions/create_token.rs) has the full instruction.

## Security checks

- The mint lives at the PDA `["mint", creator]`, so each wallet has one token. `mint_tokens` and `collect_fees` re-derive it from the signer: another wallet can't mint or collect fees for it.
- `mint::authority = creator` on `mint_tokens`; the creator is also the transfer fee config authority and the withdraw withheld authority.
- Custom errors with `require!`: `FeeTooHigh` (over 1000 basis points) and `ZeroAmount`.

## Tests (LiteSVM, in Rust)

The tests run the compiled program inside a fast in-process Solana runtime, which already ships Token-2022:

- `create_transfer_and_collect`: the full happy path. Checks the decimals, the fee config and the metadata; a transfer of 100 delivers 99 and withholds 1; collecting moves the fee to the creator
- `fee_over_ten_percent_fails`: `FeeTooHigh`, and no mint account is created
- `bob_cannot_collect_alices_fees`: another wallet is rejected by the seeds constraint, and the fee stays withheld
- `transferring_zero_fails`: `ZeroAmount`
- `bob_cannot_send_more_than_he_holds`: insufficient funds, and the balance is unchanged
- `the_fee_is_capped_at_the_maximum`: a large transfer withholds exactly the 5-token maximum

## Project structure

```
programs/token_extensions/
  src/
    lib.rs                      # program entry point and instructions
    constants.rs                # MINT_SEED, DECIMALS, MAX_FEE_BASIS_POINTS
    error.rs                    # custom errors
    instructions/
      create_token.rs           # mint with transfer fee + metadata, by hand
      mint_tokens.rs            # mint_to with token_interface
      transfer_tokens.rs        # transfer_checked
      collect_fees.rs           # withdraw_withheld_tokens_from_accounts
  tests/test_token_extensions.rs  # LiteSVM tests
scripts/
  demo.ts                       # creates the token on devnet and mints 1,000 to a wallet
  generated/                    # client generated from the IDL with Codama
metadata/
  lesson-coin.json              # the token URI (name, symbol, image)
  lesson-coin.png               # the logo
```

## Running it

### Requirements

- Rust (the toolchain is pinned in `rust-toolchain.toml`)
- Solana CLI 3.x (Agave) and Anchor CLI 1.2.2 (via `avm`)
- Node.js 24 and npm
- A wallet such as Phantom, set to devnet

### Program

```bash
anchor build
anchor test          # runs the LiteSVM tests (cargo test)
```

To deploy your own copy, use your own program ID:

```bash
anchor keys sync     # writes your program keypair's address into lib.rs and Anchor.toml
anchor build --arch v2
solana airdrop 2 --url devnet
anchor deploy        # the cluster is set to devnet in Anchor.toml
```

### Demo script

`scripts/demo.ts` uses your Solana CLI wallet (`~/.config/solana/id.json`) as the creator. Before running it, change `PHANTOM` to your own wallet address, and `URI` if you host your own metadata.

```bash
npm install
npx codama run js    # regenerates the client from target/idl/token_extensions.json
npx tsx scripts/demo.ts
```

It creates the token (1% fee, maximum 5 tokens) and mints 1,000 to your wallet. Send some from the wallet to another account and check the fee withheld in the Solana Explorer. The RPC endpoint defaults to devnet and can be changed with `RPC_URL` and `WS_URL`.

---

Made by Fernando Santos · [YouTube tutorial](https://youtu.be/qOt-TZW0bfc) · [LinkedIn](https://www.linkedin.com/in/fernando-blockchain)
