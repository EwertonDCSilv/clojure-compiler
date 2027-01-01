//! Unit tests for inline.rs: which direct calls get the body of a small leaf
//! in their place, what the copy looks like, and the budgets (#515).

use super::*;
use crate::{
    verify_function, verify_module, Arity, BinaryOp, ConstId, Constant, Effects, FunctionBuilder,
    MethodEntry, PoolItem, Region, RegionId, Representation, VerifyOptions,
};
use clojure_span::Span;

/// Effects of a call that may run Clojure code: every effect.
const CALL: Effects = Effects::MAY_ALLOCATE
    .union(Effects::MAY_SAFEPOINT)
    .union(Effects::MAY_THROW)
    .union(Effects::READS_STATE)
    .union(Effects::WRITES_STATE)
    .union(Effects::MAY_PERFORM_IO);

/// Effects of a checked arithmetic operation with a slow path.
const SLOW_PATH: Effects = Effects::MAY_ALLOCATE
    .union(Effects::MAY_SAFEPOINT)
    .union(Effects::MAY_THROW);

/// The leaf's identifier in [`module`].
const LEAF: FunctionId = FunctionId(1);

/// Appends a call of `callee` with `arguments`.
fn call(builder: &mut FunctionBuilder, callee: FunctionId, arguments: Vec<ValueId>) -> ValueId {
    builder.append(
        InstructionKind::Call { callee, arguments },
        Representation::UnknownTagged,
        CALL,
        None,
    )
}

/// Appends the fixnum `value`, tagged.
fn fixnum(builder: &mut FunctionBuilder, value: i64) -> ValueId {
    builder.append(
        InstructionKind::Constant(Constant::Fixnum(value)),
        Representation::FixnumTagged,
        Effects::none(),
        None,
    )
}

/// Appends the checked `left + right`.
fn add(builder: &mut FunctionBuilder, left: ValueId, right: ValueId) -> ValueId {
    builder.append(
        InstructionKind::Binary {
            op: BinaryOp::Add,
            left,
            right,
        },
        Representation::UnknownTagged,
        SLOW_PATH,
        Some(Span::new(0, 3, 9)),
    )
}

/// A tagged function of one method of `fixed` parameters, whose `body`
/// fills the method block.
fn function(
    name: &str,
    fixed: u32,
    body: impl FnOnce(&mut FunctionBuilder, BlockId, Vec<ValueId>),
) -> Function {
    let mut builder = FunctionBuilder::new(name);
    builder.add_entry_parameter(Representation::CallableTagged);
    let method = builder.create_method_block(Arity::fixed(fixed));
    builder.terminate(Terminator::ArityDispatch(vec![MethodEntry::new(
        Arity::fixed(fixed),
        method,
    )]));
    builder.switch_to_block(method);
    let parameters = builder.parameters(method);
    body(&mut builder, method, parameters);
    builder.finish()
}

/// `(fn [x] (+ x 1))` with `extra` more additions of 1.
fn incrementing(extra: usize) -> Function {
    function("leaf", 1, |builder, _, parameters| {
        let one = fixnum(builder, 1);
        let mut value = add(builder, parameters[0], one);
        for _ in 0..extra {
            value = add(builder, value, one);
        }
        builder.terminate(Terminator::Return(value));
    })
}

/// `(fn [n acc] (if (= n 0) acc (recur (- n 1) (+ acc n))))`: a loop whose
/// `recur` branches back to the method block.
fn counting_down() -> Function {
    function("leaf", 2, |builder, method, parameters| {
        let (n, acc) = (parameters[0], parameters[1]);
        let zero = fixnum(builder, 0);
        let done = builder.append(
            InstructionKind::Binary {
                op: BinaryOp::Equal,
                left: n,
                right: zero,
            },
            Representation::BooleanImmediate,
            SLOW_PATH,
            None,
        );
        let exit = builder.create_block(&[]);
        let step = builder.create_block(&[]);
        builder.terminate(Terminator::CondBranch {
            condition: done,
            then_target: exit,
            then_arguments: Vec::new(),
            else_target: step,
            else_arguments: Vec::new(),
        });
        builder.switch_to_block(exit);
        builder.terminate(Terminator::Return(acc));
        builder.switch_to_block(step);
        let one = fixnum(builder, 1);
        let next = builder.append(
            InstructionKind::Binary {
                op: BinaryOp::Sub,
                left: n,
                right: one,
            },
            Representation::UnknownTagged,
            SLOW_PATH,
            None,
        );
        let sum = add(builder, acc, n);
        builder.terminate(Terminator::Branch {
            target: method,
            arguments: vec![next, sum],
        });
    })
}

