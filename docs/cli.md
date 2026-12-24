# Command line

Build it with Rust 1.90 or later, from a copy of the source:

```
git clone https://github.com/qvmdev/qvm
cd qvm
cargo install --path crates/qvm-cli
```

This puts `qvm` on your path. You can also put `cargo run --release -p qvm-cli --` in front of any command below in place of `qvm`.

## Commands

| Command | What it does |
| --- | --- |
| `qvm run <file.qvm>` | Deploys to a fresh world and sends one transaction |
| `qvm asm <file.qvm>` | Prints the bytecode as hex |
| `qvm disasm <hex>` | Prints the instructions in some bytecode |
| `qvm replay <receipt.json>` | Runs a receipt again and compares |
| `qvm keygen <ed25519 or ml-dsa-44>` | Prints a new key as JSON, **including the secret seed** |
| `qvm sign <key.json> <message>` | Signs text and prints the signature as JSON |
| `qvm verify <signature.json> <message>` | Checks a signature |
| `qvm bench [--json]` | Times both schemes on this machine |
| `qvm isa` | Prints the instruction reference |

Options for `run`:

| Option | Meaning |
| --- | --- |
| `--scenario file.json` | The accounts and transaction. Defaults to the `.json` file next to the source |
| `--trace` | Print every instruction |
| `--receipt out.json` | Save the receipt |
| `--tamper what` | Change the transaction after signing: `signature`, `witness`, `value` or `argument` |

The exit code is 0 for success, 1 if the transaction was reverted or rejected or a check failed, and 2 if the command could not run.

## Scenario files

```
{
  "accounts": [
    { "name": "alice", "scheme": "ml-dsa-44", "balance": "100" },
    { "name": "bob", "scheme": "ed25519", "balance": "100" }
  ],
  "contractBalance": "2000",
  "transaction": {
    "from": "bob",
    "value": "0",
    "args": ["250", "@bob"],
    "fuelLimit": 200000,
    "witnesses": [{ "by": "alice" }]
  }
}
```

Amounts and arguments are strings holding a number, or `@name` for an account's address, or `@contract`. A witness signs the transaction unless it has `"over": ["3200", "8"]`, in which case it signs the `HASH` of those values. To attach a signature made earlier, give it as hex in `"signature"`.

Each run makes new keys, so addresses and state roots differ from one run to the next.
