//! Unit tests for sccp.rs and sccp_apply.rs: the conditional fact
//! propagation, its uses and its verifier (#1163).

use super::*;
use crate::facts::{Interval, FIXNUM_MAX};
use crate::{
    propagate_facts, verify_facts, verify_function, Arity, Effects, FunctionBuilder, GuardKind,
    MethodEntry, VerifyOptions,
};
use crate::{BinaryOp, Constant, TypeTestKind};

/// Effects of a checked operation, whose slow path may allocate and throw.
const CHECKED: Effects = Effects::MAY_ALLOCATE
    .union(Effects::MAY_SAFEPOINT)
    .union(Effects::MAY_THROW);

/// A tagged function of one parameter `n`, whose body `body` writes from the
/// method block.
fn generic(body: impl FnOnce(&mut FunctionBuilder, ValueId)) -> Function {
    let mut builder = FunctionBuilder::new("f");
    builder.add_entry_parameter(Representation::CallableTagged);
    let arity = Arity::fixed(1);
    let method = builder.create_method_block(arity);
    builder.terminate(Terminator::ArityDispatch(vec![MethodEntry::new(
        arity, method,
    )]));
    builder.switch_to_block(method);
    let parameter = builder.parameters(method)[0];
    body(&mut builder, parameter);
    builder.finish()
}

/// Appends the fixnum constant `value`.
fn fixnum(builder: &mut FunctionBuilder, value: i64) -> ValueId {
    builder.append(
        InstructionKind::Constant(Constant::Fixnum(value)),
        Representation::FixnumTagged,
        Effects::none(),
        None,
    )
}

/// Appends the checked binary `op` of `left` and `right`.
fn binary(builder: &mut FunctionBuilder, op: BinaryOp, left: ValueId, right: ValueId) -> ValueId {
    builder.append(
        InstructionKind::Binary { op, left, right },
        Representation::UnknownTagged,
        CHECKED,
        None,
    )
}

/// Appends the checked increment of `value`.
fn inc(builder: &mut FunctionBuilder, value: ValueId) -> ValueId {
    let kind = InstructionKind::Unary {
        op: UnaryOp::Inc,
        value,
    };
    builder.append(kind, Representation::UnknownTagged, CHECKED, None)
}

/// Appends a type test of `kind` on `value`.
fn type_test(builder: &mut FunctionBuilder, kind: TypeTestKind, value: ValueId) -> ValueId {
    builder.append(
        InstructionKind::TypeTest { kind, value },
        Representation::BooleanImmediate,
        Effects::none(),
        None,
    )
}

/// `(loop [i 0] (if (< i bound) (recur (inc i)) i))`, with `bound` the
/// constant 1000 or, for `None`, the parameter `n`; returns the function, the
/// loop parameter `i` and the increment.
fn counting_loop(bound: Option<i64>) -> (Function, ValueId, ValueId) {
    let mut values = (ValueId(0), ValueId(0));
    let function = generic(|builder, n| {
        let zero = fixnum(builder, 0);
        let limit = bound.map_or(n, |bound| fixnum(builder, bound));
        let header = builder.create_block(&[Representation::UnknownTagged]);
        let (body, exit) = (builder.create_block(&[]), builder.create_block(&[]));
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: vec![zero],
        });
        builder.switch_to_block(header);
        let i = builder.parameters(header)[0];
        let below = binary(builder, BinaryOp::LessThan, i, limit);
        builder.terminate(Terminator::CondBranch {
            condition: below,
            then_target: body,
            then_arguments: Vec::new(),
            else_target: exit,
            else_arguments: Vec::new(),
        });
        builder.switch_to_block(body);
        let next = inc(builder, i);
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: vec![next],
        });
        builder.switch_to_block(exit);
        builder.terminate(Terminator::Return(i));
        values = (i, next);
    });
    (function, values.0, values.1)
}

/// A counter bounded by a constant is a fixnum: the bound on the loop's true
/// edge keeps its increment in the fixnum range, and the widened parameter
/// ends the chain. Both get the `FixnumTagged` representation, which the
/// verifiers accept.
#[test]
fn a_counter_bounded_by_a_constant_is_a_fixnum() {
    let (mut function, i, next) = counting_loop(Some(1000));
    let facts = analyze(&function);
    assert!(facts.converged());
    assert_eq!(
        facts.fact(next),
        Some(Fact::fixnum_in(Interval { lo: 1, hi: 1000 }))
    );
    assert_eq!(
        facts.fact(i),
        Some(Fact::fixnum_in(Interval {
            lo: 0,
            hi: FIXNUM_MAX
        }))
    );
    let report = propagate_facts(&mut function);
    assert_eq!(report.narrowed_values, 2, "{report:?}");
    assert_eq!(function.representations[&i], Representation::FixnumTagged);
    assert_eq!(
        function.representations[&next],
        Representation::FixnumTagged
    );
    verify_function(&function, VerifyOptions::default()).expect("valid IR");
    verify_facts(&function).expect("justified representations");
}

