//! Unit tests for tag_version.rs: versioning the region a checked use of a
//! value dominates on one explicit fixnum test of that value (#513).

use super::*;
use crate::{
    propagate_facts, verify_facts, verify_function, Arity, BinaryOp, Constant, Effects,
    FunctionBuilder, FunctionId, InstructionKind, MethodEntry, Region, Representation, Terminator,
    UnaryOp, ValueId, VerifyOptions,
};

/// Effects of a checked operation, whose slow path may allocate and throw.
const CHECKED: Effects = Effects::MAY_ALLOCATE
    .union(Effects::MAY_SAFEPOINT)
    .union(Effects::MAY_THROW);

/// Effects of a call, which may run any code.
const CALL: Effects = CHECKED
    .union(Effects::READS_STATE)
    .union(Effects::WRITES_STATE)
    .union(Effects::MAY_PERFORM_IO);

/// A function of one method of `fixed` arguments, whose body `body` writes
/// from the method block with its parameters.
fn function(fixed: u32, body: impl FnOnce(&mut FunctionBuilder, Vec<ValueId>)) -> Function {
    let mut builder = FunctionBuilder::new("f");
    builder.add_entry_parameter(Representation::CallableTagged);
    let method = builder.create_method_block(Arity::fixed(fixed));
    builder.terminate(Terminator::ArityDispatch(vec![MethodEntry::new(
        Arity::fixed(fixed),
        method,
    )]));
    builder.switch_to_block(method);
    let parameters = builder.parameters(method);
    body(&mut builder, parameters);
    builder.finish()
}

/// Appends the fixnum constant `value`.
fn fixnum(builder: &mut FunctionBuilder, value: i64) -> ValueId {
    let kind = InstructionKind::Constant(Constant::Fixnum(value));
    builder.append(kind, Representation::FixnumTagged, Effects::none(), None)
}

/// Appends the checked `(op left right)`.
fn checked(builder: &mut FunctionBuilder, op: BinaryOp, left: ValueId, right: ValueId) -> ValueId {
    let kind = InstructionKind::Binary { op, left, right };
    builder.append(kind, Representation::UnknownTagged, CHECKED, None)
}

