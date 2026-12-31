//! Unit tests for invariant_version.rs: versioning a loop on a type test of
//! the invariants it unboxes (#1529) or counts (#514), so the copy reads each
//! one once.

use super::*;
use crate::{
    propagate_facts, verify_facts, verify_function, Arity, Constant, DoubleCmp, DoubleOp, Effects,
    FunctionBuilder, InstructionKind, MethodEntry, NumberOperator, Representation, Terminator,
    TypeTestKind, ValueId, VerifyOptions,
};

/// Effects of a checked operation, whose slow path may allocate and throw.
const CHECKED: Effects = Effects::MAY_ALLOCATE
    .union(Effects::MAY_SAFEPOINT)
    .union(Effects::MAY_THROW);

/// What the tested loop adds to its accumulator in each iteration.
#[derive(Clone, Copy)]
enum Addend {
    /// The parameter `c`.
    Parameter,
    /// The parameters `c` and `d`.
    TwoParameters,
    /// A double the loop boxes from its accumulator.
    LoopValue,
    /// The fixnum constant 3, defined before the loop.
    Fixnum,
}

/// How the tested loop leaves.
#[derive(Clone, Copy, PartialEq)]
enum Exits {
    /// By the false edge of its test.
    One,
    /// Also by the true edge of `(> z 50.0)` in its body, to the same exit.
    Shared,
}

/// `(fn [c d] (loop [z 0.0] (if (< z 100.0) (recur (+ z addend)) z)))`, with
/// the doubles unboxed as `unbox_doubles` leaves them.
fn accumulate(addend: Addend) -> Function {
    accumulate_with(addend, Exits::One)
}

/// [`accumulate`] that leaves by `exits`.
fn accumulate_with(addend: Addend, exits: Exits) -> Function {
    let mut builder = FunctionBuilder::new("f");
    builder.add_entry_parameter(Representation::CallableTagged);
    let method = builder.create_method_block(Arity::fixed(2));
    builder.terminate(Terminator::ArityDispatch(vec![MethodEntry::new(
        Arity::fixed(2),
        method,
    )]));
    builder.switch_to_block(method);
    let (c, d) = (builder.parameters(method)[0], builder.parameters(method)[1]);
    let zero = raw_double(&mut builder, 0.0);
    let limit = raw_double(&mut builder, 100.0);
    let half = raw_double(&mut builder, 50.0);
    let three = builder.append(
        InstructionKind::Constant(Constant::Fixnum(3)),
        Representation::FixnumTagged,
        Effects::none(),
        None,
    );
    let header = builder.create_block(&[Representation::DoubleUnboxed]);
    let (body, exit) = (builder.create_block(&[]), builder.create_block(&[]));
    builder.terminate(Terminator::Branch {
        target: header,
        arguments: vec![zero],
    });
    builder.switch_to_block(header);
    let z = builder.parameters(header)[0];
    let condition = compare(&mut builder, DoubleCmp::LessThan, z, limit);
    branch(&mut builder, condition, body, exit);
    builder.switch_to_block(body);
    if exits == Exits::Shared {
        let rest = builder.create_block(&[]);
        let over = compare(&mut builder, DoubleCmp::GreaterThan, z, half);
        branch(&mut builder, over, exit, rest);
        builder.switch_to_block(rest);
    }
    let addends = match addend {
        Addend::Parameter => vec![c],
        Addend::TwoParameters => vec![c, d],
        Addend::LoopValue => vec![boxed(&mut builder, z)],
        Addend::Fixnum => vec![three],
    };
    let next = addends
        .into_iter()
        .fold(z, |sum, value| add(&mut builder, sum, value));
    builder.terminate(Terminator::Branch {
        target: header,
        arguments: vec![next],
    });
    builder.switch_to_block(exit);
    let result = boxed(&mut builder, z);
    builder.terminate(Terminator::Return(result));
    builder.finish()
}

/// Appends the double comparison `(op left right)`.
fn compare(builder: &mut FunctionBuilder, op: DoubleCmp, left: ValueId, right: ValueId) -> ValueId {
    builder.append(
        InstructionKind::DoubleCompare { op, left, right },
        Representation::BooleanImmediate,
        Effects::none(),
        None,
    )
}

/// Ends the current block with a branch on `condition` to `then` or `other`.
fn branch(builder: &mut FunctionBuilder, condition: ValueId, then: BlockId, other: BlockId) {
    builder.terminate(Terminator::CondBranch {
        condition,
        then_target: then,
        then_arguments: Vec::new(),
        else_target: other,
        else_arguments: Vec::new(),
    });
}

/// Appends the unboxed double constant `value`.
fn raw_double(builder: &mut FunctionBuilder, value: f64) -> ValueId {
    builder.append(
        InstructionKind::Constant(Constant::Double(value.to_bits())),
        Representation::DoubleUnboxed,
        Effects::none(),
        None,
    )
}

