# Execution

## One transaction, start to finish

1. **Check.** The sender's signature must match, the contract must exist, the nonce must be the sender's next one, the fuel limit must cover the signature and size, and the sender must hold the amount sent. If not, the transaction is *rejected* and no instruction runs.
2. **Copy.** The machine copies the whole state. The nonce goes up and the amount moves, on the copy.
3. **Run.** Instructions run one at a time and touch only the copy.
4. **Finish.** `HALT` replaces the real state with the copy, and the transaction is *committed*. Anything else is a trap: the copy is thrown away and the transaction is *reverted*.

There is one function that writes to committed state, and it refuses unless the program halted and the state is still the one it started from. The test suite runs thousands of random programs and checks that every failure leaves the state exactly as it was.

A failed transaction changes nothing at all. Even its nonce is unused, so it can be sent again. A public chain could not work that way, because failed transactions would be free to send.

## Stack, memory and state

| | Holds | Lasts | Used with |
| --- | --- | --- | --- |
| Stack | Up to 256 words | One transaction | Almost everything |
| Memory | Words 0 to 1023, all zero at first | One transaction | `LOAD`, `STORE` |
| State | Up to 1,024 non-zero slots | Until changed | `SGET`, `SPUT` |

A word is 256 bits. That is wide enough for an address or a hash, so a contract handles a 1,312-byte public key as one word: its address.

## Arithmetic

Arithmetic is checked. Overflow, subtraction below zero and division by zero are traps. They never wrap around.

## Fuel

Every instruction costs fuel, and running out is a trap. [Instructions](instructions.md) lists the costs. On top of those:

- `HASH` costs 6 more for each word and `EMIT` costs 8 more.
- The first use of a memory address pays 1 for each word of growth. Using word 9 first pays for ten words.
- Before the first instruction, a transaction pays for checking the sender's signature (12,000 for Ed25519, 24,000 for ML-DSA-44) and 1 for every 16 bytes of its size.

Fuel is a limit and a measurement, not a payment. Nothing is deducted from any balance.

## Limits

| Limit | Value |
| --- | --- |
| Instructions in a program | 4,096 |
| Instructions run | 1,000,000 |
| Fuel limit | 10,000,000 |
| Stack | 256 words |
| Memory | 1,024 words |
| Nested calls | 64 |
| Events | 64 |
| Arguments | 16 |
| Witnesses | 8 |
| State slots | 1,024 |

## Reasons a transaction is reverted

| Reason | Cause |
| --- | --- |
| `requirementFailed` | `REQUIRE` found zero |
| `reverted` | `REVERT` |
| `outOfFuel`, `stepLimit` | The program ran too long |
| `stackUnderflow`, `stackOverflow` | Too few values, or more than 256 |
| `arithmeticOverflow`, `divisionByZero` | Checked arithmetic |
| `memoryOutOfRange` | An address above 1023 |
| `missingArgument` | `ARG` past the last argument |
| `insufficientFunds` | `TRANSFER` of more than the contract holds |
| `callDepth`, `returnWithoutCall` | Unbalanced `CALL` and `RET` |
| `stateFull`, `tooManyEvents` | Over a limit above |
| `missingHalt` | The program ran past its last instruction |
