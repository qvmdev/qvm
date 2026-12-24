//! The assembler: what it accepts, what it refuses and how it explains itself.

mod common;
use common::*;
use qvm_core::asm::assemble;
use qvm_core::isa::Program;
use std::collections::BTreeMap;

fn errors(source: &str) -> Vec<String> {
    let accounts = BTreeMap::from([("alice".to_string(), w(0xa11ce))]);
    assemble(source, &accounts).expect_err(source).iter().map(ToString::to_string).collect()
}

#[test]
fn names_numbers_and_shorthand() {
    let accounts = BTreeMap::from([("alice".to_string(), w(0xa11ce))]);
    let source = "; comment\n.const BIG 1_000\n.slot owner = @alice\n.slot total = BIG\n\nstart: push BIG ; note\nPUSH 0xFF\nPUSH \"hi\"\nSGET total\nJUMP start";
    let out = assemble(source, &accounts).unwrap();
    let text: Vec<String> = out.program.code().iter().map(ToString::to_string).collect();
    assert_eq!(text, ["PUSH 1000", "PUSH 255", "PUSH 26729", "PUSH 1", "SGET", "JUMP L0"]);
    assert_eq!(out.lines, [6, 7, 8, 9, 9, 10]);
    let slots: Vec<_> = out.slots.iter().map(|s| (s.name.as_str(), s.slot, s.initial)).collect();
    assert_eq!(slots, [("owner", w(0), w(0xa11ce)), ("total", w(1), w(1000))]);
}

#[test]
fn mistakes_are_located_and_explained() {
    for (source, expected) in [
        ("", "line 1, column 1: the program has no instructions"),
        ("PSH 1", "line 1, column 1: unknown instruction `PSH`. Did you mean `PUSH`?"),
        ("VERIFY_QP 0", "line 1, column 1: unknown instruction `VERIFY_QP`. Did you mean `VERIFY_PQ`?"),
        ("HALT\n  PUSH", "line 2, column 3: PUSH needs a value"),
        ("PUSH 1 2", "line 1, column 8: PUSH takes at most one operand"),
        ("HALT 1", "line 1, column 6: HALT takes no operand"),
        ("POP 1", "line 1, column 5: POP takes no operand"),
        ("DUP 0", "line 1, column 5: DUP takes a number from 1 to 16"),
        ("DUP 17", "line 1, column 5: DUP takes a number from 1 to 16"),
        ("ARG", "line 1, column 1: ARG needs a number from 0 to 15"),
        ("PUSH -1", "line 1, column 6: numbers cannot be negative"),
        ("PUSH 12ab", "line 1, column 6: `12ab` is not a decimal number"),
        ("PUSH 0x", "line 1, column 6: `0x` is not a hexadecimal number"),
        ("PUSH limit", "line 1, column 6: `limit` is not defined"),
        (".const limit 1\nPUSH limt", "line 2, column 6: `limt` is not defined. Did you mean `limit`?"),
        ("PUSH @alise", "line 1, column 6: there is no account named `alise`. Did you mean `alice`?"),
        ("PUSH \"abc", "line 1, column 6: this text has no closing quote"),
        ("PUSH \"123456789012345678901234567890123\"", "line 1, column 6: text can be at most 32 bytes"),
        ("JUMP", "line 1, column 1: JUMP needs a label"),
        ("strt:\nJUMP start", "line 2, column 6: there is no label `start`. Did you mean `strt`?"),
        ("JUMP end\nend:", "line 1, column 6: nothing follows the label `end`"),
        ("a:\na:\nHALT", "line 2, column 1: `a` is already defined"),
        (".slot a\n.const a 1", "line 2, column 8: `a` is already defined"),
        ("add:\nHALT", "line 1, column 1: `add` is an instruction and cannot be a name"),
        (".slot 1a", "line 1, column 7: a name can use letters, digits and _, and cannot start with a digit"),
        (".slt a", "line 1, column 1: unknown directive `.slt`. Did you mean `.slot`?"),
        (".const a", "line 1, column 1: write `.const name value`"),
        (".slot a 1", "line 1, column 9: write `.slot name` or `.slot name = value`"),
    ] {
        assert_eq!(errors(source).first().map(String::as_str), Some(expected), "{source}");
    }
    let too_big = format!("PUSH 0x1{}", "0".repeat(64));
    assert!(errors(&too_big)[0].ends_with("does not fit in 256 bits"));
}

#[test]
fn every_mistake_is_reported_in_order() {
    assert_eq!(errors("JUMP nowhere\nNOPE\nPUSH").len(), 3);
    assert!(errors("JUMP nowhere\nNOPE\nPUSH")[0].starts_with("line 1"));
}

#[test]
fn bytecode_has_one_encoding() {
    let program = program("PUSH 0\nPUSH 256\nDUP 2\nJUMP end\nend:\nHALT");
    let bytes = program.encode();
    assert_eq!(hex::encode(&bytes), "51564d3101000102010003024000044 5".replace(' ', ""));
    assert_eq!(Program::decode(&bytes).unwrap(), program);
    for (bad, why) in [
        ("", "not QVM bytecode"),
        ("51564d32", "not QVM bytecode"),
        ("51564d31", "no instructions"),
        ("51564d31ff", "unknown opcode 0xff"),
        ("51564d3101", "ends in the middle"),
        ("51564d31010201", "ends in the middle"),
        ("51564d31010100", "leading zeros"),
        (&format!("51564d310121{}", "01".repeat(33)), "longer than 32 bytes"),
        ("51564d310300", "out of range"),
        ("51564d31400001", "out of range"),
    ] {
        let error = Program::decode(&hex::decode(bad).unwrap()).unwrap_err();
        assert!(error.contains(why), "{bad}: {error}");
    }
}

#[test]
fn opcodes_and_names_are_unique() {
    use qvm_core::isa::{Op, SPECS};
    for spec in SPECS {
        assert_eq!((Op::from_code(spec.code), Op::from_name(spec.name)), (Some(spec.op), Some(spec.op)));
        assert_eq!(spec.op.spec().name, spec.name);
    }
}
