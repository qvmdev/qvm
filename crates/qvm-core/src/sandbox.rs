//! A single-user session: named accounts with real keys, one deployed contract, and
//! a transaction that can be run a step at a time. The playground and the command
//! line both use this.

use crate::asm::{self, Assembled, Diagnostic, Slot};
use crate::crypto::{self, KeyPair, Scheme};
use crate::ledger::{Account, MAX_ARGS, MAX_WITNESSES, SignedTransaction, Transaction, Witness, World};
use crate::receipt::{Outcome, Receipt};
use crate::vm::{Execution, Status};
use crate::{Hex, Word};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const MAX_ACCOUNTS: usize = 16;
const MAX_TRACE: usize = 400;

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountSetup {
    pub name: String,
    pub scheme: Scheme,
    pub balance: String,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WitnessRequest {
    pub by: String,
    /// What to sign: the transaction itself, or the `HASH` of these values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub over: Option<Vec<String>>,
    /// A signature made earlier, to attach as it is. Without one, a new signature is made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<Hex>,
}

/// A transaction as a person writes it. Amounts and arguments are numbers or `@names`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TransactionRequest {
    pub from: String,
    #[serde(default = "zero")]
    pub value: String,
    #[serde(default)]
    pub args: Vec<String>,
    pub fuel_limit: u64,
    #[serde(default)]
    pub witnesses: Vec<WitnessRequest>,
}

fn zero() -> String {
    "0".into()
}

/// The world a contract starts in, and a first transaction to try.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Scenario {
    pub accounts: Vec<AccountSetup>,
    #[serde(default = "zero")]
    pub contract_balance: String,
    pub transaction: TransactionRequest,
}

