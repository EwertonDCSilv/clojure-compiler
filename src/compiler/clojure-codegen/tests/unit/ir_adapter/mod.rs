//! Unit tests for ir_adapter.rs.

use super::*;
use clojure_analyzer::{FnMethod, Function};

fn binary(primitive: Prim, left: Ast, right: Ast) -> Ast {
    Ast::Call {
        span: None,
        callee: Callee::Prim(primitive),
        args: vec![left, right],
    }
}

#[test]
fn folds_a_nested_checked_scalar_island() {
    let expression = binary(
        Prim::Mul,
        binary(Prim::Add, Ast::Int(2), Ast::Int(3)),
        Ast::Int(4),
    );
    let optimized = optimize_ast(expression).expect("valid IR");
    assert!(matches!(optimized, Ast::Int(20)));
}

#[test]
fn preserves_the_runtime_slow_path_when_fixnum_folding_would_overflow() {
    let expression = binary(Prim::Add, Ast::Int((1_i64 << 62) - 1), Ast::Int(1));
    let optimized = optimize_ast(expression).expect("valid IR");
    assert!(matches!(
        optimized,
        Ast::Call {
            callee: Callee::Prim(Prim::Add),
            ..
        }
    ));
}

#[test]
fn simplifies_only_a_proven_constant_branch() {
    let optimized = optimize_ast(Ast::If(
        Box::new(Ast::Bool(false)),
        Box::new(Ast::Int(1)),
        Box::new(binary(Prim::Sub, Ast::Int(8), Ast::Int(3))),
    ))
    .expect("valid IR");
    assert!(matches!(optimized, Ast::Int(5)));
}

/// Builds `(loop [i 0] (if (< i 10) (recur step) i))` over slot 0.
fn counting_loop(step: Ast) -> Ast {
    Ast::Loop {
        slots: vec![(0, Ast::Int(0))],
        body: Box::new(Ast::If(
            Box::new(binary(Prim::Lt, Ast::Local(0), Ast::Int(10))),
            Box::new(Ast::Recur(vec![step])),
            Box::new(Ast::Local(0)),
        )),
    }
}

/// The optimized test and single recur argument of a [`counting_loop`].
fn loop_test_and_step(program: &Program) -> (Ast, Ast) {
    let Ast::Loop { body, .. } = &program.main_body[0] else {
        panic!("expected loop");
    };
    let Ast::If(test, then, _) = body.as_ref() else {
        panic!("expected conditional");
    };
    let Ast::Recur(arguments) = then.as_ref() else {
        panic!("expected recur");
    };
    (test.as_ref().clone(), arguments[0].clone())
}

/// A program whose only expression is `body`, with one local slot.
fn main_only(body: Ast) -> Program {
    Program {
        functions: Vec::new(),
        main_body: vec![body],
        main_local_count: 1,
        global_count: 0,
    }
}

#[test]
fn marks_fixnum_operations_closed_over_a_loop_fixed_point() {
    // `(mod i 7)` of a proven fixnum by a fixnum is smaller than its divisor, so
    // the loop slot stays a proven fixnum and so do `<` and the `mod` itself
    // (ADR-0026 §6, ADR-0027).
    let step = binary(Prim::Mod, Ast::Local(0), Ast::Int(7));
    let optimized = optimize_program(&main_only(counting_loop(step)), None).expect("valid IR");
    let (test, step) = loop_test_and_step(&optimized);
    assert!(matches!(
        test,
        Ast::Call {
            callee: Callee::ProvenFixnumPrim(Prim::Lt),
            ..
        }
    ));
    assert!(matches!(
        step,
        Ast::Call {
            callee: Callee::ProvenFixnumPrim(Prim::Mod),
            ..
        }
    ));
}

#[test]
fn keeps_mod_of_an_unproven_dividend_off_the_fixnum_facts() {
    // `(+ i 1)` may leave the fixnum range, and the representation facts do not
    // tell a boxed Long from a BigInt, whose `mod` is a BigInt (ADR-0027, #910):
    // `(mod (+ i 1) 7)` is not a proven fixnum, so neither is the loop slot.
    let step = binary(
        Prim::Mod,
        binary(Prim::Add, Ast::Local(0), Ast::Int(1)),
        Ast::Int(7),
    );
    let optimized = optimize_program(&main_only(counting_loop(step)), None).expect("valid IR");
    let (test, step) = loop_test_and_step(&optimized);
    assert!(matches!(
        test,
        Ast::Call {
            callee: Callee::Prim(Prim::Lt),
            ..
        }
    ));
    assert!(matches!(
        step,
        Ast::Call {
            callee: Callee::Prim(Prim::Mod),
            ..
        }
    ));
}

