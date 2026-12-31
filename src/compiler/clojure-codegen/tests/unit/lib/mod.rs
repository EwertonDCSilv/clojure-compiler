//! Unit tests for lib.rs.

use super::*;
use crate::constants::collect_strings;

mod fixnum_overflow;
mod gc_sp_state;
mod root_addressing;

#[test]
fn embedded_runtime_is_the_ordered_concatenation_of_unique_modules() {
    let mut concatenated = String::new();
    let mut names = std::collections::BTreeSet::new();
    for (name, source) in RUNTIME_MODULES {
        assert!(names.insert(*name), "módulo duplicado: {name}");
        assert!(!source.is_empty(), "módulo vazio: {name}");
        concatenated.push_str(source);
    }
    assert_eq!(RUNTIME_C, concatenated);
}

#[test]
fn collects_strings_from_every_nested_ast_container() {
    let ast = Ast::Do(vec![
        Ast::Str("plain".into()),
        Ast::Keyword("keyword".into()),
        Ast::VecLit(vec![Ast::Str("vector".into())]),
        Ast::SetLit(vec![Ast::Str("set".into())]),
        Ast::MapLit(vec![(Ast::Str("key".into()), Ast::Str("value".into()))]),
        Ast::If(
            Box::new(Ast::Str("test".into())),
            Box::new(Ast::Str("then".into())),
            Box::new(Ast::Str("else".into())),
        ),
        Ast::Recur(vec![Ast::Str("recur".into())]),
        Ast::MakeFn {
            span: None,
            lambda: "lambda".into(),
            arity: 1,
            captures: vec![Ast::Str("capture".into())],
        },
        Ast::CallValue {
            span: None,
            f: Box::new(Ast::Str("callable".into())),
            args: vec![Ast::Str("argument".into())],
        },
        Ast::Apply {
            span: None,
            f: Box::new(Ast::Str("apply".into())),
            fixed: vec![Ast::Str("fixed".into())],
            coll: Box::new(Ast::Str("collection".into())),
        },
        Ast::MakeRecord {
            type_name: "Point".into(),
            fields: vec![("x".into(), Ast::Str("field-value".into()))],
        },
        Ast::RegisterMethod {
            method_id: 1,
            key: Box::new(Ast::Str("dispatch-key".into())),
            impl_fn: Box::new(Ast::Str("implementation".into())),
        },
        Ast::Loop {
            slots: vec![(0, Ast::Str("loop-init".into()))],
            body: Box::new(Ast::Str("loop-body".into())),
        },
        Ast::Let {
            slots: vec![(1, Ast::Str("let-init".into()))],
            body: Box::new(Ast::Str("let-body".into())),
        },
        Ast::Call {
            span: None,
            callee: Callee::Prim(Prim::Print),
            args: vec![Ast::Str("call-arg".into())],
        },
    ]);

    let mut strings = Vec::new();
    collect_strings(&ast, &mut strings);
    assert!(strings.contains(&"plain".to_string()));
    assert!(strings.contains(&"keyword".to_string()));
    assert!(strings.contains(&"Point".to_string()));
    assert!(strings.contains(&"x".to_string()));
    assert!(strings.contains(&"implementation".to_string()));
    assert!(strings.contains(&"call-arg".to_string()));
    assert_eq!(strings.len(), 26);
}

#[test]
fn compiles_minimal_program_to_nonempty_object() {
    let program = Program {
        functions: vec![],
        main_body: vec![Ast::Int(42), Ast::Str("done".into())],
        main_local_count: 0,
        global_count: 0,
    };
    let object = compile_object(&program).expect("minimal program should compile");
    assert!(object.len() > 100);
    assert!(object.iter().any(|byte| *byte != 0));
}

