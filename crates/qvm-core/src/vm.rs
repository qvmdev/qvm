//! The machine, and the rule that failed executions change nothing.
//!
//! [`Execution::begin`] borrows the committed [`World`] only to check the
//! transaction and copy it. Every instruction acts on that copy. The one function
//! that can write to the committed world is [`Execution::commit`], and it does so
//! only after `HALT`.

use crate::Word;
use crate::crypto::{self, Scheme};
use crate::isa::{self, Instr, Op, Program};
use crate::ledger::{MAX_ARGS, MAX_WITNESSES, SignedTransaction, World};
use serde::{Deserialize, Serialize};
use std::fmt;

pub const MAX_STACK: usize = 256;
pub const MAX_MEMORY: usize = 1024;
pub const MAX_CALLS: usize = 64;
pub const MAX_EVENTS: usize = 64;
pub const MAX_STEPS: u64 = 1_000_000;
pub const MAX_FUEL: u64 = 10_000_000;
/// One unit of fuel pays for this many bytes of transaction.
pub const BYTES_PER_FUEL: usize = 16;

/// Why a transaction was refused before any instruction ran.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Rejection {
    InvalidSignature,
    WrongNonce,
    UnknownContract,
    TooLarge,
    FuelLimit,
    InsufficientFunds,
}

impl fmt::Display for Rejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Rejection::InvalidSignature => "the sender's signature does not match this transaction",
            Rejection::WrongNonce => "the nonce is not the sender's next one",
            Rejection::UnknownContract => "there is no such contract",
            Rejection::TooLarge => "the transaction has too many arguments or witnesses",
            Rejection::FuelLimit => "the fuel limit is above the maximum or does not cover the signature and size",
            Rejection::InsufficientFunds => "the sender does not hold the amount sent",
        })
    }
}

/// Why a running program was stopped.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Trap {
    StackUnderflow,
    StackOverflow,
    ArithmeticOverflow,
    DivisionByZero,
    MemoryOutOfRange,
    MissingArgument,
    CallDepth,
    ReturnWithoutCall,
    InsufficientFunds,
    StateFull,
    TooManyEvents,
    RequirementFailed,
    Reverted,
    OutOfFuel,
    StepLimit,
    MissingHalt,
}

impl fmt::Display for Trap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Trap::StackUnderflow => "the stack does not hold enough values",
            Trap::StackOverflow => "the stack is full (256 values)",
            Trap::ArithmeticOverflow => "the result does not fit in an unsigned 256-bit word",
            Trap::DivisionByZero => "division by zero",
            Trap::MemoryOutOfRange => "the address is outside memory (0 to 1023)",
            Trap::MissingArgument => "the transaction has no such argument",
            Trap::CallDepth => "too many nested calls (64)",
            Trap::ReturnWithoutCall => "RET without a CALL to return to",
            Trap::InsufficientFunds => "the contract does not hold that much",
            Trap::StateFull => "the contract's state is full (1024 slots)",
            Trap::TooManyEvents => "too many events (64)",
            Trap::RequirementFailed => "a requirement was not met",
            Trap::Reverted => "the contract reverted",
            Trap::OutOfFuel => "the transaction ran out of fuel",
            Trap::StepLimit => "the transaction ran for 1,000,000 instructions",
            Trap::MissingHalt => "the program ran past its last instruction without HALT",
        })
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Status {
    Running,
    Halted,
    Trapped(Trap),
}

/// What one instruction did, for traces.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Step {
    pub pc: usize,
    pub instr: Instr,
    pub fuel: u64,
    pub note: Option<String>,
}

/// A transaction in progress.
#[derive(Clone)]
pub struct Execution {
    program: Program,
    signed: SignedTransaction,
    digest: Word,
    sender: Word,
    contract: Word,
    root_before: Word,
    working: World,
    pub status: Status,
    pub pc: usize,
    pub stack: Vec<Word>,
    pub memory: Vec<Word>,
    pub calls: Vec<usize>,
    pub events: Vec<Vec<Word>>,
    pub fuel_used: u64,
    pub steps: u64,
}

/// Fuel charged before the first instruction, for the sender's signature and for size.
pub fn intrinsic_fuel(signed: &SignedTransaction) -> u64 {
    let check = match signed.transaction.scheme {
        Scheme::Ed25519 => isa::FUEL_VERIFY_ED,
        Scheme::MlDsa44 => isa::FUEL_VERIFY_PQ,
    };
    check + signed.size().div_ceil(BYTES_PER_FUEL) as u64
}

