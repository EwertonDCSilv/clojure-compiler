//! Contract of the lowering of `try`, `catch`, and `finally` (#503, D52).
//!
//! The analyzer turns a `try` into `cljn_try(body, catch, finally)` over
//! three thunks, a missing clause being nil. The lowering keeps that call:
//! the thunks become closures (functions of their own, opaque to the caller)
//! and the call has every effect, so values live across it are rooted and the
//! runtime owns the handler, the frame base, and the thrown value.

use clojure_analyzer::{analyze, Ast, Callee, Prim, Program};
use clojure_ir::{
    plan_roots, print_module, verify_module, Constant, Effects, Function, InstructionKind, Module,
    ValueId, VerifyOptions,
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
fn function<'a>(module: &'a Module, name: &str) -> &'a Function {
    module
        .functions
        .iter()
        .find(|function| function.name == name)
        .unwrap_or_else(|| panic!("no function {name}"))
}

/// What one argument of a `cljn_try` call is.
#[derive(Debug, PartialEq)]
enum Thunk {
    /// A closure of the function with this index.
    Closure(u32),
    /// The nil constant of a missing clause.
    Nil,
}

/// The arguments and effects of every `cljn_try` call of `function`, in order.
fn try_calls(function: &Function) -> Vec<(Vec<Thunk>, Effects)> {
    let instructions: Vec<_> = function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .collect();
    let thunk = |value: ValueId| {
        let producer = instructions
            .iter()
            .find(|instruction| instruction.result == Some(value))
            .expect("argument producer");
        match &producer.kind {
            InstructionKind::MakeClosure { function, .. } => Thunk::Closure(function.0),
            InstructionKind::Constant(Constant::Nil) => Thunk::Nil,
            other => panic!("unexpected try argument {other:?}"),
        }
    };
    instructions
        .iter()
        .filter_map(|instruction| match &instruction.kind {
            InstructionKind::RuntimeCall { symbol, arguments } if symbol == "cljn_try" => Some((
                arguments.iter().map(|value| thunk(*value)).collect(),
                instruction.effects,
            )),
            _ => None,
        })
        .collect()
}

/// Every IR effect.
fn every_effect() -> Effects {
    [
        Effects::READS_STATE,
        Effects::WRITES_STATE,
        Effects::MAY_ALLOCATE,
        Effects::MAY_SAFEPOINT,
        Effects::MAY_THROW,
        Effects::MAY_PERFORM_IO,
    ]
    .into_iter()
    .fold(Effects::none(), Effects::union)
}

#[test]
fn a_try_calls_the_runtime_with_its_three_thunks() {
    let module = lowered("(defn f [a] (try (inc a) (catch Exception e e) (finally (println a))))");
    let calls = try_calls(function(&module, "user__f"));
    let lambdas: Vec<u32> = ["__lambda_0", "__lambda_1", "__lambda_2"]
        .iter()
        .map(|name| {
            let index = module.functions.iter().position(|f| f.name == *name);
            u32::try_from(index.expect("lambda")).unwrap()
        })
        .collect();
    let thunks = lambdas.into_iter().map(Thunk::Closure).collect();
    assert_eq!(calls, vec![(thunks, every_effect())]);
}

#[test]
fn a_missing_catch_or_finally_is_nil() {
    let module =
        lowered("(defn f [a] (try a (finally a))) (defn g [a] (try a (catch Exception e a)))");
    let nil_catch = &try_calls(function(&module, "user__f"))[0].0;
    assert!(matches!(
        nil_catch[..],
        [Thunk::Closure(_), Thunk::Nil, Thunk::Closure(_)]
    ));
    let nil_finally = &try_calls(function(&module, "user__g"))[0].0;
    assert!(matches!(
        nil_finally[..],
        [Thunk::Closure(_), Thunk::Closure(_), Thunk::Nil]
    ));
}

#[test]
fn a_nested_try_and_a_throw_stay_in_their_thunks() {
    let module =
        lowered("(defn f [a] (try (try (throw a) (finally a)) (catch Exception e (throw e))))");
    assert_eq!(try_calls(function(&module, "user__f")).len(), 1);
    let printed = print_module(&module);
    let throws = printed.matches("throw v").count();
    let tries = module
        .functions
        .iter()
        .map(|f| try_calls(f).len())
        .sum::<usize>();
    // `(throw a)`, `(throw e)`, and the catch handler's rethrow when no class
    // matches.
    assert_eq!((tries, throws), (2, 3), "{printed}");
}

#[test]
fn a_value_live_across_a_try_and_the_thunks_have_roots() {
    let mut module = lowered("(defn f [a] (let [v [a 1]] (try a (finally a)) v))");
    for function in &mut module.functions {
        plan_roots(function);
    }
    let options = VerifyOptions {
        require_root_plan: true,
    };
    verify_module(&module, options).unwrap();
    let f = function(&module, "user__f");
    let vector = f
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .find(|instruction| {
            matches!(&instruction.kind,
                InstructionKind::RuntimeCall { symbol, .. } if symbol == "cljn_persistent_bang")
        })
        .and_then(|instruction| instruction.result)
        .expect("vector");
    assert!(
        f.root_slots.contains_key(&vector),
        "{}",
        print_module(&module)
    );
    // GC: the catch and finally closures stay rooted while the body runs.
    let thunks = f
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .find_map(|instruction| match &instruction.kind {
            InstructionKind::RuntimeCall { symbol, arguments } if symbol == "cljn_try" => {
                Some(arguments.clone())
            }
            _ => None,
        })
        .expect("cljn_try");
    for thunk in thunks {
        let heap = f.representations[&thunk].is_heap_capable();
        assert_eq!(f.root_slots.contains_key(&thunk), heap, "v{}", thunk.0);
    }
}

#[test]
fn try_is_lowered_by_this_crate() {
    let ast = Ast::call(
        Callee::Prim(Prim::Try),
        vec![Ast::Nil, Ast::Nil, Ast::Nil],
        None,
    );
    assert_eq!(lowering_owner(&ast), None);
}
