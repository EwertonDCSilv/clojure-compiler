//! Helpers shared by the IR backend tests (#505, #1444, #1446): hand-built IR
//! functions and modules, the diagnostics and CLIF of a compiled module, and
//! an executable of the runtime and an object, with or without a C harness.

use clojure_codegen::{compile_ir_module, CodegenOptions};
use clojure_ir::{
    Arity, BinaryOp, Constant, Effects, Function, FunctionBuilder, InstructionKind, MethodEntry,
    Module, Representation, Terminator, ValueId,
};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Effects of an operation whose slow path or callee may allocate and throw.
pub const SLOW_PATH: Effects = Effects::MAY_ALLOCATE
    .union(Effects::MAY_SAFEPOINT)
    .union(Effects::MAY_THROW);

/// The largest fixnum payload, as in the runtime.
pub const FIX_MAX: i64 = (1 << 62) - 1;

/// A tagged function `name` with one method of `fixed` parameters; `body`
/// fills the method block, receiving the builder and the parameters.
pub fn function(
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

/// The checked binary `op` on `left` and `right`, with its slow path.
pub fn checked(
    builder: &mut FunctionBuilder,
    op: BinaryOp,
    left: ValueId,
    right: ValueId,
) -> ValueId {
    builder.append(
        InstructionKind::Binary { op, left, right },
        Representation::UnknownTagged,
        SLOW_PATH,
        None,
    )
}

/// A tagged fixnum constant.
pub fn fixnum(builder: &mut FunctionBuilder, value: i64) -> ValueId {
    builder.append(
        InstructionKind::Constant(Constant::Fixnum(value)),
        Representation::FixnumTagged,
        Effects::none(),
        None,
    )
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

/// A module of `functions`, in order, and a `main` that returns nil.
pub fn module(functions: Vec<Function>) -> Module {
    let mut module = Module::default();
    for function in functions {
        module.add_function(function);
    }
    let main = module.add_function(main_function());
    module.main = Some(main);
    module
}

/// The error messages of compiling `module`, one per line.
pub fn rejection(module: &Module) -> String {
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

/// The CLIF of `name` in `module`.
pub fn clif_of(module: &Module, name: &str) -> String {
    let compiled = compile_ir_module(module, CodegenOptions::default()).unwrap();
    compiled
        .clif
        .into_iter()
        .find(|(symbol, _)| symbol == name)
        .map(|(_, clif)| clif)
        .unwrap_or_else(|| panic!("CLIF of {name}"))
}

/// An executable linking the runtime, an object, and optionally a C harness;
/// its directory is removed on drop.
pub struct Harness {
    directory: PathBuf,
    executable: PathBuf,
}

impl Harness {
    /// Compiles `module` and links it with the harness `tests/c/<name>.c`.
    pub fn build(module: &Module, name: &str) -> Self {
        let compiled = compile_ir_module(module, CodegenOptions::default())
            .unwrap_or_else(|errors| panic!("{:?}", errors.items));
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let harness = manifest.join(format!("tests/c/{name}.c"));
        Self::link_object(&compiled.object.object, Some(&harness), name)
    }

    /// Links `object`, which defines the C `main`, with the runtime alone.
    pub fn program(object: &[u8], name: &str) -> Self {
        Self::link_object(object, None, name)
    }

    /// Links `object` and `harness` with the runtime, as executable `name`.
    fn link_object(object: &[u8], harness: Option<&Path>, name: &str) -> Self {
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        // Tests of one binary run in parallel: each harness gets its own
        // directory.
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let unique = NEXT.fetch_add(1, Ordering::Relaxed);
        let directory =
            std::env::temp_dir().join(format!("cljn-{name}-{}-{unique}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let object_path = directory.join("program.o");
        std::fs::write(&object_path, object).unwrap();
        let executable = directory.join(name);
        link(&manifest, harness, &object_path, &executable);
        Self {
            directory,
            executable,
        }
    }

    /// Runs the harness with `arguments`, under `CLJN_GC_STRESS=1` when
    /// `stress` holds.
    pub fn run(&self, arguments: &[&str], stress: bool) -> Output {
        let mut command = Command::new(&self.executable);
        command.args(arguments);
        if stress {
            command.env("CLJN_GC_STRESS", "1");
        }
        command.output().expect("executa o harness")
    }

    /// Runs the harness without arguments, normally and under GC stress, and
    /// requires each run to succeed and print `expected`.
    pub fn expect_ok(&self, expected: &str) {
        for stress in [false, true] {
            let run = self.run(&[], stress);
            assert!(
                run.status.success(),
                "stress={stress}\n{}",
                String::from_utf8_lossy(&run.stderr)
            );
            assert_eq!(String::from_utf8_lossy(&run.stdout), expected);
        }
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

/// Links the runtime, `harness` when there is one, and `object` into
/// `executable`.
fn link(manifest: &Path, harness: Option<&Path>, object: &Path, executable: &Path) {
    let cc = std::env::var_os("CC").unwrap_or_else(|| "cc".into());
    let build = Command::new(cc)
        .args(["-std=c11", "-O0", "-g", "-Wall", "-Wextra", "-Werror"])
        .arg("-Wno-misleading-indentation")
        .arg(manifest.join("runtime/runtime_all.c"))
        .args(harness)
        .arg(object)
        .arg("-o")
        .arg(executable)
        .arg("-lm")
        .output()
        .expect("invoca o compilador C");
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
}
