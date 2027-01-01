//! Unit tests for sccp_induction.rs: the derived inductions a block keeps
//! between two parameters and the facts the SCCP narrows with them (#1528).

use super::*;
use crate::facts::FIXNUM_MAX;
use crate::{
    analyze, Arity, BinaryOp, Constant, Effects, FunctionBuilder, InstructionKind, MethodEntry,
    Representation, Terminator, UnaryOp,
};

/// Effects of a checked operation, whose slow path may allocate and throw.
const CHECKED: Effects = Effects::MAY_ALLOCATE
    .union(Effects::MAY_SAFEPOINT)
    .union(Effects::MAY_THROW);

/// What the back edge passes to `j`.
#[derive(Clone, Copy)]
enum Next {
    /// `(+ j k)`.
    Add(i64),
    /// `(* j 2)`: not a step.
    Double,
}

/// `(fn [] (loop [i 0 j start] (if (< i 50000) (recur (inc i) next) j)))`,
/// with `j` used in the body as `(+ j 0)`; returns the function and the value
/// of that use.
fn manual(start: i64, next: Next) -> (Function, ValueId) {
    let mut builder = FunctionBuilder::new("f");
    builder.add_entry_parameter(Representation::CallableTagged);
    let method = builder.create_method_block(Arity::fixed(0));
    builder.terminate(Terminator::ArityDispatch(vec![MethodEntry::new(
        Arity::fixed(0),
        method,
    )]));
    builder.switch_to_block(method);
    let zero = constant(&mut builder, 0);
    let first = constant(&mut builder, start);
    let bound = constant(&mut builder, 50_000);
    let header = builder.create_block(&[Representation::UnknownTagged; 2]);
    let (body, exit) = (builder.create_block(&[]), builder.create_block(&[]));
    builder.terminate(Terminator::Branch {
        target: header,
        arguments: vec![zero, first],
    });
    builder.switch_to_block(header);
    let (i, j) = (builder.parameters(header)[0], builder.parameters(header)[1]);
    let test = checked(&mut builder, BinaryOp::LessThan, i, bound);
    builder.terminate(Terminator::CondBranch {
        condition: test,
        then_target: body,
        then_arguments: Vec::new(),
        else_target: exit,
        else_arguments: Vec::new(),
    });
    builder.switch_to_block(body);
    let used = checked(&mut builder, BinaryOp::Add, j, zero);
    let step = builder.append(
        InstructionKind::Unary {
            op: UnaryOp::Inc,
            value: i,
        },
        Representation::UnknownTagged,
        CHECKED,
        None,
    );
    let next = match next {
        Next::Add(k) => {
            let k = constant(&mut builder, k);
            checked(&mut builder, BinaryOp::Add, j, k)
        }
        Next::Double => {
            let two = constant(&mut builder, 2);
            checked(&mut builder, BinaryOp::Mul, j, two)
        }
    };
    builder.terminate(Terminator::Branch {
        target: header,
        arguments: vec![step, next],
    });
    builder.switch_to_block(exit);
    builder.terminate(Terminator::Return(j));
    (builder.finish(), used)
}

/// Appends the fixnum constant `value`.
fn constant(builder: &mut FunctionBuilder, value: i64) -> ValueId {
    let constant = Constant::Fixnum(value);
    let representation = constant.representation();
    builder.append(
        InstructionKind::Constant(constant),
        representation,
        Effects::none(),
        None,
    )
}

/// Appends the checked operation `op` on `left` and `right`.
fn checked(builder: &mut FunctionBuilder, op: BinaryOp, left: ValueId, right: ValueId) -> ValueId {
    builder.append(
        InstructionKind::Binary { op, left, right },
        Representation::UnknownTagged,
        CHECKED,
        None,
    )
}

/// The derived inductions of `function`.
fn derived_of(function: &Function) -> Vec<Derived> {
    let definitions = function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .filter_map(|instruction| instruction.result.map(|value| (value, &instruction.kind)))
        .collect();
    derived_inductions(function, &definitions)
}

#[test]
fn a_parameter_stepped_by_twice_the_counter_step_is_derived() {
    let (function, _) = manual(0, Next::Add(2));
    let derived = derived_of(&function);
    assert_eq!(derived.len(), 1, "{derived:?}");
    assert_eq!(derived[0].scale, 2);
}

#[test]
fn the_loop_test_narrows_a_derived_parameter_to_a_fixnum() {
    let (function, used) = manual(0, Next::Add(2));
    let facts = analyze(&function);
    let fact = facts.fact(used).expect("evaluated");
    assert!(fact.is_fixnum(), "{fact:?}");
    assert_eq!((fact.range.lo, fact.range.hi), (0, 99_998));
}

#[test]
fn a_start_that_breaks_the_relation_is_not_derived() {
    let (function, used) = manual(1, Next::Add(2));
    assert!(derived_of(&function).is_empty());
    assert!(!analyze(&function)
        .fact(used)
        .expect("evaluated")
        .is_fixnum());
}

#[test]
fn a_back_edge_that_is_not_a_step_is_not_derived() {
    let (function, _) = manual(0, Next::Double);
    assert!(derived_of(&function).is_empty());
}

#[test]
fn a_step_of_the_counter_alone_is_not_derived() {
    let (function, _) = manual(0, Next::Add(0));
    assert!(derived_of(&function).is_empty());
}

#[test]
fn refine_scales_the_counter_interval() {
    let derived = Derived {
        value: ValueId(1),
        counter: ValueId(0),
        scale: -3,
    };
    let counter = Fact::fixnum_in(Interval { lo: 0, hi: 10 });
    let fact = refine(derived, counter, Fact::of(TypeSet::NUMBER));
    assert!(fact.is_fixnum());
    assert_eq!((fact.range.lo, fact.range.hi), (-30, 0));
}

#[test]
fn refine_keeps_the_fact_when_the_product_may_overflow() {
    let derived = Derived {
        value: ValueId(1),
        counter: ValueId(0),
        scale: 2,
    };
    let counter = Fact::fixnum_in(Interval {
        lo: 0,
        hi: FIXNUM_MAX,
    });
    let fact = Fact::of(TypeSet::NUMBER);
    assert_eq!(refine(derived, counter, fact), fact);
}

#[test]
fn refine_keeps_the_fact_of_a_counter_that_may_not_be_a_fixnum() {
    let derived = Derived {
        value: ValueId(1),
        counter: ValueId(0),
        scale: 2,
    };
    let fact = Fact::of(TypeSet::NUMBER);
    assert_eq!(refine(derived, Fact::of(TypeSet::NUMBER), fact), fact);
    assert_eq!(
        refine(derived, Fact::fixnum(3), Fact::of(TypeSet::EMPTY)),
        Fact::of(TypeSet::EMPTY)
    );
}
