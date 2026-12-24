# Instructions

This page is printed by `qvm isa` from the table the machine itself uses.

Before and After show the top of the stack, with the topmost value on the right. An instruction written with `[value]` can take its topmost input on the same line: `ADD 1` is short for `PUSH 1` and then `ADD`, and costs the fuel of both.

Any failure described as a trap ends the transaction and discards every change it made. Running out of stack values, of stack space or of fuel is always a trap.

### Stack

| Instruction | Code | Before | After | Fuel | What it does |
| --- | --- | --- | --- | --- | --- |
| `PUSH value` | `01` | – | `value` | 2 | Puts a value on the stack. |
| `POP` | `02` | `a` | – | 1 | Removes the top value. |
| `DUP n` | `03` | `… a …` | `… a … a` | 2 | Copies the nth value from the top. `DUP 1` copies the top. |
| `SWAP n` | `04` | `a … b` | `b … a` | 2 | Swaps the top with the value n places below it. |

### Arithmetic

| Instruction | Code | Before | After | Fuel | What it does |
| --- | --- | --- | --- | --- | --- |
| `ADD [value]` | `10` | `a b` | `a+b` | 3 | Adds. Traps on overflow. |
| `SUB [value]` | `11` | `a b` | `a-b` | 3 | Subtracts. Traps if the result would be negative. |
| `MUL [value]` | `12` | `a b` | `a×b` | 5 | Multiplies. Traps on overflow. |
| `DIV [value]` | `13` | `a b` | `a÷b` | 5 | Divides, rounding down. Traps on zero. |
| `MOD [value]` | `14` | `a b` | `a mod b` | 5 | Remainder. Traps on zero. |

### Logic

| Instruction | Code | Before | After | Fuel | What it does |
| --- | --- | --- | --- | --- | --- |
| `EQ [value]` | `20` | `a b` | `a=b` | 3 | 1 if equal, otherwise 0. |
| `LT [value]` | `21` | `a b` | `a<b` | 3 | 1 if a is less than b, otherwise 0. |
| `GT [value]` | `22` | `a b` | `a>b` | 3 | 1 if a is greater than b, otherwise 0. |
| `AND` | `23` | `a b` | `a∧b` | 3 | 1 if both are non-zero, otherwise 0. |
| `OR` | `24` | `a b` | `a∨b` | 3 | 1 if either is non-zero, otherwise 0. |
| `NOT` | `25` | `a` | `¬a` | 3 | 1 if zero, otherwise 0. |

### Memory

| Instruction | Code | Before | After | Fuel | What it does |
| --- | --- | --- | --- | --- | --- |
| `LOAD [value]` | `30` | `addr` | `value` | 3 + growth | Reads a word of memory. Untouched memory is zero. |
| `STORE [value]` | `31` | `value addr` | – | 3 + growth | Writes a word of memory. Memory is cleared after every transaction. |

### State

| Instruction | Code | Before | After | Fuel | What it does |
| --- | --- | --- | --- | --- | --- |
| `SGET [value]` | `32` | `slot` | `value` | 40 | Reads a slot of the contract's lasting state. |
| `SPUT [value]` | `33` | `value slot` | – | 200 | Writes a slot of state. It lasts only if the transaction commits. |

### Control

| Instruction | Code | Before | After | Fuel | What it does |
| --- | --- | --- | --- | --- | --- |
| `JUMP label` | `40` | – | – | 4 | Continues at a label. |
| `JUMPIF label` | `41` | `cond` | – | 5 | Continues at a label if cond is non-zero. |
| `CALL label` | `42` | – | – | 6 | Jumps to a label and remembers where to return. |
| `RET` | `43` | – | – | 4 | Returns to the instruction after the last CALL. |
| `REQUIRE` | `44` | `cond` | – | 3 | Reverts the transaction if cond is zero. |
| `HALT` | `45` | – | – | 1 | Ends successfully and commits every change. |
| `REVERT` | `46` | – | – | 1 | Ends in failure and discards every change. |

### Context

| Instruction | Code | Before | After | Fuel | What it does |
| --- | --- | --- | --- | --- | --- |
| `ARG n` | `50` | – | `value` | 2 | Pushes the nth transaction argument, counting from 0. |
| `CALLER` | `51` | – | `address` | 2 | Pushes the address that signed the transaction. |
| `THIS` | `52` | – | `address` | 2 | Pushes the contract's own address. |
| `VALUE` | `53` | – | `amount` | 2 | Pushes the amount sent with the transaction. |
| `TXHASH` | `54` | – | `digest` | 2 | Pushes the digest that the sender signed. |
| `BALANCE [value]` | `55` | `address` | `amount` | 40 | Pushes the balance of an address. |

### Crypto

| Instruction | Code | Before | After | Fuel | What it does |
| --- | --- | --- | --- | --- | --- |
| `HASH n` | `60` | `w1 … wn` | `digest` | 30 + 6n | Replaces the top n words with their SHA3-256 digest. |
| `VERIFY_ED [value]` | `61` | `witness digest signer` | `ok` | 12000 | 1 if the witness is signer's Ed25519 signature over digest, otherwise 0. |
| `VERIFY_PQ [value]` | `62` | `witness digest signer` | `ok` | 24000 | 1 if the witness is signer's ML-DSA-44 signature over digest, otherwise 0. |

### Value

| Instruction | Code | Before | After | Fuel | What it does |
| --- | --- | --- | --- | --- | --- |
| `TRANSFER [value]` | `70` | `amount to` | – | 300 | Moves funds from the contract to an address. Traps if it holds too little. |
| `EMIT n` | `71` | `w1 … wn` | – | 30 + 8n | Records the top n words as an event in the receipt. |