#[test]
fn compiles_with_every_supported_optimization_level() {
    let program = Program {
        functions: vec![],
        main_body: vec![Ast::Int(42)],
        main_local_count: 0,
        global_count: 0,
    };

    for optimization_level in [
        OptimizationLevel::None,
        OptimizationLevel::Speed,
        OptimizationLevel::SpeedAndSize,
    ] {
        let object = compile_object_with_options(
            &program,
            CodegenOptions {
                optimization_level,
                ..CodegenOptions::default()
            },
        )
        .expect("all supported optimization levels should compile");
        assert!(object.len() > 100);
    }
}

#[test]
fn parses_public_optimization_level_names() {
    assert_eq!(
        "none".parse::<OptimizationLevel>(),
        Ok(OptimizationLevel::None)
    );
    assert_eq!(
        "speed".parse::<OptimizationLevel>(),
        Ok(OptimizationLevel::Speed)
    );
    assert_eq!(
        "speed-and-size".parse::<OptimizationLevel>(),
        Ok(OptimizationLevel::SpeedAndSize)
    );
    assert!("fast".parse::<OptimizationLevel>().is_err());
    assert_eq!("adr15".parse::<IrExperiment>(), Ok(IrExperiment::Adr15));
    assert!("future".parse::<IrExperiment>().is_err());
}

#[test]
fn adr15_reports_a_specialized_call_without_generic_argv_spills() {
    let function_name = "test/add".to_string();
    let program = Program {
        functions: vec![clojure_analyzer::Function {
            span: None,
            name: function_name.clone(),
            methods: vec![FnMethod {
                span: None,
                params: vec!["left".into(), "right".into()],
                rest: None,
                // `mod` keeps a proven fixnum return; `+` may box (ADR-0026).
                body: Ast::Call {
                    span: None,
                    callee: Callee::Prim(Prim::Mod),
                    args: vec![Ast::Local(0), Ast::Local(1)],
                },
                optimization: Default::default(),
            }],
            local_count: 2,
            is_lambda: false,
            dispatch: Dispatch::None,
        }],
        main_body: vec![Ast::Call {
            span: None,
            callee: Callee::Fn(function_name),
            args: vec![Ast::Int(20), Ast::Int(22)],
        }],
        main_local_count: 0,
        global_count: 0,
    };

    let (_, stats) = compile_object_with_options_and_stats(
        &program,
        CodegenOptions {
            ir_optimization: IrOptimizationMode::Safe,
            ir_experiment: IrExperiment::Adr15,
            ..CodegenOptions::default()
        },
    )
    .expect("ADR-0015 candidate should compile");

    assert_eq!(stats.specialized_entries, 1);
    assert_eq!(stats.specialized_direct_calls, 1);
    assert_eq!(stats.generic_direct_calls, 0);
    assert_eq!(stats.generic_argv_spills, 0);
    assert!(stats.raw_fixnum_bindings >= 2);
    assert!(stats
        .to_json()
        .contains("\"schema\": \"clojure-compiler-optimization-stats-v1\""));
}

#[test]
fn adr15_compacts_fixnum_locals_but_keeps_an_escaped_generic_boundary() {
    let function_name = "test/escaped".to_string();
    let program = Program {
        functions: vec![clojure_analyzer::Function {
            span: None,
            name: function_name.clone(),
            methods: vec![FnMethod {
                span: None,
                params: vec!["unknown".into()],
                rest: None,
                body: Ast::Let {
                    slots: vec![(1, Ast::Int(41))],
                    body: Box::new(Ast::Local(0)),
                },
                optimization: Default::default(),
            }],
            local_count: 2,
            is_lambda: false,
            dispatch: Dispatch::None,
        }],
        main_body: vec![Ast::FnRef(function_name)],
        main_local_count: 0,
        global_count: 0,
    };
    let (_, control) = compile_object_with_options_and_stats(
        &program,
        CodegenOptions {
            ir_optimization: IrOptimizationMode::Safe,
            ..CodegenOptions::default()
        },
    )
    .expect("safe control should compile");
    let (_, candidate) = compile_object_with_options_and_stats(
        &program,
        CodegenOptions {
            ir_optimization: IrOptimizationMode::Safe,
            ir_experiment: IrExperiment::Adr15,
            ..CodegenOptions::default()
        },
    )
    .expect("ADR-0015 candidate should compile");

    assert_eq!(candidate.specialized_entries, 0);
    assert_eq!(candidate.root_slots, 1);
    assert_eq!(control.root_slots, 2);
}

