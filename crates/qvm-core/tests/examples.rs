//! Every example contract, run through the same session the playground uses.

use qvm_core::ledger::World;
use qvm_core::receipt::{Outcome, Receipt, replay};
use qvm_core::sandbox::{Sandbox, Scenario, Tamper, TransactionRequest, View};
use qvm_core::vm::{Rejection, Trap};
use qvm_core::{Hex, Word};
use std::collections::BTreeSet;

fn load(name: &str) -> (Sandbox, Scenario) {
    let read = |ext| std::fs::read_to_string(format!("{}/../../examples/{name}.{ext}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let scenario: Scenario = serde_json::from_str(&read("json")).unwrap();
    let mut sandbox = Sandbox::new();
    sandbox.deploy(&read("qvm"), &scenario).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    (sandbox, scenario)
}
fn send(s: &mut Sandbox, tx: &TransactionRequest, tamper: Tamper) -> Outcome {
    let before = s.world().clone();
    s.begin(tx, tamper).unwrap();
    s.step(u64::MAX, &BTreeSet::new());
    let receipt = s.receipt().expect("the run is over").clone();
    if receipt.outcome != Outcome::Committed {
        assert_eq!(*s.world(), before, "a failure changed the state");
    }
    // Through JSON, as a downloaded file would go.
    let copy: Receipt = serde_json::from_str(&serde_json::to_string_pretty(&receipt).unwrap()).unwrap();
    assert_eq!(copy, receipt);
    assert!(replay(&copy).unwrap().iter().all(|c| c.ok), "{:?}", replay(&copy));
    receipt.outcome
}
fn state(view: &View, name: &str) -> Word {
    view.state.iter().find(|c| c.name.as_deref() == Some(name)).unwrap().pending
}
fn balance(view: &View, name: &str) -> Word {
    view.accounts.iter().find(|a| a.name == name).unwrap().pending
}
fn reverted(outcome: Outcome, why: Trap) -> bool {
    matches!(outcome, Outcome::Reverted { reason, .. } if reason == why)
}
fn bad_signature(outcome: Outcome) -> bool {
    matches!(outcome, Outcome::Rejected { reason: Rejection::InvalidSignature, .. })
}
fn n(v: u64) -> Word {
    Word::from(v)
}

#[test]
fn vault() {
    let (mut s, Scenario { transaction: tx, .. }) = load("vault");
    assert_eq!(send(&mut s, &tx, Tamper::None), Outcome::Committed);
    let view = s.view();
    assert_eq!((state(&view, "withdrawn"), balance(&view, "bob"), balance(&view, "contract")), (n(250), n(350), n(1750)));
    assert!(view.trace.iter().any(|t| t.note.as_deref() == Some("valid ml-dsa-44 signature")));

    assert!(bad_signature(send(&mut s, &tx, Tamper::Signature)));
    assert!(bad_signature(send(&mut s, &tx, Tamper::Value)));
    assert!(bad_signature(send(&mut s, &tx, Tamper::Argument)));
    assert!(reverted(send(&mut s, &tx, Tamper::Witness), Trap::RequirementFailed));

    let mut thief = tx.clone();
    thief.witnesses[0].by = "bob".into();
    assert!(reverted(send(&mut s, &thief, Tamper::None), Trap::RequirementFailed));
    let mut greedy = tx.clone();
    greedy.args[0] = "501".into();
    assert!(reverted(send(&mut s, &greedy, Tamper::None), Trap::RequirementFailed));
    greedy.args[0] = "500".into();
    assert_eq!(send(&mut s, &greedy, Tamper::None), Outcome::Committed);
    assert_eq!(state(&s.view(), "withdrawn"), n(750));
}

#[test]
fn counter_keeps_state_until_reset() {
    let (mut s, Scenario { transaction: tx, .. }) = load("counter");
    for count in 1..=3 {
        assert_eq!(send(&mut s, &tx, Tamper::None), Outcome::Committed);
        assert_eq!(state(&s.view(), "count"), n(count));
    }
    s.reset();
    assert_eq!((state(&s.view(), "count"), s.view().status), (n(0), "idle"));
}

#[test]
fn multisig() {
    let (mut s, Scenario { transaction: tx, .. }) = load("multisig");
    assert_eq!(send(&mut s, &tx, Tamper::None), Outcome::Committed);
    assert_eq!(balance(&s.view(), "dave"), n(310));
    for (signers, by) in [(["0", "0"], ["alice", "alice"]), (["0", "1"], ["alice", "carol"]), (["2", "3"], ["carol", "alice"])] {
        let mut bad = tx.clone();
        bad.args[..2].clone_from_slice(&signers.map(String::from));
        for (witness, name) in bad.witnesses.iter_mut().zip(by) {
            witness.by = name.into();
        }
        assert!(reverted(send(&mut s, &bad, Tamper::None), Trap::RequirementFailed), "{signers:?}");
    }
    let mut alone = tx.clone();
    alone.witnesses.pop();
    assert!(reverted(send(&mut s, &alone, Tamper::None), Trap::RequirementFailed));
}

#[test]
fn migrate_retires_the_old_key() {
    let (mut s, Scenario { transaction: tx, .. }) = load("migrate");
    assert_eq!(send(&mut s, &tx, Tamper::None), Outcome::Committed);
    assert_eq!(state(&s.view(), "owner"), s.addresses()["new_key"]);
    assert!(reverted(send(&mut s, &tx, Tamper::None), Trap::RequirementFailed));
}

#[test]
fn oracle_takes_each_signed_round_once() {
    let (mut s, Scenario { transaction: tx, .. }) = load("oracle");
    let mut forged = tx.clone();
    forged.args[0] = "9999".into();
    assert!(reverted(send(&mut s, &forged, Tamper::None), Trap::RequirementFailed));
    assert_eq!(send(&mut s, &tx, Tamper::None), Outcome::Committed);
    assert_eq!((state(&s.view(), "price"), state(&s.view(), "round")), (n(3200), n(8)));
    assert!(reverted(send(&mut s, &tx, Tamper::None), Trap::RequirementFailed));
}

#[test]
fn approval_pays_what_was_signed_once() {
    let (mut s, Scenario { transaction: tx, .. }) = load("approval");
    // Too little fuel to start, so this only gets the approval signed.
    let mut unsent = tx.clone();
    unsent.fuel_limit = 0;
    assert!(matches!(send(&mut s, &unsent, Tamper::None), Outcome::Rejected { reason: Rejection::FuelLimit, .. }));
    let signature = s.receipt().unwrap().signed_transaction.witnesses[0].signature.clone();
    let mut tx = tx.clone();
    tx.witnesses[0].signature = Some(signature.clone());

    for (arg, value) in [(0, "251"), (0, "900"), (1, "@mallory")] {
        let mut changed = tx.clone();
        changed.args[arg] = value.into();
        assert!(reverted(send(&mut s, &changed, Tamper::None), Trap::RequirementFailed), "{value}");
    }
    for byte in [0, 1000, 2419] {
        let mut damaged = signature.clone();
        damaged.0[byte] ^= 1;
        let mut changed = tx.clone();
        changed.witnesses[0].signature = Some(damaged);
        assert!(reverted(send(&mut s, &changed, Tamper::None), Trap::RequirementFailed), "byte {byte}");
    }
    assert!(bad_signature(send(&mut s, &tx, Tamper::Signature)));

    assert_eq!(send(&mut s, &tx, Tamper::None), Outcome::Committed);
    assert_eq!(s.receipt().unwrap().signed_transaction.witnesses[0].signature, signature, "the attached signature is the one sent");
    let view = s.view();
    assert_eq!((state(&view, "payments"), balance(&view, "bob"), balance(&view, "contract")), (n(1), n(350), n(1750)));
    assert!(reverted(send(&mut s, &tx, Tamper::None), Trap::RequirementFailed), "an approval works once");

    tx.witnesses[0].signature = Some(Hex(vec![0; 5]));
    assert_eq!(s.begin(&tx, Tamper::Witness).unwrap_err(), "a ml-dsa-44 signature is 2420 bytes");
}

#[test]
fn approval_shows_the_payment_before_undoing_it() {
    let (mut s, Scenario { transaction: mut tx, .. }) = load("approval");
    tx.args[0] = "900".into();
    s.begin(&tx, Tamper::None).unwrap();
    s.step(3, &BTreeSet::new());
    let view = s.view();
    let bob = view.accounts.iter().find(|a| a.name == "bob").unwrap();
    assert_eq!((view.status, bob.committed, bob.pending), ("running", n(100), n(1000)));
    s.step(u64::MAX, &BTreeSet::new());
    assert_eq!((s.view().status, balance(&s.view(), "bob"), balance(&s.view(), "contract")), ("reverted", n(100), n(2000)));
}

#[test]
fn fibonacci() {
    let (mut s, Scenario { transaction: mut tx, .. }) = load("fibonacci");
    assert_eq!(send(&mut s, &tx, Tamper::None), Outcome::Committed);
    assert_eq!(state(&s.view(), "result"), n(46368));
    assert_eq!(s.view().memory[..8], [0, 1, 1, 2, 3, 5, 8, 13].map(n));
    // F(370) is the largest Fibonacci number below 2^256.
    tx.args[0] = "370".into();
    assert_eq!(send(&mut s, &tx, Tamper::None), Outcome::Committed);
    tx.args[0] = "371".into();
    assert!(reverted(send(&mut s, &tx, Tamper::None), Trap::ArithmeticOverflow));
}

#[test]
fn rollback() {
    let (mut s, Scenario { transaction: mut tx, .. }) = load("rollback");
    assert!(reverted(send(&mut s, &tx, Tamper::None), Trap::RequirementFailed));
    assert_eq!((state(&s.view(), "paid"), balance(&s.view(), "alice")), (n(0), n(100)));
    tx.args[0] = "300".into();
    assert_eq!(send(&mut s, &tx, Tamper::None), Outcome::Committed);
    assert_eq!((state(&s.view(), "paid"), balance(&s.view(), "alice")), (n(300), n(360)));
}

#[test]
fn every_example_file_is_tested_here() {
    let mut names: Vec<String> = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples"))
        .unwrap()
        .filter_map(|f| f.unwrap().file_name().into_string().unwrap().strip_suffix(".qvm").map(String::from))
        .collect();
    names.sort();
    assert_eq!(names, ["approval", "counter", "fibonacci", "migrate", "multisig", "oracle", "rollback", "vault"]);
}

#[test]
fn stepping_shows_pending_state_without_committing_it() {
    let (mut s, Scenario { transaction: tx, .. }) = load("counter");
    let root = s.view().state_root;
    s.begin(&tx, Tamper::None).unwrap();
    s.step(7, &BTreeSet::new());
    let view = s.view();
    let count = &view.state[0];
    assert_eq!((view.status, count.committed, count.pending), ("running", n(0), n(1)));
    assert_eq!(view.state_root, root);
    s.clear();
    assert_eq!((s.view().status, state(&s.view(), "count")), ("idle", n(0)));
}

#[test]
fn breakpoints_stop_before_their_line_and_can_be_passed() {
    let (mut s, Scenario { transaction: tx, .. }) = load("fibonacci");
    let source = include_str!("../../../examples/fibonacci.qvm");
    let line = 1 + source.lines().position(|l| l.trim() == "ADD 1").unwrap();
    s.begin(&tx, Tamper::None).unwrap();
    for i in 0..23 {
        assert!(s.step(u64::MAX, &BTreeSet::from([line])));
        assert_eq!((s.view().status, s.view().line, s.view().stack.clone()), ("running", Some(line), vec![n(i + 2)]));
    }
    assert!(!s.step(u64::MAX, &BTreeSet::from([line])));
    assert_eq!(s.view().status, "committed");
}

#[test]
fn a_failed_deploy_leaves_the_session_alone() {
    let (mut s, scenario) = load("counter");
    assert_eq!(send(&mut s, &scenario.transaction, Tamper::None), Outcome::Committed);
    let (view, keys) = (s.view(), s.addresses());
    let mut bad = scenario.clone();
    bad.accounts[0].balance = "lots".into();
    assert!(s.deploy("HALT", &bad).is_err());
    assert!(s.deploy("NOPE", &scenario).is_err());
    assert_eq!((s.view(), s.addresses()), (view, keys.clone()));
    s.deploy("HALT", &scenario).unwrap();
    assert_eq!(s.addresses(), keys, "keys outlive a new deployment");
}

#[test]
fn an_edited_receipt_fails_replay() {
    let (mut s, Scenario { transaction: tx, .. }) = load("vault");
    send(&mut s, &tx, Tamper::None);
    let good = s.receipt().unwrap().clone();
    let edits: [fn(&mut Receipt); 7] = [
        |r| r.fuel_used -= 1,
        |r| r.events[0][1] = n(1),
        |r| r.state_root_after = r.state_root_before,
        |r| r.outcome = Outcome::Reverted { reason: Trap::Reverted, message: String::new(), pc: 0 },
        |r| r.signed_transaction.transaction.args[0] = n(400),
        |r| r.state_before = World::default(),
        |r| r.id = n(1),
    ];
    for (i, edit) in edits.iter().enumerate() {
        let mut bad = good.clone();
        edit(&mut bad);
        assert!(replay(&bad).unwrap().iter().any(|c| !c.ok), "edit {i} went unnoticed");
    }
    let mut old = good.clone();
    old.engine = "0.0.1".into();
    assert!(replay(&old).is_err());
}
