# Language

A `.qvm` file is a list of instructions, one on each line. It is assembled to bytecode exactly as written.

```qvm
; Everything after a semicolon is a comment.
.const LIMIT 1_000          ; a name for a number
.slot owner = @alice        ; a named slot of lasting state
.slot total                 ; starts at zero

start:                      ; a label
    PUSH 5
    ADD 1
    JUMPIF start
    HALT
```

Instruction names can be upper or lower case. Other names are case-sensitive.

## Values

Every value is an unsigned 256-bit whole number. There are no negative numbers or fractions.

| Written as | Meaning |
| --- | --- |
| `250`, `1_000` | Decimal. Underscores are ignored |
| `0xff` | Hexadecimal |
| `"paid"` | Text of up to 32 bytes, read as one big-endian number |
| `@alice` | The address of an account in this session |
| `LIMIT` | A constant |
| `owner` | A slot's number, not its contents. Use `SGET owner` to read it |

Values larger than 64 bits are printed in hexadecimal.

## Directives

`.const NAME value` names a value. `.slot NAME` and `.slot NAME = value` reserve the next slot of contract state, counting from 0, and can give it a starting value.

Starting values are part of the deployment, not the bytecode. A name must be defined above the line that uses it. Labels are the exception and can be used before they appear.

## Values on the same line

Most instructions take their inputs from the stack. As a shorthand you can write the topmost one after the name:

```qvm
    SGET total
    ADD 1
    SPUT total
```

is the same as

```qvm
    PUSH 0              ; total is slot 0
    SGET
    PUSH 1
    ADD
    PUSH 0
    SPUT
```

Each shorthand line is two instructions, and stepping through it takes two steps.

## Order of inputs

The first value pushed is the first operand, so this leaves 7:

```qvm
    PUSH 10
    PUSH 3
    SUB
```

For instructions that write, the destination goes on top: `STORE` takes a value and then an address, and `TRANSFER` takes an amount and then a recipient.

## Subroutines

`CALL` remembers where to come back to and `RET` goes there. Inputs and results stay on the stack.

```qvm
    PUSH 6
    CALL square
    HALT

square:                 ; takes n, leaves n × n
    DUP 1
    MUL
    RET
```

## Bytecode

Bytecode starts with the four bytes `QVM1`. Each instruction is then one opcode byte followed by its operand:

| Operand | Encoding |
| --- | --- |
| `PUSH` value | A length from 0 to 32, then that many big-endian bytes with no leading zeros |
| Count or index | One byte |
| Label | Two big-endian bytes giving an instruction number |

Before a program can run, every operand is range-checked and every jump is checked to land on an instruction. A program has only one valid encoding, so its address is unambiguous.
