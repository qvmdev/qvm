//! Accounts, contract state and signed transactions.

use crate::crypto::{self, KeyPair, Scheme};
use crate::{Hex, NETWORK, Word};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_ARGS: usize = 16;
pub const MAX_WITNESSES: usize = 8;
pub const MAX_SLOTS: usize = 1024;

#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Account {
    pub balance: Word,
    /// How many transactions this account has had committed.
    pub nonce: u64,
    /// Whether this account is a contract. Its address is the hash of its code.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub contract: bool,
    /// State slots that are not zero.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub state: BTreeMap<Word, Word>,
}

/// Every account. Executions work on a copy; see `vm::Execution`.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct World(pub BTreeMap<Word, Account>);

impl World {
    pub fn balance(&self, address: Word) -> Word {
        self.0.get(&address).map_or(Word::ZERO, |a| a.balance)
    }
    pub fn nonce(&self, address: Word) -> u64 {
        self.0.get(&address).map_or(0, |a| a.nonce)
    }
    pub fn slot(&self, contract: Word, slot: Word) -> Word {
        self.0.get(&contract).and_then(|a| a.state.get(&slot)).copied().unwrap_or_default()
    }

    /// Writes a slot. Zero removes it. Returns false when the contract is full.
    pub fn set_slot(&mut self, contract: Word, slot: Word, value: Word) -> bool {
        let state = &mut self.0.entry(contract).or_default().state;
        if value.is_zero() {
            state.remove(&slot);
        } else if state.len() >= MAX_SLOTS && !state.contains_key(&slot) {
            return false;
        } else {
            state.insert(slot, value);
        }
        true
    }

    /// Moves funds. Returns false, changing nothing, if `from` holds too little.
    pub fn transfer(&mut self, from: Word, to: Word, amount: Word) -> bool {
        let Some(left) = self.balance(from).checked_sub(amount) else { return false };
        if from == to {
            return true;
        }
        let Some(raised) = self.balance(to).checked_add(amount) else { return false };
        if !amount.is_zero() {
            self.0.entry(from).or_default().balance = left;
            self.0.entry(to).or_default().balance = raised;
        }
        true
    }

    /// The sum of all balances, or None if it overflows.
    pub fn supply(&self) -> Option<Word> {
        self.0.values().try_fold(Word::ZERO, |sum, a| sum.checked_add(a.balance))
    }

    /// A SHA3-256 commitment to every account. It is a flat hash, not a Merkle tree:
    /// it shows whether anything changed, but gives no compact proofs.
    pub fn root(&self) -> Word {
        let mut bytes = Vec::new();
        for (address, a) in &self.0 {
            if *a == Account::default() {
                continue;
            }
            bytes.extend(address.to_bytes());
            bytes.extend(a.balance.to_bytes());
            bytes.extend(a.nonce.to_be_bytes());
            bytes.push(a.contract.into());
            bytes.extend((a.state.len() as u32).to_be_bytes());
            for (slot, value) in &a.state {
                bytes.extend(slot.to_bytes());
                bytes.extend(value.to_bytes());
            }
        }
        crypto::hash("qvm/state/v1", &[&bytes])
    }
}

/// A signature that travels with a transaction for the contract to check.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Witness {
    pub scheme: Scheme,
    pub public_key: Hex,
    pub signature: Hex,
}

impl Witness {
    /// Whether this is `signer`'s signature of the given scheme over `digest`.
    pub fn proves(&self, scheme: Scheme, digest: Word, signer: Word) -> Result<(), &'static str> {
        if self.scheme != scheme {
            return Err("the witness uses the other signature scheme");
        }
        if crypto::address(self.scheme, &self.public_key.0) != signer {
            return Err("the witness was made with a different key");
        }
        if !crypto::verify(self.scheme, &self.public_key.0, &digest.to_bytes(), &self.signature.0) {
            return Err("the signature does not match the digest");
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Transaction {
    pub scheme: Scheme,
    pub public_key: Hex,
    pub nonce: u64,
    pub contract: Word,
    /// Moved from the sender to the contract before the first instruction.
    pub value: Word,
    pub fuel_limit: u64,
    pub args: Vec<Word>,
}

impl Transaction {
    pub fn sender(&self) -> Word {
        crypto::address(self.scheme, &self.public_key.0)
    }

    /// The exact bytes that are hashed and signed. Fields are fixed-width or
    /// length-prefixed, so two different transactions never encode the same way.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![NETWORK.len() as u8];
        out.extend(NETWORK.as_bytes());
        out.push(self.scheme.id());
        out.extend((self.public_key.0.len() as u32).to_be_bytes());
        out.extend(&self.public_key.0);
        out.extend(self.nonce.to_be_bytes());
        out.extend(self.contract.to_bytes());
        out.extend(self.value.to_bytes());
        out.extend(self.fuel_limit.to_be_bytes());
        out.push(self.args.len() as u8);
        for arg in &self.args {
            out.extend(arg.to_bytes());
        }
        out
    }

    pub fn digest(&self) -> Word {
        crypto::hash("qvm/transaction/v1", &[&self.encode()])
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SignedTransaction {
    pub transaction: Transaction,
    pub signature: Hex,
    /// Not covered by the sender's signature. Removing or damaging a witness can
    /// only make a transaction fail.
    pub witnesses: Vec<Witness>,
}

impl SignedTransaction {
    pub fn sign(transaction: Transaction, key: &KeyPair) -> Result<Self, String> {
        let signature = Hex(key.sign(&transaction.digest().to_bytes())?);
        Ok(SignedTransaction { transaction, signature, witnesses: Vec::new() })
    }

    /// The size of everything that would have to be sent and stored.
    pub fn size(&self) -> usize {
        let witnesses: usize = self.witnesses.iter().map(|w| 1 + w.public_key.0.len() + w.signature.0.len()).sum();
        self.transaction.encode().len() + self.signature.0.len() + witnesses
    }

    pub fn signature_is_valid(&self) -> bool {
        let tx = &self.transaction;
        crypto::verify(tx.scheme, &tx.public_key.0, &tx.digest().to_bytes(), &self.signature.0)
    }
}