#[test]
fn adr15_compiles_every_proven_fixnum_operation_and_raw_mod() {
    let call = |primitive, args| Ast::Call {
        span: None,
        callee: Callee::Prim(primitive),
        args,
    };
    let binary = |primitive| call(primitive, vec![Ast::Local(0), Ast::Local(1)]);
    let unary = |primitive| call(primitive, vec![Ast::Local(0)]);
    let loop_body = Ast::Loop {
        slots: vec![(2, Ast::Local(0))],
        body: Box::new(Ast::If(
            Box::new(call(Prim::Lt, vec![Ast::Local(2), Ast::Local(1)])),
            Box::new(Ast::Recur(vec![call(Prim::Inc, vec![Ast::Local(2)])])),
            Box::new(Ast::Local(2)),
        )),
    };
    let body = Ast::Do(vec![
        binary(Prim::Add),
        unary(Prim::Sub),
        binary(Prim::Sub),
        binary(Prim::Mul),
        binary(Prim::Quot),
        binary(Prim::Mod),
        unary(Prim::Inc),
        unary(Prim::Dec),
        binary(Prim::Eq),
        binary(Prim::Lt),
        binary(Prim::Le),
        binary(Prim::Gt),
        binary(Prim::Ge),
        Ast::Let {
            slots: vec![(3, call(Prim::Mod, vec![Ast::Local(0), Ast::Int(5)]))],
            body: Box::new(Ast::Local(3)),
        },
        loop_body,
        // A proven `mod` return keeps the specialized entry (ADR-0026).
        binary(Prim::Mod),
    ]);
    let function_name = "test/raw-operations".to_string();
    let program = Program {
        functions: vec![clojure_analyzer::Function {
            span: None,
            name: function_name.clone(),
            methods: vec![FnMethod {
                span: None,
                params: vec!["left".into(), "right".into()],
                rest: None,
                body,
                optimization: Default::default(),
            }],
            local_count: 4,
            is_lambda: false,
            dispatch: Dispatch::None,
        }],
        main_body: vec![Ast::Call {
            span: None,
            callee: Callee::Fn(function_name),
            args: vec![Ast::Int(4), Ast::Int(9)],
        }],
        main_local_count: 0,
        global_count: 0,
    };

    let (object, stats) = compile_object_with_options_and_stats(
        &program,
        CodegenOptions {
            ir_optimization: IrOptimizationMode::Safe,
            ir_experiment: IrExperiment::Adr15,
            ..CodegenOptions::default()
        },
    )
    .expect("all ADR-0015 raw operations should lower");

    assert!(!object.is_empty());
    assert_eq!(stats.specialized_entries, 1);
    assert_eq!(stats.specialized_direct_calls, 1);
    // Raw: the two parameters of the specialized entry and the `mod` let slot
    // of both entries. The loop slot fed by `inc` stays tagged, as `inc` may
    // box past the fixnum range (ADR-0026).
    assert_eq!(stats.raw_fixnum_bindings, 4);
    assert!(stats.runtime_abi_calls > 0, "slow paths must stay imported");
}

#[test]
fn default_optimization_remains_unoptimized_until_the_speed_gate_passes() {
    assert_eq!(CodegenOptions::default(), CodegenOptions::unoptimized());
    assert_eq!(
        CodegenOptions::optimized_for_speed().optimization_level,
        OptimizationLevel::Speed
    );
}

