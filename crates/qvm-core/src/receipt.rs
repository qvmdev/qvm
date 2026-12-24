//! Receipts: a full record of one transaction that anyone can run again.

use crate::isa::Program;
use crate::ledger::{SignedTransaction, World};
use crate::vm::{Execution, Rejection, Status, Trap};
use crate::{ENGINE, Hex, NETWORK, Word, crypto};
use serde::{Deserialize, Serialize};

pub const FORMAT: &str = "qvm-receipt/1";

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "status")]
pub enum Outcome {
    /// Every change was applied.
    Committed,
    /// The program was stopped at `pc`. Nothing was applied.
    Reverted { reason: Trap, message: String, pc: usize },
    /// The transaction was refused before it ran. Nothing was applied.
    Rejected { reason: Rejection, message: String },
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Receipt {
    pub format: String,
    pub engine: String,
    pub network: String,
    /// Hash of the fields that `replay` reproduces.
    pub id: Word,
    pub outcome: Outcome,
    pub fuel_used: u64,
    pub steps: u64,
    pub events: Vec<Vec<Word>>,
    pub transaction_digest: Word,
    pub transaction_bytes: usize,
    pub state_root_before: Word,
    pub state_root_after: Word,
    pub bytecode: Hex,
    pub signed_transaction: SignedTransaction,
    /// The whole state before the transaction, which is what makes a replay possible.
    pub state_before: World,
}

impl Receipt {
    fn new(world: &World, program: &Program, signed: SignedTransaction, outcome: Outcome, run: Option<&Execution>) -> Self {
        let before = world.root();
        let after = match (&outcome, run) {
            (Outcome::Committed, Some(run)) => run.pending().root(),
            _ => before,
        };
        let mut receipt = Receipt {
            format: FORMAT.into(),
            engine: ENGINE.into(),
            network: NETWORK.into(),
            id: Word::ZERO,
            fuel_used: run.map_or(0, |r| r.fuel_used),
            steps: run.map_or(0, |r| r.steps),
            events: match (&outcome, run) {
                (Outcome::Committed, Some(run)) => run.events.clone(),
                _ => Vec::new(),
            },
            outcome,
            transaction_digest: signed.transaction.digest(),
            transaction_bytes: signed.size(),
            state_root_before: before,
            state_root_after: after,
            bytecode: Hex(program.encode()),
            signed_transaction: signed,
            state_before: world.clone(),
        };
        receipt.id = receipt.compute_id();
        receipt
    }

    fn compute_id(&self) -> Word {
        let blank = Receipt { id: Word::ZERO, ..self.clone() };
        crypto::hash("qvm/receipt/v1", &[&serde_json::to_vec(&blank).unwrap_or_default()])
    }

    pub fn rejected(world: &World, program: &Program, signed: SignedTransaction, why: Rejection) -> Self {
        let outcome = Outcome::Rejected { message: why.to_string(), reason: why };
        Self::new(world, program, signed, outcome, None)
    }

    /// The receipt of a stopped execution, or None while it is still running.
    /// `world` must be the committed world from before it was applied.
    pub fn finished(world: &World, run: &Execution) -> Option<Self> {
        let outcome = match &run.status {
            Status::Running => return None,
            Status::Halted => Outcome::Committed,
            Status::Trapped(trap) => Outcome::Reverted { message: trap.to_string(), reason: trap.clone(), pc: run.pc },
        };
        Some(Self::new(world, run.program(), run.signed().clone(), outcome, Some(run)))
    }
}

/// Runs a transaction from start to finish and applies it if it succeeds.
pub fn process(world: &mut World, program: &Program, signed: SignedTransaction) -> Receipt {
    match Execution::begin(world, program, signed.clone()) {
        Err(why) => Receipt::rejected(world, program, signed, why),
        Ok(mut run) => {
            run.run();
            let receipt = Receipt::finished(world, &run).expect("run() returns only once the program has stopped");
            run.commit(world);
            receipt
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Check {
    pub name: &'static str,
    pub ok: bool,
}

/// Runs a receipt's transaction again from its recorded state and compares every
/// field. This shows that the receipt is what this engine produces. It does not show
/// who made it or when.
pub fn replay(receipt: &Receipt) -> Result<Vec<Check>, String> {
    if receipt.format != FORMAT {
        return Err(format!("unknown receipt format `{}`", receipt.format));
    }
    if receipt.engine != ENGINE {
        return Err(format!("this receipt was made by engine {}, and this is {ENGINE}", receipt.engine));
    }
    let program = Program::decode(&receipt.bytecode.0)?;
    let again = process(&mut receipt.state_before.clone(), &program, receipt.signed_transaction.clone());
    let check = |name, ok| Check { name, ok };
    Ok(vec![
        check("Sender signature agrees with the outcome", {
            let valid = receipt.signed_transaction.signature_is_valid();
            match &receipt.outcome {
                Outcome::Rejected { reason: Rejection::InvalidSignature, .. } => !valid,
                Outcome::Rejected { .. } => true,
                _ => valid,
            }
        }),
        check("State before matches its root", again.state_root_before == receipt.state_root_before),
        check("Same outcome", again.outcome == receipt.outcome),
        check("Same fuel and steps", (again.fuel_used, again.steps) == (receipt.fuel_used, receipt.steps)),
        check("Same events", again.events == receipt.events),
        check("Same state after", again.state_root_after == receipt.state_root_after),
        check("Receipt id covers these contents", again == *receipt),
    ])
}
