//! Unit tests for strength_reduce.rs: the products of a loop counter by a
//! constant become a header parameter stepped by a sum (#1528).

use super::*;
use crate::{
    propagate_facts, verify_facts, verify_function, Arity, FunctionBuilder, MethodEntry, Region,
    Representation, UnaryOp, VerifyOptions,
};

/// Effects of a checked operation, whose slow path may allocate and throw.
const CHECKED: Effects = Effects::MAY_ALLOCATE
    .union(Effects::MAY_SAFEPOINT)
    .union(Effects::MAY_THROW);

/// What the loop adds to its sum in each iteration.
#[derive(Clone, Copy)]
enum Product {
    /// `(* i k)`.
    Right(i64),
    /// `(* k i)`.
    Left(i64),
    /// `(+ 1 (* 2 i))`, and `(* 2 i)` again.
    Based,
    /// `(* i n)`: no constant.
    ByParameter,
    /// `(* i i)`: no constant.
    Square,
}

/// The start of the counter.
#[derive(Clone, Copy)]
enum Start {
    /// The fixnum constant.
    Constant(i64),
    /// `(inc k)`: a fixnum the facts know, defined by no constant.
    Computed(i64),
    /// The parameter `n`.
    Parameter,
}

/// How the loop runs: its start, bound and step, and its product.
#[derive(Clone, Copy)]
struct Shape {
    start: Start,
    /// The bound: a constant, or `None` for the parameter `n`.
    bound: Option<i64>,
    /// The constant step of the counter.
    step: i64,
    product: Product,
}

/// The shape of `(loop [i 0 s 0] (if (< i 50000) (recur (inc i) (+ s product)) s))`.
const fn shape(product: Product) -> Shape {
    Shape {
        start: Start::Constant(0),
        bound: Some(50_000),
        step: 1,
        product,
    }
}

/// `(fn [n] (loop [i start s 0] (if (< i bound) (recur (step i) (+ s product)) s)))`.
fn summing(shape: Shape) -> Function {
    let mut builder = FunctionBuilder::new("f");
    builder.add_entry_parameter(Representation::CallableTagged);
    let method = builder.create_method_block(Arity::fixed(1));
    builder.terminate(Terminator::ArityDispatch(vec![MethodEntry::new(
        Arity::fixed(1),
        method,
    )]));
    builder.switch_to_block(method);
    let n = builder.parameters(method)[0];
    let zero = constant(&mut builder, 0);
    let start = match shape.start {
        Start::Constant(start) => constant(&mut builder, start),
        Start::Computed(before) => {
            let before = constant(&mut builder, before);
            let kind = InstructionKind::Unary {
                op: UnaryOp::Inc,
                value: before,
            };
            builder.append(kind, Representation::UnknownTagged, CHECKED, None)
        }
        Start::Parameter => n,
    };
    let bound = shape.bound.map_or(n, |bound| constant(&mut builder, bound));
    let header = builder.create_block(&[Representation::UnknownTagged; 2]);
    let (body, exit) = (builder.create_block(&[]), builder.create_block(&[]));
    builder.terminate(Terminator::Branch {
        target: header,
        arguments: vec![start, zero],
    });
    builder.switch_to_block(header);
    let (i, s) = (builder.parameters(header)[0], builder.parameters(header)[1]);
    let test = checked(&mut builder, BinaryOp::LessThan, i, bound);
    builder.terminate(Terminator::CondBranch {
        condition: test,
        then_target: body,
        then_arguments: Vec::new(),
        else_target: exit,
        else_arguments: Vec::new(),
    });
    builder.switch_to_block(body);
    let addend = product(&mut builder, shape.product, i, n);
    let sum = checked(&mut builder, BinaryOp::Add, s, addend);
    let next = if shape.step == 1 {
        let kind = InstructionKind::Unary {
            op: UnaryOp::Inc,
            value: i,
        };
        builder.append(kind, Representation::UnknownTagged, CHECKED, None)
    } else {
        let step = constant(&mut builder, shape.step);
        checked(&mut builder, BinaryOp::Add, i, step)
    };
    builder.terminate(Terminator::Branch {
        target: header,
        arguments: vec![next, sum],
    });
    builder.switch_to_block(exit);
    builder.terminate(Terminator::Return(s));
    builder.finish()
}

