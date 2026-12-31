//! Contract of the IR → Cranelift backend for the scalar subset (#505,
//! D53–D54): hand-built IR compiles to an object without the AST emitter, a C
//! harness linked with the runtime checks the results of its tagged entries,
//! the CLIF keeps each checked operation's slow path, and invalid or
//! unsupported IR is a diagnostic, never a panic or a partial object.

#[allow(dead_code)]
mod ir_support;

use clojure_codegen::{compile_ir_module, CodegenOptions};
use clojure_ir::{
    BinaryOp, Constant, Effects, Function, FunctionId, GuardKind, InstructionKind, Module,
    Representation, Terminator, TypeTestKind, UnaryOp,
};
use ir_support::{
    checked, clif_of, fixnum, function, module, rejection, Harness, FIX_MAX, SLOW_PATH,
};
use std::path::PathBuf;

/// `(fn [a b] (op a b))` for a checked arithmetic `op`.
fn arithmetic(name: &str, op: BinaryOp) -> Function {
    function(name, 2, |builder, parameters| {
        let result = builder.append(
            InstructionKind::Binary {
                op,
                left: parameters[0],
                right: parameters[1],
            },
            Representation::UnknownTagged,
            SLOW_PATH,
            None,
        );
        builder.terminate(Terminator::Return(result));
    })
}

/// `(fn [a] (+ 5 a))` with `5` as an unboxed constant.
fn add5() -> Function {
    function("ir_add5", 1, |builder, parameters| {
        let five = builder.append(
            InstructionKind::Constant(Constant::Fixnum(5)),
            Representation::FixnumUnboxed,
            Effects::none(),
            None,
        );
        let result = builder.append(
            InstructionKind::Binary {
                op: BinaryOp::Add,
                left: five,
                right: parameters[0],
            },
            Representation::UnknownTagged,
            SLOW_PATH,
            None,
        );
        builder.terminate(Terminator::Return(result));
    })
}

/// `(fn [x] (if x 1 2))`.
fn truth() -> Function {
    function("ir_truth", 1, |builder, parameters| {
        let then = builder.create_block(&[]);
        let otherwise = builder.create_block(&[]);
        builder.terminate(Terminator::CondBranch {
            condition: parameters[0],
            then_target: then,
            then_arguments: Vec::new(),
            else_target: otherwise,
            else_arguments: Vec::new(),
        });
        for (block, value) in [(then, 1), (otherwise, 2)] {
            builder.switch_to_block(block);
            let constant = builder.append(
                InstructionKind::Constant(Constant::Fixnum(value)),
                Representation::FixnumTagged,
                Effects::none(),
                None,
            );
            builder.terminate(Terminator::Return(constant));
        }
    })
}

/// `(fn [x] (not x))`.
fn not() -> Function {
    function("ir_not", 1, |builder, parameters| {
        let result = builder.append(
            InstructionKind::Unary {
                op: UnaryOp::Not,
                value: parameters[0],
            },
            Representation::BooleanImmediate,
            Effects::none(),
            None,
        );
        builder.terminate(Terminator::Return(result));
    })
}

/// `(fn [a b] (loop [x a] (if (< x b) (recur b) x)))`.
fn max() -> Function {
    function("ir_max", 2, |builder, parameters| {
        let header = builder.create_block(&[Representation::UnknownTagged]);
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: vec![parameters[0]],
        });
        builder.switch_to_block(header);
        let x = builder.parameters(header)[0];
        let less = builder.append(
            InstructionKind::Binary {
                op: BinaryOp::LessThan,
                left: x,
                right: parameters[1],
            },
            Representation::BooleanImmediate,
            SLOW_PATH,
            None,
        );
        let again = builder.create_block(&[]);
        let done = builder.create_block(&[]);
        builder.terminate(Terminator::CondBranch {
            condition: less,
            then_target: again,
            then_arguments: Vec::new(),
            else_target: done,
            else_arguments: Vec::new(),
        });
        builder.switch_to_block(again);
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: vec![parameters[1]],
        });
        builder.switch_to_block(done);
        builder.terminate(Terminator::Return(x));
    })
}

