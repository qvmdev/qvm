//! What each instruction does, the limits, and the rule that failure changes nothing.

mod common;
use common::*;
use qvm_core::Word;
use qvm_core::crypto::{self, KeyPair, Scheme};
use qvm_core::isa::{FUEL_VERIFY_ED, SPECS};
use qvm_core::ledger::Witness;
use qvm_core::receipt::{Outcome, process};
use qvm_core::vm::{Execution, MAX_FUEL, Rejection, Status, Trap, intrinsic_fuel};
use qvm_core::{Hex, ledger::Account};

#[test]
fn stack_arithmetic_and_logic() {
    for (source, expected) in [
        ("PUSH 1\nPUSH 2\nPOP", vec![1]),
        ("PUSH 1\nPUSH 2\nDUP 2", vec![1, 2, 1]),
        ("PUSH 1\nPUSH 2\nPUSH 3\nSWAP 2", vec![3, 2, 1]),
        ("PUSH 7\nADD 3", vec![10]),
        ("PUSH 7\nSUB 3", vec![4]),
        ("PUSH 7\nMUL 3", vec![21]),
        ("PUSH 7\nDIV 3", vec![2]),
        ("PUSH 7\nMOD 3", vec![1]),
        ("PUSH 7\nEQ 7", vec![1]),
        ("PUSH 7\nEQ 3", vec![0]),
        ("PUSH 3\nLT 7", vec![1]),
        ("PUSH 7\nLT 7", vec![0]),
        ("PUSH 7\nGT 3", vec![1]),
        ("PUSH 7\nGT 7", vec![0]),
        ("PUSH 4\nPUSH 2\nAND", vec![1]),
        ("PUSH 4\nPUSH 0\nAND", vec![0]),
        ("PUSH 4\nPUSH 0\nOR", vec![1]),
        ("PUSH 0\nPUSH 0\nOR", vec![0]),
        ("PUSH 0\nNOT", vec![1]),
        ("PUSH 9\nNOT", vec![0]),
        ("ARG 0\nARG 1", vec![7, 9]),
        ("VALUE", vec![0]),
    ] {
        assert_eq!(stack(source), expected.into_iter().map(w).collect::<Vec<_>>(), "{source}");
    }
}

#[test]
fn memory_state_and_control_flow() {
    assert_eq!(stack("PUSH 5\nSTORE 3\nLOAD 3\nLOAD 2"), [w(5), w(0)]);
    assert_eq!(stack("PUSH 5\nSPUT 3\nSGET 3\nSGET 4"), [w(5), w(0)]);
    assert_eq!(stack("JUMP over\nPUSH 1\nover:\nPUSH 2"), [w(2)]);
    assert_eq!(stack("PUSH 1\nJUMPIF over\nPUSH 1\nover:\nPUSH 2"), [w(2)]);
    assert_eq!(stack("PUSH 0\nJUMPIF over\nPUSH 1\nover:\nPUSH 2"), [w(1), w(2)]);
    assert_eq!(stack("CALL two\nCALL two\nJUMP end\ntwo:\nPUSH 2\nRET\nend:\nPUSH 3"), [w(2), w(2), w(3)]);
}

#[test]
fn context_hashing_and_events() {
    let f = Fixture::new(program("CALLER\nTHIS\nTXHASH\nTHIS\nBALANCE\nPUSH 1\nPUSH 2\nHASH 2\nPUSH 3\nPUSH 4\nEMIT 2\nHALT"));
    let mut run = f.start();
    assert_eq!(*run.run(), Status::Halted);
    let hash = crypto::hash_words(&[w(1), w(2)]);
    assert_eq!(run.stack, [f.key.address(), f.program.address(), f.transaction().digest(), w(500), hash]);
    assert_eq!(run.events, [[w(3), w(4)]]);
    assert_ne!(hash, crypto::hash_words(&[w(2), w(1)]));
}

