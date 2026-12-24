# Receipts

Every transaction ends with a receipt, including rejected and reverted ones. It is a JSON file holding everything needed to run the transaction again: the bytecode, the signed transaction with its witnesses, and the whole state beforehand.

Get one with **Download receipt** in the playground, or with `qvm run contract.qvm --receipt out.json`.

## Checking one

Use **Check a file** in the playground, or:

```
qvm replay out.json
```

This runs the transaction again from the recorded state and compares the outcome, fuel, steps, events, both state roots and the receipt id. Changing any part of the file makes at least one comparison fail.

## What it proves

A matching replay shows that this engine turns that starting state and that transaction into that result, and that the holder of the sender's key signed it.

It does not show who made the file, when it was made, or that the starting state ever existed. Someone could build a different starting state and produce a receipt that replays perfectly. Receipts carry no date for that reason.

## Fields

| Field | Meaning |
| --- | --- |
| `format`, `engine`, `network` | `qvm-receipt/1`, the engine version, and always `qvm-local` |
| `id` | SHA3-256 of the rest of the receipt |
| `outcome` | `committed`, `reverted` with a reason and position, or `rejected` with a reason |
| `fuelUsed`, `steps`, `events` | What the run used and recorded. Events are kept only if it committed |
| `transactionDigest`, `transactionBytes` | What the sender signed, and the full size with signatures |
| `stateRootBefore`, `stateRootAfter` | Hashes of the whole state. They are equal unless it committed |
| `bytecode`, `signedTransaction`, `stateBefore` | The inputs for a replay |

Numbers that can be large are strings, so that JavaScript does not round them. A receipt holds public keys and signatures but never a secret key.

A receipt can only be replayed by the engine version that made it.
