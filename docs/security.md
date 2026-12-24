# Limits and security

QVM is for learning and experiments. **It does not provide production-grade security, quantum or otherwise.** Do not use its keys, contracts or receipts to protect anything of value.

## What has been checked

- ML-DSA-44 key generation, signing and verification match NIST's published ACVP test vectors: 25, 30 and 15 cases.
- Ed25519 matches test vectors from RFC 8032.
- ML-DSA-44 signatures made here are accepted by two unrelated implementations, the `fips204` crate and OpenSSL, and theirs are accepted here.
- Thousands of random programs run on each test. None may crash, create or destroy value, or change state after failing.

## What has not

- Nobody has audited QVM.
- The ML-DSA library it uses, RustCrypto's `ml-dsa`, says in its own documentation that it has never been independently audited.
- Nothing has been checked for side channels. WebAssembly gives no guarantee that secret-dependent code runs in constant time.
- The QVM language, transaction format and hashing scheme are original and have had no outside review.

QVM contains no cryptography of its own. It calls `ml-dsa`, `ed25519-dalek` and `sha3`.

## What post-quantum covers here

Only signatures. An ML-DSA-44 signature is designed to resist a large quantum computer. An account that uses Ed25519 is not, and a contract that accepts either is only as strong as the weaker one.

ML-DSA-44 is the smallest parameter set in FIPS 204, in NIST security category 2.

## Keys

The playground makes keys in the browser tab with the browser's secure random source. They stay in the memory of that tab. They are never stored or sent, and they are gone when you close it. The lab can display a secret seed because the keys are meant to be thrown away.

## Not a blockchain

QVM has no network, blocks, consensus, fees, contract-to-contract calls or history. State roots are plain hashes, with no compact proofs. A session has one contract.

## Not compatible with Solana

QVM runs its own bytecode on its own machine, with its own accounts and transactions. It cannot run Solana programs, a QVM contract cannot be deployed to Solana, and QVM never contacts a Solana network.

| | QVM | Solana mainnet |
| --- | --- | --- |
| Bytecode | QVM | sBPF |
| Metering | Fuel | Compute units, which are not comparable |
| Transaction signatures | Ed25519 or ML-DSA-44 | Ed25519 |
| State | One sandbox in memory | Accounts on a public network |

At the time of writing, in December 2026, ML-DSA-44 transaction signatures were a proposal for Solana being tried on test clusters. They were not active on mainnet. Reports gave February 2027 as a target. This will change, so check Solana's own sources. A contract working in QVM says nothing about whether the same idea would work, fit or be affordable there.

## Reporting a problem

If a failed transaction changes state, an invalid signature is accepted, or a receipt replays when it should not, that is a bug worth reporting. Please [open an issue](https://github.com/qvmdev/qvm/issues) and include the receipt.
