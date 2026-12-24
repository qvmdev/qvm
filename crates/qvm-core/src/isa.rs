//! The instruction set, its bytecode encoding and its metering table.

use crate::{Word, crypto};
use serde::Serialize;

pub const MAX_INSTRUCTIONS: usize = 4096;
const MAGIC: &[u8; 4] = b"QVM1";

/// What follows an opcode in the bytecode.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Operand {
    None,
    /// A 256-bit value.
    Word,
    /// A small count or index with an inclusive range.
    Small {
        min: u8,
        max: u8,
    },
    /// An instruction index, written as a label.
    Label,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Spec {
    #[serde(skip)]
    pub op: Op,
    pub code: u8,
    pub name: &'static str,
    pub group: &'static str,
    pub operand: Operand,
    /// Whether the assembler accepts `NAME value` as short for `PUSH value`, `NAME`.
    pub shorthand: bool,
    /// Fuel charged before the instruction runs, not counting per-item charges.
    pub fuel: u64,
    pub before: &'static str,
    pub after: &'static str,
    pub summary: &'static str,
}

macro_rules! instructions {
    ($($op:ident $code:literal $name:literal $group:literal $operand:expr, $short:literal, $fuel:expr, $before:literal => $after:literal, $summary:literal;)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(u8)]
        pub enum Op { $($op = $code),* }

        pub const SPECS: &[Spec] = &[$(Spec {
            op: Op::$op, code: $code, name: $name, group: $group, operand: $operand, shorthand: $short,
            fuel: $fuel, before: $before, after: $after, summary: $summary,
        }),*];

        impl Op {
            pub fn spec(self) -> &'static Spec {
                const fn index(op: Op) -> usize {
                    let mut i = 0;
                    while i < SPECS.len() {
                        if SPECS[i].code == op as u8 { return i }
                        i += 1;
                    }
                    unreachable!()
                }
                match self { $(Op::$op => { const I: usize = index(Op::$op); &SPECS[I] })* }
            }
        }
    };
}

/// Fuel for one signature check, chosen so that fuel roughly follows measured time
/// next to simple instructions. `docs/benchmarks.md` shows the measurements.
pub const FUEL_VERIFY_ED: u64 = 12_000;
pub const FUEL_VERIFY_PQ: u64 = 24_000;
/// Fuel per extra word for HASH and EMIT, and per word of memory first touched.
pub const FUEL_PER_HASHED_WORD: u64 = 6;
pub const FUEL_PER_EVENT_WORD: u64 = 8;
pub const FUEL_PER_MEMORY_WORD: u64 = 1;

use Operand::{Label, None as No, Small, Word as Wide};