/// Appends a new boxed double of the unboxed `value`.
fn boxed(builder: &mut FunctionBuilder, value: ValueId) -> ValueId {
    builder.append(
        InstructionKind::DoubleBox(value),
        Representation::HeapReference,
        Effects::MAY_ALLOCATE.union(Effects::MAY_SAFEPOINT),
        None,
    )
}

/// Appends `(+ sum value)` with the tagged `value` unboxed first.
fn add(builder: &mut FunctionBuilder, sum: ValueId, value: ValueId) -> ValueId {
    let raw = builder.append(
        InstructionKind::DoubleUnbox {
            op: NumberOperator::Add,
            value,
        },
        Representation::DoubleUnboxed,
        CHECKED,
        None,
    );
    builder.append(
        InstructionKind::DoubleArith {
            op: DoubleOp::Add,
            left: sum,
            right: raw,
        },
        Representation::DoubleUnboxed,
        Effects::none(),
        None,
    )
}

/// What versioning `addend`'s loop leaves, under every verifier: how many
/// loops it versions, how many double tests and how many unboxes it keeps.
fn versioned(addend: Addend) -> (usize, usize, usize) {
    versioned_function(accumulate(addend))
}

/// What versioning `function` leaves, as [`versioned`] counts it.
fn versioned_function(mut function: Function) -> (usize, usize, usize) {
    let versioned = version_invariant_reads(&mut function);
    verify_function(&function, VerifyOptions::default()).expect("valid versioned IR");
    propagate_facts(&mut function);
    verify_function(&function, VerifyOptions::default()).expect("valid IR with facts");
    verify_facts(&function).expect("justified facts");
    let kinds = || {
        function
            .blocks
            .iter()
            .flat_map(|block| &block.instructions)
            .map(|instruction| &instruction.kind)
    };
    let tests = kinds()
        .filter(|kind| {
            matches!(
                kind,
                InstructionKind::TypeTest {
                    kind: TypeTestKind::Double,
                    ..
                }
            )
        })
        .count();
    let unboxes = kinds()
        .filter(|kind| matches!(kind, InstructionKind::DoubleUnbox { .. }))
        .count();
    (versioned, tests, unboxes)
}

/// The copy unboxes `c` once before the loop; the original keeps its unbox.
#[test]
fn an_invariant_the_loop_unboxes_is_unboxed_once_before_the_copy() {
    assert_eq!(versioned(Addend::Parameter), (1, 1, 2));
}

#[test]
fn every_invariant_the_loop_unboxes_is_tested() {
    assert_eq!(versioned(Addend::TwoParameters), (1, 2, 4));
}

#[test]
fn a_value_of_the_loop_is_not_an_invariant() {
    assert_eq!(versioned(Addend::LoopValue), (0, 0, 1));
}

/// A proven fixnum is never a double: its conversion has no tag tests.
#[test]
fn an_invariant_that_is_never_a_double_is_not_tested() {
    assert_eq!(versioned(Addend::Fixnum), (0, 0, 1));
}

#[test]
fn a_function_with_exception_regions_is_left_unchanged() {
    let mut function = accumulate(Addend::Parameter);
    let state = function.blocks[1].parameters[0].value;
    function.regions.push(crate::Region {
        parent: None,
        landing: function.blocks[1].id,
        state,
    });
    assert_eq!(version_invariant_reads(&mut function), 0);
}

/// The exit that both loop edges enter receives the accumulator from either
/// copy.
#[test]
fn an_exit_that_two_loop_edges_enter_is_repaired() {
    let function = accumulate_with(Addend::Parameter, Exits::Shared);
    assert_eq!(versioned_function(function), (1, 1, 2));
}

/// What the counted value of [`indexing`] is.
#[derive(Clone, Copy)]
enum Counted {
    /// The parameter `v`, which may be a vector.
    Parameter,
    /// `nil`, never a vector.
    Nil,
}

/// What the body of [`indexing`] reads with `nth`.
#[derive(Clone, Copy, PartialEq)]
enum Indexed {
    /// Nothing.
    Nothing,
    /// The counted value.
    Counted,
    /// A vector the body conjoins, defined in the loop.
    LoopValue,
}