impl Execution {
    /// Checks a transaction against the committed world and prepares to run it.
    pub fn begin(world: &World, program: &Program, signed: SignedTransaction) -> Result<Self, Rejection> {
        let tx = &signed.transaction;
        if tx.args.len() > MAX_ARGS || signed.witnesses.len() > MAX_WITNESSES {
            return Err(Rejection::TooLarge);
        }
        if !signed.signature_is_valid() {
            return Err(Rejection::InvalidSignature);
        }
        if tx.contract != program.address() || !world.0.get(&tx.contract).is_some_and(|a| a.contract) {
            return Err(Rejection::UnknownContract);
        }
        let sender = tx.sender();
        if tx.nonce != world.nonce(sender) {
            return Err(Rejection::WrongNonce);
        }
        let fuel_used = intrinsic_fuel(&signed);
        if tx.fuel_limit > MAX_FUEL || fuel_used > tx.fuel_limit {
            return Err(Rejection::FuelLimit);
        }
        let mut working = world.clone();
        if !working.transfer(sender, tx.contract, tx.value) {
            return Err(Rejection::InsufficientFunds);
        }
        // Without this a transaction could be committed twice.
        let nonce = tx.nonce.checked_add(1).ok_or(Rejection::WrongNonce)?;
        working.0.entry(sender).or_default().nonce = nonce;
        Ok(Execution {
            program: program.clone(),
            digest: tx.digest(),
            sender,
            contract: tx.contract,
            root_before: world.root(),
            working,
            status: Status::Running,
            pc: 0,
            stack: Vec::new(),
            memory: Vec::new(),
            calls: Vec::new(),
            events: Vec::new(),
            fuel_used,
            steps: 0,
            signed,
        })
    }

    pub fn signed(&self) -> &SignedTransaction {
        &self.signed
    }
    pub fn program(&self) -> &Program {
        &self.program
    }
    /// The state as it would be if the transaction committed now.
    pub fn pending(&self) -> &World {
        &self.working
    }

    /// Runs one instruction. Returns None once the program has stopped.
    pub fn step(&mut self) -> Option<Step> {
        if self.status != Status::Running {
            return None;
        }
        let pc = self.pc;
        let Some(&instr) = self.program.code().get(pc) else {
            self.status = Status::Trapped(Trap::MissingHalt);
            return None;
        };
        let fuel_before = self.fuel_used;
        let mut note = None;
        if let Err(trap) = self.execute(instr, &mut note) {
            self.status = Status::Trapped(trap);
        }
        Some(Step { pc, instr, fuel: self.fuel_used - fuel_before, note })
    }

    /// Runs until the program stops. Fuel and the step limit guarantee that it does.
    pub fn run(&mut self) -> &Status {
        while self.step().is_some() {}
        &self.status
    }

    /// Writes the result to the committed world. This happens only if the program
    /// halted and the world is still the one it started from.
    pub fn commit(&self, world: &mut World) -> bool {
        let ok = self.status == Status::Halted && world.root() == self.root_before;
        if ok {
            *world = self.working.clone();
        }
        ok
    }

    fn charge(&mut self, fuel: u64) -> Result<(), Trap> {
        let limit = self.signed.transaction.fuel_limit;
        match self.fuel_used.checked_add(fuel) {
            Some(total) if total <= limit => {
                self.fuel_used = total;
                Ok(())
            }
            _ => {
                self.fuel_used = limit;
                Err(Trap::OutOfFuel)
            }
        }
    }
    fn pop(&mut self) -> Result<Word, Trap> {
        self.stack.pop().ok_or(Trap::StackUnderflow)
    }
    fn pop_many(&mut self, n: usize) -> Result<Vec<Word>, Trap> {
        let at = self.stack.len().checked_sub(n).ok_or(Trap::StackUnderflow)?;
        Ok(self.stack.split_off(at))
    }
    fn push(&mut self, value: impl Into<Word>) -> Result<(), Trap> {
        if self.stack.len() >= MAX_STACK {
            return Err(Trap::StackOverflow);
        }
        self.stack.push(value.into());
        Ok(())
    }
    fn binary(&mut self, f: impl Fn(Word, Word) -> Result<Word, Trap>) -> Result<(), Trap> {
        let (b, a) = (self.pop()?, self.pop()?);
        self.push(f(a, b)?)
    }
    /// Checks an address and grows memory to include it.
    fn memory_at(&mut self, address: Word) -> Result<usize, Trap> {
        let at = address.to_u64().filter(|a| *a < MAX_MEMORY as u64).ok_or(Trap::MemoryOutOfRange)? as usize;
        if at >= self.memory.len() {
            self.charge((at + 1 - self.memory.len()) as u64 * isa::FUEL_PER_MEMORY_WORD)?;
            self.memory.resize(at + 1, Word::ZERO);
        }
        Ok(at)
    }
    fn verify(&mut self, scheme: Scheme, note: &mut Option<String>) -> Result<(), Trap> {
        let (signer, digest, index) = (self.pop()?, self.pop()?, self.pop()?);
        let witness = index.to_u64().and_then(|i| self.signed.witnesses.get(usize::try_from(i).ok()?));
        let result = witness.ok_or("there is no such witness").and_then(|w| w.proves(scheme, digest, signer));
        *note = Some(match result {
            Ok(()) => format!("valid {scheme} signature"),
            Err(why) => format!("not valid: {why}"),
        });
        self.push(result.is_ok())
    }

