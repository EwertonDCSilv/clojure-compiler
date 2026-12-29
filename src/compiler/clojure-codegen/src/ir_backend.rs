//! Backend from the optimization IR to Cranelift (#505, D53–D54): it
//! compiles a verified [`clojure_ir::Module`] to an object without the AST
//! emitter of `lib.rs`.
//!
//! The subset is:
//! - blocks and block parameters;
//! - constants and copies;
//! - checked fixnum arithmetic, comparison, equality, and `not`;
//! - the inline type tests of maps, persistent vectors, and host objects (#1441);
//! - `Branch`, `CondBranch`, `Return`, `Throw`, and `Unreachable`;
//! - the generic entry's arity dispatch over fixed-arity methods;
//! - calls and closures (#1444);
//! - runtime calls, heap constants of the module pool, and `def` globals
//!   (#1445).
//!
//! Each checked operation keeps the direct path's slow path (D53): the fixnum
//! fast path, then a call of the catalog's runtime symbol, such as `cljn_add`,
//! on a non-fixnum operand or an overflow. The backend reuses the emission
//! context [`crate::FnGen`] and its operation helpers (ADR-0034 D6).
//!
//! Every check runs before any code is emitted, so a rejected module produces
//! diagnostics and no object:
//! - the module must pass `verify_module`;
//! - every construct must be in the subset, or the diagnostic names the issue
//!   that owns it (#1446 private entries, variadic methods and dispatch
//!   stubs; #1384 exception regions; #513 guards; #516 unboxed results);
//! - every runtime call must name a function of `runtime/abi.tsv` with its
//!   argument count and at least its effects;
//! - the root plan must pass the strict verifier (see [`roots`]).
//!
//! GC: a function with planned roots enters one shadow-stack frame of them in
//! its entry, before any branch, stores each planned value in its slot right
//! after its definition, and leaves the frame at every return (#507). A
//! `throw` leaves it to the runtime's unwinding, as on the direct path.
//!
//! ABI: each function is exported under its IR name with the generic
//! `(self, argc, argv) -> Value` signature. The program entry `main` is
//! exported as `__cljn_ir_main`, with no parameters, and returns its tagged
//! value. It does not initialize the runtime as the direct path's C `main`
//! does; the integral IR mode (#508) owns that.

mod calls;
mod emit;
mod roots;
mod runtime;
mod scalar;
mod subset;

use crate::constants::define_strings;
use crate::diagnostics::single;
use crate::runtime_abi::{declare_runtime, Runtime};
use crate::runtime_imports::{self, RuntimeImports};
use crate::{CodegenOptions, CompiledObject, ConstSites, FnGen, OptimizationStats};
use clojure_diagnostics::{Diagnostic, Diagnostics};
use clojure_ir::{verify_module, Function, Module, VerifyOptions};
use cranelift_codegen::ir::{types, AbiParam, Signature};
use cranelift_codegen::settings::{self, Configurable};
use cranelift_codegen::{isa, Context};
use cranelift_frontend::FunctionBuilderContext;
use cranelift_module::{default_libcall_names, DataId, FuncId, Linkage, Module as _};
use cranelift_object::{ObjectBuilder, ObjectModule};
use std::cell::RefCell;
use std::collections::HashMap;
use target_lexicon::Triple;

/// The exported symbol of the program entry.
const MAIN_SYMBOL: &str = "__cljn_ir_main";

/// The object compiled from an IR module, with the CLIF of each function.
pub struct IrObject {
    /// The object, its metrics, and its runtime imports.
    pub object: CompiledObject,
    /// Each function's exported symbol and CLIF text, in module order, as
    /// built and before Cranelift optimizes it.
    pub clif: Vec<(String, String)>,
}

/// Compiles every function of `module` to an object.
///
/// # Errors
///
/// One diagnostic when `module` fails `verify_module`, or one per function
/// outside the subset. Nothing is emitted in either case.
pub fn compile_ir_module(
    module: &Module,
    options: CodegenOptions,
) -> Result<IrObject, Diagnostics> {
    verify_module(module, VerifyOptions::default())
        .map_err(|error| single(format!("IR inválida: {error}")))?;
    let planned = check_subset(module)?;
    let mut object = object_module(options)?;
    let symbols: Vec<String> = (0..module.functions.len())
        .map(|index| symbol(module, index))
        .collect();
    let ids = declare_functions(&mut object, module, &symbols)?;
    let pointer = object.target_config().pointer_type();
    let runtime = declare_runtime(&mut object, pointer);
    let names = module
        .functions
        .iter()
        .map(|function| crate::arity_error::jvm_fn_name(&function.name))
        .chain(runtime::texts(&module.constants))
        .collect();
    let strings = define_strings(&mut object, names)?;
    let functions = function_entries(&planned, &ids);
    let sites = ConstSites::default();
    let mut emitted = Emitted::default();
    for (index, function) in planned.iter().enumerate() {
        let shared = Shared {
            runtime: &runtime,
            strings: &strings,
            functions: &functions,
            sites: &sites,
            module,
        };
        let clif = define_function(&mut object, function, ids[index], shared, &mut emitted)?;
        emitted.clif.push((symbols[index].clone(), clif));
    }
    let product = object.finish();
    let bytes = product
        .emit()
        .map_err(|error| single(format!("emit do objeto: {error}")))?;
    Ok(IrObject {
        object: CompiledObject {
            object: bytes,
            stats: emitted.stats.into_inner(),
            runtime_symbols: emitted.imports.into_sorted(),
            ir_dump: None,
        },
        clif: emitted.clif,
    })
}

