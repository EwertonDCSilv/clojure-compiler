//! Unit tests for loop_version.rs: versioning a counted loop on the fixnum
//! test of its bound and start, so the SCCP proves its counter (#1164).

use super::*;
use crate::{
    propagate_facts, verify_facts, verify_function, Arity, BinaryOp, Constant, Effects,
    FunctionBuilder, InstructionKind, MethodEntry, Representation, Terminator, UnaryOp,
    VerifyOptions,
};

/// Effects of a checked operation, whose slow path may allocate and throw.
const CHECKED: Effects = Effects::MAY_ALLOCATE
    .union(Effects::MAY_SAFEPOINT)
    .union(Effects::MAY_THROW);

/// How the tested loop starts, tests and steps its counter.
#[derive(Clone)]
struct Shape {
    /// The start: a fixnum constant, or `None` for the parameter `n`.
    start: Option<i64>,
    /// The comparison of the counter with the bound, counter on the left.
    test: BinaryOp,
    /// The bound: a constant, or `None` for the parameter `n`.
    bound: Option<Constant>,
    /// The step of the back edge.
    step: Step,
}

/// The value the back edge passes to the counter.
#[derive(Clone, Copy)]
enum Step {
    /// `(inc i)`.
    Inc,
    /// `(dec i)`.
    Dec,
    /// `(+ i k)`.
    Add(i64),
    /// `(+ i n)`: a step that is not a constant.
    ByParameter,
    /// `(* i 2)`: not an induction.
    Double,
}

/// `(fn [n] (loop [i start] (if (test i bound) (recur (step i)) i)))`.
fn counted(shape: Shape) -> Function {
    let mut builder = FunctionBuilder::new("f");
    builder.add_entry_parameter(Representation::CallableTagged);
    let method = builder.create_method_block(Arity::fixed(1));
    builder.terminate(Terminator::ArityDispatch(vec![MethodEntry::new(
        Arity::fixed(1),
        method,
    )]));
    builder.switch_to_block(method);
    let n = builder.parameters(method)[0];
    let start = shape
        .start
        .map_or(n, |start| constant(&mut builder, Constant::Fixnum(start)));
    let bound = shape.bound.map_or(n, |bound| constant(&mut builder, bound));
    let header = builder.create_block(&[Representation::UnknownTagged]);
    let (body, exit) = (builder.create_block(&[]), builder.create_block(&[]));
    builder.terminate(Terminator::Branch {
        target: header,
        arguments: vec![start],
    });
    builder.switch_to_block(header);
    let i = builder.parameters(header)[0];
    let condition = checked(
        &mut builder,
        InstructionKind::Binary {
            op: shape.test,
            left: i,
            right: bound,
        },
    );
    builder.terminate(Terminator::CondBranch {
        condition,
        then_target: body,
        then_arguments: Vec::new(),
        else_target: exit,
        else_arguments: Vec::new(),
    });
    builder.switch_to_block(body);
    let next = step(&mut builder, shape.step, i, n);
    builder.terminate(Terminator::Branch {
        target: header,
        arguments: vec![next],
    });
    builder.switch_to_block(exit);
    builder.terminate(Terminator::Return(i));
    builder.finish()
}

/// Appends `constant`.
fn constant(builder: &mut FunctionBuilder, constant: Constant) -> ValueId {
    let representation = constant.representation();
    builder.append(
        InstructionKind::Constant(constant),
        representation,
        Effects::none(),
        None,
    )
}

/// Appends the checked operation `kind`.
fn checked(builder: &mut FunctionBuilder, kind: InstructionKind) -> ValueId {
    builder.append(kind, Representation::UnknownTagged, CHECKED, None)
}

/// Appends the back edge's value of the counter `i`.
fn step(builder: &mut FunctionBuilder, step: Step, i: ValueId, n: ValueId) -> ValueId {
    let unary = |op| InstructionKind::Unary { op, value: i };
    let binary = |op, right| InstructionKind::Binary { op, left: i, right };
    let kind = match step {
        Step::Inc => unary(UnaryOp::Inc),
        Step::Dec => unary(UnaryOp::Dec),
        Step::Add(k) => binary(BinaryOp::Add, constant(builder, Constant::Fixnum(k))),
        Step::ByParameter => binary(BinaryOp::Add, n),
        Step::Double => binary(BinaryOp::Mul, constant(builder, Constant::Fixnum(2))),
    };
    checked(builder, kind)
}

/// How many loops versioning `shape` versions and how many exact increments
/// the facts then find, under every verifier.
fn exact_after_versioning(shape: Shape) -> (usize, usize) {
    versioned_and_exact(counted(shape))
}

/// The usual counter: from 0, below the parameter, by one.
const UP_TO_N: Shape = Shape {
    start: Some(0),
    test: BinaryOp::LessThan,
    bound: None,
    step: Step::Inc,
};

#[test]
fn a_counter_below_a_parameter_is_versioned_and_exact() {
    assert_eq!(exact_after_versioning(UP_TO_N), (1, 1));
}

#[test]
fn a_counter_from_a_parameter_up_to_a_constant_is_versioned_and_exact() {
    let shape = Shape {
        start: None,
        test: BinaryOp::LessThanOrEqual,
        bound: Some(Constant::Fixnum(1000)),
        ..UP_TO_N
    };
    assert_eq!(exact_after_versioning(shape), (1, 1));
}

