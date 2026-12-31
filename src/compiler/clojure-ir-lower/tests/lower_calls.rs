//! Contract of the lowering of calls, `apply`, function values, closures, and
//! captures (#501, D47–D48): direct calls through the generic entry (a call
//! of a function to itself included), left-to-right evaluation with the
//! callee first, closures over transitive captures, `apply` with no or many
//! fixed arguments, arity and callability left to run time, and roots for
//! arguments that live across a later allocating evaluation.

use clojure_analyzer::{analyze, Ast, Callee, Program};
use clojure_ir::{
    plan_roots, print_module, verify_module, FunctionId, InstructionKind, Module, ValueId,
    VerifyOptions,
};
use clojure_ir_lower::{lower_program, lowering_owner};

/// The program analyzed from `source`.
fn program(source: &str) -> Program {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    analyze(&forms).unwrap_or_else(|errors| panic!("analyzer: {:?}", errors.items))
}

/// The lowered module of `source`, which must lower and verify.
fn lowered(source: &str) -> Module {
    let module = lower_program(&program(source)).unwrap_or_else(|error| panic!("{error}"));
    verify_module(&module, VerifyOptions::default()).unwrap();
    module
}

/// The function named `name` of `module`.
fn function<'a>(module: &'a Module, name: &str) -> &'a clojure_ir::Function {
    module
        .functions
        .iter()
        .find(|function| function.name == name)
        .unwrap_or_else(|| panic!("no function {name}"))
}

/// The instruction kinds of `function`, in block order.
fn kinds(function: &clojure_ir::Function) -> Vec<&InstructionKind> {
    function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .map(|instruction| &instruction.kind)
        .collect()
}

/// The `(callee, arguments)` of every direct call of `function`, in order.
fn direct_calls(function: &clojure_ir::Function) -> Vec<(FunctionId, Vec<ValueId>)> {
    kinds(function)
        .into_iter()
        .filter_map(|kind| match kind {
            InstructionKind::Call { callee, arguments } => Some((*callee, arguments.clone())),
            _ => None,
        })
        .collect()
}

/// The result of the instruction whose kind satisfies `wanted`.
fn result_of(function: &clojure_ir::Function, wanted: fn(&InstructionKind) -> bool) -> ValueId {
    function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .find(|instruction| wanted(&instruction.kind))
        .and_then(|instruction| instruction.result)
        .expect("instruction with a result")
}

#[test]
fn a_call_of_a_function_to_itself_is_a_generic_direct_call() {
    let module = lowered("(defn f [n] (if n (f n) n))");
    let f = function(&module, "user__f");
    let n = f.blocks[2].parameters[0].value;
    assert_eq!(direct_calls(f), vec![(FunctionId(0), vec![n])]);
}

#[test]
fn direct_call_arguments_are_evaluated_left_to_right() {
    let module = lowered("(defn g [a b] a) (defn f [x] (g (g x x) (g x nil)))");
    let calls = direct_calls(function(&module, "user__f"));
    assert_eq!(calls.len(), 3);
    let results: Vec<ValueId> = function(&module, "user__f")
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .filter(|instruction| matches!(instruction.kind, InstructionKind::Call { .. }))
        .filter_map(|instruction| instruction.result)
        .collect();
    assert_eq!(calls[2].1, vec![results[0], results[1]]);
}

#[test]
fn a_returned_closure_captures_its_argument() {
    let expected = "\
main f2
fn __lambda_0 captures=1 @0:15..29 {
  b0(v0:callable):
    dispatch.arity [1 => b1]
  b1(v1:tagged):
    br b2(v1)
  b2(v2:tagged):
    v3:tagged = capture v0[0]
    v4:tagged = call.value v3(v2) effects=0x3f @0:23..28
    return v4
}
fn user__make @0:0..30 {
  b0(v0:callable):
    dispatch.arity [1 => b1]
  b1(v1:tagged):
    br b2(v1)
  b2(v2:tagged):
    v3:callable = closure f0(v2) effects=0x0c @0:15..29
    return v3
}
fn main {
  b0():
    v0:nil = const.nil
    return v0
}
";
    let module = lowered("(defn make [a] (fn [x] (a x)))");
    assert_eq!(print_module(&module), expected);
    let lambda = &module.functions[0];
    assert_eq!(lambda.captures, 1);
}

#[test]
fn a_nested_closure_captures_through_its_parent() {
    let module = lowered("(defn make [a] (fn [] (fn [] a)))");
    let inner = function(&module, "__lambda_0");
    let outer = function(&module, "__lambda_1");
    assert_eq!((inner.captures, outer.captures), (1, 1));
    let read = result_of(outer, |kind| {
        matches!(kind, InstructionKind::Capture { .. })
    });
    assert!(kinds(outer).contains(&&InstructionKind::MakeClosure {
        function: FunctionId(0),
        captures: vec![read],
    }));
    assert!(kinds(inner)
        .iter()
        .any(|kind| matches!(kind, InstructionKind::Capture { index: 0, .. })));
}