#[test]
fn adr18_d1_gc_sp_flushed_once_per_call_not_per_push() {
    // Without D1 each gc_push_val stores gc_sp to the global, so 3 pushes
    // before a call produce ≥ 3 stores.  With D1 a single flush before each
    // call site reduces stores to at most 1 per call regardless of push count.
    let function_name = "test/three-arg-assoc".to_string();
    let program = Program {
        functions: vec![clojure_analyzer::Function {
            span: None,
            name: function_name.clone(),
            methods: vec![FnMethod {
                span: None,
                params: vec!["coll".into(), "k".into(), "v".into()],
                rest: None,
                body: Ast::Call {
                    span: None,
                    callee: Callee::Prim(Prim::Assoc),
                    args: vec![Ast::Local(0), Ast::Local(1), Ast::Local(2)],
                },
                optimization: Default::default(),
            }],
            local_count: 3,
            is_lambda: false,
            dispatch: Dispatch::None,
        }],
        main_body: vec![Ast::Call {
            span: None,
            callee: Callee::Fn(function_name),
            args: vec![Ast::Str("key".into()), Ast::Int(1), Ast::Int(2)],
        }],
        main_local_count: 0,
        global_count: 0,
    };
    let (_, stats) = compile_object_with_options_and_stats(&program, CodegenOptions::default())
        .expect("should compile");
    // D1: 3 consecutive pushes before a call must not each store gc_sp
    // separately; the cached variable absorbs them and only every runtime
    // call (`call1`/`call2`/.../`gc_enter`) flushes it. The two functions
    // here (main body, `test/three-arg-assoc`) have 2 `gc_enter` flushes,
    // and the one user-function call site flushes twice (once to compute
    // `argv`, once immediately before the call itself), plus the `assoc`
    // primitive's own runtime call: 7 total, well under the 3-per-push
    // count D1 replaces (9+ pre-D1 for this program). The budget check is
    // deliberately loose -- it is not a substitute for the end-to-end
    // `gc_correctness_under_stress`/`native_connector_bodies_and_gc_stress`
    // tests in clojure-native-cli, which exercise real GC collection and
    // are the tests that actually catch a stale/desynchronized `gc_sp`.
    assert!(
        stats.gc_sp_global_stores <= 8,
        "D1 (ADR-0018): flush count should track call sites, not push count; got {}",
        stats.gc_sp_global_stores
    );
}

#[test]
fn codegen_diagnostics_use_stable_code() {
    let one = single("failure");
    assert_eq!(one.items[0].code, "E0120");
    assert_eq!(one.items[0].message, "failure");
    assert_eq!(single_d("other").code, "E0120");
}

/// Runtime calls emitted for a program whose only function has one parameter
/// and `body`.
fn runtime_calls_for_unary_body(body: Ast) -> u64 {
    let program = Program {
        functions: vec![clojure_analyzer::Function {
            span: None,
            name: "test/unary".to_string(),
            methods: vec![FnMethod {
                span: None,
                params: vec!["x".into()],
                rest: None,
                body,
                optimization: Default::default(),
            }],
            local_count: 1,
            is_lambda: false,
            dispatch: Dispatch::None,
        }],
        main_body: vec![Ast::Int(0)],
        main_local_count: 0,
        global_count: 0,
    };
    let (_, stats) = compile_object_with_options_and_stats(&program, CodegenOptions::default())
        .expect("should compile");
    stats.runtime_abi_calls
}

fn char_of(arg: Ast) -> Ast {
    Ast::Call {
        span: None,
        callee: Callee::Prim(Prim::CharOf),
        args: vec![arg],
    }
}

