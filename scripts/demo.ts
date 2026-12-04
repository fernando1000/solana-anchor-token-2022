import { readFileSync } from "node:fs";
import { homedir } from "node:os";
import {
  address,
  appendTransactionMessageInstruction,
  assertIsTransactionWithBlockhashLifetime,
  createKeyPairSignerFromBytes,
  createSolanaRpc,
  createSolanaRpcSubscriptions,
  createTransactionMessage,
  getSignatureFromTransaction,
  pipe,
  sendAndConfirmTransactionFactory,
  setTransactionMessageFeePayerSigner,
  setTransactionMessageLifetimeUsingBlockhash,
  signTransactionMessageWithSigners,
  type Instruction,
  type KeyPairSigner,
} from "@solana/kit";
import {
  findMintPda,
  getCreateTokenInstructionAsync,
  getMintTokensInstructionAsync,
} from "./generated";

const RPC_URL = process.env.RPC_URL ?? "https://api.devnet.solana.com";
const rpc = createSolanaRpc(RPC_URL);
const WS_URL = process.env.WS_URL ?? "wss://api.devnet.solana.com";
const rpcSubscriptions = createSolanaRpcSubscriptions(WS_URL);
const sendAndConfirm = sendAndConfirmTransactionFactory({ rpc, rpcSubscriptions });

// Token-2022 has its own address. The generated client defaults to the original Token Program.
const TOKEN_2022 = address("TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb");
const PHANTOM = address("2dgM5FaqpzW8w5SPX8hHf8acoBMjEfLPeU4EuATVQDuj");
const URI =
  "https://raw.githubusercontent.com/fernando1000/solana-anchor-token-2022/main/metadata/lesson-coin.json";
const ONE_TOKEN = 1_000_000n; // 6 decimals

async function send(payer: KeyPairSigner, instruction: Instruction) {
  const { value: blockhash } = await rpc.getLatestBlockhash().send();
  const message = pipe(
    createTransactionMessage({ version: 0 }),
    (m) => setTransactionMessageFeePayerSigner(payer, m),
    (m) => setTransactionMessageLifetimeUsingBlockhash(blockhash, m),
    (m) => appendTransactionMessageInstruction(instruction, m),
  );
  const transaction = await signTransactionMessageWithSigners(message);
  assertIsTransactionWithBlockhashLifetime(transaction);
  await sendAndConfirm(transaction, { commitment: "confirmed" });
  return getSignatureFromTransaction(transaction);
}

// The same wallet that deployed the program creates the token.
const secret = JSON.parse(readFileSync(`${homedir()}/.config/solana/id.json`, "utf8"));
const creator = await createKeyPairSignerFromBytes(new Uint8Array(secret));
const [mint] = await findMintPda({ creator: creator.address });

const createToken = await getCreateTokenInstructionAsync({
  creator,
  name: "Lesson Coin",
  symbol: "LSC",
  uri: URI,
  feeBasisPoints: 100, // 1%
  maxFee: 5n * ONE_TOKEN,
});
console.log("Mint:", mint);
console.log("Create token:", await send(creator, createToken));

const mintTokens = await getMintTokensInstructionAsync({
  creator,
  recipient: PHANTOM,
  amount: 1_000n * ONE_TOKEN,
  tokenProgram: TOKEN_2022,
});
console.log("Mint 1000 LSC to Phantom:", await send(creator, mintTokens));