#[test]
fn every_trap() {
    let max = format!("0x{}", "f".repeat(64));
    for (source, expected) in [
        ("POP".to_string(), Trap::StackUnderflow),
        ("PUSH 1\nPUSH 1\nADD\nADD".into(), Trap::StackUnderflow),
        ("PUSH 1\nDUP 2".into(), Trap::StackUnderflow),
        ("PUSH 1\nSWAP 1".into(), Trap::StackUnderflow),
        ("PUSH 1\nEMIT 2".into(), Trap::StackUnderflow),
        ("again:\nPUSH 1\nJUMP again".into(), Trap::StackOverflow),
        (format!("PUSH {max}\nADD 1"), Trap::ArithmeticOverflow),
        (format!("PUSH {max}\nMUL 2"), Trap::ArithmeticOverflow),
        ("PUSH 1\nSUB 2".into(), Trap::ArithmeticOverflow),
        ("PUSH 1\nDIV 0".into(), Trap::DivisionByZero),
        ("PUSH 1\nMOD 0".into(), Trap::DivisionByZero),
        ("LOAD 1024".into(), Trap::MemoryOutOfRange),
        (format!("PUSH 1\nSTORE {max}"), Trap::MemoryOutOfRange),
        ("ARG 2".into(), Trap::MissingArgument),
        ("again:\nCALL again".into(), Trap::CallDepth),
        ("RET".into(), Trap::ReturnWithoutCall),
        ("PUSH 501\nCALLER\nTRANSFER".into(), Trap::InsufficientFunds),
        ("again:\nPUSH 1\nEMIT 1\nJUMP again".into(), Trap::TooManyEvents),
        ("PUSH 0\nREQUIRE".into(), Trap::RequirementFailed),
        ("REVERT".into(), Trap::Reverted),
        ("again:\nJUMP again".into(), Trap::OutOfFuel),
        ("PUSH 1".into(), Trap::MissingHalt),
    ] {
        assert_eq!(trap(&source), expected, "{source}");
    }
}

#[test]
fn state_and_steps_are_limited() {
    // Fills slot after slot until the contract is full.
    let mut f = Fixture::new(program("PUSH 0\nagain:\nADD 1\nDUP 1\nDUP 1\nSPUT\nJUMP again"));
    let mut tx = f.transaction();
    tx.fuel_limit = MAX_FUEL;
    let receipt = f.send(tx.clone());
    assert!(matches!(receipt.outcome, Outcome::Reverted { reason: Trap::StateFull, .. }));

    // The cheapest loop costs 4 fuel a step, so the step limit is reached first.
    let f = Fixture::new(program("again:\nJUMP again"));
    tx.contract = f.program.address();
    let mut run = Execution::begin(&f.world, &f.program, f.sign(tx)).unwrap();
    run.run();
    assert_eq!((run.status, run.steps), (Status::Trapped(Trap::StepLimit), 1_000_000));
}

#[test]
fn fuel_is_charged_as_documented() {
    // PUSH 2, PUSH 2, ADD 3, HALT 1.
    let run = run("PUSH 1\nADD 1\nHALT");
    assert_eq!(run.fuel_used - intrinsic_fuel(run.signed()), 8);
    assert_eq!(intrinsic_fuel(run.signed()), FUEL_VERIFY_ED + run.signed().size().div_ceil(16) as u64);
    // Touching address 9 pays for ten words, once.
    let run = common::run("LOAD 9\nLOAD 9\nHALT");
    assert_eq!(run.fuel_used - intrinsic_fuel(run.signed()), 2 + 3 + 10 + 2 + 3 + 1);
    assert!(SPECS.iter().all(|s| s.fuel > 0), "a free instruction could loop forever");
}

#[test]
fn a_program_needs_its_exact_fuel() {
    let mut f = Fixture::new(program("PUSH 1\nSPUT 0\nHALT"));
    let mut probe = f.start();
    probe.run();
    let mut tx = f.transaction();
    tx.fuel_limit = probe.fuel_used - 1;
    let receipt = f.send(tx.clone());
    assert!(matches!(receipt.outcome, Outcome::Reverted { reason: Trap::OutOfFuel, pc: 3, .. }));
    assert_eq!(receipt.fuel_used, tx.fuel_limit);
    tx.fuel_limit += 1;
    assert_eq!(f.send(tx).outcome, Outcome::Committed);
}

