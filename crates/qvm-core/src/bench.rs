//! Timing. The browser and the command line run this same code and differ only in
//! the clock they pass in. Nothing here has a default or an expected result.

use crate::Word;
use crate::crypto::{self, KeyPair, Scheme};
use crate::isa::{Instr, Op, Program};
use crate::ledger::{Account, SignedTransaction, Transaction, World};
use crate::receipt::{Outcome, process};
use crate::vm::MAX_FUEL;
use crate::{Hex, asm};
use serde::Serialize;
use std::collections::BTreeMap;
use std::hint::black_box;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Operation {
    KeyGeneration,
    Sign,
    Verify,
    /// Check, run and commit a transaction whose contract only halts.
    Transaction,
    /// One simple instruction, averaged over a long loop. Needs no scheme.
    Instruction,
}

impl Operation {
    pub const SIGNED: [Operation; 4] = [Operation::KeyGeneration, Operation::Sign, Operation::Verify, Operation::Transaction];

    pub fn name(self) -> &'static str {
        match self {
            Operation::KeyGeneration => "keygen",
            Operation::Sign => "sign",
            Operation::Verify => "verify",
            Operation::Transaction => "transaction",
            Operation::Instruction => "instruction",
        }
    }
    pub fn parse(name: &str) -> Option<Self> {
        Self::SIGNED.into_iter().chain([Operation::Instruction]).find(|o| o.name() == name)
    }
}

/// Times are in microseconds per operation.
#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Measurement {
    pub operation: &'static str,
    pub scheme: Option<Scheme>,
    /// How many operations each sample averages over.
    pub batch: u64,
    pub median: f64,
    pub p10: f64,
    pub p90: f64,
    pub samples: Vec<f64>,
}

const SAMPLES: usize = 40;

/// Measures one operation for roughly `budget` milliseconds. `now` returns milliseconds.
///
/// Browser clocks are coarse, so each sample times a batch of operations. The batch
/// size is found by doubling until a batch takes a fair share of the budget; those
/// warm-up runs are not counted.
pub fn measure(operation: Operation, scheme: Scheme, budget: f64, now: impl Fn() -> f64) -> Result<Measurement, String> {
    let (mut work, per_call) = workload(operation, scheme)?;
    let mut time = |batch: u64| {
        let start = now();
        for _ in 0..batch {
            work();
        }
        now() - start
    };
    let target = (budget / SAMPLES as f64).max(1.0);
    let mut batch = 1u64;
    while time(batch) < target * 0.7 && batch < 1 << 24 {
        batch *= 2;
    }
    let per_operation = 1000.0 / (batch * per_call) as f64;
    let samples: Vec<f64> = (0..SAMPLES).map(|_| time(batch) * per_operation).collect();
    let mut sorted = samples.clone();
    sorted.sort_by(f64::total_cmp);
    let at = |q: f64| sorted[((SAMPLES - 1) as f64 * q).round() as usize];
    Ok(Measurement {
        operation: operation.name(),
        scheme: (operation != Operation::Instruction).then_some(scheme),
        batch: batch * per_call,
        median: (sorted[SAMPLES / 2 - 1] + sorted[SAMPLES / 2]) / 2.0,
        p10: at(0.1),
        p90: at(0.9),
        samples,
    })
}

type Work = Box<dyn FnMut()>;

/// The code to time, and how many operations one call of it performs.
fn workload(operation: Operation, scheme: Scheme) -> Result<(Work, u64), String> {
    let key = KeyPair::generate(scheme)?;
    // A new message each time: how long ML-DSA takes to sign depends on the message.
    let mut counter = 0u64;
    let mut message = move || {
        counter += 1;
        crypto::hash("qvm/bench/v1", &[&counter.to_be_bytes()]).to_bytes()
    };
    Ok(match operation {
        Operation::KeyGeneration => (Box::new(move || drop(black_box(KeyPair::from_seed(scheme, &message())))), 1),
        Operation::Sign => (Box::new(move || drop(black_box(key.sign(&message())))), 1),
        Operation::Verify => {
            let signed = (0..16).map(|_| message()).map(|m| key.sign(&m).map(|s| (m, s))).collect::<Result<Vec<_>, _>>()?;
            let mut next = signed.into_iter().cycle();
            let work = move || {
                if let Some((message, signature)) = next.next() {
                    assert!(black_box(crypto::verify(scheme, key.public_key(), &message, &signature)));
                }
            };
            (Box::new(work), 1)
        }
        Operation::Transaction => {
            let program = Program::new(vec![Instr { op: Op::Halt, arg: Word::ZERO }])?;
            let (world, signed) = setup(&key, &program, 100_000)?;
            (Box::new(move || run(&world, &program, &signed)), 1)
        }
        Operation::Instruction => {
            const ROUNDS: u64 = 20_000;
            let source = format!("PUSH {ROUNDS}\nagain:\nSUB 1\nDUP 1\nJUMPIF again\nHALT");
            let program = asm::assemble(&source, &BTreeMap::new()).map_err(|e| format!("{e:?}"))?.program;
            let (world, signed) = setup(&key, &program, MAX_FUEL)?;
            // Four instructions a round, and enough rounds that the rest hardly counts.
            (Box::new(move || run(&world, &program, &signed)), ROUNDS * 4)
        }
    })
}

fn setup(key: &KeyPair, program: &Program, fuel_limit: u64) -> Result<(World, SignedTransaction), String> {
    let mut world = World::default();
    world.0.insert(program.address(), Account { contract: true, ..Account::default() });
    let transaction = Transaction {
        scheme: key.scheme(),
        public_key: Hex(key.public_key().to_vec()),
        nonce: 0,
        contract: program.address(),
        value: Word::ZERO,
        fuel_limit,
        args: Vec::new(),
    };
    Ok((world, SignedTransaction::sign(transaction, key)?))
}

fn run(world: &World, program: &Program, signed: &SignedTransaction) {
    let receipt = process(&mut world.clone(), program, signed.clone());
    assert!(matches!(black_box(receipt).outcome, Outcome::Committed));
}