#[test]
fn apply_spreads_after_no_or_many_fixed_arguments() {
    let module = lowered("(defn h [f] (apply f [])) (defn k [f xs] (apply f 1 2 3 4 5 6 7 8 xs))");
    let fixed = |name| {
        kinds(function(&module, name))
            .into_iter()
            .find_map(|kind| match kind {
                InstructionKind::Apply { fixed, .. } => Some(fixed.len()),
                _ => None,
            })
    };
    assert_eq!((fixed("user__h"), fixed("user__k")), (Some(0), Some(8)));
}

#[test]
fn a_function_value_is_called_through_the_callable_abi() {
    let module = lowered("(defn g [] 1) (defn h [] (let [f g] (f)))");
    let h = function(&module, "user__h");
    let reference = result_of(h, |kind| matches!(kind, InstructionKind::FunctionRef(_)));
    assert!(kinds(h).contains(&&InstructionKind::CallValue {
        callee: reference,
        arguments: Vec::new(),
    }));
}

#[test]
fn arity_and_callability_errors_stay_at_run_time() {
    let module = lowered("(defn h [f] (f 1 2 3)) (defn k [] (let [f 1] (f)))");
    for name in ["user__h", "user__k"] {
        assert!(
            kinds(function(&module, name))
                .iter()
                .any(|kind| matches!(kind, InstructionKind::CallValue { .. })),
            "{name}"
        );
    }
}

#[test]
fn an_argument_live_across_a_later_allocation_has_a_root() {
    let mut module = lowered("(defn g [a b] a) (defn f [x] (g (g x x) (fn [] x)))");
    for function in &mut module.functions {
        plan_roots(function);
    }
    let options = VerifyOptions {
        require_root_plan: true,
    };
    verify_module(&module, options).unwrap();
    let f = function(&module, "user__f");
    let first = result_of(f, |kind| matches!(kind, InstructionKind::Call { .. }));
    assert!(
        f.root_slots.contains_key(&first),
        "{}",
        print_module(&module)
    );
}

#[test]
fn calls_and_closures_are_lowered_by_this_crate() {
    for ast in [Ast::Capture(0), Ast::FnRef("f".into())] {
        assert_eq!(lowering_owner(&ast), None, "{ast:?}");
    }
}

#[test]
fn a_capture_outside_a_closure_and_an_unknown_function_are_rejected() {
    for (body, message) in [
        (Ast::Capture(0), "main: captura 0 fora de uma closure"),
        (
            Ast::Call {
                callee: Callee::Fn("nope".into()),
                args: Vec::new(),
                span: None,
            },
            "main: função nope inexistente no programa",
        ),
    ] {
        let program = Program {
            functions: Vec::new(),
            main_body: vec![body],
            main_local_count: 0,
            global_count: 0,
        };
        assert_eq!(lower_program(&program).unwrap_err().to_string(), message);
    }
}

#[test]
fn a_call_of_a_variadic_multi_arity_function_passes_every_argument() {
    let module = lowered("(defn f ([a] a) ([a & r] r)) (defn g [x] (f x x x))");
    let calls = direct_calls(function(&module, "user__g"));
    assert_eq!(calls.len(), 1);
    assert_eq!((calls[0].0, calls[0].1.len()), (FunctionId(0), 3));
    let printed = print_module(&module);
    assert!(
        printed.contains("dispatch.arity [1 => b1, 1+ => b2]"),
        "{printed}"
    );
}

/// A direct call to a compiled-core arity with a fast path lowers as
/// `CoreFast` (#1455, D65): with every call effect when its slow path calls,
/// as a pure boolean for a constant test. Another arity of the same function,
/// and a function outside `clojure.core`, stay `call.direct`.
#[test]
fn a_core_arity_with_a_fast_path_lowers_as_core_fast() {
    let module = lowered(
        "(ns clojure.core) (defn bit-and ([x y] x) ([x y z] x)) (defn some? [x] x)
         (ns user) (defn bit-not [x] x)
         (defn f [x] [(bit-and x 7) (some? x) (bit-and x 1 2) (bit-not x)])",
    );
    let printed = print_module(&module);
    for line in [
        "v4:tagged = core.fast bit-and f0(v2, v3) effects=0x3f",
        "v5:bool = core.fast some? f1(v2)",
        "v8:tagged = call.direct f0(v2, v6, v7) effects=0x3f",
        "v9:tagged = call.direct f2(v2) effects=0x3f",
    ] {
        assert!(printed.contains(line), "{line}\n{printed}");
    }
}
