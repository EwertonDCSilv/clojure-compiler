//! Contract of the IR → Cranelift backend for the scalar subset (#505,
//! D53–D54): hand-built IR compiles to an object without the AST emitter, a C
//! harness linked with the runtime checks the results of its tagged entries,
//! the CLIF keeps each checked operation's slow path, and invalid or
//! unsupported IR is a diagnostic, never a panic or a partial object.

use clojure_codegen::{compile_ir_module, CodegenOptions};
use clojure_ir::{
    Arity, BinaryOp, Constant, Effects, Function, FunctionBuilder, FunctionId, InstructionKind,
    MethodEntry, Module, Representation, Terminator, TypeTestKind, UnaryOp, ValueId,
};
use std::path::PathBuf;
use std::process::Command;

/// Effects of a checked operation whose slow path may allocate and throw.
const SLOW_PATH: Effects = Effects::MAY_ALLOCATE
    .union(Effects::MAY_SAFEPOINT)
    .union(Effects::MAY_THROW);

/// A tagged function `name` with one method of `fixed` parameters; `body`
/// fills the method block, receiving the builder and the parameters.
fn function(
    name: &str,
    fixed: u32,
    body: impl FnOnce(&mut FunctionBuilder, Vec<ValueId>),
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
    body(&mut builder, parameters);
    builder.finish()
}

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

/// A `main` that returns nil.
fn main_function() -> Function {
    let mut builder = FunctionBuilder::new("main");
    let nil = builder.append(
        InstructionKind::Constant(Constant::Nil),
        Representation::NilImmediate,
        Effects::none(),
        None,
    );
    builder.terminate(Terminator::Return(nil));
    builder.finish()
}

/// A module of `functions` and a `main` that returns nil.
fn module(functions: Vec<Function>) -> Module {
    let mut module = Module::default();
    for function in functions {
        module.add_function(function);
    }
    let main = module.add_function(main_function());
    module.main = Some(main);
    module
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
    ])
}

/// The error message of compiling `module`.
fn rejection(module: &Module) -> String {
    let errors = compile_ir_module(module, CodegenOptions::default())
        .err()
        .expect("the module is rejected");
    errors
        .items
        .iter()
        .map(|diagnostic| diagnostic.message.clone())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_scalar_subset_runs_through_the_c_harness() {
    let compiled = compile_ir_module(&scalar_module(), CodegenOptions::default())
        .unwrap_or_else(|errors| panic!("{:?}", errors.items));
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let directory = std::env::temp_dir().join(format!("cljn-ir-backend-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let object = directory.join("ir.o");
    std::fs::write(&object, &compiled.object.object).unwrap();
    let executable = directory.join("ir_backend");
    let cc = std::env::var_os("CC").unwrap_or_else(|| "cc".into());
    let build = Command::new(cc)
        .args(["-std=c11", "-O0", "-g", "-Wall", "-Wextra", "-Werror"])
        .arg("-Wno-misleading-indentation")
        .arg(manifest.join("runtime/runtime_all.c"))
        .arg(manifest.join("tests/c/ir_backend.c"))
        .arg(&object)
        .arg("-o")
        .arg(&executable)
        .arg("-lm")
        .output()
        .expect("invoca o compilador C");
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    for environment in [None, Some(("CLJN_GC_STRESS", "1"))] {
        let mut command = Command::new(&executable);
        command.envs(environment);
        let run = command.output().expect("executa o harness");
        assert!(
            run.status.success(),
            "{:?}\n{}",
            environment,
            String::from_utf8_lossy(&run.stderr)
        );
        assert_eq!(
            String::from_utf8_lossy(&run.stdout),
            "ir backend harness: ok\n"
        );
    }
    let _ = std::fs::remove_dir_all(&directory);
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
fn constructs_outside_the_scalar_subset_name_their_owner() {
    let runtime_call = function("ir_call", 1, |builder, parameters| {
        let result = builder.append(
            InstructionKind::RuntimeCall {
                symbol: "cljn_first".into(),
                arguments: vec![parameters[0]],
            },
            Representation::UnknownTagged,
            Effects::MAY_ALLOCATE.union(Effects::MAY_SAFEPOINT),
            None,
        );
        builder.terminate(Terminator::Return(result));
    });
    assert_eq!(
        rejection(&module(vec![runtime_call])),
        "ir_call: RuntimeCall ainda não tem backend IR (#506)"
    );
    let mut variadic = FunctionBuilder::new("ir_rest");
    variadic.add_entry_parameter(Representation::CallableTagged);
    let method = variadic.create_method_block(Arity::variadic(0));
    variadic.terminate(Terminator::ArityDispatch(vec![MethodEntry::new(
        Arity::variadic(0),
        method,
    )]));
    variadic.switch_to_block(method);
    let rest = variadic.parameters(method)[0];
    variadic.terminate(Terminator::Return(rest));
    assert_eq!(
        rejection(&module(vec![variadic.finish()])),
        "ir_rest: método variádico ainda não tem backend IR (#506)"
    );
}

#[test]
fn a_heap_value_live_across_a_slow_path_needs_the_root_backend() {
    // (fn [a b] (let [s (+ a b)] (+ s s))): `s` lives across the second
    // addition's slow path, and no caller roots it.
    let twice = function("ir_twice", 2, |builder, parameters| {
        let sum = builder.append(
            InstructionKind::Binary {
                op: BinaryOp::Add,
                left: parameters[0],
                right: parameters[1],
            },
            Representation::UnknownTagged,
            SLOW_PATH,
            None,
        );
        let again = builder.append(
            InstructionKind::Binary {
                op: BinaryOp::Add,
                left: sum,
                right: sum,
            },
            Representation::UnknownTagged,
            SLOW_PATH,
            None,
        );
        builder.terminate(Terminator::Return(again));
    });
    assert_eq!(
        rejection(&module(vec![twice])),
        "ir_twice: v3 precisa de raiz através de um safepoint, o que ainda não tem backend IR (#507)"
    );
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

/// The CLIF of `name` in the scalar module.
fn clif_of(name: &str) -> String {
    let compiled = compile_ir_module(&scalar_module(), CodegenOptions::default()).unwrap();
    compiled
        .clif
        .into_iter()
        .find(|(symbol, _)| symbol == name)
        .map(|(_, clif)| clif)
        .unwrap_or_else(|| panic!("CLIF of {name}"))
}

/// Each type test's CLIF equals its golden in `tests/golden/ir_backend`: the
/// direct path's pointer guard, the type-byte load, and one comparison per
/// accepted type. `CLJN_IR_BACKEND_DUMP=1` rewrites the goldens, whose diff
/// must then be reviewed.
#[test]
fn each_type_test_matches_its_golden_clif() {
    let golden = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden/ir_backend");
    for name in ["ir_vectorp", "ir_hostp", "ir_mapp"] {
        let path = golden.join(format!("{name}.clif"));
        let clif = clif_of(name);
        if std::env::var_os("CLJN_IR_BACKEND_DUMP").is_some() {
            std::fs::write(&path, &clif).unwrap();
        }
        let expected = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(clif, expected, "{name}");
    }
}