    fn execute(&mut self, instr: Instr, note: &mut Option<String>) -> Result<(), Trap> {
        if self.steps >= MAX_STEPS {
            return Err(Trap::StepLimit);
        }
        self.steps += 1;
        self.charge(instr.op.spec().fuel)?;
        let n = instr.small();
        let mut next = self.pc + 1;
        let overflow = Trap::ArithmeticOverflow;
        match instr.op {
            Op::Push => self.push(instr.arg)?,
            Op::Pop => {
                self.pop()?;
            }
            Op::Dup => {
                let at = self.stack.len().checked_sub(n).ok_or(Trap::StackUnderflow)?;
                self.push(self.stack[at])?;
            }
            Op::Swap => {
                let top = self.stack.len().checked_sub(1).ok_or(Trap::StackUnderflow)?;
                let other = top.checked_sub(n).ok_or(Trap::StackUnderflow)?;
                self.stack.swap(top, other);
            }
            Op::Add => self.binary(|a, b| a.checked_add(b).ok_or(overflow.clone()))?,
            Op::Sub => self.binary(|a, b| a.checked_sub(b).ok_or(overflow.clone()))?,
            Op::Mul => self.binary(|a, b| a.checked_mul(b).ok_or(overflow.clone()))?,
            Op::Div => self.binary(|a, b| a.checked_div(b).ok_or(Trap::DivisionByZero))?,
            Op::Mod => self.binary(|a, b| a.checked_rem(b).ok_or(Trap::DivisionByZero))?,
            Op::Eq => self.binary(|a, b| Ok((a == b).into()))?,
            Op::Lt => self.binary(|a, b| Ok((a < b).into()))?,
            Op::Gt => self.binary(|a, b| Ok((a > b).into()))?,
            Op::And => self.binary(|a, b| Ok((!a.is_zero() && !b.is_zero()).into()))?,
            Op::Or => self.binary(|a, b| Ok((!a.is_zero() || !b.is_zero()).into()))?,
            Op::Not => {
                let a = self.pop()?;
                self.push(a.is_zero())?;
            }
            Op::Load => {
                let address = self.pop()?;
                let at = self.memory_at(address)?;
                self.push(self.memory[at])?;
            }
            Op::Store => {
                let (address, value) = (self.pop()?, self.pop()?);
                let at = self.memory_at(address)?;
                self.memory[at] = value;
            }
            Op::Sget => {
                let slot = self.pop()?;
                self.push(self.working.slot(self.contract, slot))?;
            }
            Op::Sput => {
                let (slot, value) = (self.pop()?, self.pop()?);
                if !self.working.set_slot(self.contract, slot, value) {
                    return Err(Trap::StateFull);
                }
            }
            Op::Jump => next = n,
            Op::JumpIf => {
                if !self.pop()?.is_zero() {
                    next = n;
                }
            }
            Op::Call => {
                if self.calls.len() >= MAX_CALLS {
                    return Err(Trap::CallDepth);
                }
                self.calls.push(next);
                next = n;
            }
            Op::Ret => next = self.calls.pop().ok_or(Trap::ReturnWithoutCall)?,
            Op::Require => {
                if self.pop()?.is_zero() {
                    return Err(Trap::RequirementFailed);
                }
            }
            Op::Halt => {
                self.status = Status::Halted;
                return Ok(());
            }
            Op::Revert => return Err(Trap::Reverted),
            Op::Arg => {
                let arg = *self.signed.transaction.args.get(n).ok_or(Trap::MissingArgument)?;
                self.push(arg)?;
            }
            Op::Caller => self.push(self.sender)?,
            Op::This => self.push(self.contract)?,
            Op::Value => self.push(self.signed.transaction.value)?,
            Op::TxHash => self.push(self.digest)?,
            Op::Balance => {
                let address = self.pop()?;
                self.push(self.working.balance(address))?;
            }
            Op::Hash => {
                self.charge(n as u64 * isa::FUEL_PER_HASHED_WORD)?;
                let words = self.pop_many(n)?;
                self.push(crypto::hash_words(&words))?;
            }
            Op::VerifyEd => self.verify(Scheme::Ed25519, note)?,
            Op::VerifyPq => self.verify(Scheme::MlDsa44, note)?,
            Op::Transfer => {
                let (to, amount) = (self.pop()?, self.pop()?);
                if !self.working.transfer(self.contract, to, amount) {
                    return Err(Trap::InsufficientFunds);
                }
            }
            Op::Emit => {
                self.charge(n as u64 * isa::FUEL_PER_EVENT_WORD)?;
                if self.events.len() >= MAX_EVENTS {
                    return Err(Trap::TooManyEvents);
                }
                let words = self.pop_many(n)?;
                self.events.push(words);
            }
        }
        self.pc = next;
        Ok(())
    }
}
