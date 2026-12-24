//! Signatures and hashing.
//!
//! No cryptography is implemented here. Ed25519 comes from `ed25519-dalek`,
//! ML-DSA-44 (FIPS 204) from RustCrypto's `ml-dsa`, and SHA3-256 from `sha3`.

use crate::Word;
use ed25519_dalek as ed;
use ml_dsa::{KeyExport, MlDsa44, signature::Keypair as _};
use serde::{Deserialize, Serialize};
use sha3::{Digest, Sha3_256};
use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub enum Scheme {
    #[serde(rename = "ed25519")]
    Ed25519,
    #[serde(rename = "ml-dsa-44")]
    MlDsa44,
}

impl Scheme {
    pub const ALL: [Scheme; 2] = [Scheme::Ed25519, Scheme::MlDsa44];

    pub fn name(self) -> &'static str {
        match self {
            Scheme::Ed25519 => "ed25519",
            Scheme::MlDsa44 => "ml-dsa-44",
        }
    }
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.name() == name)
    }
    /// The byte that stands for this scheme in signed and hashed data.
    pub fn id(self) -> u8 {
        match self {
            Scheme::Ed25519 => 1,
            Scheme::MlDsa44 => 2,
        }
    }
    pub fn public_key_len(self) -> usize {
        match self {
            Scheme::Ed25519 => 32,
            Scheme::MlDsa44 => 1312,
        }
    }
    pub fn signature_len(self) -> usize {
        match self {
            Scheme::Ed25519 => 64,
            Scheme::MlDsa44 => 2420,
        }
    }
}

impl fmt::Display for Scheme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

enum Secret {
    Ed25519(Box<ed::SigningKey>),
    MlDsa44(Box<ml_dsa::SigningKey<MlDsa44>>),
}

/// A signing key. Both schemes are derived from a 32-byte seed.
pub struct KeyPair {
    secret: Secret,
    public_key: Vec<u8>,
}

impl KeyPair {
    /// A new key from the operating system's (or browser's) secure random source.
    pub fn generate(scheme: Scheme) -> Result<Self, String> {
        let mut seed = [0u8; 32];
        getrandom::fill(&mut seed).map_err(|e| format!("no secure randomness available: {e}"))?;
        Ok(Self::from_seed(scheme, &seed))
    }

    pub fn from_seed(scheme: Scheme, seed: &[u8; 32]) -> Self {
        match scheme {
            Scheme::Ed25519 => {
                let key = ed::SigningKey::from_bytes(seed);
                let public_key = key.verifying_key().to_bytes().to_vec();
                KeyPair { secret: Secret::Ed25519(Box::new(key)), public_key }
            }
            Scheme::MlDsa44 => {
                let key = ml_dsa::SigningKey::<MlDsa44>::from_seed(&(*seed).into());
                let public_key = key.verifying_key().to_bytes().to_vec();
                KeyPair { secret: Secret::MlDsa44(Box::new(key)), public_key }
            }
        }
    }

    pub fn scheme(&self) -> Scheme {
        match self.secret {
            Secret::Ed25519(_) => Scheme::Ed25519,
            Secret::MlDsa44(_) => Scheme::MlDsa44,
        }
    }
    pub fn seed(&self) -> [u8; 32] {
        match &self.secret {
            Secret::Ed25519(k) => k.to_bytes(),
            Secret::MlDsa44(k) => k.to_seed().into(),
        }
    }
    pub fn public_key(&self) -> &[u8] {
        &self.public_key
    }
    pub fn address(&self) -> Word {
        address(self.scheme(), &self.public_key)
    }

    /// Ed25519 signing is deterministic. ML-DSA signing is hedged: it mixes in
    /// fresh randomness, so signing the same message twice gives two signatures.
    pub fn sign(&self, message: &[u8]) -> Result<Vec<u8>, String> {
        match &self.secret {
            Secret::Ed25519(k) => Ok(ed::Signer::sign(&**k, message).to_bytes().to_vec()),
            Secret::MlDsa44(k) => k
                .expanded_key()
                .sign_randomized(message, &[], &mut getrandom::SysRng)
                .map(|s| s.encode().to_vec())
                .map_err(|e| format!("signing failed: {e}")),
        }
    }
}

/// Checks a signature. Malformed keys and signatures are simply not valid.
pub fn verify(scheme: Scheme, public_key: &[u8], message: &[u8], signature: &[u8]) -> bool {
    match scheme {
        Scheme::Ed25519 => {
            let (Ok(key), Ok(signature)) = (public_key.try_into(), signature.try_into()) else { return false };
            ed::VerifyingKey::from_bytes(key).is_ok_and(|k| k.verify_strict(message, &ed::Signature::from_bytes(signature)).is_ok())
        }
        Scheme::MlDsa44 => {
            let Ok(key) = public_key.try_into() else { return false };
            let Ok(signature) = ml_dsa::Signature::<MlDsa44>::try_from(signature) else { return false };
            ml_dsa::VerifyingKey::<MlDsa44>::decode(key).verify_with_context(message, &[], &signature)
        }
    }
}

/// SHA3-256 over a domain tag and some parts. The tag is length-prefixed; callers
/// must make the parts themselves unambiguous.
pub fn hash(domain: &str, parts: &[&[u8]]) -> Word {
    let mut h = Sha3_256::new();
    h.update([domain.len() as u8]);
    h.update(domain);
    for part in parts {
        h.update(part);
    }
    Word::from_bytes(h.finalize().into())
}

/// An address is the hash of a scheme and a public key, so it fits in one word
/// whatever the size of the key.
pub fn address(scheme: Scheme, public_key: &[u8]) -> Word {
    hash("qvm/address/v1", &[&[scheme.id()], public_key])
}

/// What the `HASH` instruction computes.
pub fn hash_words(words: &[Word]) -> Word {
    let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_bytes()).collect();
    hash("qvm/words/v1", &[&[words.len() as u8], &bytes])
}