#[test]
fn a_counter_with_a_constant_step_is_versioned_and_exact() {
    let shape = Shape {
        start: None,
        bound: Some(Constant::Fixnum(1000)),
        step: Step::Add(3),
        ..UP_TO_N
    };
    assert_eq!(exact_after_versioning(shape), (1, 1));
}

#[test]
fn a_counter_down_to_zero_is_versioned_and_exact() {
    let shape = Shape {
        start: None,
        test: BinaryOp::GreaterThan,
        bound: Some(Constant::Fixnum(0)),
        step: Step::Dec,
    };
    assert_eq!(exact_after_versioning(shape), (1, 1));
}

#[test]
fn a_loop_the_facts_already_prove_is_not_versioned() {
    let shape = Shape {
        bound: Some(Constant::Fixnum(1000)),
        ..UP_TO_N
    };
    assert_eq!(exact_after_versioning(shape), (0, 1));
}

#[test]
fn a_bound_that_is_never_a_fixnum_is_not_versioned() {
    let shape = Shape {
        bound: Some(Constant::Nil),
        ..UP_TO_N
    };
    assert_eq!(exact_after_versioning(shape).0, 0);
}

#[test]
fn a_step_that_is_not_a_constant_is_not_versioned() {
    let shape = Shape {
        step: Step::ByParameter,
        ..UP_TO_N
    };
    assert_eq!(exact_after_versioning(shape), (0, 0));
}

#[test]
fn a_back_edge_that_is_not_an_induction_is_not_versioned() {
    let shape = Shape {
        step: Step::Double,
        ..UP_TO_N
    };
    assert_eq!(exact_after_versioning(shape), (0, 0));
}

#[test]
fn a_copy_whose_counter_may_pass_the_fixnum_range_is_undone() {
    let shape = Shape {
        step: Step::Add(3),
        ..UP_TO_N
    };
    assert_eq!(exact_after_versioning(shape), (0, 0));
}

/// `(fn [n] (loop [i 0] (if (< i n) (if (< i 10) (recur (inc i)) (recur
/// other)) i)))`, where `other` is the step `other` of `i`, or `i` itself
/// for `None`.
fn two_back_edges(other: Option<Step>) -> Function {
    let mut builder = FunctionBuilder::new("f");
    builder.add_entry_parameter(Representation::CallableTagged);
    let method = builder.create_method_block(Arity::fixed(1));
    builder.terminate(Terminator::ArityDispatch(vec![MethodEntry::new(
        Arity::fixed(1),
        method,
    )]));
    builder.switch_to_block(method);
    let n = builder.parameters(method)[0];
    let start = constant(&mut builder, Constant::Fixnum(0));
    let header = builder.create_block(&[Representation::UnknownTagged]);
    let [body, first, second, exit] = [(); 4].map(|()| builder.create_block(&[]));
    builder.terminate(Terminator::Branch {
        target: header,
        arguments: vec![start],
    });
    builder.switch_to_block(header);
    let i = builder.parameters(header)[0];
    let below = comparison(&mut builder, i, n);
    split(&mut builder, below, body, exit);
    builder.switch_to_block(body);
    let ten = constant(&mut builder, Constant::Fixnum(10));
    let small = comparison(&mut builder, i, ten);
    split(&mut builder, small, first, second);
    for (latch, step_of) in [(first, Some(Step::Inc)), (second, other)] {
        builder.switch_to_block(latch);
        let next = step_of.map_or(i, |kind| step(&mut builder, kind, i, n));
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: vec![next],
        });
    }
    builder.switch_to_block(exit);
    builder.terminate(Terminator::Return(i));
    builder.finish()
}

/// Appends the checked `(< left right)`.
fn comparison(builder: &mut FunctionBuilder, left: ValueId, right: ValueId) -> ValueId {
    let kind = InstructionKind::Binary {
        op: BinaryOp::LessThan,
        left,
        right,
    };
    checked(builder, kind)
}

/// Ends the current block with a branch on `condition` to `then` or `other`.
fn split(builder: &mut FunctionBuilder, condition: ValueId, then: BlockId, other: BlockId) {
    builder.terminate(Terminator::CondBranch {
        condition,
        then_target: then,
        then_arguments: Vec::new(),
        else_target: other,
        else_arguments: Vec::new(),
    });
}

/// How many loops versioning `function` versions and how many exact
/// increments the facts then find, under every verifier.
fn versioned_and_exact(mut function: Function) -> (usize, usize) {
    let versioned = version_counted_loops(&mut function);
    verify_function(&function, VerifyOptions::default()).expect("valid versioned IR");
    let report = propagate_facts(&mut function);
    verify_function(&function, VerifyOptions::default()).expect("valid IR with facts");
    verify_facts(&function).expect("justified facts");
    (versioned, report.exact_operations)
}

#[test]
fn a_counter_that_every_back_edge_steps_is_versioned_and_exact() {
    assert_eq!(versioned_and_exact(two_back_edges(Some(Step::Inc))), (1, 2));
}

/// The increment below the constant 10 stays exact without versioning.
#[test]
fn a_back_edge_that_keeps_the_counter_is_not_versioned() {
    assert_eq!(versioned_and_exact(two_back_edges(None)), (0, 1));
}