/// The program entry: `calls` calls of the leaf with `arguments` fixnums,
/// whose results it adds, the first call in a `try` region when `in_try`.
fn main_calling(arguments: usize, calls: usize) -> Function {
    let mut builder = FunctionBuilder::new("main");
    let values: Vec<ValueId> = (0..arguments)
        .map(|index| fixnum(&mut builder, index as i64 + 5))
        .collect();
    let mut total = call(&mut builder, LEAF, values.clone());
    for _ in 1..calls {
        let next = call(&mut builder, LEAF, values.clone());
        total = add(&mut builder, total, next);
    }
    builder.terminate(Terminator::Return(total));
    builder.finish()
}

/// Appends the checked `left - right`.
fn sub(builder: &mut FunctionBuilder, left: ValueId, right: ValueId) -> ValueId {
    builder.append(
        InstructionKind::Binary {
            op: BinaryOp::Sub,
            left,
            right,
        },
        Representation::UnknownTagged,
        SLOW_PATH,
        None,
    )
}

/// Ends the current block with a branch on `(= value 0)`: to `zero` when it
/// holds, else to a new block, which becomes current and is returned.
fn unless_zero(builder: &mut FunctionBuilder, value: ValueId, zero: BlockId) -> BlockId {
    let nought = fixnum(builder, 0);
    let done = builder.append(
        InstructionKind::Binary {
            op: BinaryOp::Equal,
            left: value,
            right: nought,
        },
        Representation::BooleanImmediate,
        SLOW_PATH,
        None,
    );
    let other = builder.create_block(&[]);
    builder.terminate(Terminator::CondBranch {
        condition: done,
        then_target: zero,
        then_arguments: Vec::new(),
        else_target: other,
        else_arguments: Vec::new(),
    });
    builder.switch_to_block(other);
    other
}

/// Where the leaf call of [`main_looping`] sits in its loop.
#[derive(Clone, Copy, Debug)]
enum Placement {
    /// On every iteration.
    Always,
    /// Behind a test that some iterations fail.
    Guarded,
    /// In an inner loop, on each of its iterations, which an outer iteration
    /// may skip.
    Inner,
}

/// The program entry: a loop `(loop [n 3] (when-not (= n 0) ... (recur (- n
/// 1))))` that calls the leaf with `arguments` copies of `n` at `placement`.
fn main_looping(arguments: usize, placement: Placement) -> Function {
    let mut builder = FunctionBuilder::new("main");
    let start = fixnum(&mut builder, 3);
    let header = builder.create_block(&[Representation::UnknownTagged]);
    builder.terminate(Terminator::Branch {
        target: header,
        arguments: vec![start],
    });
    builder.switch_to_block(header);
    let n = builder.parameters(header)[0];
    let exit = builder.create_block(&[]);
    unless_zero(&mut builder, n, exit);
    let latch = builder.create_block(&[]);
    match placement {
        Placement::Always => {
            call(&mut builder, LEAF, vec![n; arguments]);
            builder.terminate(Terminator::Branch {
                target: latch,
                arguments: Vec::new(),
            });
        }
        Placement::Guarded => {
            let one = fixnum(&mut builder, 1);
            let odd = sub(&mut builder, n, one);
            unless_zero(&mut builder, odd, latch);
            call(&mut builder, LEAF, vec![n; arguments]);
            builder.terminate(Terminator::Branch {
                target: latch,
                arguments: Vec::new(),
            });
        }
        Placement::Inner => {
            let inner = builder.create_block(&[Representation::UnknownTagged]);
            builder.terminate(Terminator::Branch {
                target: inner,
                arguments: vec![n],
            });
            builder.switch_to_block(inner);
            let m = builder.parameters(inner)[0];
            unless_zero(&mut builder, m, latch);
            call(&mut builder, LEAF, vec![m; arguments]);
            let one = fixnum(&mut builder, 1);
            let next = sub(&mut builder, m, one);
            builder.terminate(Terminator::Branch {
                target: inner,
                arguments: vec![next],
            });
        }
    }
    builder.switch_to_block(latch);
    let one = fixnum(&mut builder, 1);
    let next = sub(&mut builder, n, one);
    builder.terminate(Terminator::Branch {
        target: header,
        arguments: vec![next],
    });
    builder.switch_to_block(exit);
    builder.terminate(Terminator::Return(n));
    builder.finish()
}

/// A program whose `main` calls `leaf` `calls` times with `arguments` values.
fn module(leaf: Function, arguments: usize, calls: usize) -> Module {
    Module {
        functions: vec![main_calling(arguments, calls), leaf],
        constants: Vec::new(),
        global_count: 0,
        main: Some(FunctionId(0)),
    }
}