/// Damage to do to a transaction after it has been signed.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tamper {
    #[default]
    None,
    /// Flip one bit of the sender's signature.
    Signature,
    /// Flip one bit of the first witness signature.
    Witness,
    /// Raise the amount sent by one.
    Value,
    /// Raise the first argument by one.
    Argument,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Deployed {
    pub contract: Word,
    pub bytecode: Hex,
    pub disassembly: Vec<Listing>,
    pub slots: Vec<Slot>,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Listing {
    pub pc: usize,
    pub line: usize,
    pub text: String,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct TraceEntry {
    pub step: u64,
    pub pc: usize,
    pub line: usize,
    pub text: String,
    pub fuel: u64,
    pub note: Option<String>,
}

/// A committed value next to what the running transaction would make it.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Cell {
    pub name: Option<String>,
    pub key: Word,
    pub committed: Word,
    pub pending: Word,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Holder {
    pub name: String,
    pub scheme: Option<Scheme>,
    pub address: Word,
    pub nonce: u64,
    pub committed: Word,
    pub pending: Word,
}

/// Everything there is to show about the session at one moment.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    /// `idle`, `running`, `committed`, `reverted` or `rejected`.
    pub status: &'static str,
    pub message: Option<String>,
    pub pc: usize,
    pub line: Option<usize>,
    pub steps: u64,
    pub fuel_used: u64,
    pub fuel_limit: u64,
    pub stack: Vec<Word>,
    pub memory: Vec<Word>,
    pub calls: Vec<usize>,
    pub events: Vec<Vec<Word>>,
    pub state: Vec<Cell>,
    pub accounts: Vec<Holder>,
    pub state_root: Word,
    /// The most recent instructions, oldest first.
    pub trace: Vec<TraceEntry>,
}

struct Contract {
    source: Assembled,
    address: Word,
}

#[derive(Default)]
pub struct Sandbox {
    keys: BTreeMap<String, KeyPair>,
    contract: Option<Contract>,
    genesis: World,
    world: World,
    run: Option<Execution>,
    receipt: Option<Receipt>,
    trace: Vec<TraceEntry>,
}

fn one_error(message: impl Into<String>) -> Vec<Diagnostic> {
    vec![Diagnostic { line: 0, column: 0, length: 0, message: message.into() }]
}

impl Sandbox {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn addresses(&self) -> BTreeMap<String, Word> {
        self.keys.iter().map(|(name, key)| (name.clone(), key.address())).collect()
    }

    /// Checks source without deploying it. `names` are the accounts it may mention.
    pub fn check(source: &str, names: &[String]) -> Result<Assembled, Vec<Diagnostic>> {
        asm::assemble(source, &names.iter().map(|n| (n.clone(), Word::ZERO)).collect())
    }

    /// Sets up the accounts, assembles the source and deploys it to a fresh world.
    /// Keys are kept for accounts that already exist. Problems with the setup rather
    /// than the source are reported on line 0. On failure the session is unchanged.
    pub fn deploy(&mut self, source: &str, scenario: &Scenario) -> Result<Deployed, Vec<Diagnostic>> {
        if scenario.accounts.is_empty() || scenario.accounts.len() > MAX_ACCOUNTS {
            return Err(one_error(format!("a session needs between 1 and {MAX_ACCOUNTS} accounts")));
        }
        let mut fresh = BTreeMap::new();
        let mut addresses = BTreeMap::new();
        let mut world = World::default();
        for a in &scenario.accounts {
            if a.name.is_empty() || a.name.len() > 24 || !a.name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return Err(one_error(format!("`{}` is not a usable account name", a.name)));
            }
            let address = match self.keys.get(&a.name) {
                Some(key) if key.scheme() == a.scheme => key.address(),
                _ => {
                    let key = KeyPair::generate(a.scheme).map_err(one_error)?;
                    let address = key.address();
                    fresh.insert(a.name.clone(), key);
                    address
                }
            };
            if addresses.insert(a.name.clone(), address).is_some() {
                return Err(one_error(format!("there are two accounts named `{}`", a.name)));
            }
            let balance = Word::parse(&a.balance).map_err(one_error)?;
            world.0.insert(address, Account { balance, ..Account::default() });
        }
        let source = asm::assemble(source, &addresses)?;
        let address = source.program.address();
        let mut account =
            Account { balance: Word::parse(&scenario.contract_balance).map_err(one_error)?, contract: true, ..Account::default() };
        account.state.extend(source.slots.iter().filter(|s| !s.initial.is_zero()).map(|s| (s.slot, s.initial)));
        world.0.insert(address, account);
        if world.supply().is_none() {
            return Err(one_error("the balances add up to more than 256 bits"));
        }

        self.keys.retain(|name, _| addresses.contains_key(name));
        self.keys.extend(fresh);
        let code = source.program.code().iter().enumerate();
        let deployed = Deployed {
            contract: address,
            bytecode: Hex(source.program.encode()),
            disassembly: code.map(|(pc, i)| Listing { pc, line: source.lines[pc], text: i.to_string() }).collect(),
            slots: source.slots.clone(),
        };
        self.contract = Some(Contract { source, address });
        self.genesis = world;
        self.reset();
        Ok(deployed)
    }

    /// Drops the current transaction and returns every account to its starting state.
    pub fn reset(&mut self) {
        self.world = self.genesis.clone();
        self.clear();
    }

    /// Drops the current transaction and keeps the committed state.
    pub fn clear(&mut self) {
        self.run = None;
        self.receipt = None;
        self.trace.clear();
    }

    fn value(&self, text: &str) -> Result<Word, String> {
        match text.trim().strip_prefix('@') {
            Some("contract") => self.contract.as_ref().map(|c| c.address).ok_or_else(|| "nothing is deployed".into()),
            Some(name) => self.key(name).map(KeyPair::address),
            None => Word::parse(text.trim()),
        }
    }
    fn key(&self, name: &str) -> Result<&KeyPair, String> {
        self.keys.get(name).ok_or_else(|| format!("there is no account named `{name}`"))
    }

    fn sign(&self, request: &TransactionRequest, contract: Word) -> Result<SignedTransaction, String> {
        if request.args.len() > MAX_ARGS {
            return Err(format!("a transaction takes at most {MAX_ARGS} arguments"));
        }
        if request.witnesses.len() > MAX_WITNESSES {
            return Err(format!("a transaction takes at most {MAX_WITNESSES} witnesses"));
        }
        let key = self.key(&request.from)?;
        let transaction = Transaction {
            scheme: key.scheme(),
            public_key: Hex(key.public_key().to_vec()),
            nonce: self.world.nonce(key.address()),
            contract,
            value: self.value(&request.value)?,
            fuel_limit: request.fuel_limit,
            args: request.args.iter().map(|a| self.value(a)).collect::<Result<_, _>>()?,
        };
        let digest = transaction.digest();
        let mut signed = SignedTransaction::sign(transaction, key)?;
        for w in &request.witnesses {
            let key = self.key(&w.by)?;
            let message = match &w.over {
                None => digest,
                Some(values) if values.is_empty() || values.len() > 8 => return Err("a witness signs between 1 and 8 values".into()),
                Some(values) => crypto::hash_words(&values.iter().map(|v| self.value(v)).collect::<Result<Vec<_>, _>>()?),
            };
            let signature = match &w.signature {
                None => Hex(key.sign(&message.to_bytes())?),
                Some(made) if made.0.len() == key.scheme().signature_len() => made.clone(),
                Some(_) => return Err(format!("a {} signature is {} bytes", key.scheme(), key.scheme().signature_len())),
            };
            signed.witnesses.push(Witness { scheme: key.scheme(), public_key: Hex(key.public_key().to_vec()), signature });
        }
        Ok(signed)
    }

    /// Signs a transaction, damages it if asked to, and starts it. A transaction that
    /// the machine refuses is not an error here: it produces a `rejected` receipt.
    pub fn begin(&mut self, request: &TransactionRequest, tamper: Tamper) -> Result<(), String> {
        let contract = self.contract.as_ref().ok_or("nothing is deployed")?;
        let mut signed = self.sign(request, contract.address)?;
        let raise = |w: &mut Word| *w = w.checked_add(Word::ONE).unwrap_or_default();
        match tamper {
            Tamper::None => {}
            Tamper::Signature => signed.signature.0[0] ^= 1,
            Tamper::Witness => signed.witnesses.first_mut().ok_or("there is no witness to change")?.signature.0[0] ^= 1,
            Tamper::Value => raise(&mut signed.transaction.value),
            Tamper::Argument => raise(signed.transaction.args.first_mut().ok_or("there is no argument to change")?),
        }
        let program = &contract.source.program;
        let started = Execution::begin(&self.world, program, signed.clone());
        let rejected = started.as_ref().err().map(|why| Receipt::rejected(&self.world, program, signed, why.clone()));
        self.clear();
        self.receipt = rejected;
        self.run = started.ok();
        Ok(())
    }

    /// Runs up to `count` instructions and commits if the program halts. Stops early,
    /// returning true, on arriving at a line in `breakpoints`.
    pub fn step(&mut self, count: u64, breakpoints: &BTreeSet<usize>) -> bool {
        let (Some(run), Some(contract), None) = (&mut self.run, &self.contract, &self.receipt) else { return false };
        let lines = &contract.source.lines;
        let line_at = |pc: usize| lines.get(pc).copied().unwrap_or(0);
        for _ in 0..count {
            let Some(step) = run.step() else { break };
            if self.trace.len() >= MAX_TRACE * 2 {
                self.trace.drain(..MAX_TRACE);
            }
            self.trace.push(TraceEntry {
                step: run.steps,
                pc: step.pc,
                line: line_at(step.pc),
                text: step.instr.to_string(),
                fuel: step.fuel,
                note: step.note,
            });
            // A line can hold two instructions, so only its first one counts as arriving.
            let first = run.pc.checked_sub(1).is_none_or(|before| line_at(before) != line_at(run.pc));
            if run.status == Status::Running && first && breakpoints.contains(&line_at(run.pc)) {
                return true;
            }
        }
        if let Some(receipt) = Receipt::finished(&self.world, run) {
            run.commit(&mut self.world);
            self.receipt = Some(receipt);
        }
        false
    }

    pub fn receipt(&self) -> Option<&Receipt> {
        self.receipt.as_ref()
    }
    pub fn world(&self) -> &World {
        &self.world
    }

    pub fn view(&self) -> View {
        let outcome = self.receipt.as_ref().map(|r| &r.outcome);
        let (status, message) = match (outcome, &self.run) {
            (Some(Outcome::Committed), _) => ("committed", None),
            (Some(Outcome::Reverted { message, .. }), _) => ("reverted", Some(message.clone())),
            (Some(Outcome::Rejected { message, .. }), _) => ("rejected", Some(message.clone())),
            (None, Some(_)) => ("running", None),
            (None, None) => ("idle", None),
        };
        // While a transaction runs, show what it would change. Once it ends, show what is true.
        let pending = match &self.run {
            Some(run) if self.receipt.is_none() => run.pending(),
            _ => &self.world,
        };
        // After a commit the old values are still worth showing, and the receipt has them.
        let committed = self.receipt.as_ref().map_or(&self.world, |r| &r.state_before);
        let run = self.run.as_ref();
        let contract = self.contract.as_ref();
        let address = contract.map(|c| c.address).unwrap_or_default();

        let named = contract.map_or(&[][..], |c| &c.source.slots);
        let mut slots: BTreeSet<Word> = named.iter().map(|s| s.slot).collect();
        for world in [committed, pending] {
            slots.extend(world.0.get(&address).into_iter().flat_map(|a| a.state.keys()));
        }
        let state = slots
            .into_iter()
            .map(|key| Cell {
                name: named.iter().find(|s| s.slot == key).map(|s| s.name.clone()),
                key,
                committed: committed.slot(address, key),
                pending: pending.slot(address, key),
            })
            .collect();

        let holder = |name: &str, scheme, address| Holder {
            name: name.into(),
            scheme,
            address,
            nonce: pending.nonce(address),
            committed: committed.balance(address),
            pending: pending.balance(address),
        };
        let accounts = contract
            .map(|c| holder("contract", None, c.address))
            .into_iter()
            .chain(self.keys.iter().map(|(name, key)| holder(name, Some(key.scheme()), key.address())))
            .collect();

        View {
            status,
            message,
            pc: run.map_or(0, |r| r.pc),
            line: run.zip(contract).and_then(|(r, c)| c.source.lines.get(r.pc).copied()),
            steps: run.map_or(0, |r| r.steps),
            fuel_used: run.map_or(0, |r| r.fuel_used),
            fuel_limit: run.map_or(0, |r| r.signed().transaction.fuel_limit),
            stack: run.map_or(Vec::new(), |r| r.stack.clone()),
            memory: run.map_or(Vec::new(), |r| r.memory.clone()),
            calls: run.map_or(Vec::new(), |r| r.calls.clone()),
            events: run.map_or(Vec::new(), |r| r.events.clone()),
            state,
            accounts,
            state_root: self.world.root(),
            trace: self.trace[self.trace.len().saturating_sub(MAX_TRACE)..].to_vec(),
        }
    }
}
