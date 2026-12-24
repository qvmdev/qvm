use qvm_core::bench::{Measurement, Operation, measure};
use qvm_core::crypto::{self, KeyPair, Scheme};
use qvm_core::isa::{Operand, Program, SPECS};
use qvm_core::ledger::Witness;
use qvm_core::receipt::{Outcome, Receipt, replay};
use qvm_core::sandbox::{Sandbox, Scenario, Tamper};
use qvm_core::{ENGINE, Hex};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

const HELP: &str = "\
QVM runs contracts locally and checks Ed25519 and ML-DSA-44 signatures.
It is an experiment. It does not connect to any network.

  qvm run <file.qvm> [--scenario file.json] [--tamper what] [--trace] [--receipt out.json]
      Deploy a contract to a fresh world and send it one transaction.
      The scenario defaults to the .json file next to the source.
      --tamper changes the transaction after signing: signature, witness, value or argument.
  qvm asm <file.qvm> [--scenario file.json]    Print bytecode
  qvm disasm <hex>                             Print the instructions in some bytecode
  qvm replay <receipt.json>                    Run a receipt again and compare
  qvm keygen <ed25519|ml-dsa-44>               Make a key and print it, secret seed included
  qvm sign <key.json> <message>                Sign some text
  qvm verify <signature.json> <message>        Check a signature
  qvm bench [--json]                           Time both schemes on this machine
  qvm isa                                      Print the instruction set as Markdown

Exit codes: 0 success, 1 reverted, rejected or not valid, 2 could not run.
";

type Result<T> = std::result::Result<T, String>;

/// Splits arguments into positional ones and `--name value` options.
struct Args(Vec<String>);

impl Args {
    fn flag(&mut self, name: &str) -> bool {
        let found = self.0.iter().position(|a| a == name);
        found.map(|i| self.0.remove(i)).is_some()
    }
    fn option(&mut self, name: &str) -> Result<Option<String>> {
        let Some(i) = self.0.iter().position(|a| a == name) else { return Ok(None) };
        if i + 1 >= self.0.len() {
            return Err(format!("{name} needs a value"));
        }
        self.0.remove(i);
        Ok(Some(self.0.remove(i)))
    }
    fn positional<const N: usize>(self, usage: &str) -> Result<[String; N]> {
        match self.0.iter().find(|a| a.starts_with("--")) {
            Some(unknown) => Err(format!("unknown option {unknown}")),
            None => self.0.try_into().map_err(|_| format!("usage: qvm {usage}")),
        }
    }
}

