//! Unit tests for unbox_doubles.rs and double_flow.rs (#1488): which values
//! become unboxed doubles, where their boxes go, and which stay tagged.

use super::*;
use crate::double_flow::DOUBLE_OF;
use crate::{verify_function, Arity, ConstId, FunctionBuilder, MethodEntry, VerifyOptions};

/// Effects of a checked operation, whose slow path may allocate and throw.
const CHECKED: Effects = SLOW_CALL;

/// The pool of the tests: `c0` is 0.0, `c1` is 4.0, `c2` is a string.
fn pool() -> Vec<HeapConstant> {
    vec![
        HeapConstant::float(0.0),
        HeapConstant::float(4.0),
        HeapConstant::Str("s".into()),
    ]
}

/// Appends the load of pool constant `index`.
fn load(builder: &mut FunctionBuilder, index: u32) -> ValueId {
    builder.append(
        InstructionKind::LoadConstant(ConstId(index)),
        Representation::HeapReference,
        Effects::READS_STATE.union(BOXING),
        None,
    )
}

/// Appends the checked binary `op` of `left` and `right`.
fn binary(
    builder: &mut FunctionBuilder,
    op: BinaryOp,
    (left, right): (ValueId, ValueId),
) -> ValueId {
    builder.append(
        InstructionKind::Binary { op, left, right },
        Representation::UnknownTagged,
        CHECKED,
        None,
    )
}

/// Appends a fixnum constant.
fn fixnum(builder: &mut FunctionBuilder, value: i64) -> ValueId {
    builder.append(
        InstructionKind::Constant(Constant::Fixnum(value)),
        Representation::FixnumTagged,
        Effects::none(),
        None,
    )
}

/// Appends the call of `cljn_print` with `value`.
fn print(builder: &mut FunctionBuilder, value: ValueId) {
    builder.append(
        InstructionKind::RuntimeCall {
            symbol: "cljn_print".into(),
            arguments: vec![value],
        },
        Representation::NilImmediate,
        CHECKED,
        None,
    );
}

/// A tagged function of one parameter `c`, whose body `body` writes from
/// the method block, block 1, with `c`.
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

/// `(loop [x 0.0 k 0] (if (> x 4.0) <exit> (recur (+ (* x x) c) (+ k 1))))`
/// with the header b2, the body b3 and the exit b4, where `exit` receives
/// `x` and `k` and ends the function.
fn mandel_loop(exit: impl FnOnce(&mut FunctionBuilder, ValueId, ValueId)) -> Function {
    generic(|builder, c| {
        let zero = load(builder, 0);
        let k0 = fixnum(builder, 0);
        let tagged = Representation::UnknownTagged;
        let header = builder.create_block(&[tagged, tagged]);
        let body = builder.create_block(&[]);
        let done = builder.create_block(&[]);
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: vec![zero, k0],
        });
        builder.switch_to_block(header);
        let (x, k) = (builder.parameters(header)[0], builder.parameters(header)[1]);
        let four = load(builder, 1);
        let escaped = binary(builder, BinaryOp::GreaterThan, (x, four));
        builder.terminate(Terminator::CondBranch {
            condition: escaped,
            then_target: done,
            then_arguments: Vec::new(),
            else_target: body,
            else_arguments: Vec::new(),
        });
        builder.switch_to_block(body);
        let square = binary(builder, BinaryOp::Mul, (x, x));
        let next = binary(builder, BinaryOp::Add, (square, c));
        let one = fixnum(builder, 1);
        let k1 = binary(builder, BinaryOp::Add, (k, one));
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: vec![next, k1],
        });
        builder.switch_to_block(done);
        exit(builder, x, k);
    })
}

/// The instructions of `function` that may allocate, as `(block, kind)`.
fn allocations(function: &Function) -> Vec<(u32, InstructionKind)> {
    function
        .blocks
        .iter()
        .flat_map(|block| block.instructions.iter().map(move |i| (block.id.0, i)))
        .filter(|(_, instruction)| instruction.effects.contains(Effects::MAY_ALLOCATE))
        .map(|(block, instruction)| (block, instruction.kind.clone()))
        .collect()
}

/// The blocks of the `DoubleBox`es of `function`.
fn box_blocks(function: &Function) -> Vec<u32> {
    allocations(function)
        .into_iter()
        .filter(|(_, kind)| matches!(kind, InstructionKind::DoubleBox(_)))
        .map(|(block, _)| block)
        .collect()
}

/// `function` rewritten with the test pool and verified, with the number of
/// rewritten operations.
fn unboxed(mut function: Function) -> (Function, usize) {
    let rewritten = unbox_doubles(&mut function, &pool());
    verify_function(&function, VerifyOptions::default()).unwrap();
    (function, rewritten)
}

