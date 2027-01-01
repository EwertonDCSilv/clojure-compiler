//! Contract of the IR backend for calls and closures (#1444): direct calls
//! of a generic entry, recursion, calls of function values and keywords,
//! `apply`, function references, closures, and capture reads run through a C
//! harness linked with the runtime, normally and under GC stress, and their
//! arity and callability errors are the runtime's, as on the direct path.

#[allow(dead_code)]
mod ir_support;

use clojure_ir::{
    Arity, BinaryOp, Effects, Function, FunctionBuilder, FunctionId, InstructionKind, MethodEntry,
    Module, Representation, Terminator, ValueId,
};
use ir_support::{checked, clif_of, fixnum, function, module, Harness};

/// Effects of a call, which may do anything.
const CALL: Effects = Effects::READS_STATE
    .union(Effects::WRITES_STATE)
    .union(Effects::MAY_ALLOCATE)
    .union(Effects::MAY_SAFEPOINT)
    .union(Effects::MAY_THROW)
    .union(Effects::MAY_PERFORM_IO);

/// Effects of a function reference, built once into the constant cache.
const CONSTANT_CACHE: Effects = Effects::READS_STATE
    .union(Effects::MAY_ALLOCATE)
    .union(Effects::MAY_SAFEPOINT);

/// Effects of a closure construction, which allocates its object.
const CLOSURE: Effects = Effects::MAY_ALLOCATE.union(Effects::MAY_SAFEPOINT);

/// The functions of the harness module, in `FunctionId` order.
const INC1: FunctionId = FunctionId(0);
const FIB: FunctionId = FunctionId(2);
const ADDER_FN: FunctionId = FunctionId(6);
const ADD2: FunctionId = FunctionId(8);

/// A call of `kind` with the effects of any call.
fn call(builder: &mut FunctionBuilder, kind: InstructionKind) -> ValueId {
    builder.append(kind, Representation::UnknownTagged, CALL, None)
}

/// `(fn [x] (+ x 1))`.
fn inc1() -> Function {
    function("ir_inc1", 1, |builder, parameters| {
        let one = fixnum(builder, 1);
        let result = checked(builder, BinaryOp::Add, parameters[0], one);
        builder.terminate(Terminator::Return(result));
    })
}

/// `(fn [a b] (+ a b))`.
fn add2() -> Function {
    function("ir_add2", 2, |builder, parameters| {
        let result = checked(builder, BinaryOp::Add, parameters[0], parameters[1]);
        builder.terminate(Terminator::Return(result));
    })
}

/// `(fn [a] (ir_inc1 a))`: a direct call of a generic entry.
fn direct() -> Function {
    function("ir_call", 1, |builder, parameters| {
        let kind = InstructionKind::Call {
            callee: INC1,
            arguments: parameters,
        };
        let result = call(builder, kind);
        builder.terminate(Terminator::Return(result));
    })
}

/// `(fn [n] (if (< n 2) n (+ (fib (- n 1)) (fib (- n 2)))))`: the first
/// result lives across the second recursive call.
fn fib() -> Function {
    function("ir_fib", 1, |builder, parameters| {
        let n = parameters[0];
        let two = fixnum(builder, 2);
        let small = builder.append(
            InstructionKind::Binary {
                op: BinaryOp::LessThan,
                left: n,
                right: two,
            },
            Representation::BooleanImmediate,
            ir_support::SLOW_PATH,
            None,
        );
        let (base, recursive) = (builder.create_block(&[]), builder.create_block(&[]));
        builder.terminate(Terminator::CondBranch {
            condition: small,
            then_target: base,
            then_arguments: Vec::new(),
            else_target: recursive,
            else_arguments: Vec::new(),
        });
        builder.switch_to_block(base);
        builder.terminate(Terminator::Return(n));
        builder.switch_to_block(recursive);
        let mut results = Vec::new();
        for step in [1, 2] {
            let step = fixnum(builder, step);
            let smaller = checked(builder, BinaryOp::Sub, n, step);
            let kind = InstructionKind::Call {
                callee: FIB,
                arguments: vec![smaller],
            };
            results.push(call(builder, kind));
        }
        let sum = checked(builder, BinaryOp::Add, results[0], results[1]);
        builder.terminate(Terminator::Return(sum));
    })
}

/// `(fn [] target)`: the value of the capture-free function `target`.
fn reference(name: &str, target: FunctionId) -> Function {
    function(name, 0, |builder, _| {
        let value = builder.append(
            InstructionKind::FunctionRef(target),
            Representation::CallableTagged,
            CONSTANT_CACHE,
            None,
        );
        builder.terminate(Terminator::Return(value));
    })
}