/// `(fn [v] (loop [i 0] (if (< i (count counted)) (recur (inc i)) i)))`, whose
/// body also reads `(nth indexed i)`.
fn indexing(counted: Counted, indexed: Indexed) -> Function {
    let mut builder = FunctionBuilder::new("f");
    builder.add_entry_parameter(Representation::CallableTagged);
    let method = builder.create_method_block(Arity::fixed(1));
    builder.terminate(Terminator::ArityDispatch(vec![MethodEntry::new(
        Arity::fixed(1),
        method,
    )]));
    builder.switch_to_block(method);
    let value = match counted {
        Counted::Parameter => builder.parameters(method)[0],
        Counted::Nil => builder.append(
            InstructionKind::Constant(Constant::Nil),
            Representation::NilImmediate,
            Effects::none(),
            None,
        ),
    };
    let zero = builder.append(
        InstructionKind::Constant(Constant::Fixnum(0)),
        Representation::FixnumTagged,
        Effects::none(),
        None,
    );
    let header = builder.create_block(&[Representation::UnknownTagged]);
    let (body, exit) = (builder.create_block(&[]), builder.create_block(&[]));
    builder.terminate(Terminator::Branch {
        target: header,
        arguments: vec![zero],
    });
    builder.switch_to_block(header);
    let i = builder.parameters(header)[0];
    let count = builder.append(
        InstructionKind::InlineCall {
            op: InlineOp::Count,
            arguments: vec![value],
        },
        Representation::UnknownTagged,
        Effects::READS_STATE
            .union(Effects::WRITES_STATE)
            .union(CHECKED)
            .union(Effects::MAY_PERFORM_IO),
        None,
    );
    let below = builder.append(
        InstructionKind::Binary {
            op: crate::BinaryOp::LessThan,
            left: i,
            right: count,
        },
        Representation::UnknownTagged,
        CHECKED,
        None,
    );
    branch(&mut builder, below, body, exit);
    builder.switch_to_block(body);
    let read = match indexed {
        Indexed::Nothing => None,
        Indexed::Counted => Some(value),
        Indexed::LoopValue => Some(builder.append(
            InstructionKind::RuntimeCall {
                symbol: "cljn_vector".into(),
                arguments: vec![i],
            },
            Representation::UnknownTagged,
            Effects::MAY_ALLOCATE.union(Effects::MAY_SAFEPOINT),
            None,
        )),
    };
    if let Some(read) = read {
        builder.append(
            InstructionKind::InlineCall {
                op: InlineOp::Nth,
                arguments: vec![read, i],
            },
            Representation::UnknownTagged,
            CHECKED.union(Effects::READS_STATE),
            None,
        );
    }
    let next = builder.append(
        InstructionKind::Unary {
            op: crate::UnaryOp::Inc,
            value: i,
        },
        Representation::UnknownTagged,
        CHECKED,
        None,
    );
    builder.terminate(Terminator::Branch {
        target: header,
        arguments: vec![next],
    });
    builder.switch_to_block(exit);
    builder.terminate(Terminator::Return(i));
    builder.finish()
}

/// How many loops versioning `counted`'s loop versions, how many vector
/// tests and how many counts it leaves, under every verifier.
fn counted_once(counted: Counted) -> (usize, usize, usize) {
    let (versioned, tests, counts, _) = indexed_once(counted, Indexed::Nothing);
    (versioned, tests, counts)
}

/// [`counted_once`] of [`indexing`], with the index reads of a proven vector
/// it leaves.
fn indexed_once(counted: Counted, indexed: Indexed) -> (usize, usize, usize, usize) {
    let mut function = indexing(counted, indexed);
    let versioned = version_invariant_reads(&mut function);
    verify_function(&function, VerifyOptions::default()).expect("valid versioned IR");
    propagate_facts(&mut function);
    verify_function(&function, VerifyOptions::default()).expect("valid IR with facts");
    verify_facts(&function).expect("justified facts");
    let kinds: Vec<&InstructionKind> = function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .map(|instruction| &instruction.kind)
        .collect();
    let tests = kinds
        .iter()
        .filter(|kind| {
            matches!(
                kind,
                InstructionKind::TypeTest {
                    kind: TypeTestKind::PersistentVector,
                    ..
                }
            )
        })
        .count();
    let counts = kinds
        .iter()
        .filter(|kind| {
            matches!(
                kind,
                InstructionKind::InlineCall {
                    op: InlineOp::Count,
                    ..
                }
            )
        })
        .count();
    let proven = kinds
        .iter()
        .filter(|kind| {
            matches!(
                kind,
                InstructionKind::InlineCall {
                    op: InlineOp::VectorNth { .. },
                    ..
                }
            )
        })
        .count();
    (versioned, tests, counts, proven)
}

/// The copy counts the vector once before the loop; the original keeps its
/// count, which a lazy sequence would realize.
#[test]
fn an_invariant_the_loop_counts_is_counted_once_before_the_copy() {
    assert_eq!(counted_once(Counted::Parameter), (1, 1, 2));
}

#[test]
fn an_invariant_that_is_never_a_vector_is_not_tested() {
    assert_eq!(counted_once(Counted::Nil), (0, 0, 1));
}

/// The copy reads the counted vector without its type test, and still counts
/// it once (#1532); the original keeps its `nth`.
#[test]
fn an_invariant_the_loop_indexes_is_read_as_a_proven_vector_in_the_copy() {
    assert_eq!(
        indexed_once(Counted::Parameter, Indexed::Counted),
        (1, 1, 2, 1)
    );
}

#[test]
fn an_indexed_value_of_the_loop_is_not_tested() {
    assert_eq!(
        indexed_once(Counted::Parameter, Indexed::LoopValue),
        (1, 1, 2, 0)
    );
}

#[test]
fn an_indexed_invariant_that_is_never_a_vector_is_not_tested() {
    assert_eq!(indexed_once(Counted::Nil, Indexed::Counted), (0, 0, 1, 0));
}
