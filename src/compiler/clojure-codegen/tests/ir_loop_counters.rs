//! IR backend contracts of loop counters (#1164): an increment that the SCCP
//! facts prove cannot overflow is emitted without its overflow check, so the
//! object no longer calls its slow path, while one that may overflow keeps it,
//! and checked arithmetic on a proven counter tests only the other operand's
//! tag.

// The shared support serves every IR backend test; each uses part of it.
#[allow(dead_code)]
mod ir_support;

use clojure_codegen::{compile_ir_module, CodegenOptions};
use clojure_ir::{
    BinaryOp, Function, FunctionBuilder, InstructionKind, Representation, Terminator, UnaryOp,
    ValueId,
};
use ir_support::{checked, clif_of, fixnum, function, module, SLOW_PATH};

/// Appends the checked increment of `value`, with its slow path.
fn increment(builder: &mut FunctionBuilder, value: ValueId) -> ValueId {
    let kind = InstructionKind::Unary {
        op: UnaryOp::Inc,
        value,
    };
    builder.append(kind, Representation::UnknownTagged, SLOW_PATH, None)
}

/// `(fn [n] (loop [i 0] (if (< i bound) (recur (inc i)) i)))`, with `bound`
/// the constant `limit` or, for `None`, the parameter `n`.
fn counting(limit: Option<i64>) -> Function {
    function("user__count", 1, |builder, parameters| {
        let zero = fixnum(builder, 0);
        let bound = limit.map_or(parameters[0], |limit| fixnum(builder, limit));
        let header = builder.create_block(&[Representation::UnknownTagged]);
        let (body, exit) = (builder.create_block(&[]), builder.create_block(&[]));
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: vec![zero],
        });
        builder.switch_to_block(header);
        let i = builder.parameters(header)[0];
        let below = checked(builder, BinaryOp::LessThan, i, bound);
        builder.terminate(Terminator::CondBranch {
            condition: below,
            then_target: body,
            then_arguments: Vec::new(),
            else_target: exit,
            else_arguments: Vec::new(),
        });
        builder.switch_to_block(body);
        let next = increment(builder, i);
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: vec![next],
        });
        builder.switch_to_block(exit);
        builder.terminate(Terminator::Return(i));
    })
}

/// Whether the object of `tested` imports the runtime symbol `symbol`.
fn imports(tested: Function, symbol: &str) -> bool {
    let compiled = compile_ir_module(&module(vec![tested]), CodegenOptions::default())
        .unwrap_or_else(|errors| panic!("{:?}", errors.items));
    compiled
        .object
        .runtime_symbols
        .iter()
        .any(|imported| imported == symbol)
}

#[test]
fn an_increment_bounded_by_a_constant_has_no_slow_path() {
    assert!(!imports(counting(Some(1000)), "cljn_inc"));
}

#[test]
fn an_increment_that_may_overflow_keeps_its_slow_path() {
    assert!(imports(counting(None), "cljn_inc"));
}

/// `(fn [x] (loop [i 0 acc x] (if (< i 1000) (recur (inc i) (+ acc i)) acc)))`.
fn accumulating() -> Function {
    function("user__accumulate", 1, |builder, parameters| {
        let zero = fixnum(builder, 0);
        let limit = fixnum(builder, 1000);
        let header =
            builder.create_block(&[Representation::UnknownTagged, Representation::UnknownTagged]);
        let (body, exit) = (builder.create_block(&[]), builder.create_block(&[]));
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: vec![zero, parameters[0]],
        });
        builder.switch_to_block(header);
        let (i, acc) = (builder.parameters(header)[0], builder.parameters(header)[1]);
        let below = checked(builder, BinaryOp::LessThan, i, limit);
        builder.terminate(Terminator::CondBranch {
            condition: below,
            then_target: body,
            then_arguments: Vec::new(),
            else_target: exit,
            else_arguments: Vec::new(),
        });
        builder.switch_to_block(body);
        let next = increment(builder, i);
        let sum = checked(builder, BinaryOp::Add, acc, i);
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: vec![next, sum],
        });
        builder.switch_to_block(exit);
        builder.terminate(Terminator::Return(acc));
    })
}

/// The sum keeps its overflow check and slow path, but its guard tests the
/// tag of the accumulator alone: the only `band`s are that tag test and the
/// untagging of the counter, without the `band` of both operands.
#[test]
fn a_sum_with_a_proven_counter_tests_only_the_other_tag() {
    let clif = clif_of(&module(vec![accumulating()]), "user__accumulate");
    assert!(clif.contains("sadd_overflow"), "{clif}");
    assert_eq!(clif.matches(" = band").count(), 2, "{clif}");
}