fn read(path: &str) -> Result<String> {
    std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))
}
fn json<T: serde::de::DeserializeOwned>(path: &str) -> Result<T> {
    serde_json::from_str(&read(path)?).map_err(|e| format!("{path}: {e}"))
}
fn pretty(value: &impl Serialize) -> Result<String> {
    serde_json::to_string_pretty(value).map_err(|e| e.to_string())
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct KeyFile {
    scheme: Scheme,
    /// Secret. Anyone who has it can sign as this key.
    seed: Hex,
    public_key: Hex,
    address: Hex,
}

/// Assembles and deploys a source file with its scenario.
fn deploy(path: &str, scenario: Option<String>) -> Result<(Sandbox, Scenario, String)> {
    let scenario_path = scenario.unwrap_or_else(|| Path::new(path).with_extension("json").to_string_lossy().into_owned());
    let scenario: Scenario = json(&scenario_path)?;
    let mut sandbox = Sandbox::new();
    let deployed = sandbox.deploy(&read(path)?, &scenario).map_err(|errors| {
        let lines = errors.iter().map(|e| if e.line == 0 { format!("{scenario_path}: {}", e.message) } else { format!("{path}: {e}") });
        lines.collect::<Vec<_>>().join("\n")
    })?;
    Ok((sandbox, scenario, deployed.bytecode.to_string()))
}

fn run(mut args: Args) -> Result<(String, bool)> {
    let (trace, receipt_path) = (args.flag("--trace"), args.option("--receipt")?);
    let tamper = match args.option("--tamper")? {
        None => Tamper::None,
        Some(t) => serde_json::from_value(t.clone().into()).map_err(|_| format!("cannot tamper with `{t}`"))?,
    };
    let scenario = args.option("--scenario")?;
    let [path] = args.positional("run <file.qvm>")?;
    let (mut sandbox, scenario, _) = deploy(&path, scenario)?;
    sandbox.begin(&scenario.transaction, tamper)?;
    let mut out = String::new();
    let mut last = 0;
    loop {
        sandbox.step(200, &BTreeSet::new());
        let view = sandbox.view();
        if trace {
            for t in view.trace.iter().filter(|t| t.step > last) {
                let note = t.note.as_ref().map_or(String::new(), |n| format!("  ; {n}"));
                out += &format!("{:>6}  line {:<4} {:<24} {:>6} fuel{note}\n", t.step, t.line, t.text, t.fuel);
            }
            last = view.steps;
        }
        if view.status != "running" {
            break;
        }
    }
    let (view, receipt) = (sandbox.view(), sandbox.receipt().ok_or("the run produced no receipt")?);
    let committed = receipt.outcome == Outcome::Committed;
    out += &match &receipt.outcome {
        Outcome::Committed => "committed\n".to_string(),
        Outcome::Reverted { message, .. } => format!("reverted at line {}: {message}\n", view.line.unwrap_or(0)),
        Outcome::Rejected { message, .. } => format!("rejected before running: {message}\n"),
    };
    out += &format!("  fuel         {} of {}\n", receipt.fuel_used, receipt.signed_transaction.transaction.fuel_limit);
    out += &format!("  steps        {}\n  size         {} bytes\n", receipt.steps, receipt.transaction_bytes);
    out += &format!("  root before  {}\n  root after   {}\n", receipt.state_root_before, receipt.state_root_after);
    for event in &receipt.events {
        out += &format!("  event        {}\n", event.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "));
    }
    for cell in view.state.iter().filter(|c| c.committed != c.pending) {
        let name = cell.name.clone().unwrap_or_else(|| format!("slot {}", cell.key));
        out += &format!("  state        {name}: {} -> {}\n", cell.committed, cell.pending);
    }
    for a in view.accounts.iter().filter(|a| a.committed != a.pending) {
        out += &format!("  balance      {}: {} -> {}\n", a.name, a.committed, a.pending);
    }
    if let Some(path) = receipt_path {
        std::fs::write(&path, pretty(receipt)?).map_err(|e| format!("cannot write {path}: {e}"))?;
        out += &format!("  receipt      {path}\n");
    }
    Ok((out, committed))
}

fn replay_file(args: Args) -> Result<(String, bool)> {
    let [path] = args.positional("replay <receipt.json>")?;
    let receipt: Receipt = json(&path)?;
    let checks = replay(&receipt)?;
    let mut out: String = checks.iter().map(|c| format!("{}  {}\n", if c.ok { "ok  " } else { "FAIL" }, c.name)).collect();
    let ok = checks.iter().all(|c| c.ok);
    out += if ok { "The receipt matches a fresh run.\n" } else { "The receipt does not match a fresh run.\n" };
    Ok((out, ok))
}

fn bench(mut args: Args) -> Result<(String, bool)> {
    let as_json = args.flag("--json");
    let [] = args.positional("bench [--json]")?;
    if cfg!(debug_assertions) {
        return Err("benchmarks need an optimised build: cargo run --release -p qvm-cli -- bench".into());
    }
    let start = Instant::now();
    let clock = || start.elapsed().as_secs_f64() * 1000.0;
    let mut all: Vec<Measurement> = Vec::new();
    for operation in Operation::SIGNED {
        for scheme in Scheme::ALL {
            all.push(measure(operation, scheme, 1500.0, clock)?);
        }
    }
    all.push(measure(Operation::Instruction, Scheme::Ed25519, 1500.0, clock)?);
    if as_json {
        let target = format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS);
        return Ok((pretty(&serde_json::json!({ "engine": ENGINE, "target": target, "results": all }))? + "\n", true));
    }
    let mut out = format!("{:<13}{:<12}{:>12}{:>12}{:>12}\n", "operation", "scheme", "median µs", "p10", "p90");
    for m in &all {
        let scheme = m.scheme.map_or("-", Scheme::name);
        out += &format!("{:<13}{:<12}{:>12.3}{:>12.3}{:>12.3}\n", m.operation, scheme, m.median, m.p10, m.p90);
    }
    Ok((out, true))
}

const ISA_HEADING: &str = "\
# Instructions

This page is printed by `qvm isa` from the table the machine itself uses.

Before and After show the top of the stack, with the topmost value on the right. An instruction written with `[value]` can take its topmost input on the same line: `ADD 1` is short for `PUSH 1` and then `ADD`, and costs the fuel of both.

Any failure described as a trap ends the transaction and discards every change it made. Running out of stack values, of stack space or of fuel is always a trap.
";

fn isa() -> String {
    let mut out = String::from(ISA_HEADING);
    let mut group = "";
    for s in SPECS {
        if s.group != group {
            group = s.group;
            out += &format!(
                "\n### {group}\n\n| Instruction | Code | Before | After | Fuel | What it does |\n| --- | --- | --- | --- | --- | --- |\n"
            );
        }
        let operand = match s.operand {
            Operand::None if s.shorthand => " [value]",
            Operand::None => "",
            Operand::Word => " value",
            Operand::Small { .. } => " n",
            Operand::Label => " label",
        };
        let extra = match s.name {
            "HASH" => " + 6n",
            "EMIT" => " + 8n",
            "LOAD" | "STORE" => " + growth",
            _ => "",
        };
        let stack = |s: &str| if s.is_empty() { "–".to_string() } else { format!("`{s}`") };
        out += &format!(
            "| `{}{operand}` | `{:02x}` | {} | {} | {}{extra} | {} |\n",
            s.name,
            s.code,
            stack(s.before),
            stack(s.after),
            s.fuel,
            s.summary
        );
    }
    out
}

fn dispatch(command: &str, mut args: Args) -> Result<(String, bool)> {
    Ok(match command {
        "run" => run(args)?,
        "replay" => replay_file(args)?,
        "bench" => bench(args)?,
        "asm" => {
            let scenario = args.option("--scenario")?;
            let [path] = args.positional("asm <file.qvm>")?;
            (deploy(&path, scenario)?.2 + "\n", true)
        }
        "disasm" => {
            let [code] = args.positional("disasm <hex>")?;
            let bytes = hex::decode(code.trim()).map_err(|e| format!("not hex: {e}"))?;
            (Program::decode(&bytes)?.disassemble(), true)
        }
        "keygen" => {
            let [name] = args.positional("keygen <ed25519|ml-dsa-44>")?;
            let key = KeyPair::generate(Scheme::parse(&name).ok_or("the scheme is ed25519 or ml-dsa-44")?)?;
            let file = KeyFile {
                scheme: key.scheme(),
                seed: Hex(key.seed().to_vec()),
                public_key: Hex(key.public_key().to_vec()),
                address: Hex(key.address().to_bytes().to_vec()),
            };
            (pretty(&file)? + "\n", true)
        }
        "sign" => {
            let [path, message] = args.positional("sign <key.json> <message>")?;
            let file: KeyFile = json(&path)?;
            let seed = file.seed.0.as_slice().try_into().map_err(|_| "a seed is 32 bytes")?;
            let key = KeyPair::from_seed(file.scheme, seed);
            let signature = Hex(key.sign(message.as_bytes())?);
            (pretty(&Witness { scheme: file.scheme, public_key: Hex(key.public_key().to_vec()), signature })? + "\n", true)
        }
        "verify" => {
            let [path, message] = args.positional("verify <signature.json> <message>")?;
            let s: Witness = json(&path)?;
            let ok = crypto::verify(s.scheme, &s.public_key.0, message.as_bytes(), &s.signature.0);
            (if ok { "valid\n" } else { "not valid\n" }.into(), ok)
        }
        "isa" => (isa(), true),
        "help" | "--help" | "-h" => (HELP.into(), true),
        "--version" | "-V" => (format!("qvm {ENGINE}\n"), true),
        other => return Err(format!("unknown command `{other}`. Try `qvm help`.")),
    })
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let command = if args.is_empty() { "help".into() } else { args.remove(0) };
    match dispatch(&command, Args(args)) {
        Ok((text, ok)) => {
            // A closed pipe, as with `| head`, is not worth a panic.
            let _ = std::io::stdout().write_all(text.as_bytes());
            if ok { ExitCode::SUCCESS } else { ExitCode::from(1) }
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    /// If this fails, run `cargo run -p qvm-cli -- isa > docs/instructions.md`.
    #[test]
    fn the_documented_instruction_set_is_current() {
        assert_eq!(super::isa(), include_str!("../../../docs/instructions.md"));
    }
}