#[test]
fn char_literal_is_an_immediate_without_a_runtime_call() {
    // #481: `\a` lowers to `(char 97)`; a literal code point needs no `cljn_char`.
    let baseline = runtime_calls_for_unary_body(Ast::Int(97));
    assert_eq!(
        runtime_calls_for_unary_body(char_of(Ast::Int(97))),
        baseline
    );
    assert_eq!(
        runtime_calls_for_unary_body(char_of(Ast::Int(0x10FFFF))),
        baseline
    );
    // A dynamic or out-of-range argument still goes through the runtime.
    assert_eq!(
        runtime_calls_for_unary_body(char_of(Ast::Local(0))),
        baseline + 1
    );
    assert_eq!(
        runtime_calls_for_unary_body(char_of(Ast::Int(-1))),
        baseline + 1
    );
}

#[test]
fn persistent_vector_test_is_inline() {
    // #484: `reduce` dispatches on `__cljn-persistent-vector?` once per call, so the
    // test must be a type-byte check, not a runtime call, and `if` must branch on
    // it inline.
    let baseline = runtime_calls_for_unary_body(Ast::Int(0));
    let test = Ast::Call {
        span: None,
        callee: Callee::Prim(Prim::Query(clojure_analyzer::QueryOp::PersistentVectorP)),
        args: vec![Ast::Local(0)],
    };
    assert_eq!(runtime_calls_for_unary_body(test.clone()), baseline);
    let branch = Ast::If(Box::new(test), Box::new(Ast::Int(1)), Box::new(Ast::Int(2)));
    assert_eq!(runtime_calls_for_unary_body(branch), baseline);
}

#[test]
fn map_test_is_inline() {
    // #484: `map?` is a type-byte check like `cljn_mapp`, not a runtime call.
    let baseline = runtime_calls_for_unary_body(Ast::Int(0));
    let test = Ast::Call {
        span: None,
        callee: Callee::Prim(Prim::MapP),
        args: vec![Ast::Local(0)],
    };
    assert_eq!(runtime_calls_for_unary_body(test), baseline);
}

#[test]
fn host_object_test_is_inline() {
    // #484: `reduce` checks for a reified IReduceInit with this type-byte test.
    let baseline = runtime_calls_for_unary_body(Ast::Int(0));
    let test = Ast::Call {
        span: None,
        callee: Callee::Prim(Prim::HostObject(clojure_analyzer::HostObjectOp::IsHost)),
        args: vec![Ast::Local(0)],
    };
    assert_eq!(runtime_calls_for_unary_body(test), baseline);
}

/// Runtime calls emitted for a program whose main body calls `callee` with
/// `function` and two immediates; `__lambda_0` is a capture-free binary lambda.
fn runtime_calls_for_call_with(callee: &str, function: Ast) -> u64 {
    let binary = |name: &str, is_lambda: bool| clojure_analyzer::Function {
        span: None,
        name: name.to_string(),
        methods: vec![FnMethod {
            span: None,
            params: vec!["a".into(), "b".into()],
            rest: None,
            body: Ast::Local(0),
            optimization: Default::default(),
        }],
        local_count: 2,
        is_lambda,
        dispatch: Dispatch::None,
    };
    let ternary = clojure_analyzer::Function {
        span: None,
        name: callee.to_string(),
        methods: vec![FnMethod {
            span: None,
            params: vec!["f".into(), "init".into(), "coll".into()],
            rest: None,
            body: Ast::Local(1),
            optimization: Default::default(),
        }],
        local_count: 3,
        is_lambda: false,
        dispatch: Dispatch::None,
    };
    let program = Program {
        functions: vec![
            binary("__lambda_0", true),
            binary("user__add", false),
            ternary,
        ],
        main_body: vec![Ast::Call {
            span: None,
            callee: Callee::Fn(callee.to_string()),
            args: vec![function, Ast::Int(0), Ast::Nil],
        }],
        main_local_count: 0,
        global_count: 0,
    };
    let (_, stats) = compile_object_with_options_and_stats(&program, CodegenOptions::default())
        .expect("should compile");
    stats.runtime_abi_calls
}

fn lambda_with(captures: Vec<Ast>) -> Ast {
    Ast::MakeFn {
        span: None,
        lambda: "__lambda_0".into(),
        arity: 2,
        captures,
    }
}