#[test]
fn committing_moves_value_and_counts_the_transaction() {
    let mut f = Fixture::new(program("PUSH 30\nPUSH 0xb0b\nTRANSFER\nVALUE\nSPUT 0\nHALT"));
    let mut tx = f.transaction();
    tx.value = w(100);
    let receipt = f.send(tx);
    assert_eq!(receipt.outcome, Outcome::Committed);
    let sender = f.key.address();
    let contract = f.program.address();
    assert_eq!((f.world.balance(sender), f.world.balance(contract), f.world.balance(w(0xb0b))), (w(900), w(570), w(30)));
    assert_eq!((f.world.slot(contract, w(0)), f.world.nonce(sender)), (w(100), 1));
    assert_eq!(f.world.root(), receipt.state_root_after);
    assert_ne!(receipt.state_root_before, receipt.state_root_after);
}

#[test]
fn a_failure_after_every_kind_of_write_changes_nothing() {
    let writes =
        "PUSH 1\nSPUT 0\nPUSH 0\nSPUT 5\nPUSH 1\nSTORE 0\nPUSH 100\nCALLER\nTRANSFER\nPUSH 1\nPUSH 0xb0b\nTRANSFER\nPUSH 1\nEMIT 1\n";
    for ending in ["REVERT", "PUSH 0\nREQUIRE", "POP", "PUSH 0\nSUB 1", "again:\nJUMP again", "PUSH 9999\nCALLER\nTRANSFER", ""] {
        let mut f = Fixture::new(program(&format!("{writes}{ending}")));
        f.world.set_slot(f.program.address(), w(5), w(55));
        let before = f.world.clone();
        let mut tx = f.transaction();
        tx.value = w(10);
        let receipt = f.send(tx);
        assert!(matches!(receipt.outcome, Outcome::Reverted { .. }), "{ending}");
        assert_eq!(f.world, before, "{ending}");
        assert_eq!(receipt.state_root_before, receipt.state_root_after);
        assert!(receipt.events.is_empty());
    }
}

#[test]
fn refused_transactions_change_nothing() {
    let mut f = Fixture::new(program("PUSH 1\nSPUT 0\nHALT"));
    let before = f.world.clone();
    let good = f.sign(f.transaction());

    let mut damaged = good.clone();
    damaged.signature.0[10] ^= 1;
    let mut empty = good.clone();
    empty.signature = Hex(Vec::new());
    let mut other_key = good.clone();
    other_key.transaction.public_key = Hex(KeyPair::from_seed(Scheme::Ed25519, &[2; 32]).public_key().to_vec());
    let mut other_scheme = good.clone();
    other_scheme.transaction.scheme = Scheme::MlDsa44;
    let mut cases = vec![
        (damaged, Rejection::InvalidSignature),
        (empty, Rejection::InvalidSignature),
        (other_key, Rejection::InvalidSignature),
        (other_scheme, Rejection::InvalidSignature),
    ];
    // Changing any signed field after signing breaks the signature.
    let edits: [fn(&mut qvm_core::ledger::Transaction); 5] =
        [|t| t.nonce += 1, |t| t.value = w(1), |t| t.fuel_limit += 1, |t| t.args[0] = w(8), |t| t.args.push(w(0))];
    for edit in edits {
        let mut changed = good.clone();
        edit(&mut changed.transaction);
        cases.push((changed, Rejection::InvalidSignature));
    }
    // Properly signed, but not acceptable.
    let mut signed = |edit: fn(&mut qvm_core::ledger::Transaction), why| {
        let mut tx = f.transaction();
        edit(&mut tx);
        cases.push((f.sign(tx), why));
    };
    signed(|t| t.nonce = 1, Rejection::WrongNonce);
    signed(|t| t.value = w(1001), Rejection::InsufficientFunds);
    signed(|t| t.contract = w(1), Rejection::UnknownContract);
    signed(|t| t.fuel_limit = 10, Rejection::FuelLimit);
    signed(|t| t.fuel_limit = MAX_FUEL + 1, Rejection::FuelLimit);
    signed(|t| t.args = vec![w(0); 17], Rejection::TooLarge);

    for (tx, why) in cases {
        let receipt = process(&mut f.world, &f.program, tx);
        assert!(matches!(&receipt.outcome, Outcome::Rejected { reason, .. } if *reason == why), "{why:?}: {:?}", receipt.outcome);
        assert_eq!((receipt.steps, receipt.fuel_used), (0, 0));
        assert_eq!(f.world, before);
    }
    assert_eq!(process(&mut f.world, &f.program, good.clone()).outcome, Outcome::Committed);
    let after = f.world.clone();
    let replayed = process(&mut f.world, &f.program, good);
    assert!(matches!(replayed.outcome, Outcome::Rejected { reason: Rejection::WrongNonce, .. }));
    assert_eq!(f.world, after);
}