#[test]
fn a_double_loop_allocates_nothing_but_the_conversion_of_its_tagged_operand() {
    let (function, rewritten) = unboxed(mandel_loop(|builder, _, k| {
        builder.terminate(Terminator::Return(k))
    }));
    // `>`, `*`, and the `+` of `c`; the fixnum `+ k 1` stays checked.
    assert_eq!(rewritten, 3);
    let header = &function.blocks[2];
    let representations: Vec<_> = header.parameters.iter().map(|p| p.representation).collect();
    assert_eq!(
        representations,
        [Representation::DoubleUnboxed, Representation::UnknownTagged]
    );
    let allocating: Vec<_> = allocations(&function)
        .into_iter()
        .map(|(_, kind)| kind)
        .collect();
    // `c` is converted right before the `+` that reads it, where `cljn_add`
    // converted it; the loads of 0.0 and 4.0 are gone.
    assert!(
        matches!(
            allocating[..],
            [
                InstructionKind::DoubleUnbox {
                    op: NumberOperator::Add,
                    ..
                },
                InstructionKind::Binary {
                    op: BinaryOp::Add,
                    ..
                },
            ]
        ),
        "{allocating:?}"
    );
}

#[test]
fn a_returned_loop_double_is_boxed_once_on_the_exit_path() {
    let (function, _) = unboxed(mandel_loop(|builder, x, _| {
        builder.terminate(Terminator::Return(x))
    }));
    // b4 is the exit block, outside the loop of b2 and b3.
    assert_eq!(box_blocks(&function), [4]);
}

#[test]
fn a_double_passed_to_a_call_in_a_loop_is_boxed_after_its_definition() {
    // The call in the loop body reads the square: one box per iteration,
    // as the checked `*` allocated before.
    let (function, _) = unboxed(generic(|builder, c| {
        let zero = load(builder, 0);
        let header = builder.create_block(&[Representation::UnknownTagged]);
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: vec![zero],
        });
        builder.switch_to_block(header);
        let x = builder.parameters(header)[0];
        let square = binary(builder, BinaryOp::Mul, (x, x));
        print(builder, square);
        let next = binary(builder, BinaryOp::Add, (square, c));
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: vec![next],
        });
    }));
    assert_eq!(box_blocks(&function), [2]);
    let instructions = &function.blocks[2].instructions;
    let boxed = instructions.iter().find_map(|i| match i.kind {
        InstructionKind::DoubleBox(_) => i.result,
        _ => None,
    });
    let printed = instructions.iter().find_map(|i| match &i.kind {
        InstructionKind::RuntimeCall { arguments, .. } => Some(arguments[0]),
        _ => None,
    });
    assert_eq!(printed, boxed);
}

#[test]
fn a_loop_parameter_with_a_tagged_input_stays_tagged() {
    // `(loop [x c] (recur (* x 0.0)))`: `x` enters with the unknown `c`.
    let (function, rewritten) = unboxed(generic(|builder, c| {
        let header = builder.create_block(&[Representation::UnknownTagged]);
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: vec![c],
        });
        builder.switch_to_block(header);
        let x = builder.parameters(header)[0];
        let zero = load(builder, 0);
        let next = binary(builder, BinaryOp::Mul, (x, zero));
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: vec![next],
        });
    }));
    assert_eq!(rewritten, 1);
    let header = &function.blocks[2];
    assert_eq!(
        header.parameters[0].representation,
        Representation::UnknownTagged
    );
    // The product is a double, boxed for the tagged parameter.
    assert_eq!(box_blocks(&function), [2]);
}

#[test]
fn fixnum_code_and_non_double_constants_are_left_unchanged() {
    let build = || {
        generic(|builder, c| {
            let text = load(builder, 2);
            let one = fixnum(builder, 1);
            let sum = binary(builder, BinaryOp::Add, (c, one));
            let more = binary(builder, BinaryOp::Add, (sum, text));
            builder.terminate(Terminator::Return(more));
        })
    };
    let mut function = build();
    assert_eq!(unbox_doubles(&mut function, &pool()), 0);
    assert_eq!(function, build());
}

#[test]
fn an_unboxed_constant_serves_the_double_uses_of_a_loaded_double() {
    // `(let [z 0.0] (print z) (< (* z c) 1))`: `z` stays the pool constant
    // for the call, and an unboxed constant feeds the product.
    let (function, _) = unboxed(generic(|builder, c| {
        let zero = load(builder, 0);
        print(builder, zero);
        let product = binary(builder, BinaryOp::Mul, (zero, c));
        let one = fixnum(builder, 1);
        let compared = binary(builder, BinaryOp::LessThan, (product, one));
        builder.terminate(Terminator::Return(compared));
    }));
    let kinds: Vec<&InstructionKind> = function.blocks[1]
        .instructions
        .iter()
        .map(|i| &i.kind)
        .collect();
    assert!(
        matches!(
            kinds[..],
            [
                InstructionKind::LoadConstant(_),
                InstructionKind::Constant(Constant::Double(0)),
                InstructionKind::RuntimeCall { .. },
                InstructionKind::DoubleUnbox {
                    op: NumberOperator::Mul,
                    ..
                },
                InstructionKind::DoubleArith {
                    op: DoubleOp::Mul,
                    ..
                },
                InstructionKind::Constant(Constant::Fixnum(1)),
                InstructionKind::DoubleUnbox {
                    op: NumberOperator::LessThan,
                    ..
                },
                InstructionKind::DoubleCompare {
                    op: DoubleCmp::LessThan,
                    ..
                },
            ]
        ),
        "{kinds:?}"
    );
    assert!(box_blocks(&function).is_empty());
}