/// `(fn [x] (test x))` for the inline type test `kind`.
fn type_test(name: &str, kind: TypeTestKind) -> Function {
    function(name, 1, |builder, parameters| {
        let result = builder.append(
            InstructionKind::TypeTest {
                kind,
                value: parameters[0],
            },
            Representation::BooleanImmediate,
            Effects::none(),
            None,
        );
        builder.terminate(Terminator::Return(result));
    })
}

/// `(fn [a b] (let [s (+ a b) t (+ a a)] (- s t)))`: `s` lives across the
/// slow path of `t`, which allocates when both overflow, without being one
/// of its operands.
fn spread() -> Function {
    function("ir_spread", 2, |builder, parameters| {
        let sum = checked(builder, BinaryOp::Add, parameters[0], parameters[1]);
        let double = checked(builder, BinaryOp::Add, parameters[0], parameters[0]);
        let difference = checked(builder, BinaryOp::Sub, sum, double);
        builder.terminate(Terminator::Return(difference));
    })
}

/// `(fn [x n] (loop [acc x i n] (if (> i FIX_MAX) (recur (+ acc 1) (- i 1)) acc)))`:
/// the loop carries `acc` across the slow path of `(- i 1)`, which allocates
/// while `i` is a heap integer.
fn climb() -> Function {
    function("ir_climb", 2, |builder, parameters| {
        let tagged = Representation::UnknownTagged;
        let header = builder.create_block(&[tagged, tagged]);
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: parameters.clone(),
        });
        builder.switch_to_block(header);
        let [acc, i] = builder.parameters(header)[..] else {
            unreachable!("two loop parameters")
        };
        let limit = fixnum(builder, FIX_MAX);
        let above = builder.append(
            InstructionKind::Binary {
                op: BinaryOp::GreaterThan,
                left: i,
                right: limit,
            },
            Representation::BooleanImmediate,
            SLOW_PATH,
            None,
        );
        let again = builder.create_block(&[]);
        let done = builder.create_block(&[]);
        builder.terminate(Terminator::CondBranch {
            condition: above,
            then_target: again,
            then_arguments: Vec::new(),
            else_target: done,
            else_arguments: Vec::new(),
        });
        builder.switch_to_block(again);
        let one = fixnum(builder, 1);
        let next_acc = checked(builder, BinaryOp::Add, acc, one);
        let next_i = checked(builder, BinaryOp::Sub, i, one);
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: vec![next_acc, next_i],
        });
        builder.switch_to_block(done);
        builder.terminate(Terminator::Return(acc));
    })
}

/// The scalar module the C harness calls.
fn scalar_module() -> Module {
    module(vec![
        arithmetic("ir_add", BinaryOp::Add),
        arithmetic("ir_mul", BinaryOp::Mul),
        add5(),
        truth(),
        not(),
        max(),
        type_test("ir_vectorp", TypeTestKind::PersistentVector),
        type_test("ir_hostp", TypeTestKind::HostObject),
        type_test("ir_mapp", TypeTestKind::Map),
        type_test("ir_doublep", TypeTestKind::Double),
        spread(),
        climb(),
    ])
}

/// `(fn [a b] (if (< a b) 1 r))`: `r` is `2`, or the comparison itself when
/// `reuse` is set, which then has a use besides the branch.
fn compare_branch(name: &str, reuse: bool) -> Function {
    function(name, 2, |builder, parameters| {
        let less = checked(builder, BinaryOp::LessThan, parameters[0], parameters[1]);
        let then = builder.create_block(&[]);
        let otherwise = builder.create_block(&[]);
        builder.terminate(Terminator::CondBranch {
            condition: less,
            then_target: then,
            then_arguments: Vec::new(),
            else_target: otherwise,
            else_arguments: Vec::new(),
        });
        for (block, value) in [(then, 1), (otherwise, 2)] {
            builder.switch_to_block(block);
            let constant = builder.append(
                InstructionKind::Constant(Constant::Fixnum(value)),
                Representation::FixnumTagged,
                Effects::none(),
                None,
            );
            let result = if reuse && value == 2 { less } else { constant };
            builder.terminate(Terminator::Return(result));
        }
    })
}

