#![allow(dead_code)]
use qvm_core::asm::assemble;
use qvm_core::crypto::{KeyPair, Scheme};
use qvm_core::isa::Program;
use qvm_core::ledger::{Account, SignedTransaction, Transaction, World};
use qvm_core::receipt::{Receipt, process};
use qvm_core::vm::{Execution, Status, Trap};
use qvm_core::{Hex, Word};
use std::collections::BTreeMap;

pub fn w(n: u64) -> Word {
    Word::from(n)
}

pub fn program(source: &str) -> Program {
    assemble(source, &BTreeMap::new()).unwrap_or_else(|e| panic!("{e:?}\n{source}")).program
}

/// One Ed25519 user with 1,000 and a contract with 500.
pub struct Fixture {
    pub key: KeyPair,
    pub program: Program,
    pub world: World,
}

impl Fixture {
    pub fn new(program: Program) -> Self {
        let key = KeyPair::from_seed(Scheme::Ed25519, &[1; 32]);
        let mut world = World::default();
        world.0.insert(key.address(), Account { balance: w(1000), ..Default::default() });
        world.0.insert(program.address(), Account { balance: w(500), contract: true, ..Default::default() });
        Fixture { key, program, world }
    }
    pub fn transaction(&self) -> Transaction {
        Transaction {
            scheme: self.key.scheme(),
            public_key: Hex(self.key.public_key().to_vec()),
            nonce: self.world.nonce(self.key.address()),
            contract: self.program.address(),
            value: w(0),
            fuel_limit: 100_000,
            args: vec![w(7), w(9)],
        }
    }
    pub fn sign(&self, tx: Transaction) -> SignedTransaction {
        SignedTransaction::sign(tx, &self.key).unwrap()
    }
    pub fn send(&mut self, tx: Transaction) -> Receipt {
        let signed = self.sign(tx);
        process(&mut self.world, &self.program, signed)
    }
    pub fn start(&self) -> Execution {
        Execution::begin(&self.world, &self.program, self.sign(self.transaction())).unwrap()
    }
}

pub fn run(source: &str) -> Execution {
    let mut run = Fixture::new(program(source)).start();
    run.run();
    run
}
/// The stack a program leaves behind when it halts.
pub fn stack(source: &str) -> Vec<Word> {
    let run = run(&format!("{source}\nHALT"));
    assert_eq!(run.status, Status::Halted, "{source}");
    run.stack
}
pub fn trap(source: &str) -> Trap {
    match run(source).status {
        Status::Trapped(t) => t,
        s => panic!("{s:?}: {source}"),
    }
}
