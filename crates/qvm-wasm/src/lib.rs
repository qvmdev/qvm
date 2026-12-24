//! Browser bindings. Everything crosses as JSON text; `web/src/engine/index.ts`
//! gives it types.

use qvm_core::asm::Diagnostic;
use qvm_core::bench::{Operation, measure};
use qvm_core::crypto::{self, KeyPair, Scheme};
use qvm_core::receipt::replay;
use qvm_core::sandbox::{Sandbox, Tamper};
use qvm_core::{Hex, isa, ledger, vm};
use serde::Serialize;
use serde_json::json;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = performance)]
    fn now() -> f64;
}

fn error(e: impl std::fmt::Display) -> JsError {
    JsError::new(&e.to_string())
}
fn text(value: &impl Serialize) -> Result<String, JsError> {
    serde_json::to_string(value).map_err(error)
}
fn result<T: Serialize>(outcome: Result<T, Vec<Diagnostic>>) -> Result<String, JsError> {
    text(&match outcome {
        Ok(value) => json!({ "ok": true, "value": value }),
        Err(errors) => json!({ "ok": false, "errors": errors }),
    })
}
fn scheme(name: &str) -> Result<Scheme, JsError> {
    Scheme::parse(name).ok_or_else(|| error(format!("unknown scheme `{name}`")))
}

#[wasm_bindgen]
#[derive(Default)]
pub struct Session(Sandbox);

#[wasm_bindgen]
impl Session {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }
    pub fn deploy(&mut self, source: &str, scenario: &str) -> Result<String, JsError> {
        let scenario = serde_json::from_str(scenario).map_err(error)?;
        result(self.0.deploy(source, &scenario))
    }
    pub fn begin(&mut self, request: &str, tamper: &str) -> Result<(), JsError> {
        let request = serde_json::from_str(request).map_err(error)?;
        let tamper: Tamper = serde_json::from_value(tamper.into()).map_err(error)?;
        self.0.begin(&request, tamper).map_err(error)
    }
    pub fn step(&mut self, count: u32, breakpoints: Vec<u32>) -> bool {
        self.0.step(count.into(), &breakpoints.into_iter().map(|b| b as usize).collect())
    }
    pub fn clear(&mut self) {
        self.0.clear();
    }
    pub fn reset(&mut self) {
        self.0.reset();
    }
    pub fn view(&self) -> Result<String, JsError> {
        text(&self.0.view())
    }
    pub fn receipt(&self) -> Result<Option<String>, JsError> {
        self.0.receipt().map(|r| serde_json::to_string_pretty(r).map_err(error)).transpose()
    }
}

/// Checks source that may mention the given accounts, without deploying it.
#[wasm_bindgen]
pub fn check(source: &str, names: Vec<String>) -> Result<String, JsError> {
    result(Sandbox::check(source, &names).map(|_| ()))
}

/// The instruction set and every limit, straight from the engine.
#[wasm_bindgen]
pub fn describe() -> Result<String, JsError> {
    let schemes: Vec<_> =
        Scheme::ALL.iter().map(|s| json!({ "scheme": s, "publicKey": s.public_key_len(), "signature": s.signature_len() })).collect();
    text(&json!({
        "engine": qvm_core::ENGINE,
        "instructions": isa::SPECS,
        "schemes": schemes,
        "limits": {
            "instructions": isa::MAX_INSTRUCTIONS, "stack": vm::MAX_STACK, "memory": vm::MAX_MEMORY, "calls": vm::MAX_CALLS,
            "events": vm::MAX_EVENTS, "steps": vm::MAX_STEPS, "fuel": vm::MAX_FUEL,
            "args": ledger::MAX_ARGS, "witnesses": ledger::MAX_WITNESSES, "slots": ledger::MAX_SLOTS,
        },
    }))
}

#[wasm_bindgen]
pub fn keygen(name: &str) -> Result<String, JsError> {
    let key = KeyPair::generate(scheme(name)?).map_err(error)?;
    text(&json!({
        "scheme": key.scheme(),
        "seed": Hex(key.seed().to_vec()),
        "publicKey": Hex(key.public_key().to_vec()),
        "address": Hex(key.address().to_bytes().to_vec()),
    }))
}

#[wasm_bindgen]
pub fn sign(name: &str, seed: &[u8], message: &[u8]) -> Result<Vec<u8>, JsError> {
    let seed = seed.try_into().map_err(|_| error("a seed is 32 bytes"))?;
    KeyPair::from_seed(scheme(name)?, seed).sign(message).map_err(error)
}

#[wasm_bindgen]
pub fn verify(name: &str, public_key: &[u8], message: &[u8], signature: &[u8]) -> Result<bool, JsError> {
    Ok(crypto::verify(scheme(name)?, public_key, message, signature))
}

#[wasm_bindgen(js_name = replayReceipt)]
pub fn replay_receipt(receipt: &str) -> Result<String, JsError> {
    let receipt = serde_json::from_str(receipt).map_err(|e| error(format!("not a QVM receipt: {e}")))?;
    text(&replay(&receipt).map_err(error)?)
}

#[wasm_bindgen]
pub fn bench(operation: &str, name: &str, budget: f64) -> Result<String, JsError> {
    let operation = Operation::parse(operation).ok_or_else(|| error("unknown operation"))?;
    text(&measure(operation, scheme(name)?, budget, now).map_err(error)?)
}