/// The callees of the direct calls of `function`, in order.
fn callees(function: &Function) -> Vec<FunctionId> {
    function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .filter_map(|instruction| match instruction.kind {
            InstructionKind::Call { callee, .. } => Some(callee),
            _ => None,
        })
        .collect()
}

/// The number of instructions of `function` of the binary `op`.
fn binaries(function: &Function, op: BinaryOp) -> usize {
    function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .filter(|instruction| matches!(instruction.kind, InstructionKind::Binary { op: found, .. } if found == op))
        .count()
}

/// Checks `module` and each of its functions with the IR verifier.
fn verifies(module: &Module) {
    verify_module(module, VerifyOptions::default())
        .unwrap_or_else(|error| panic!("{error:?}\n{}", crate::print_module(module)));
    for function in &module.functions {
        verify_function(function, VerifyOptions::default()).expect("function verifies");
    }
}

#[test]
fn a_call_of_a_small_leaf_gets_its_body() {
    let mut module = module(incrementing(0), 1, 1);
    assert_eq!(inline_leaf_calls(&mut module), 1);
    let main = &module.functions[0];
    assert!(callees(main).is_empty());
    assert_eq!(binaries(main, BinaryOp::Add), 1);
    let span = main
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .find(|instruction| matches!(instruction.kind, InstructionKind::Binary { .. }))
        .and_then(|instruction| instruction.span);
    assert_eq!(span, Some(Span::new(0, 3, 9)));
    verifies(&module);
}

#[test]
fn a_leaf_with_a_loop_is_copied_with_its_recur_edge() {
    let mut module = module(counting_down(), 2, 2);
    assert_eq!(inline_leaf_calls(&mut module), 2);
    let main = &module.functions[0];
    assert!(callees(main).is_empty());
    assert_eq!(binaries(main, BinaryOp::Sub), 2);
    verifies(&module);
}

#[test]
fn calls_outside_the_contract_keep_the_call() {
    let recursive = function("leaf", 1, |builder, _, parameters| {
        let result = call(builder, LEAF, parameters);
        builder.terminate(Terminator::Return(result));
    });
    let large = incrementing(LEAF_BUDGET);
    let reads_self = {
        let mut builder = FunctionBuilder::new("leaf");
        let this = builder.add_entry_parameter(Representation::CallableTagged);
        let method = builder.create_method_block(Arity::fixed(1));
        builder.terminate(Terminator::ArityDispatch(vec![MethodEntry::new(
            Arity::fixed(1),
            method,
        )]));
        builder.switch_to_block(method);
        builder.terminate(Terminator::Return(this));
        builder.finish()
    };
    for (case, leaf, arguments) in [
        ("recursive", recursive, 1),
        ("large", large, 1),
        ("self", reads_self, 1),
        ("arity", incrementing(0), 2),
    ] {
        let mut module = module(leaf, arguments, 1);
        assert_eq!(inline_leaf_calls(&mut module), 0, "{case}");
        assert_eq!(callees(&module.functions[0]), vec![LEAF], "{case}");
    }
}

#[test]
fn a_call_in_a_try_region_keeps_the_call() {
    let mut module = module(incrementing(0), 1, 1);
    let main = &mut module.functions[0];
    main.regions.push(Region {
        parent: None,
        landing: main.entry,
        state: ValueId(0),
    });
    main.blocks[0].region = Some(RegionId(0));
    assert_eq!(inline_leaf_calls(&mut module), 0);
    assert_eq!(callees(&module.functions[0]), vec![LEAF]);
}

#[test]
fn a_caller_stops_growing_at_its_budget() {
    let leaf = incrementing(LEAF_BUDGET - 3);
    let size = LEAF_BUDGET - 1;
    let calls = CALLER_BUDGET / size + 2;
    let mut module = module(leaf, 1, calls);
    let inlined = inline_leaf_calls(&mut module);
    assert_eq!(inlined, CALLER_BUDGET / size);
    assert_eq!(callees(&module.functions[0]).len(), calls - inlined);
    verifies(&module);
}

#[test]
fn a_leaf_with_a_loop_is_copied_only_where_every_iteration_calls_it() {
    for (placement, inlined) in [
        (Placement::Always, 1),
        (Placement::Guarded, 0),
        (Placement::Inner, 1),
    ] {
        let mut module = module(counting_down(), 2, 1);
        module.functions[0] = main_looping(2, placement);
        verifies(&module);
        assert_eq!(inline_leaf_calls(&mut module), inlined, "{placement:?}");
        assert_eq!(
            callees(&module.functions[0]).len(),
            1 - inlined,
            "{placement:?}"
        );
        verifies(&module);
    }
}

