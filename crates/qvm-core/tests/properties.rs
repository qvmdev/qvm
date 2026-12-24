//! Random programs, random bytes and random edits.

mod common;
use common::*;
use proptest::prelude::*;
use qvm_core::Word;
use qvm_core::asm::assemble;
use qvm_core::isa::{Instr, Operand, Program, SPECS};
use qvm_core::receipt::{Outcome, replay};
use std::collections::BTreeMap;

fn word() -> impl Strategy<Value = Word> {
    prop_oneof![4 => (0u64..12).prop_map(Word::from), 1 => any::<u64>().prop_map(Word::from), 1 => any::<[u8; 32]>().prop_map(Word::from_bytes)]
}

/// Any valid program. Values are mostly small so that a good share of them do
/// something before they trap.
fn programs() -> impl Strategy<Value = Program> {
    prop::collection::vec((0..SPECS.len() + 25, word(), any::<u64>()), 1..60).prop_map(|raw| {
        let len = raw.len() as u64;
        let code = raw.into_iter().map(|(i, value, n)| {
            // Extra weight on PUSH, or nearly every program would underflow at once.
            let spec = SPECS.get(i).unwrap_or(&SPECS[0]);
            let arg = match spec.operand {
                Operand::None => Word::ZERO,
                Operand::Word => value,
                Operand::Small { min, max } => Word::from(u64::from(min) + n % u64::from(max - min + 1)),
                Operand::Label => Word::from(n % len),
            };
            Instr { op: spec.op, arg }
        });
        Program::new(code.collect()).unwrap()
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4000))]

    #[test]
    fn any_program_is_safe(program in programs(), value in 0u64..1100) {
        let mut f = Fixture::new(program);
        let before = f.world.clone();
        let mut tx = f.transaction();
        tx.value = w(value);
        tx.fuel_limit = 20_000;
        let receipt = f.send(tx);

        prop_assert!(receipt.fuel_used <= 20_000);
        prop_assert_eq!(f.world.supply(), before.supply());
        prop_assert_eq!(f.world.root(), receipt.state_root_after);
        if receipt.outcome == Outcome::Committed {
            prop_assert_eq!(f.world.nonce(f.key.address()), 1);
        } else {
            prop_assert_eq!(&f.world, &before);
        }
        prop_assert!(replay(&receipt).unwrap().iter().all(|c| c.ok));
    }

    #[test]
    fn programs_survive_encoding_and_disassembly(program in programs()) {
        prop_assert_eq!(&Program::decode(&program.encode()).unwrap(), &program);
        let again = assemble(&program.disassemble(), &BTreeMap::new()).unwrap();
        prop_assert_eq!(&again.program, &program);
    }

    #[test]
    fn decoding_never_panics_and_is_canonical(bytes in prop::collection::vec(any::<u8>(), 0..80)) {
        let bytes = [b"QVM1".to_vec(), bytes].concat();
        if let Ok(program) = Program::decode(&bytes) {
            prop_assert_eq!(program.encode(), bytes);
        }
    }

    #[test]
    fn the_assembler_never_panics(source in "([ -~\\n;:@\"=.é]|PUSH |JUMP |\\.slot ){0,60}") {
        let _ = assemble(&source, &BTreeMap::new());
    }

    #[test]
    fn words_survive_printing(value in word()) {
        prop_assert_eq!(Word::parse(&value.to_string()).unwrap(), value);
        prop_assert_eq!(Word::from_slice(&value.trimmed()).unwrap(), value);
    }
}