/// A counter bounded by an unknown parameter may overflow the fixnum range
/// into a boxed long, so neither the counter nor its increment is narrowed.
#[test]
fn a_counter_bounded_by_an_unknown_value_keeps_its_representation() {
    let (mut function, i, next) = counting_loop(None);
    let facts = analyze(&function);
    assert!(facts.converged());
    assert!(!facts.fact(next).is_some_and(|fact| fact.is_fixnum()));
    assert_eq!(propagate_facts(&mut function).narrowed_values, 0);
    assert_eq!(function.representations[&i], Representation::UnknownTagged);
}

/// The verifier rejects a fixnum representation of a checked operation that
/// no fact justifies: the guard the backend would drop has no proof.
#[test]
fn the_verifier_rejects_a_removed_guard_without_a_fact() {
    let (mut function, _, next) = counting_loop(None);
    verify_facts(&function).expect("nothing narrowed");
    function
        .representations
        .insert(next, Representation::FixnumTagged);
    for instruction in function
        .blocks
        .iter_mut()
        .flat_map(|block| &mut block.instructions)
    {
        if instruction.result == Some(next) {
            instruction.representation = Some(Representation::FixnumTagged);
        }
    }
    let error = verify_facts(&function).expect_err("unjustified fixnum");
    assert!(error.to_string().contains("sem fato"), "{error}");
}

/// A merge that receives a fixnum on one edge and the unknown parameter on
/// the other gains no fixnum fact.
#[test]
fn a_value_unknown_on_one_incoming_edge_gains_no_fact() {
    let mut merged = ValueId(0);
    let mut function = generic(|builder, n| {
        let one = fixnum(builder, 1);
        let test = type_test(builder, TypeTestKind::Map, n);
        let merge = builder.create_block(&[Representation::UnknownTagged]);
        builder.terminate(Terminator::CondBranch {
            condition: test,
            then_target: merge,
            then_arguments: vec![one],
            else_target: merge,
            else_arguments: vec![n],
        });
        builder.switch_to_block(merge);
        merged = builder.parameters(merge)[0];
        let sum = binary(builder, BinaryOp::Add, merged, one);
        builder.terminate(Terminator::Return(sum));
    });
    let facts = analyze(&function);
    assert_eq!(facts.fact(merged).map(|fact| fact.is_fixnum()), Some(false));
    assert_eq!(propagate_facts(&mut function).narrowed_values, 0);
}

/// A type test of a fixnum constant is false, so its true edge never runs:
/// the branch becomes a jump and the dead block goes.
#[test]
fn a_type_test_of_a_constant_decides_its_branch() {
    let mut function = generic(|builder, _| {
        let one = fixnum(builder, 1);
        let test = type_test(builder, TypeTestKind::PersistentVector, one);
        let (dead, live) = (builder.create_block(&[]), builder.create_block(&[]));
        builder.terminate(Terminator::CondBranch {
            condition: test,
            then_target: dead,
            then_arguments: Vec::new(),
            else_target: live,
            else_arguments: Vec::new(),
        });
        builder.switch_to_block(dead);
        builder.terminate(Terminator::Return(test));
        builder.switch_to_block(live);
        builder.terminate(Terminator::Return(one));
    });
    let blocks = function.blocks.len();
    let report = propagate_facts(&mut function);
    assert_eq!((report.decided_branches, report.removed_blocks), (1, 1));
    assert_eq!(function.blocks.len(), blocks - 1);
    verify_function(&function, VerifyOptions::default()).expect("valid IR");
}

/// The true edge of a type test gives the tested value its classes in the
/// blocks it alone enters: a repeated test there is decided.
#[test]
fn a_type_test_refines_the_blocks_its_edge_enters() {
    let (mut repeated, mut tested) = (ValueId(0), ValueId(0));
    let function = generic(|builder, n| {
        tested = n;
        let test = type_test(builder, TypeTestKind::PersistentVector, n);
        let (vector, other) = (builder.create_block(&[]), builder.create_block(&[]));
        builder.terminate(Terminator::CondBranch {
            condition: test,
            then_target: vector,
            then_arguments: Vec::new(),
            else_target: other,
            else_arguments: Vec::new(),
        });
        builder.switch_to_block(vector);
        repeated = type_test(builder, TypeTestKind::PersistentVector, n);
        builder.terminate(Terminator::Return(repeated));
        builder.switch_to_block(other);
        let map = type_test(builder, TypeTestKind::PersistentVector, n);
        builder.terminate(Terminator::Return(map));
    });
    let facts = analyze(&function);
    assert_eq!(facts.fact(repeated), Some(Fact::boolean(true)));
    let other = function.blocks.last().expect("block").id;
    assert_eq!(
        facts.fact_in(other, tested).map(|fact| fact.types),
        Some(TypeSet::UNKNOWN.difference(TypeSet::VECTOR))
    );
}

