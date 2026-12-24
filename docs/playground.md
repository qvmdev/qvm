# Using the playground

The playground is the real engine compiled to WebAssembly. What you see on screen is read from it after each step.

## Guided run

The [guided run](/playground/guided) needs no code. Alice signs an approval to pay from a vault. You can then change the amount, the recipient or the signature, send it, and watch four checks decide what happens:

1. The machine checks the sender's own signature. If it is wrong, the transaction is rejected and the contract never starts.
2. The contract makes the payment on a working copy of the balances.
3. The contract checks Alice's ML-DSA-44 signature against the amount and recipient that arrived.
4. If that passes, the copy becomes the real state. If not, the transaction reverts and the copy is thrown away.

It runs the Signed approval example, which you can also open in the advanced playground. The rest of this page is about that one.

## Panels

- **Transaction** (left): who sends, the amount, the arguments, and any witnesses. The accounts and their starting balances are below.
- **Code** (centre): the contract. Mistakes are underlined as you type. Click the narrow margin to the left of the line numbers to set a breakpoint.
- **Output** (below the code): the trace, the receipt, the bytecode and any problems.
- **Machine** (right): registers, stack, memory, contract state and balances.

On a narrow screen the panels become tabs.

## Running

| Control | Keys | What it does |
| --- | --- | --- |
| Run | Ctrl or Cmd + Enter | Signs the transaction and runs it. After a pause, continues |
| Pause | Ctrl or Cmd + Enter | Stops between two instructions |
| Step | F10 | Starts the transaction, then runs one instruction at a time |
| Reset | Shift + Escape | Drops the current transaction and keeps committed state |
| Reset state | | Returns every balance and slot to its starting value |

The speed menu changes how fast you see it, never the result.

## Registers

| Name | Meaning |
| --- | --- |
| PC | The next instruction, counted from 0 |
| LINE | The source line it came from |
| SP | How many values are on the stack |
| RP | How many calls are waiting to return |
| MEM | How many words of memory are in use |
| STEPS | How many instructions have run |

## State carries over

A committed transaction changes the state that the next one starts from. Run Counter three times and it reaches 3. Editing the contract gives it a new address, so the next run deploys it to a fresh state. Changing an account does the same.

Your source and transaction are saved in this browser. Keys are not: each visit makes new ones.

## Breaking things on purpose

**After signing** changes the transaction once it is signed. This is how you see what a signature protects:

| Choice | Result |
| --- | --- |
| Damage the sender's signature | Rejected before the first instruction |
| Raise the amount sent, or argument 0 | Rejected, because the sender signed something else |
| Damage the first witness | The contract runs, and its own check fails |

## Cryptography lab

The [lab](/playground/lab) signs one message with both schemes. Edit the message, generate a different key or click a byte of the signature, and each signature is checked again straight away.

The lab signs the message bytes directly, with no extra prefix and an empty ML-DSA context, so other FIPS 204 tools can check its signatures.