#[test]
fn keeps_a_loop_counter_advanced_by_inc_on_the_guarded_path() {
    // `inc` past 2^62 - 1 returns a boxed Long (ADR-0026), so the slot it feeds
    // is not a proven fixnum and neither is the comparison that reads it.
    let step = Ast::Call {
        span: None,
        callee: Callee::Prim(Prim::Inc),
        args: vec![Ast::Local(0)],
    };
    let optimized = optimize_program(&main_only(counting_loop(step)), None).expect("valid IR");
    let (test, step) = loop_test_and_step(&optimized);
    assert!(matches!(
        test,
        Ast::Call {
            callee: Callee::Prim(Prim::Lt),
            ..
        }
    ));
    assert!(matches!(
        step,
        Ast::Call {
            callee: Callee::Prim(Prim::Inc),
            ..
        }
    ));
}

#[test]
fn leaves_unknown_function_parameters_on_the_guarded_path() {
    let program = Program {
        functions: Vec::new(),
        main_body: vec![binary(Prim::Add, Ast::Local(0), Ast::Int(1))],
        main_local_count: 1,
        global_count: 0,
    };
    let optimized = optimize_program(&program, None).expect("valid IR");
    assert!(matches!(
        &optimized.main_body[0],
        Ast::Call {
            callee: Callee::Prim(Prim::Add),
            ..
        }
    ));
}

#[test]
fn propagates_fixnum_facts_through_a_direct_function_call() {
    let program = Program {
        functions: vec![Function {
            span: None,
            name: "bench/add-one".to_owned(),
            methods: vec![FnMethod {
                span: None,
                params: vec!["value".to_owned()],
                rest: None,
                body: binary(Prim::Add, Ast::Local(0), Ast::Int(1)),
                optimization: Default::default(),
            }],
            local_count: 1,
            is_lambda: false,
            dispatch: Dispatch::None,
        }],
        main_body: vec![Ast::Call {
            span: None,
            callee: Callee::Fn("bench/add-one".to_owned()),
            args: vec![Ast::Int(41)],
        }],
        main_local_count: 0,
        global_count: 0,
    };
    let optimized = optimize_program(&program, None).expect("valid IR");
    assert!(matches!(
        &optimized.functions[0].methods[0].body,
        Ast::Call {
            callee: Callee::ProvenFixnumPrim(Prim::Add),
            ..
        }
    ));
    assert_eq!(
        optimized.functions[0].methods[0]
            .optimization
            .proven_fixnum_params,
        vec![true]
    );
    // `+` may return a boxed Long (ADR-0026), so neither the return value nor
    // the specialized fixnum ABI is proven.
    assert!(
        !optimized.functions[0].methods[0]
            .optimization
            .proven_fixnum_return
    );
    assert!(
        !optimized.functions[0].methods[0]
            .optimization
            .specialized_fixnum_abi
    );
}

#[test]
fn specializes_the_abi_of_a_function_returning_mod_by_a_fixnum() {
    let program = Program {
        functions: vec![Function {
            span: None,
            name: "bench/mod-three".to_owned(),
            methods: vec![FnMethod {
                span: None,
                params: vec!["value".to_owned()],
                rest: None,
                body: binary(Prim::Mod, Ast::Local(0), Ast::Int(3)),
                optimization: Default::default(),
            }],
            local_count: 1,
            is_lambda: false,
            dispatch: Dispatch::None,
        }],
        main_body: vec![Ast::Call {
            span: None,
            callee: Callee::Fn("bench/mod-three".to_owned()),
            args: vec![Ast::Int(41)],
        }],
        main_local_count: 0,
        global_count: 0,
    };
    let optimized = optimize_program(&program, None).expect("valid IR");
    let optimization = &optimized.functions[0].methods[0].optimization;
    assert_eq!(optimization.proven_fixnum_params, vec![true]);
    assert!(optimization.proven_fixnum_return);
    assert!(optimization.specialized_fixnum_abi);
}

