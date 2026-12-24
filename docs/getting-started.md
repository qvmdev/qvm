# Getting started

QVM is a small virtual machine for trying out contracts that check post-quantum signatures. It runs contracts written in a simple assembly language, signs transactions with real Ed25519 and ML-DSA-44 keys, and shows you every step.

It runs entirely on your own device. There is no wallet, account, server or network.

> QVM is an experiment. It has not been audited, and nothing here should protect anything of value. [Limits and security](security.md) says what that means in detail.

The name stands for Quantum Virtual Machine because of the signatures it checks. It does not simulate a quantum computer or run quantum circuits.

## Try it in the browser

New to this? The [guided run](/playground/guided) shows the idea without any code. To work with the contract itself:

1. Open the [playground](/playground). The Vault example is already deployed.
2. Press **Run**. Bob asks the vault for 250, with Alice's ML-DSA-44 signature attached. The contract checks it and pays.
3. Under **After signing**, choose **Damage the first witness** and run again. The transaction reverts and no balance moves.
4. Press **Step** to go one instruction at a time and watch the stack.

## Run it from a terminal

You need Rust 1.90 or later. Then:

```
git clone https://github.com/qvmdev/qvm
cd qvm
cargo run --release -p qvm-cli -- run examples/vault.qvm --trace
```

This makes new keys, deploys the contract, sends one transaction and prints each instruction. [Command line](cli.md) lists the other commands.

## Write a contract

Save this as `tip.qvm`. It keeps a running total of what it has been sent.

```qvm
.slot total

    SGET total          ; read the old total
    VALUE               ; the amount sent with this transaction
    ADD
    SPUT total          ; write the new one
    HALT                ; commit
```

A contract needs a world to run in. Save this next to it as `tip.json`:

```
{
  "accounts": [{ "name": "alice", "scheme": "ml-dsa-44", "balance": "100" }],
  "transaction": { "from": "alice", "value": "25", "fuelLimit": 100000 }
}
```

Then run `qvm run tip.qvm`, or paste the source into the playground and set the amount there.

[Language](language.md) covers the syntax and [Instructions](instructions.md) covers what each instruction does.