#[test]
fn function_values_become_constants_where_identity_is_unobservable() {
    // #480: a cached function value is built once in its constant slot, so
    // the call site gains the slot registration on its first evaluation.
    let reduce = "clojure_core__reduce";
    let plain = runtime_calls_for_call_with(reduce, Ast::Int(1));
    // A function reference is always a constant (one `make_fn` + register).
    assert_eq!(
        runtime_calls_for_call_with("user__other", Ast::FnRef("user__add".into())),
        runtime_calls_for_call_with("user__other", Ast::Int(1)) + 2
    );
    // A capture-free literal passed to `reduce` is a constant.
    assert_eq!(
        runtime_calls_for_call_with(reduce, lambda_with(vec![])),
        plain + 2
    );
    // Rejection: passed to a user function, it still allocates per evaluation.
    assert_eq!(
        runtime_calls_for_call_with("user__other", lambda_with(vec![])),
        runtime_calls_for_call_with("user__other", Ast::Int(1)) + 1
    );
    // Rejection: a literal with captures allocates and fills its slot.
    assert_eq!(
        runtime_calls_for_call_with(reduce, lambda_with(vec![Ast::Int(7)])),
        plain + 2
    );
}

fn equality(left: Ast, right: Ast) -> Ast {
    Ast::Call {
        span: None,
        callee: Callee::Prim(Prim::Eq),
        args: vec![left, right],
    }
}

#[test]
fn equality_with_a_fixnum_literal_decides_immediates_inline() {
    // #652: an immediate operand of `(= x 0)` (the body of `zero?`) is decided
    // inline. A heap operand may be a BigInt of the same value (ADR-0027 §4),
    // so the lowering keeps one `cljn_eq` call site, reached only behind the
    // inline fixnum, Byte and heap-pointer tests.
    let baseline = runtime_calls_for_unary_body(Ast::Int(0));
    assert_eq!(
        runtime_calls_for_unary_body(equality(Ast::Local(0), Ast::Int(0))),
        baseline + 1
    );
    assert_eq!(
        runtime_calls_for_unary_body(equality(Ast::Int(1), Ast::Local(0))),
        baseline + 1
    );
    assert_eq!(
        runtime_calls_for_unary_body(equality(Ast::Local(0), Ast::Int(1 << 40))),
        baseline + 1
    );
    // Two dynamic operands keep the complete runtime slow path.
    assert_eq!(
        runtime_calls_for_unary_body(equality(Ast::Local(0), Ast::Local(0))),
        baseline + 1
    );
    // A non-fixnum literal is not decided inline: one `cljn_eq` call beyond the
    // calls that materialize the string itself.
    let string = Ast::Str("0".into());
    assert_eq!(
        runtime_calls_for_unary_body(equality(Ast::Local(0), string.clone())),
        runtime_calls_for_unary_body(string) + 1
    );
}

#[test]
fn dynamic_vector_literal_up_to_one_tail_is_built_by_one_call() {
    // #654: up to 32 items fill one tail node, so the literal is one
    // `cljn_vec_of` call instead of `cljn_vec_empty` plus one `conj` per item.
    let baseline = runtime_calls_for_unary_body(Ast::Int(0));
    let dynamic = |count: usize| Ast::VecLit(vec![Ast::Local(0); count]);
    assert_eq!(runtime_calls_for_unary_body(dynamic(1)), baseline + 1);
    assert_eq!(runtime_calls_for_unary_body(dynamic(3)), baseline + 1);
    assert_eq!(runtime_calls_for_unary_body(dynamic(32)), baseline + 1);
    // 33 items no longer fit in the tail: `cljn_vec_empty`, `cljn_transient`,
    // one in-place `conj!` per item and `cljn_persistent_bang`.
    assert_eq!(runtime_calls_for_unary_body(dynamic(33)), baseline + 36);
}