instructions! {
    Push     0x01 "PUSH"      "Stack"      Wide, false, 2, "" => "value", "Puts a value on the stack.";
    Pop      0x02 "POP"       "Stack"      No, false, 1, "a" => "", "Removes the top value.";
    Dup      0x03 "DUP"       "Stack"      Small { min: 1, max: 16 }, false, 2, "… a …" => "… a … a", "Copies the nth value from the top. `DUP 1` copies the top.";
    Swap     0x04 "SWAP"      "Stack"      Small { min: 1, max: 16 }, false, 2, "a … b" => "b … a", "Swaps the top with the value n places below it.";
    Add      0x10 "ADD"       "Arithmetic" No, true, 3, "a b" => "a+b", "Adds. Traps on overflow.";
    Sub      0x11 "SUB"       "Arithmetic" No, true, 3, "a b" => "a-b", "Subtracts. Traps if the result would be negative.";
    Mul      0x12 "MUL"       "Arithmetic" No, true, 5, "a b" => "a×b", "Multiplies. Traps on overflow.";
    Div      0x13 "DIV"       "Arithmetic" No, true, 5, "a b" => "a÷b", "Divides, rounding down. Traps on zero.";
    Mod      0x14 "MOD"       "Arithmetic" No, true, 5, "a b" => "a mod b", "Remainder. Traps on zero.";
    Eq       0x20 "EQ"        "Logic"      No, true, 3, "a b" => "a=b", "1 if equal, otherwise 0.";
    Lt       0x21 "LT"        "Logic"      No, true, 3, "a b" => "a<b", "1 if a is less than b, otherwise 0.";
    Gt       0x22 "GT"        "Logic"      No, true, 3, "a b" => "a>b", "1 if a is greater than b, otherwise 0.";
    And      0x23 "AND"       "Logic"      No, false, 3, "a b" => "a∧b", "1 if both are non-zero, otherwise 0.";
    Or       0x24 "OR"        "Logic"      No, false, 3, "a b" => "a∨b", "1 if either is non-zero, otherwise 0.";
    Not      0x25 "NOT"       "Logic"      No, false, 3, "a" => "¬a", "1 if zero, otherwise 0.";
    Load     0x30 "LOAD"      "Memory"     No, true, 3, "addr" => "value", "Reads a word of memory. Untouched memory is zero.";
    Store    0x31 "STORE"     "Memory"     No, true, 3, "value addr" => "", "Writes a word of memory. Memory is cleared after every transaction.";
    Sget     0x32 "SGET"      "State"      No, true, 40, "slot" => "value", "Reads a slot of the contract's lasting state.";
    Sput     0x33 "SPUT"      "State"      No, true, 200, "value slot" => "", "Writes a slot of state. It lasts only if the transaction commits.";
    Jump     0x40 "JUMP"      "Control"    Label, false, 4, "" => "", "Continues at a label.";
    JumpIf   0x41 "JUMPIF"    "Control"    Label, false, 5, "cond" => "", "Continues at a label if cond is non-zero.";
    Call     0x42 "CALL"      "Control"    Label, false, 6, "" => "", "Jumps to a label and remembers where to return.";
    Ret      0x43 "RET"       "Control"    No, false, 4, "" => "", "Returns to the instruction after the last CALL.";
    Require  0x44 "REQUIRE"   "Control"    No, false, 3, "cond" => "", "Reverts the transaction if cond is zero.";
    Halt     0x45 "HALT"      "Control"    No, false, 1, "" => "", "Ends successfully and commits every change.";
    Revert   0x46 "REVERT"    "Control"    No, false, 1, "" => "", "Ends in failure and discards every change.";
    Arg      0x50 "ARG"       "Context"    Small { min: 0, max: 15 }, false, 2, "" => "value", "Pushes the nth transaction argument, counting from 0.";
    Caller   0x51 "CALLER"    "Context"    No, false, 2, "" => "address", "Pushes the address that signed the transaction.";
    This     0x52 "THIS"      "Context"    No, false, 2, "" => "address", "Pushes the contract's own address.";
    Value    0x53 "VALUE"     "Context"    No, false, 2, "" => "amount", "Pushes the amount sent with the transaction.";
    TxHash   0x54 "TXHASH"    "Context"    No, false, 2, "" => "digest", "Pushes the digest that the sender signed.";
    Balance  0x55 "BALANCE"   "Context"    No, true, 40, "address" => "amount", "Pushes the balance of an address.";
    Hash     0x60 "HASH"      "Crypto"     Small { min: 1, max: 8 }, false, 30, "w1 … wn" => "digest", "Replaces the top n words with their SHA3-256 digest.";
    VerifyEd 0x61 "VERIFY_ED" "Crypto"     No, true, FUEL_VERIFY_ED, "witness digest signer" => "ok", "1 if the witness is signer's Ed25519 signature over digest, otherwise 0.";
    VerifyPq 0x62 "VERIFY_PQ" "Crypto"     No, true, FUEL_VERIFY_PQ, "witness digest signer" => "ok", "1 if the witness is signer's ML-DSA-44 signature over digest, otherwise 0.";
    Transfer 0x70 "TRANSFER"  "Value"      No, true, 300, "amount to" => "", "Moves funds from the contract to an address. Traps if it holds too little.";
    Emit     0x71 "EMIT"      "Value"      Small { min: 1, max: 4 }, false, 30, "w1 … wn" => "", "Records the top n words as an event in the receipt.";
}

impl Op {
    pub fn from_code(code: u8) -> Option<Op> {
        SPECS.iter().find(|s| s.code == code).map(|s| s.op)
    }
    pub fn from_name(name: &str) -> Option<Op> {
        SPECS.iter().find(|s| s.name.eq_ignore_ascii_case(name)).map(|s| s.op)
    }
}