#[test]
fn does_not_specialize_parameters_of_an_escaped_function() {
    let program = Program {
        functions: vec![Function {
            span: None,
            name: "bench/add-one".to_owned(),
            methods: vec![FnMethod {
                span: None,
                params: vec!["value".to_owned()],
                rest: None,
                body: binary(Prim::Add, Ast::Local(0), Ast::Int(1)),
                optimization: Default::default(),
            }],
            local_count: 1,
            is_lambda: false,
            dispatch: Dispatch::None,
        }],
        main_body: vec![
            Ast::FnRef("bench/add-one".to_owned()),
            Ast::Call {
                span: None,
                callee: Callee::Fn("bench/add-one".to_owned()),
                args: vec![Ast::Int(41)],
            },
        ],
        main_local_count: 0,
        global_count: 0,
    };
    let optimized = optimize_program(&program, None).expect("valid IR");
    assert!(matches!(
        &optimized.functions[0].methods[0].body,
        Ast::Call {
            callee: Callee::Prim(Prim::Add),
            ..
        }
    ));
    assert!(
        !optimized.functions[0].methods[0]
            .optimization
            .specialized_fixnum_abi
    );
}

#[test]
fn joins_every_direct_call_before_specializing_a_parameter() {
    let program = Program {
        functions: vec![Function {
            span: None,
            name: "bench/add-one".to_owned(),
            methods: vec![FnMethod {
                span: None,
                params: vec!["value".to_owned()],
                rest: None,
                body: binary(Prim::Add, Ast::Local(0), Ast::Int(1)),
                optimization: Default::default(),
            }],
            local_count: 1,
            is_lambda: false,
            dispatch: Dispatch::None,
        }],
        main_body: vec![
            Ast::Call {
                span: None,
                callee: Callee::Fn("bench/add-one".to_owned()),
                args: vec![Ast::Int(41)],
            },
            Ast::Call {
                span: None,
                callee: Callee::Fn("bench/add-one".to_owned()),
                args: vec![Ast::Float(1.5)],
            },
        ],
        main_local_count: 0,
        global_count: 0,
    };
    let optimized = optimize_program(&program, None).expect("valid IR");
    assert!(matches!(
        &optimized.functions[0].methods[0].body,
        Ast::Call {
            callee: Callee::Prim(Prim::Add),
            ..
        }
    ));
}

#[test]
fn uses_intrinsic_fixnum_results_to_remove_downstream_guards() {
    let expression = binary(
        Prim::Lt,
        Ast::Int(0),
        Ast::Call {
            span: None,
            callee: Callee::Prim(Prim::Count),
            args: vec![Ast::Local(0)],
        },
    );
    let optimized = specialize_fixnums(expression, &HashMap::new());
    assert!(matches!(
        optimized,
        Ast::Call {
            callee: Callee::ProvenFixnumPrim(Prim::Lt),
            ..
        }
    ));
}

/// #494: only the safe mode has IR to dump or experiment with; the direct
/// path keeps the program as it is.
#[test]
fn the_direct_path_rejects_a_dump_and_an_experiment() {
    let program = main_only(binary(Prim::Add, Ast::Int(1), Ast::Int(2)));
    let direct = CodegenOptions::default();
    assert!(optimize_for(&program, direct, None)
        .expect("direct")
        .is_none());
    let mut dump = IrDump::new(None);
    assert!(optimize_for(&program, direct, Some(&mut dump)).is_err());
    let experiment = CodegenOptions {
        ir_experiment: IrExperiment::Adr15,
        ..direct
    };
    assert!(optimize_for(&program, experiment, None).is_err());
    let safe = CodegenOptions {
        ir_optimization: IrOptimizationMode::Safe,
        ..direct
    };
    let optimized = optimize_for(&program, safe, Some(&mut dump)).expect("safe");
    assert!(matches!(
        optimized.expect("optimized").main_body[..],
        [Ast::Int(3)]
    ));
    assert!(dump.finish().contains(";; main\n== input\n"));
}