/// The module-wide declarations every definition reads.
#[derive(Clone, Copy)]
struct Shared<'a> {
    runtime: &'a Runtime,
    strings: &'a HashMap<String, (DataId, usize)>,
    /// The entry and callable arity of each function, by IR name.
    functions: &'a HashMap<String, (FuncId, usize)>,
    /// The constant-cache slots, shared by the module so that a function
    /// reference keeps one slot and one identity.
    sites: &'a ConstSites,
    /// The module: its functions by `FunctionId` and its constant pool.
    module: &'a Module,
}

/// The entry and callable arity of each function of `module`, declared as
/// `ids`, by IR name. The arity is that of the first method, as the direct
/// path stores it in a function object, which the runtime does not read.
fn function_entries(module: &[Function], ids: &[FuncId]) -> HashMap<String, (FuncId, usize)> {
    module
        .iter()
        .zip(ids)
        .map(|(function, id)| (function.name.clone(), (*id, first_arity(function))))
        .collect()
}

/// The fixed parameter count of the first method of `function`, or 0.
fn first_arity(function: &Function) -> usize {
    let entry = function.block(function.entry);
    match entry.map(|block| &block.terminator) {
        Some(clojure_ir::Terminator::ArityDispatch(methods)) => methods
            .first()
            .map_or(0, |method| method.arity.fixed as usize),
        _ => 0,
    }
}

/// What the definitions accumulate.
#[derive(Default)]
struct Emitted {
    stats: RefCell<OptimizationStats>,
    imports: RuntimeImports,
    clif: Vec<(String, String)>,
}

/// Every function of `module` with its root plan, or a diagnostic for each
/// function outside the subset.
fn check_subset(module: &Module) -> Result<Vec<Function>, Diagnostics> {
    let mut diagnostics = Diagnostics::new();
    let mut planned = Vec::with_capacity(module.functions.len());
    for function in &module.functions {
        match subset::check(function) {
            Ok(function) => planned.push(function),
            Err(reason) => diagnostics.push(Diagnostic::error(
                "E0120",
                format!("{}: {reason}", function.name),
            )),
        }
    }
    if diagnostics.has_errors() {
        Err(diagnostics)
    } else {
        Ok(planned)
    }
}

/// The exported symbol of function `index` of `module`.
fn symbol(module: &Module, index: usize) -> String {
    if module.main.is_some_and(|main| main.0 as usize == index) {
        MAIN_SYMBOL.to_owned()
    } else {
        module.functions[index].name.clone()
    }
}

/// An object module for the host, with the Cranelift settings of `options`,
/// as the direct path configures it.
fn object_module(options: CodegenOptions) -> Result<ObjectModule, Diagnostics> {
    let mut flags = settings::builder();
    for (name, value) in options.cranelift_settings() {
        flags
            .set(name, value)
            .map_err(|error| single(format!("falha ao configurar {name}: {error}")))?;
    }
    let isa = isa::lookup(Triple::host())
        .map_err(|error| single(format!("ISA host não suportada: {error}")))?
        .finish(settings::Flags::new(flags))
        .map_err(|error| single(format!("falha ao configurar ISA: {error}")))?;
    let mut builder = ObjectBuilder::new(isa, "clojure_native_ir", default_libcall_names())
        .map_err(|error| single(format!("falha no ObjectBuilder: {error}")))?;
    if cfg!(target_os = "linux") {
        builder
            .per_function_section(true)
            .per_data_object_section(true);
    }
    Ok(ObjectModule::new(builder))
}

/// Declares every function of `module` under `symbols`, exported.
fn declare_functions(
    object: &mut ObjectModule,
    module: &Module,
    symbols: &[String],
) -> Result<Vec<FuncId>, Diagnostics> {
    let pointer = object.target_config().pointer_type();
    let mut ids = Vec::with_capacity(symbols.len());
    for (index, name) in symbols.iter().enumerate() {
        let is_main = module.main.is_some_and(|main| main.0 as usize == index);
        let signature = signature(object, pointer, is_main);
        let id = object
            .declare_function(name, Linkage::Export, &signature)
            .map_err(|error| single(format!("declare_function {name}: {error}")))?;
        ids.push(id);
    }
    Ok(ids)
}

/// `() -> Value` for the program entry, `(self, argc, argv) -> Value`
/// otherwise.
fn signature(object: &ObjectModule, pointer: types::Type, is_main: bool) -> Signature {
    let mut signature = object.make_signature();
    if !is_main {
        signature.params.push(AbiParam::new(types::I64));
        signature.params.push(AbiParam::new(types::I64));
        signature.params.push(AbiParam::new(pointer));
    }
    signature.returns.push(AbiParam::new(types::I64));
    signature
}

/// Emits and defines `function` as `id`; returns its CLIF text.
fn define_function(
    object: &mut ObjectModule,
    function: &Function,
    id: FuncId,
    shared: Shared<'_>,
    emitted: &mut Emitted,
) -> Result<String, Diagnostics> {
    let pointer = object.target_config().pointer_type();
    let mut context = Context::new();
    context.func.signature = object
        .declarations()
        .get_function_decl(id)
        .signature
        .clone();
    let mut builder_context = FunctionBuilderContext::new();
    let no_entries = HashMap::new();
    let generator = FnGen::new(
        object,
        &mut context.func,
        &mut builder_context,
        pointer,
        shared.runtime,
        shared.functions,
        &no_entries,
        shared.strings,
        shared.sites,
        false,
        &emitted.stats,
    );
    emit::function(generator, function, shared.module)?;
    let clif = context.func.display().to_string();
    runtime_imports::define(object, id, &mut context, &mut emitted.imports)
        .map_err(|error| single(format!("define_function {}: {error}", function.name)))?;
    Ok(clif)
}