/// A checked comparison whose only use is the branch condition branches on
/// the `icmp` of its fast path and on the truth of its slow path's result,
/// as the direct path's `branch_on_comparison`, without materializing the
/// boolean (#1463). With another use, the boolean stays.
#[test]
fn a_comparison_used_only_by_a_branch_is_fused_into_it() {
    let module = module(vec![
        compare_branch("ir_fused", false),
        compare_branch("ir_kept", true),
    ]);
    let fused = clif_of(&module, "ir_fused");
    assert!(!fused.contains("select"), "{fused}");
    for expected in ["icmp.i64 slt", "call fn", "brif"] {
        assert!(fused.contains(expected), "{expected}:\n{fused}");
    }
    let kept = clif_of(&module, "ir_kept");
    assert!(kept.contains("select"), "{kept}");
}

#[test]
fn the_scalar_subset_runs_through_the_c_harness() {
    Harness::build(&scalar_module(), "ir_backend").expect_ok("ir backend harness: ok\n");
}

#[test]
fn the_clif_keeps_the_slow_path_of_a_checked_operation() {
    let compiled = compile_ir_module(&scalar_module(), CodegenOptions::default()).unwrap();
    let (_, add) = compiled
        .clif
        .iter()
        .find(|(name, _)| name == "ir_add")
        .expect("CLIF of ir_add");
    for expected in ["sadd_overflow", "call fn", "brif"] {
        assert!(add.contains(expected), "{expected}:\n{add}");
    }
    let names: Vec<&str> = compiled
        .clif
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "ir_add",
            "ir_mul",
            "ir_add5",
            "ir_truth",
            "ir_not",
            "ir_max",
            "ir_vectorp",
            "ir_hostp",
            "ir_mapp",
            "ir_doublep",
            "ir_spread",
            "ir_climb",
            "__cljn_ir_main"
        ]
    );
}

#[test]
fn invalid_ir_is_a_diagnostic() {
    let mut module = scalar_module();
    module.main = Some(FunctionId(99));
    assert!(
        rejection(&module).starts_with("IR inválida:"),
        "{}",
        rejection(&module)
    );
}

#[test]
fn constructs_outside_the_backend_name_their_owner() {
    let guard = function("ir_guard", 1, |builder, parameters| {
        builder.append_effect(
            InstructionKind::Guard {
                kind: GuardKind::IsFixnum,
                value: parameters[0],
            },
            Effects::MAY_THROW,
            None,
        );
        builder.terminate(Terminator::Return(parameters[0]));
    });
    assert_eq!(
        rejection(&module(vec![guard])),
        "ir_guard: Guard ainda não tem backend IR (#513)"
    );
    let unboxed = function("ir_unboxed", 1, |builder, parameters| {
        let one = fixnum(builder, 1);
        let sum = builder.append(
            InstructionKind::Binary {
                op: BinaryOp::Add,
                left: parameters[0],
                right: one,
            },
            Representation::FixnumUnboxed,
            SLOW_PATH,
            None,
        );
        let tagged = builder.append(
            InstructionKind::Copy(sum),
            Representation::FixnumTagged,
            Effects::none(),
            None,
        );
        builder.terminate(Terminator::Return(tagged));
    });
    assert_eq!(
        rejection(&module(vec![unboxed])),
        "ir_unboxed: resultado unboxed de operação checked exige prova de intervalo (#516)"
    );
}

#[test]
fn a_heap_value_live_across_a_slow_path_gets_a_root_frame() {
    let compiled = compile_ir_module(&scalar_module(), CodegenOptions::default())
        .unwrap_or_else(|errors| panic!("{:?}", errors.items));
    // The plan roots each heap-capable value live across a slow path, except
    // the arguments that the caller's `argv` roots (D61 of #510): only
    // `ir_spread`, whose sum crosses the slow path of the doubling, and
    // `ir_climb`, whose loop carries new values, enter a frame. `ir_max` loops
    // over its arguments only, and `ir_add`, `ir_mul`, and `ir_add5` use only
    // their arguments.
    assert_eq!(compiled.object.stats.root_frame_entries, 2);
    let spread = clif_of(&scalar_module(), "ir_spread");
    // Each return, the arity error's included, follows the store that
    // restores `gc_sp` to the frame base.
    let lines: Vec<&str> = spread.lines().map(str::trim).collect();
    let returns: Vec<usize> = (0..lines.len())
        .filter(|&index| lines[index].starts_with("return"))
        .collect();
    assert_eq!(returns.len(), 2, "{spread}");
    for index in returns {
        assert!(
            lines[index - 1].starts_with("store.i64 notrap aligned"),
            "{spread}"
        );
    }
}