/// Appends the value the loop adds for `product` of the counter `i`.
fn product(builder: &mut FunctionBuilder, product: Product, i: ValueId, n: ValueId) -> ValueId {
    match product {
        Product::Right(k) => {
            let k = constant(builder, k);
            checked(builder, BinaryOp::Mul, i, k)
        }
        Product::Left(k) => {
            let k = constant(builder, k);
            checked(builder, BinaryOp::Mul, k, i)
        }
        Product::Based => {
            let (one, two) = (constant(builder, 1), constant(builder, 2));
            let twice = checked(builder, BinaryOp::Mul, two, i);
            let based = checked(builder, BinaryOp::Add, one, twice);
            let again = checked(builder, BinaryOp::Mul, i, two);
            checked(builder, BinaryOp::Add, based, again)
        }
        Product::ByParameter => checked(builder, BinaryOp::Mul, i, n),
        Product::Square => checked(builder, BinaryOp::Mul, i, i),
    }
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

/// The multiplications of `function`.
fn multiplications(function: &Function) -> usize {
    function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .filter(|instruction| {
            matches!(
                instruction.kind,
                InstructionKind::Binary {
                    op: BinaryOp::Mul,
                    ..
                }
            )
        })
        .count()
}

/// Reduces `function`, checks the result valid with justified facts, and
/// returns how many reductions ran and the multiplications left.
fn reduced(mut function: Function) -> (usize, usize) {
    let count = reduce_derived_indices(&mut function);
    verify_function(&function, VerifyOptions::default()).expect("valid reduced IR");
    propagate_facts(&mut function);
    verify_function(&function, VerifyOptions::default()).expect("valid IR with facts");
    verify_facts(&function).expect("justified facts");
    (count, multiplications(&function))
}

#[test]
fn a_product_by_a_constant_becomes_a_stepped_parameter() {
    assert_eq!(reduced(summing(shape(Product::Right(3)))), (1, 0));
    assert_eq!(reduced(summing(shape(Product::Left(-2)))), (1, 0));
}

#[test]
fn every_product_by_the_same_constant_shares_one_parameter() {
    let mut function = summing(shape(Product::Based));
    assert_eq!(reduce_derived_indices(&mut function), 1);
    let header = &function.blocks.iter().find(|b| b.parameters.len() == 3);
    assert!(header.is_some(), "one derived parameter for both products");
    assert_eq!(reduced(summing(shape(Product::Based))), (1, 0));
}

#[test]
fn a_counter_stepped_by_a_constant_steps_the_parameter_by_its_multiple() {
    let stepped = Shape {
        step: 3,
        ..shape(Product::Right(2))
    };
    let mut function = summing(stepped);
    assert_eq!(reduce_derived_indices(&mut function), 1);
    let six = function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .any(|instruction| instruction.kind == InstructionKind::Constant(Constant::Fixnum(6)));
    assert!(six, "the parameter grows by 2 · 3");
    assert_eq!(reduced(summing(stepped)).1, 0);
}

#[test]
fn a_start_that_is_not_a_constant_is_multiplied_once_before_the_loop() {
    let computed = Shape {
        start: Start::Computed(4),
        ..shape(Product::Right(2))
    };
    assert_eq!(
        reduced(summing(computed)),
        (1, 1),
        "only the start's product"
    );
}

#[test]
fn a_start_that_may_be_any_fixnum_is_not_reduced() {
    let from_parameter = Shape {
        start: Start::Parameter,
        ..shape(Product::Right(2))
    };
    let original = summing(from_parameter);
    let mut function = original.clone();
    assert_eq!(
        reduce_derived_indices(&mut function),
        0,
        "n may be any fixnum"
    );
    assert_eq!(function, original);
}

#[test]
fn a_product_that_may_leave_the_fixnum_range_is_not_reduced() {
    let below_parameter = Shape {
        bound: None,
        ..shape(Product::Right(2))
    };
    let original = summing(below_parameter);
    let mut function = original.clone();
    assert_eq!(reduce_derived_indices(&mut function), 0);
    assert_eq!(function, original);
}

#[test]
fn a_product_without_a_constant_is_not_reduced() {
    assert_eq!(reduced(summing(shape(Product::ByParameter))), (0, 1));
    assert_eq!(reduced(summing(shape(Product::Square))), (0, 1));
}

#[test]
fn a_function_with_exception_regions_is_left_unchanged() {
    let mut function = summing(shape(Product::Right(2)));
    let state = function.blocks[1].parameters[0].value;
    function.regions.push(Region {
        parent: None,
        landing: function.blocks[1].id,
        state,
    });
    let original = function.clone();
    assert_eq!(reduce_derived_indices(&mut function), 0);
    assert_eq!(function, original);
}