#[test]
fn nothing_is_visible_before_commit_and_a_stale_run_cannot_commit() {
    let mut f = Fixture::new(program("PUSH 1\nSPUT 0\nHALT"));
    let before = f.world.clone();
    let mut run = f.start();
    run.step();
    assert!(!run.commit(&mut f.world), "still running");
    run.run();
    assert_eq!(f.world, before, "halting alone writes nothing");
    let twin = run.clone();
    assert!(run.commit(&mut f.world));
    let after = f.world.clone();
    assert!(!twin.commit(&mut f.world), "the world has moved on");
    assert_eq!(f.world, after);
}

#[test]
fn verify_instructions_check_scheme_signer_and_digest() {
    let pq = KeyPair::from_seed(Scheme::MlDsa44, &[3; 32]);
    let ed = KeyPair::from_seed(Scheme::Ed25519, &[4; 32]);
    let digest = w(77);
    let witness = |k: &KeyPair, digest: Word| Witness {
        scheme: k.scheme(),
        public_key: Hex(k.public_key().to_vec()),
        signature: Hex(k.sign(&digest.to_bytes()).unwrap()),
    };
    let witnesses = vec![witness(&pq, digest), witness(&ed, digest), witness(&pq, w(78))];
    let check = |op: &str, index: u64, digest: u64, signer: &KeyPair| {
        let source = format!("PUSH {index}\nPUSH {digest}\n{op} {}\nHALT", signer.address());
        let f = Fixture::new(program(&source));
        let mut signed = f.sign(f.transaction());
        signed.witnesses = witnesses.clone();
        let mut run = Execution::begin(&f.world, &f.program, signed).unwrap();
        assert_eq!(*run.run(), Status::Halted);
        run.stack == [Word::ONE]
    };
    assert!(check("VERIFY_PQ", 0, 77, &pq));
    assert!(check("VERIFY_ED", 1, 77, &ed));
    assert!(check("VERIFY_PQ", 2, 78, &pq));
    assert!(!check("VERIFY_PQ", 0, 78, &pq), "other digest");
    assert!(!check("VERIFY_PQ", 0, 77, &ed), "other signer");
    assert!(!check("VERIFY_ED", 0, 77, &pq), "other scheme");
    assert!(!check("VERIFY_PQ", 1, 77, &ed), "other scheme");
    assert!(!check("VERIFY_PQ", 3, 77, &pq), "no such witness");
}

#[test]
fn transfers_cannot_create_or_lose_value() {
    let mut world = qvm_core::ledger::World::default();
    world.0.insert(w(1), Account { balance: Word::MAX, ..Default::default() });
    world.0.insert(w(2), Account { balance: w(5), ..Default::default() });
    let before = world.clone();
    assert!(!world.transfer(w(2), w(1), w(1)), "would overflow the receiver");
    assert!(!world.transfer(w(2), w(3), w(6)), "holds too little");
    assert!(world.transfer(w(2), w(2), w(5)), "to itself");
    assert!(!world.transfer(w(2), w(2), w(6)));
    assert_eq!(world, before);
}

#[test]
fn benchmarks_time_the_real_operations() {
    use qvm_core::bench::{Operation, measure};
    let start = std::time::Instant::now();
    for operation in Operation::SIGNED.into_iter().chain([Operation::Instruction]) {
        let m = measure(operation, Scheme::MlDsa44, 40.0, || start.elapsed().as_secs_f64() * 1000.0).unwrap();
        assert!(m.samples.len() == 40 && m.p10 > 0.0 && m.p10 <= m.median && m.median <= m.p90, "{m:?}");
    }
}