#[test]
fn an_unboxed_result_of_a_checked_operation_is_rejected() {
    let unboxed = function("ir_unboxed", 1, |builder, parameters| {
        let result = builder.append(
            InstructionKind::Unary {
                op: UnaryOp::Inc,
                value: parameters[0],
            },
            Representation::FixnumUnboxed,
            SLOW_PATH,
            None,
        );
        let tagged = builder.append(
            InstructionKind::Constant(Constant::Nil),
            Representation::NilImmediate,
            Effects::none(),
            None,
        );
        let _ = result;
        builder.terminate(Terminator::Return(tagged));
    });
    assert_eq!(
        rejection(&module(vec![unboxed])),
        "ir_unboxed: resultado unboxed de operação checked exige prova de intervalo (#516)"
    );
}

/// Each type test's CLIF equals its golden in `tests/golden/ir_backend`: the
/// direct path's pointer guard, the type-byte load, and one comparison per
/// accepted type. `CLJN_IR_BACKEND_DUMP=1` rewrites the goldens, whose diff
/// must then be reviewed.
#[test]
fn each_type_test_matches_its_golden_clif() {
    let golden = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden/ir_backend");
    // A module of only the type tests, so the function ids in the CLIF do
    // not depend on the other functions of the harness.
    let type_test_module = module(vec![
        type_test("ir_vectorp", TypeTestKind::PersistentVector),
        type_test("ir_hostp", TypeTestKind::HostObject),
        type_test("ir_mapp", TypeTestKind::Map),
        type_test("ir_doublep", TypeTestKind::Double),
    ]);
    for name in ["ir_vectorp", "ir_hostp", "ir_mapp", "ir_doublep"] {
        let path = golden.join(format!("{name}.clif"));
        let clif = clif_of(&type_test_module, name);
        if std::env::var_os("CLJN_IR_BACKEND_DUMP").is_some() {
            std::fs::write(&path, &clif).unwrap();
        }
        let expected = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(clif, expected, "{name}");
    }
}

/// `(loop [i 0] (if (< i 1000) (recur (inc i)) i))` with `i` unknown-tagged,
/// as the lowering builds it.
fn counted_loop() -> Function {
    function("ir_count", 0, |builder, _| {
        let zero = fixnum(builder, 0);
        let header = builder.create_block(&[Representation::UnknownTagged]);
        let body = builder.create_block(&[]);
        let exit = builder.create_block(&[]);
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: vec![zero],
        });
        builder.switch_to_block(header);
        let i = builder.parameters(header)[0];
        let limit = fixnum(builder, 1000);
        let below = checked(builder, BinaryOp::LessThan, i, limit);
        builder.terminate(Terminator::CondBranch {
            condition: below,
            then_target: body,
            then_arguments: Vec::new(),
            else_target: exit,
            else_arguments: Vec::new(),
        });
        builder.switch_to_block(body);
        let one = fixnum(builder, 1);
        let next = checked(builder, BinaryOp::Add, i, one);
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: vec![next],
        });
        builder.switch_to_block(exit);
        builder.terminate(Terminator::Return(i));
    })
}

/// The facts of the integral pipeline (#1163) prove the counter of a loop
/// bounded by a constant a fixnum: the comparison has no tag guard and no
/// slow path, and the increment, whose result the bound keeps a fixnum, no
/// overflow check either (#1164). The calls left are the stack guard and the
/// arity error; without the facts, the tag guards add the comparison's and
/// the increment's slow paths.
#[test]
fn a_counter_proven_a_fixnum_loses_its_tag_guards() {
    let clif = clif_of(&module(vec![counted_loop()]), "ir_count");
    assert_eq!(clif.matches("call fn").count(), 2, "{clif}");
    assert!(!clif.contains("sadd_overflow"), "{clif}");
    assert!(!clif.contains("band"), "{clif}");
}
