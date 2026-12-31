//! Unit tests of the cached `gc_sp` state in lib.rs and shadow_stack.rs
//! (#483): a flush that would store the value the global already holds is
//! elided, while a push or pop in between keeps it.

use crate::runtime_imports::capture_clif;
use crate::{compile_object_with_options_and_stats, compile_program, CodegenOptions};
use clojure_analyzer::{Ast, Callee, FnMethod, Function, Program};

/// `(f)`: a call of the generic entry of the zero-parameter `user__f`.
fn call_f() -> Ast {
    Ast::call(Callee::Fn("user__f".to_owned()), vec![], None)
}

/// `(g 1)`: the call spills its argument, a push and a pop of `gc_sp`.
fn call_g() -> Ast {
    Ast::call(Callee::Fn("user__g".to_owned()), vec![Ast::Int(1)], None)
}

/// The program whose `user__h` evaluates `forms` in a `do`.
fn program(forms: Vec<Ast>) -> Program {
    let method = |params: Vec<String>, body| FnMethod::new(params, None, body, None);
    let function = |name: &str, params, body| {
        Function::of_methods(name.to_owned(), vec![method(params, body)], 1, false, None)
    };
    Program {
        functions: vec![
            function("user__h", vec![], Ast::Do(forms)),
            function("user__f", vec![], Ast::Nil),
            function("user__g", vec!["x".to_owned()], Ast::Local(0)),
        ],
        main_body: vec![Ast::Nil],
        main_local_count: 0,
        global_count: 0,
    }
}

/// The stores of the cached `gc_sp` to the global in the whole program.
fn gc_sp_stores(forms: Vec<Ast>) -> u64 {
    let (_, stats) =
        compile_object_with_options_and_stats(&program(forms), CodegenOptions::default())
            .expect("compiles");
    stats.gc_sp_global_stores
}

/// #483: a second call with no push or pop since the first stores nothing.
#[test]
fn a_second_call_without_a_push_does_not_flush() {
    let one = gc_sp_stores(vec![call_f()]);
    let two = gc_sp_stores(vec![call_f(), call_f()]);
    assert_eq!(two, one);
}

/// #483: rejection: the argument pushed for `(g 1)` changes `gc_sp`, so its
/// call flushes after the call of `f`.
#[test]
fn a_push_between_two_calls_keeps_the_flush() {
    let alone = gc_sp_stores(vec![call_g()]);
    let after_f = gc_sp_stores(vec![call_f(), call_g()]);
    assert_eq!(after_f, alone + 1);
}

/// The `store` instructions of `user__r`, `(fn [f acc coll] (let [next (f
/// acc coll)] (g argument)))`. The result of the call is pushed, stored in
/// the root slot of `next` and popped; the argument of `g` is then pushed
/// into the same slot.
fn stores_with_argument(argument: Ast) -> usize {
    let call = Ast::CallValue {
        span: None,
        f: Box::new(Ast::Local(0)),
        args: vec![Ast::Local(1), Ast::Local(2)],
    };
    let g = Ast::call(Callee::Fn("user__g".to_owned()), vec![argument], None);
    let body = Ast::Let {
        slots: vec![(3, call)],
        body: Box::new(g),
    };
    let params = ["f", "acc", "coll"].map(str::to_owned).to_vec();
    let method = FnMethod::new(params, None, body, None);
    let mut program = program(vec![]);
    program.functions[0] = Function::of_methods("user__r".to_owned(), vec![method], 4, false, None);
    let (compiled, texts) = capture_clif(|| compile_program(&program, CodegenOptions::default()));
    compiled.expect("compiles");
    texts[0]
        .lines()
        .filter(|line| line.contains("store"))
        .count()
}

/// #483: pushing `next` stores the value its slot already holds since the
/// push of the call result, so the store is elided; pushing `acc` is not.
#[test]
fn a_repeated_root_store_without_a_call_is_elided() {
    let next = stores_with_argument(Ast::Local(3));
    let other = stores_with_argument(Ast::Local(1));
    assert_eq!(next + 1, other);
}

/// #483: rejection: a call between the two pushes may overwrite the popped
/// slot, so the second push stores `next` again.
#[test]
fn a_call_between_root_stores_keeps_the_store() {
    let after_call = |local| Ast::Do(vec![call_f(), Ast::Local(local)]);
    let next = stores_with_argument(after_call(3));
    let other = stores_with_argument(after_call(1));
    assert_eq!(next, other);
}
