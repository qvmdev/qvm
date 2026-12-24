<img src="brand/banner.png" alt="QVM" width="100%">

# QVM

[![CI](https://github.com/qvmdev/qvm/actions/workflows/ci.yml/badge.svg)](https://github.com/qvmdev/qvm/actions/workflows/ci.yml)

[Website](https://qvm-ashen.vercel.app) · [Guided run](https://qvm-ashen.vercel.app/playground/guided) · [Playground](https://qvm-ashen.vercel.app/playground) · [Documentation](https://qvm-ashen.vercel.app/docs) · [X](https://x.com/qvmdev)

A small virtual machine for experimenting with contracts that check post-quantum signatures. The engine is written in Rust and also runs in the browser through WebAssembly.

- A stack machine with 37 instructions, 256-bit words, memory, lasting state and fuel metering
- Real Ed25519 and ML-DSA-44 (FIPS 204) keys and signatures, from established libraries
- An assembly language, `.qvm`, with located error messages
- Failed or badly signed transactions never change committed state
- Receipts that anyone can replay
- A guided run that shows signing, tampering and rollback without any code
- A playground with stepping, breakpoints, a cryptography lab and benchmarks measured on your device

> **Experimental.** QVM is not audited and does not offer production-grade security. It runs locally, connects to no network and is not compatible with Solana or any other chain. See [Limits and security](docs/security.md). It does not simulate a quantum computer.

## Start

```
git clone https://github.com/qvmdev/qvm
cd qvm
```

The site needs Node 22.12 or later:

```
cd web
npm install
npm run dev
```

The command line needs Rust 1.90 or later:

```
cargo run --release -p qvm-cli -- run examples/vault.qvm --trace
```

## A contract

```
.slot owner = @alice

    PUSH 0              ; witness number
    TXHASH              ; what the owner signed
    SGET owner          ; who must have signed it
    VERIFY_PQ
    REQUIRE             ; stop unless it was valid

    ARG 0               ; amount
    ARG 1               ; recipient
    TRANSFER
    HALT
```

## Test

```
cargo test --workspace
cd web && npm test && npm run build && npm run e2e
```

## Documentation

[Getting started](docs/getting-started.md) ·
[Playground](docs/playground.md) ·
[Language](docs/language.md) ·
[Instructions](docs/instructions.md) ·
[Execution](docs/execution.md) ·
[Transactions and signatures](docs/transactions.md) ·
[Receipts](docs/receipts.md) ·
[Command line](docs/cli.md) ·
[Benchmarks](docs/benchmarks.md) ·
[Limits and security](docs/security.md) ·
[Development](docs/development.md)

## Layout

| Folder | What is in it |
| --- | --- |
| `crates/qvm-core` | The engine: assembler, machine, signatures, ledger, receipts |
| `crates/qvm-cli` | The `qvm` command |
| `crates/qvm-wasm` | Bindings that let the site use the engine |
| `web` | The site and playground |
| `examples` | Contracts, each with a scenario to run |
| `docs` | The documentation, also shown on the site |

## Licence

[Apache-2.0](LICENSE)