/// Appends the checked `(op left k)` for the fixnum constant `k`.
fn with_constant(builder: &mut FunctionBuilder, op: BinaryOp, left: ValueId, k: i64) -> ValueId {
    let constant = fixnum(builder, k);
    checked(builder, op, left, constant)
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

/// `(fn [n] (if (< n 2) n (+ (- n 1) (- n 2))))`, the shape of `fib`.
fn fib_shape() -> Function {
    function(1, |builder, parameters| {
        let n = parameters[0];
        let below = with_constant(builder, BinaryOp::LessThan, n, 2);
        let (leaf, inner) = (builder.create_block(&[]), builder.create_block(&[]));
        split(builder, below, leaf, inner);
        builder.switch_to_block(leaf);
        builder.terminate(Terminator::Return(n));
        builder.switch_to_block(inner);
        let first = with_constant(builder, BinaryOp::Sub, n, 1);
        let second = with_constant(builder, BinaryOp::Sub, n, 2);
        let sum = checked(builder, BinaryOp::Add, first, second);
        builder.terminate(Terminator::Return(sum));
    })
}

/// How many regions versioning `function` versions and how many exact
/// operations the facts then find, under every verifier.
fn versioned_and_exact(mut function: Function) -> (usize, usize) {
    let versioned = version_fixnum_regions(&mut function);
    verify_function(&function, VerifyOptions::default()).expect("valid versioned IR");
    let report = propagate_facts(&mut function);
    verify_function(&function, VerifyOptions::default()).expect("valid IR with facts");
    verify_facts(&function).expect("justified facts");
    (versioned, report.exact_operations)
}

/// The checked operations of `function` with an operand that is not
/// fixnum-represented, after the facts: those that keep a tag guard.
fn guarded(mut function: Function) -> usize {
    propagate_facts(&mut function);
    let fixnum = |value: &ValueId| {
        matches!(
            function.representations.get(value),
            Some(Representation::FixnumTagged | Representation::FixnumUnboxed)
        )
    };
    function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .filter(|instruction| instruction.effects.may_safepoint())
        .filter(|instruction| {
            matches!(
                instruction.kind,
                InstructionKind::Binary { .. } | InstructionKind::Unary { .. }
            )
        })
        .filter(|instruction| !instruction.kind.operands().iter().all(fixnum))
        .count()
}

#[test]
fn the_uses_that_a_first_checked_use_dominates_share_one_test() {
    assert_eq!(versioned_and_exact(fib_shape()), (1, 2));
}

/// Before, `<` and both `-` guard `n`, and `+` guards their results. After,
/// the generic version keeps those 4 guards and the fast one has none: its
/// subtractions are exact, and its sum adds two proven fixnums.
#[test]
fn the_fast_version_has_no_tag_guard() {
    let mut versioned = fib_shape();
    version_fixnum_regions(&mut versioned);
    assert_eq!(guarded(fib_shape()), 4);
    assert_eq!(guarded(versioned), 4);
}

#[test]
fn versioning_twice_changes_nothing() {
    let mut once = fib_shape();
    assert_eq!(version_fixnum_regions(&mut once), 1);
    let mut twice = once.clone();
    assert_eq!(version_fixnum_regions(&mut twice), 0);
    assert_eq!(twice, once);
}

#[test]
fn uses_in_sibling_branches_keep_their_guards() {
    let sibling = function(2, |builder, parameters| {
        let (v, c) = (parameters[0], parameters[1]);
        let zero = fixnum(builder, 0);
        let positive = checked(builder, BinaryOp::LessThan, zero, c);
        let (then, other) = (builder.create_block(&[]), builder.create_block(&[]));
        split(builder, positive, then, other);
        builder.switch_to_block(then);
        let up = with_constant(builder, BinaryOp::Add, v, 1);
        builder.terminate(Terminator::Return(up));
        builder.switch_to_block(other);
        let down = with_constant(builder, BinaryOp::Sub, v, 1);
        builder.terminate(Terminator::Return(down));
    });
    assert_eq!(versioned_and_exact(sibling).0, 0);
}

#[test]
fn a_use_after_a_join_is_not_dominated_by_one_in_a_branch() {
    let joined = function(2, |builder, parameters| {
        let (v, c) = (parameters[0], parameters[1]);
        let zero = fixnum(builder, 0);
        let positive = checked(builder, BinaryOp::LessThan, zero, c);
        let then = builder.create_block(&[]);
        let join = builder.create_block(&[Representation::UnknownTagged]);
        builder.terminate(Terminator::CondBranch {
            condition: positive,
            then_target: then,
            then_arguments: Vec::new(),
            else_target: join,
            else_arguments: vec![zero],
        });
        builder.switch_to_block(then);
        let up = with_constant(builder, BinaryOp::Add, v, 1);
        builder.terminate(Terminator::Branch {
            target: join,
            arguments: vec![up],
        });
        builder.switch_to_block(join);
        let x = builder.parameters(join)[0];
        let sum = checked(builder, BinaryOp::Add, x, v);
        builder.terminate(Terminator::Return(sum));
    });
    assert_eq!(versioned_and_exact(joined).0, 0);
}

/// The tag of a value never changes, so a call between its uses does not
/// invalidate the test.
#[test]
fn a_call_between_the_uses_keeps_the_test_valid() {
    let called = function(1, |builder, parameters| {
        let v = parameters[0];
        let up = with_constant(builder, BinaryOp::Add, v, 1);
        let kind = InstructionKind::Call {
            callee: FunctionId(0),
            arguments: vec![up],
        };
        let result = builder.append(kind, Representation::UnknownTagged, CALL, None);
        let down = with_constant(builder, BinaryOp::Sub, v, 1);
        let sum = checked(builder, BinaryOp::Add, result, down);
        builder.terminate(Terminator::Return(sum));
    });
    assert_eq!(versioned_and_exact(called).0, 1);
}

#[test]
fn a_value_used_once_is_not_versioned() {
    let once = function(1, |builder, parameters| {
        let up = with_constant(builder, BinaryOp::Add, parameters[0], 1);
        builder.terminate(Terminator::Return(up));
    });
    assert_eq!(versioned_and_exact(once), (0, 0));
}

#[test]
fn a_value_that_is_never_a_fixnum_is_not_versioned() {
    let never = function(0, |builder, _| {
        let kind = InstructionKind::Constant(Constant::Nil);
        let nil = builder.append(kind, Representation::NilImmediate, Effects::none(), None);
        let first = with_constant(builder, BinaryOp::Add, nil, 1);
        let second = with_constant(builder, BinaryOp::Add, nil, 2);
        let sum = checked(builder, BinaryOp::Add, first, second);
        builder.terminate(Terminator::Return(sum));
    });
    assert_eq!(versioned_and_exact(never).0, 0);
}

/// Two uses of `v` with more than [`REGION_LIMIT`] instructions between
/// them: the region of the first is too large, and the second dominates no
/// other use.
#[test]
fn a_region_above_the_size_limit_is_not_versioned() {
    let large = function(2, |builder, parameters| {
        let (v, w) = (parameters[0], parameters[1]);
        let first = with_constant(builder, BinaryOp::Add, v, 1);
        let mut acc = checked(builder, BinaryOp::Add, w, first);
        for _ in 0..REGION_LIMIT {
            let kind = InstructionKind::Copy(acc);
            acc = builder.append(kind, Representation::UnknownTagged, Effects::none(), None);
        }
        let last = checked(builder, BinaryOp::Add, acc, v);
        builder.terminate(Terminator::Return(last));
    });
    assert_eq!(versioned_and_exact(large).0, 0);
}

#[test]
fn a_function_with_try_regions_is_not_versioned() {
    let mut guarded = fib_shape();
    guarded.regions.push(Region {
        parent: None,
        landing: guarded.entry,
        state: ValueId(0),
    });
    assert_eq!(version_fixnum_regions(&mut guarded), 0);
}

#[test]
fn an_increment_counts_as_a_checked_use() {
    let incremented = function(1, |builder, parameters| {
        let v = parameters[0];
        let kind = InstructionKind::Unary {
            op: UnaryOp::Inc,
            value: v,
        };
        let up = builder.append(kind, Representation::UnknownTagged, CHECKED, None);
        let down = with_constant(builder, BinaryOp::Sub, v, 1);
        let sum = checked(builder, BinaryOp::Add, up, down);
        builder.terminate(Terminator::Return(sum));
    });
    assert_eq!(versioned_and_exact(incremented).0, 1);
}

/// `(loop [i 0] (if (< i n) (recur (+ (inc i) i)) i))`: the region of the
/// header's use of `i` loops back to the header, so a version would test
/// `i` again on every iteration; counted-loop versioning owns such loops.
#[test]
fn a_region_that_loops_back_to_its_test_is_not_versioned() {
    let looping = function(1, |builder, parameters| {
        let n = parameters[0];
        let zero = fixnum(builder, 0);
        let header = builder.create_block(&[Representation::UnknownTagged]);
        let (body, exit) = (builder.create_block(&[]), builder.create_block(&[]));
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: vec![zero],
        });
        builder.switch_to_block(header);
        let i = builder.parameters(header)[0];
        let below = checked(builder, BinaryOp::LessThan, i, n);
        split(builder, below, body, exit);
        builder.switch_to_block(body);
        let kind = InstructionKind::Unary {
            op: UnaryOp::Inc,
            value: i,
        };
        let up = builder.append(kind, Representation::UnknownTagged, CHECKED, None);
        let next = checked(builder, BinaryOp::Add, up, i);
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: vec![next],
        });
        builder.switch_to_block(exit);
        builder.terminate(Terminator::Return(i));
    });
    assert_eq!(versioned_and_exact(looping).0, 0);
}

/// `(fn [x y] (if (< y x) (- y 1) y))`, the shape of `tak`: in `(< y x)`,
/// `x` keeps its guard, so only `(- y 1)` would lose its guard entirely,
/// which does not pay for the test.
#[test]
fn a_use_that_keeps_another_operands_guard_does_not_count() {
    let partial = function(2, |builder, parameters| {
        let (x, y) = (parameters[0], parameters[1]);
        let below = checked(builder, BinaryOp::LessThan, y, x);
        let (then, other) = (builder.create_block(&[]), builder.create_block(&[]));
        split(builder, below, then, other);
        builder.switch_to_block(then);
        let down = with_constant(builder, BinaryOp::Sub, y, 1);
        builder.terminate(Terminator::Return(down));
        builder.switch_to_block(other);
        builder.terminate(Terminator::Return(y));
    });
    assert_eq!(versioned_and_exact(partial).0, 0);
}