/// `(fn [f x] (f x))`: a call of a value through the callable ABI.
fn call_value() -> Function {
    function("ir_call_value", 2, |builder, parameters| {
        let kind = InstructionKind::CallValue {
            callee: parameters[0],
            arguments: vec![parameters[1]],
        };
        let result = call(builder, kind);
        builder.terminate(Terminator::Return(result));
    })
}

/// `(fn [f xs] (apply f 1 xs))`.
fn apply() -> Function {
    function("ir_apply", 2, |builder, parameters| {
        let one = fixnum(builder, 1);
        let kind = InstructionKind::Apply {
            callee: parameters[0],
            fixed: vec![one],
            sequence: parameters[1],
        };
        let result = call(builder, kind);
        builder.terminate(Terminator::Return(result));
    })
}

/// The lambda of `(fn [n] (fn [x] (+ x n)))`: one capture, read from the
/// running closure `self`.
fn adder_fn() -> Function {
    let mut builder = FunctionBuilder::new("ir_adder_fn");
    builder.set_captures(1);
    let closure = builder.add_entry_parameter(Representation::CallableTagged);
    let method = builder.create_method_block(Arity::fixed(1));
    builder.terminate(Terminator::ArityDispatch(vec![MethodEntry::new(
        Arity::fixed(1),
        method,
    )]));
    builder.switch_to_block(method);
    let x = builder.parameters(method)[0];
    let n = builder.append(
        InstructionKind::Capture { closure, index: 0 },
        Representation::UnknownTagged,
        Effects::none(),
        None,
    );
    let sum = checked(&mut builder, BinaryOp::Add, x, n);
    builder.terminate(Terminator::Return(sum));
    builder.finish()
}

/// `(fn [n] (fn [x] (+ x n)))`: a closure over `n`.
fn adder() -> Function {
    function("ir_adder", 1, |builder, parameters| {
        let closure = builder.append(
            InstructionKind::MakeClosure {
                function: ADDER_FN,
                captures: parameters,
            },
            Representation::CallableTagged,
            CLOSURE,
            None,
        );
        builder.terminate(Terminator::Return(closure));
    })
}

/// The module the C harness calls, in the order of the `FunctionId`s above.
fn calls_module() -> Module {
    module(vec![
        inc1(),
        direct(),
        fib(),
        reference("ir_ref", INC1),
        call_value(),
        apply(),
        adder_fn(),
        adder(),
        add2(),
        reference("ir_ref2", ADD2),
    ])
}

#[test]
fn calls_and_closures_run_through_the_c_harness() {
    Harness::build(&calls_module(), "ir_backend_calls").expect_ok("ir backend calls: ok\n");
}

#[test]
fn arity_and_callability_errors_are_the_runtimes() {
    let harness = Harness::build(&calls_module(), "ir_backend_calls");
    for (mode, expected) in [
        ("arity", "erro: aridade errada (recebeu 2 argumentos)"),
        ("not-callable", "erro: valor chamado não é uma função"),
    ] {
        let run = harness.run(&[mode], false);
        let stderr = String::from_utf8_lossy(&run.stderr);
        assert!(!run.status.success(), "{mode}: {stderr}");
        assert!(stderr.contains(expected), "{mode}: {stderr}");
    }
}

/// The direct call of `inc1`, a small leaf, gets the leaf's body (#515), so
/// `inc1` needs no private entry; the recursive calls of `fib`, in every
/// emitted copy of their blocks, reach its private entry (#512), and
/// `adder_fn`, which captures, and `add2`, only used as a value, get none.
#[test]
fn direct_calls_reach_a_copy_of_a_leaf_or_a_private_entry() {
    let compiled = clojure_codegen::compile_ir_module(
        &calls_module(),
        clojure_codegen::CodegenOptions::default(),
    )
    .unwrap_or_else(|errors| panic!("{:?}", errors.items));
    let stats = compiled.object.stats;
    assert_eq!(stats.inlined_calls, 1);
    assert_eq!(stats.specialized_entries, 1);
    assert!(stats.specialized_direct_calls > 0);
    assert_eq!(stats.generic_direct_calls, 0);
}

/// #1167: `ir_call`, whose only call reaches the private entry of `inc1`,
/// which calls no generated code, is bounded and opens without the stack
/// check, as are `ir_ref` and `ir_adder`, whose runtime calls build a
/// constant or a closure without running generated code. `fib`, which calls
/// itself, and the calls of an unknown value or through `apply` keep it.
#[test]
fn a_bounded_caller_drops_the_stack_check_and_a_recursive_one_keeps_it() {
    let module = calls_module();
    let checks = |name: &str| clif_of(&module, name).contains("get_stack_pointer");
    for name in ["ir_call", "ir_ref", "ir_adder"] {
        assert!(!checks(name), "{name}: {}", clif_of(&module, name));
    }
    for name in ["ir_fib", "ir_fib.private", "ir_call_value", "ir_apply"] {
        assert!(checks(name), "{name}: {}", clif_of(&module, name));
    }
}