#[test]
fn a_function_with_exception_regions_is_left_unchanged() {
    let mut function = mandel_loop(|builder, x, _| builder.terminate(Terminator::Return(x)));
    let state = function.blocks[1].parameters[0].value;
    function.regions.push(crate::Region {
        parent: None,
        landing: function.blocks[1].id,
        state,
    });
    let before = function.clone();
    assert_eq!(unbox_doubles(&mut function, &pool()), 0);
    assert_eq!(function, before);
}

/// Appends `(double value)`, the coercion of a `^double` hint (#1530).
fn double_of(builder: &mut FunctionBuilder, value: ValueId) -> ValueId {
    builder.append(
        InstructionKind::RuntimeCall {
            symbol: DOUBLE_OF.into(),
            arguments: vec![value],
        },
        Representation::UnknownTagged,
        CHECKED,
        None,
    )
}

/// The kinds of the instructions of block `id` of `function`.
fn kinds(function: &Function, id: usize) -> Vec<&InstructionKind> {
    function.blocks[id]
        .instructions
        .iter()
        .map(|i| &i.kind)
        .collect()
}

#[test]
fn a_coerced_double_used_only_as_a_double_converts_once_without_its_call() {
    // `(let [d (double c)] (< (* d d) 1))`: the call is gone and `d` is the
    // unboxed conversion of `c`, which throws as `double` does.
    let (function, _) = unboxed(generic(|builder, c| {
        let d = double_of(builder, c);
        let square = binary(builder, BinaryOp::Mul, (d, d));
        let one = fixnum(builder, 1);
        let compared = binary(builder, BinaryOp::LessThan, (square, one));
        builder.terminate(Terminator::Return(compared));
    }));
    let kinds = kinds(&function, 1);
    assert!(
        matches!(
            kinds[..],
            [
                InstructionKind::DoubleUnbox {
                    op: NumberOperator::Double,
                    ..
                },
                InstructionKind::DoubleArith {
                    op: DoubleOp::Mul,
                    ..
                },
                InstructionKind::Constant(Constant::Fixnum(1)),
                InstructionKind::DoubleUnbox {
                    op: NumberOperator::LessThan,
                    ..
                },
                InstructionKind::DoubleCompare { .. },
            ]
        ),
        "{kinds:?}"
    );
    assert!(box_blocks(&function).is_empty());
}

#[test]
fn a_coerced_double_that_escapes_keeps_its_call_and_allocates_no_box() {
    // `(let [d (double c)] (print d) (* d 0.0))`: `double` returns a double
    // unchanged, so the escaping use keeps its result; the product reads an
    // unboxed copy of it.
    let (function, _) = unboxed(generic(|builder, c| {
        let d = double_of(builder, c);
        print(builder, d);
        let zero = load(builder, 0);
        let product = binary(builder, BinaryOp::Mul, (d, zero));
        builder.terminate(Terminator::Return(product));
    }));
    let kinds = kinds(&function, 1);
    let call = function.blocks[1].instructions[0].result;
    assert!(
        matches!(
            kinds[..],
            [
                InstructionKind::RuntimeCall { .. },
                InstructionKind::DoubleUnbox {
                    op: NumberOperator::Double,
                    value,
                },
                InstructionKind::RuntimeCall { .. },
                InstructionKind::Constant(Constant::Double(0)),
                InstructionKind::DoubleArith { .. },
                InstructionKind::DoubleBox(_),
            ] if Some(*value) == call
        ),
        "{kinds:?}"
    );
}

#[test]
fn a_coerced_loop_input_is_converted_before_the_loop() {
    // mandel_loop with `c` coerced first: the `+` in the body reads the
    // unboxed conversion, so the loop converts nothing.
    let (function, _) = unboxed(generic(|builder, c| {
        let d = double_of(builder, c);
        let zero = load(builder, 0);
        let header = builder.create_block(&[Representation::UnknownTagged]);
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: vec![zero],
        });
        builder.switch_to_block(header);
        let x = builder.parameters(header)[0];
        let next = binary(builder, BinaryOp::Add, (x, d));
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: vec![next],
        });
    }));
    assert!(
        kinds(&function, 2)
            .iter()
            .all(|kind| !matches!(kind, InstructionKind::DoubleUnbox { .. })),
        "{:?}",
        kinds(&function, 2)
    );
    assert!(allocations(&function).iter().all(|(block, _)| *block == 1));
}
