//! QVM: a small stack machine for experimenting with contracts that check
//! post-quantum signatures.
//!
//! Everything here runs locally. There is no network, no consensus and no
//! compatibility with any existing chain. See `docs/security.md`.

pub mod asm;
pub mod bench;
pub mod crypto;
pub mod isa;
pub mod ledger;
pub mod receipt;
pub mod sandbox;
pub mod vm;
pub mod word;

pub use word::{Hex, Word};

/// Version of the engine, written into every receipt.
pub const ENGINE: &str = env!("CARGO_PKG_VERSION");
/// Signed into every transaction so that a signature made here means nothing elsewhere.
pub const NETWORK: &str = "qvm-local";