#[test]
fn a_leaf_without_a_loop_is_copied_on_a_guarded_path() {
    let mut module = module(incrementing(0), 1, 1);
    module.functions[0] = main_looping(1, Placement::Guarded);
    assert_eq!(inline_leaf_calls(&mut module), 1);
    assert!(callees(&module.functions[0]).is_empty());
    verifies(&module);
}

/// The pool of the constant tests: `[1]`, `:k`, 1.0, `[]` and a string.
fn pool() -> Vec<HeapConstant> {
    vec![
        HeapConstant::Vector(vec![PoolItem::Immediate(Constant::Fixnum(1))]),
        HeapConstant::Keyword("k".into()),
        HeapConstant::float(1.0),
        HeapConstant::Vector(Vec::new()),
        HeapConstant::Str("s".into()),
    ]
}

/// The pool index of 1.0 in [`pool`].
const ONE_POINT_ZERO: u32 = 2;

/// Appends the load of pool constant `index`.
fn load(builder: &mut FunctionBuilder, index: u32) -> ValueId {
    builder.append(
        InstructionKind::LoadConstant(ConstId(index)),
        Representation::HeapReference,
        Effects::READS_STATE.union(SLOW_PATH),
        None,
    )
}

/// Appends `(/ dividend divisor)`, the runtime call of `cljn_div`.
fn divide(builder: &mut FunctionBuilder, dividend: ValueId, divisor: ValueId) -> ValueId {
    builder.append(
        InstructionKind::RuntimeCall {
            symbol: DIVIDE.into(),
            arguments: vec![dividend, divisor],
        },
        Representation::UnknownTagged,
        SLOW_PATH,
        None,
    )
}

/// The program entry `(leaf (load constant))` of [`pool`], then `body` of
/// the call's result and the loaded constant, whose value it returns.
fn main_with_pool(
    constant: u32,
    body: impl FnOnce(&mut FunctionBuilder, ValueId, ValueId) -> ValueId,
) -> Function {
    let mut builder = FunctionBuilder::new("main");
    let loaded = load(&mut builder, constant);
    let result = call(&mut builder, LEAF, vec![loaded]);
    let value = body(&mut builder, result, loaded);
    builder.terminate(Terminator::Return(value));
    builder.finish()
}

/// A program of `main` and `leaf` over [`pool`].
fn pooled(main: Function, leaf: Function) -> Module {
    Module {
        functions: vec![main, leaf],
        constants: pool(),
        global_count: 0,
        main: Some(FunctionId(0)),
    }
}

#[test]
fn a_leaf_that_loads_a_site_cached_literal_keeps_the_call() {
    for (constant, inlined) in [(0, 0), (1, 1), (ONE_POINT_ZERO, 1), (3, 1), (4, 1)] {
        let leaf = function("leaf", 1, |builder, _, _| {
            let literal = load(builder, constant);
            builder.terminate(Terminator::Return(literal));
        });
        let mut module = pooled(main_with_pool(0, |_, result, _| result), leaf);
        assert_eq!(
            inline_leaf_calls(&mut module),
            inlined,
            "constant {constant}"
        );
        verifies(&module);
    }
}

#[test]
fn a_copy_that_would_make_a_division_ieee_keeps_the_call() {
    let identity = || {
        function("leaf", 1, |builder, _, parameters| {
            builder.terminate(Terminator::Return(parameters[0]));
        })
    };
    let halving = function("leaf", 1, |builder, _, parameters| {
        let zero = fixnum(builder, 0);
        let quotient = divide(builder, parameters[0], zero);
        builder.terminate(Terminator::Return(quotient));
    });
    let through_result = main_with_pool(ONE_POINT_ZERO, |builder, result, _| {
        let zero = fixnum(builder, 0);
        divide(builder, result, zero)
    });
    let through_argument = main_with_pool(ONE_POINT_ZERO, |_, result, _| result);
    for (case, main, leaf) in [
        ("result", through_result, identity()),
        ("argument", through_argument, halving),
    ] {
        let mut module = pooled(main, leaf);
        assert_eq!(inline_leaf_calls(&mut module), 0, "{case}");
        assert_eq!(callees(&module.functions[0]), vec![LEAF], "{case}");
    }
    let already_ieee = main_with_pool(ONE_POINT_ZERO, |builder, _, loaded| {
        let zero = fixnum(builder, 0);
        divide(builder, loaded, zero)
    });
    let mut module = pooled(already_ieee, identity());
    assert_eq!(inline_leaf_calls(&mut module), 1);
    verifies(&module);
}