/// A fixnum guard on a proven fixnum goes; one on an unknown value stays.
#[test]
fn a_fixnum_guard_goes_only_with_a_fixnum_fact() {
    let mut function = generic(|builder, n| {
        let one = fixnum(builder, 1);
        for value in [one, n] {
            builder.append_effect(
                InstructionKind::Guard {
                    kind: GuardKind::IsFixnum,
                    value,
                },
                Effects::MAY_THROW,
                None,
            );
        }
        builder.terminate(Terminator::Return(one));
    });
    assert_eq!(propagate_facts(&mut function).removed_guards, 1);
    let guards = function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .filter(|instruction| matches!(instruction.kind, InstructionKind::Guard { .. }))
        .count();
    assert_eq!(guards, 1);
}

/// Nested counting loops reach a fixed point well within the round bound.
#[test]
fn nested_loops_converge() {
    let function = generic(|builder, n| {
        let zero = fixnum(builder, 0);
        let outer = builder.create_block(&[Representation::UnknownTagged]);
        let inner = builder.create_block(&[Representation::UnknownTagged; 2]);
        let (step, done) = (builder.create_block(&[]), builder.create_block(&[]));
        builder.terminate(Terminator::Branch {
            target: outer,
            arguments: vec![zero],
        });
        builder.switch_to_block(outer);
        let i = builder.parameters(outer)[0];
        builder.terminate(Terminator::Branch {
            target: inner,
            arguments: vec![i, zero],
        });
        builder.switch_to_block(inner);
        let params = builder.parameters(inner);
        let below = binary(builder, BinaryOp::LessThan, params[1], n);
        builder.terminate(Terminator::CondBranch {
            condition: below,
            then_target: step,
            then_arguments: Vec::new(),
            else_target: done,
            else_arguments: Vec::new(),
        });
        builder.switch_to_block(step);
        let j = inc(builder, params[1]);
        builder.terminate(Terminator::Branch {
            target: inner,
            arguments: vec![params[0], j],
        });
        builder.switch_to_block(done);
        let next = inc(builder, params[0]);
        builder.terminate(Terminator::Branch {
            target: outer,
            arguments: vec![next],
        });
    });
    assert!(analyze(&function).converged());
}

/// The instruction that defines `value` in `function`.
fn definition(function: &Function, value: ValueId) -> &crate::Instruction {
    function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .find(|instruction| instruction.result == Some(value))
        .expect("defined value")
}

/// An increment whose fixnum result the facts prove cannot overflow: it loses
/// its slow path, so it is no safepoint, and the verifier accepts it (#1164).
#[test]
fn a_bounded_counter_increment_is_exact() {
    let (mut function, _, next) = counting_loop(Some(1000));
    let report = propagate_facts(&mut function);
    assert_eq!(report.exact_operations, 1, "{report:?}");
    let increment = definition(&function, next);
    assert!(!increment.effects.may_safepoint());
    assert_eq!(increment.representation, Some(Representation::FixnumTagged));
    verify_function(&function, VerifyOptions::default()).expect("valid IR");
    verify_facts(&function).expect("justified exact increment");
}

/// An increment that may overflow keeps its slow path and its effects.
#[test]
fn an_unbounded_counter_increment_stays_checked() {
    let (mut function, _, next) = counting_loop(None);
    assert_eq!(propagate_facts(&mut function).exact_operations, 0);
    assert!(definition(&function, next).effects.may_safepoint());
}

/// The verifier rejects checked arithmetic without a safepoint whose fixnum
/// result no fact justifies: the backend would drop its overflow check.
#[test]
fn the_verifier_rejects_an_exact_increment_without_a_fact() {
    let (mut function, _, next) = counting_loop(None);
    for instruction in function
        .blocks
        .iter_mut()
        .flat_map(|block| &mut block.instructions)
        .filter(|instruction| instruction.result == Some(next))
    {
        instruction.effects = Effects::none();
    }
    let error = verify_facts(&function).expect_err("exact without a fact");
    assert!(error.to_string().contains("sem overflow"), "{error}");
}