/// One instruction. `arg` is zero for instructions that take no operand.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Instr {
    pub op: Op,
    pub arg: Word,
}

impl Instr {
    /// The operand of an instruction whose operand is a count, index or label.
    /// `Program::new` has already checked that it is small.
    pub fn small(self) -> usize {
        self.arg.to_u64().unwrap_or(u64::MAX) as usize
    }
}

impl std::fmt::Display for Instr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.op.spec().operand {
            No => f.write_str(self.op.spec().name),
            Label => write!(f, "{} L{}", self.op.spec().name, self.arg),
            _ => write!(f, "{} {}", self.op.spec().name, self.arg),
        }
    }
}

/// A checked sequence of instructions: every operand is in range and every jump
/// lands on an instruction. A `Program` cannot be built any other way.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Program(Vec<Instr>);

impl Program {
    pub fn new(code: Vec<Instr>) -> Result<Self, String> {
        if code.is_empty() {
            return Err("the program has no instructions".into());
        }
        if code.len() > MAX_INSTRUCTIONS {
            return Err(format!("the program has {} instructions; the limit is {MAX_INSTRUCTIONS}", code.len()));
        }
        for (i, instr) in code.iter().enumerate() {
            let n = instr.arg.to_u64();
            let ok = match instr.op.spec().operand {
                No => instr.arg.is_zero(),
                Wide => true,
                Small { min, max } => n.is_some_and(|n| (min.into()..=max.into()).contains(&n)),
                Label => n.is_some_and(|n| n < code.len() as u64),
            };
            if !ok {
                return Err(format!("instruction {i} ({}) has an operand out of range", instr.op.spec().name));
            }
        }
        Ok(Program(code))
    }

    pub fn code(&self) -> &[Instr] {
        &self.0
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        for instr in &self.0 {
            out.push(instr.op as u8);
            match instr.op.spec().operand {
                No => {}
                Wide => {
                    let bytes = instr.arg.trimmed();
                    out.push(bytes.len() as u8);
                    out.extend(bytes);
                }
                Small { .. } => out.push(instr.small() as u8),
                Label => out.extend((instr.small() as u16).to_be_bytes()),
            }
        }
        out
    }

    /// Reads bytecode. Each program has exactly one valid encoding.
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut rest = bytes.strip_prefix(MAGIC).ok_or("not QVM bytecode")?;
        let mut take = |n: usize| -> Result<&[u8], String> {
            let (head, tail) = rest.split_at_checked(n).ok_or("the bytecode ends in the middle of an instruction")?;
            rest = tail;
            Ok(head)
        };
        let mut code = Vec::new();
        while let Ok(op) = take(1) {
            let op = Op::from_code(op[0]).ok_or_else(|| format!("unknown opcode 0x{:02x}", op[0]))?;
            let raw = match op.spec().operand {
                No => &[][..],
                Wide => {
                    let len = take(1)?[0] as usize;
                    take(len)?
                }
                Small { .. } => take(1)?,
                Label => take(2)?,
            };
            if op.spec().operand == Wide && raw.first() == Some(&0) {
                return Err("a pushed value has leading zeros".into());
            }
            let arg = Word::from_slice(raw).ok_or("a pushed value is longer than 32 bytes")?;
            code.push(Instr { op, arg });
        }
        Program::new(code)
    }

    /// The contract address: a hash of the bytecode.
    pub fn address(&self) -> Word {
        crypto::hash("qvm/contract/v1", &[&self.encode()])
    }

    /// Source text that assembles back to this exact program.
    pub fn disassemble(&self) -> String {
        let targets: std::collections::BTreeSet<usize> =
            self.0.iter().filter(|i| i.op.spec().operand == Label).map(|i| i.small()).collect();
        self.0
            .iter()
            .enumerate()
            .map(|(i, instr)| {
                let label = if targets.contains(&i) { format!("L{i}:\n") } else { String::new() };
                format!("{label}    {instr}\n")
            })
            .collect()
    }
}
