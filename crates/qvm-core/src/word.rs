//! The 256-bit unsigned word that the machine computes with.

use ruint::aliases::U256;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};
use std::fmt;

/// A 256-bit unsigned integer. Wide enough to hold an address or a digest.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Debug)]
pub struct Word(U256);

impl Word {
    pub const ZERO: Word = Word(U256::ZERO);
    pub const ONE: Word = Word(U256::ONE);
    pub const MAX: Word = Word(U256::MAX);

    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Word(U256::from_be_bytes(bytes))
    }
    pub const fn to_bytes(self) -> [u8; 32] {
        self.0.to_be_bytes()
    }
    /// Reads up to 32 big-endian bytes.
    pub fn from_slice(bytes: &[u8]) -> Option<Self> {
        U256::try_from_be_slice(bytes).map(Word)
    }
    /// Big-endian bytes without leading zeros. Zero has no bytes.
    pub fn trimmed(self) -> Vec<u8> {
        self.0.to_be_bytes_trimmed_vec()
    }
    pub fn is_zero(self) -> bool {
        self.0.is_zero()
    }
    pub fn to_u64(self) -> Option<u64> {
        u64::try_from(self.0).ok()
    }
    pub fn checked_add(self, b: Self) -> Option<Self> {
        self.0.checked_add(b.0).map(Word)
    }
    pub fn checked_sub(self, b: Self) -> Option<Self> {
        self.0.checked_sub(b.0).map(Word)
    }
    pub fn checked_mul(self, b: Self) -> Option<Self> {
        self.0.checked_mul(b.0).map(Word)
    }
    pub fn checked_div(self, b: Self) -> Option<Self> {
        self.0.checked_div(b.0).map(Word)
    }
    pub fn checked_rem(self, b: Self) -> Option<Self> {
        self.0.checked_rem(b.0).map(Word)
    }

    /// Parses `1_000` or `0xff`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let (digits, radix, kind) = match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
            Some(rest) => (rest, 16, "hexadecimal"),
            None => (text, 10, "decimal"),
        };
        let clean: String = digits.chars().filter(|c| *c != '_').collect();
        if clean.is_empty() || !clean.chars().all(|c| c.is_digit(radix)) {
            return Err(format!("`{text}` is not a {kind} number"));
        }
        U256::from_str_radix(&clean, radix.into()).map(Word).map_err(|_| format!("`{text}` does not fit in 256 bits"))
    }
}

impl From<u64> for Word {
    fn from(n: u64) -> Self {
        Word(U256::from(n))
    }
}
impl From<bool> for Word {
    fn from(b: bool) -> Self {
        if b { Word::ONE } else { Word::ZERO }
    }
}

/// Values that fit in 64 bits print as decimal, larger ones as 64 hex digits.
impl fmt::Display for Word {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.to_u64() {
            Some(n) => write!(f, "{n}"),
            None => write!(f, "0x{}", hex::encode(self.to_bytes())),
        }
    }
}
impl Serialize for Word {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}
impl<'de> Deserialize<'de> for Word {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Word::parse(&String::deserialize(d)?).map_err(D::Error::custom)
    }
}

/// Bytes that serialise as lowercase hex.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Hex(pub Vec<u8>);

impl fmt::Display for Hex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&hex::encode(&self.0))
    }
}
impl fmt::Debug for Hex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self}")
    }
}
impl Serialize for Hex {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}
impl<'de> Deserialize<'de> for Hex {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        hex::decode(String::deserialize(d)?).map(Hex).map_err(D::Error::custom)
    }
}
