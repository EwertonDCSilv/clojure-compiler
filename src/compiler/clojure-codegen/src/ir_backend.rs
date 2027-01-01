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
//! - the generic entry's arity dispatch, variadic methods included (#1446);
//! - private entries and the protocol and multimethod dispatch stubs (#1446);
//! - calls and closures (#1444);
//! - runtime calls, heap constants of the module pool, and `def` globals
//!   (#1445).
//!
//! Each checked operation keeps the direct path's slow path (D53): the fixnum
//! fast path, then a call of the catalog's runtime symbol, such as `cljn_add`,
//! on a non-fixnum operand or an overflow. The backend reuses the emission
//! context [`crate::FnGen`] and its operation helpers (ADR-0034 D6).
//!
//! Before its roots are planned, each function is rewritten with its SCCP facts
//! (#1163, [`clojure_ir::propagate_facts`]): branches the facts decide become
//! jumps, and a value proven a fixnum gets the `FixnumTagged` representation,
//! so the checked operations that use it drop their tag guards.
//!
//! Every check runs before any code is emitted, so a rejected module produces
//! diagnostics and no object:
//! - the module must pass `verify_module`, and each rewritten function
//!   `verify_function` and `verify_facts`;
//! - every construct must be in the subset, or the diagnostic names the issue
//!   that owns it (#1384 exception regions; #513 guards; #516 unboxed
//!   results);
//! - every runtime call must name a function of `runtime/abi.tsv` with its
//!   argument count and at least its effects;
//! - the root plan must pass the strict verifier (see [`roots`]).
//!
//! GC: a function with planned roots enters one shadow-stack frame of them in
//! its entry, before any branch, stores each planned value in its slot right
//! after its definition, and leaves the frame at every return (#507). A
//! `throw` leaves it to the runtime's unwinding, as on the direct path.
//!
//! ABI: each tagged function is exported under its IR name with the generic
//! `(self, argc, argv) -> Value` signature. A private entry is local, with one
//! word per parameter and a word result, each in its IR representation. The
//! program entry is exported as `__cljn_ir_main`, with no parameters, and
//! returns its tagged value. [`compile_ir_program`] also defines the process
//! entry `main(argc, argv)`, which does what the direct path's does: it stores
//! the arguments with `cljn_set_args`, runs the program entry, and returns 0.
//! Selecting the backend in a build is the integral IR mode's (#508).

mod branch_fusion;
mod callbacks;
mod calls;
mod double;
mod emit;
mod roots;
mod runtime;
mod scalar;
mod stack_checks;
mod subset;

use crate::constants::define_strings;
use crate::diagnostics::single;
use crate::runtime_abi::{declare_runtime, Runtime};
use crate::runtime_imports::{self, RuntimeImports};
use crate::{CodegenOptions, CompiledObject, ConstSites, FnGen, OptimizationStats};
use clojure_diagnostics::{Diagnostic, Diagnostics};
use clojure_ir::{
    verify_module, DispatchTarget, Function, FunctionAbi, FunctionId, Module, Terminator,
    VerifyOptions,
};
use cranelift_codegen::ir::{types, AbiParam, InstBuilder, Signature};
use cranelift_codegen::settings::{self, Configurable};
use cranelift_codegen::{isa, Context};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_module::{default_libcall_names, DataId, FuncId, Linkage, Module as _};
use cranelift_object::{ObjectBuilder, ObjectModule};
use stack_checks::Body;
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

/// Compiles every function of `module` to an object without a process
/// entry, for a harness that defines its own C `main`.
///
/// # Errors
///
/// One diagnostic when `module` fails `verify_module`, or one per function
/// outside the subset. Nothing is emitted in either case.
pub fn compile_ir_module(
    module: &Module,
    options: CodegenOptions,
) -> Result<IrObject, Diagnostics> {
    compile(module, options, false)
}

/// Compiles the whole program `module` to an object with the process entry
/// `main(argc, argv)` (#1446): it stores the arguments in
/// `*command-line-args*` with `cljn_set_args`, runs the program entry, and
/// returns 0, as the direct path's `main` does.
///
/// # Errors
///
/// As [`compile_ir_module`], and one diagnostic when `module` has no
/// program entry.
pub fn compile_ir_program(
    module: &Module,
    options: CodegenOptions,
) -> Result<IrObject, Diagnostics> {
    if module.main.is_none() {
        return Err(single("programa IR sem main".to_owned()));
    }
    compile(module, options, true)
}

/// Compiles `module`, with the process entry when `process` holds. The
/// direct calls of small leaves first get the leaves' bodies
/// ([`clojure_ir::inline_leaf_calls`], #515), and the module then gets the
/// private entries of its directly called functions
/// ([`clojure_ir::add_private_entries`], #512), which its direct calls of
/// their arity reach without `argc` and `argv`.
fn compile(
    module: &Module,
    options: CodegenOptions,
    process: bool,
) -> Result<IrObject, Diagnostics> {
    verify_module(module, VerifyOptions::default())
        .map_err(|error| single(format!("IR inválida: {error}")))?;
    let mut module = module.clone();
    let inlined = clojure_ir::inline_leaf_calls(&mut module);
    clojure_ir::add_private_entries(&mut module);
    let module = &module;
    let planned = check_subset(module)?;
    let mut object = object_module(options)?;
    let symbols: Vec<String> = (0..module.functions.len())
        .map(|index| symbol(module, index))
        .collect();
    let ids = declare_functions(&mut object, module, &symbols)?;
    let pointer = object.target_config().pointer_type();
    let runtime = declare_runtime(&mut object, pointer);
    let strings = define_strings(&mut object, texts(module))?;
    let functions = function_entries(&planned, &ids);
    let sites = ConstSites::default();
    let shared = Shared {
        runtime: &runtime,
        strings: &strings,
        functions: &functions,
        sites: &sites,
        module,
    };
    let mut emitted = Emitted::default();
    emitted.stats.borrow_mut().inlined_calls = inlined as u64;
    let mut bodies = planned
        .iter()
        .zip(&ids)
        .map(|(function, &id)| emit_function(&mut object, function, id, shared, &emitted))
        .collect::<Result<Vec<_>, _>>()?;
    let quiet = stack_checks::quiet_runtime(&object, &runtime);
    stack_checks::remove_bounded_checks(&mut bodies, &ids, &quiet);
    for (index, body) in bodies.iter_mut().enumerate() {
        let name = &planned[index].name;
        let clif = define_body(&mut object, ids[index], name, body, &mut emitted)?;
        emitted.clif.push((symbols[index].clone(), clif));
    }
    if let Some(main) = module.main.filter(|_| process) {
        let clif = define_process_entry(
            &mut object,
            runtime.set_args,
            ids[main.0 as usize],
            &mut emitted,
        )?;
        emitted.clif.push(("main".to_owned(), clif));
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

/// The texts the functions build from static bytes: each function's
/// arity-error name, each protocol stub's missing-implementation message, and
/// each string, keyword, and symbol of the pool.
fn texts(module: &Module) -> Vec<String> {
    let names = module
        .functions
        .iter()
        .map(|function| crate::arity_error::jvm_fn_name(&function.name));
    let missing = module.functions.iter().flat_map(|function| {
        function
            .blocks
            .iter()
            .filter_map(|block| match &block.terminator {
                Terminator::ForwardDispatch(DispatchTarget::Protocol { missing, .. }) => {
                    Some(missing.clone())
                }
                _ => None,
            })
    });
    names
        .chain(missing)
        .chain(runtime::texts(&module.constants))
        .collect()
}

/// Defines the process entry `main(argc, argv) -> int`, which stores the
/// arguments with `set_args`, calls the program entry `program`, and returns
/// 0; returns its CLIF text.
///
/// GC: the program entry opens and leaves its own frame; this entry holds no
/// value.
fn define_process_entry(
    object: &mut ObjectModule,
    set_args: FuncId,
    program: FuncId,
    emitted: &mut Emitted,
) -> Result<String, Diagnostics> {
    let pointer = object.target_config().pointer_type();
    let mut signature = object.make_signature();
    signature.params.push(AbiParam::new(types::I32));
    signature.params.push(AbiParam::new(pointer));
    signature.returns.push(AbiParam::new(types::I32));
    let id = object
        .declare_function("main", Linkage::Export, &signature)
        .map_err(|error| single(format!("declare_function main: {error}")))?;
    let mut context = Context::new();
    context.func.signature = signature;
    let mut builder_context = FunctionBuilderContext::new();
    let mut builder = FunctionBuilder::new(&mut context.func, &mut builder_context);
    let entry = builder.create_block();
    builder.append_block_params_for_function_params(entry);
    builder.switch_to_block(entry);
    builder.seal_block(entry);
    let (argc, argv) = (
        builder.block_params(entry)[0],
        builder.block_params(entry)[1],
    );
    let argc = builder.ins().uextend(types::I64, argc);
    let set_args = object.declare_func_in_func(set_args, builder.func);
    builder.ins().call(set_args, &[argc, argv]);
    let program = object.declare_func_in_func(program, builder.func);
    builder.ins().call(program, &[]);
    let zero = builder.ins().iconst(types::I32, 0);
    builder.ins().return_(&[zero]);
    builder.finalize(object.target_config());
    let clif = context.func.display().to_string();
    runtime_imports::define(object, id, &mut context, &mut emitted.imports)
        .map_err(|error| single(format!("define_function main: {error}")))?;
    Ok(clif)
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
/// function outside the subset. Each function first gets its
/// [`Function::argv_callees`] from the module, so the plan gives no slot to
/// an argument that the generic call's `argv` roots (#1464), its
/// [`Function::private_callees`], so it gives none to an argument that dies
/// at a call of a private entry, which roots its parameters (#512), and its
/// [`Function::own_id`], so the plan knows a call of itself (#1514).
fn check_subset(module: &Module) -> Result<Vec<Function>, Diagnostics> {
    let mut diagnostics = Diagnostics::new();
    let mut planned = Vec::with_capacity(module.functions.len());
    let factories = clojure_ir::record_factories(module);
    for (index, function) in (0u32..).zip(&module.functions) {
        let mut function = function.clone();
        function.argv_callees = module.argv_callees(&function);
        function.private_callees = module.private_callees(&function);
        function.own_id = Some(FunctionId(index));
        match subset::check(&function, &module.constants, &factories) {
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
        let function = &module.functions[index];
        let signature = signature(object, pointer, function, is_main);
        let linkage = match function.abi {
            FunctionAbi::Tagged => Linkage::Export,
            FunctionAbi::Private { .. } => Linkage::Local,
        };
        let id = object
            .declare_function(name, linkage, &signature)
            .map_err(|error| single(format!("declare_function {name}: {error}")))?;
        ids.push(id);
    }
    Ok(ids)
}

/// `() -> Value` for the program entry, one word per parameter of a private
/// entry and a word result, and `(self, argc, argv) -> Value` otherwise.
fn signature(
    object: &ObjectModule,
    pointer: types::Type,
    function: &Function,
    is_main: bool,
) -> Signature {
    let mut signature = object.make_signature();
    if let FunctionAbi::Private { .. } = function.abi {
        let parameters = function
            .block(function.entry)
            .map_or(0, |entry| entry.parameters.len());
        for _ in 0..parameters {
            signature.params.push(AbiParam::new(types::I64));
        }
    } else if !is_main {
        signature.params.push(AbiParam::new(types::I64));
        signature.params.push(AbiParam::new(types::I64));
        signature.params.push(AbiParam::new(pointer));
    }
    signature.returns.push(AbiParam::new(types::I64));
    signature
}

/// Emits `function` as `id` without defining it, so that
/// [`stack_checks::remove_bounded_checks`] can still drop its stack check.
fn emit_function(
    object: &mut ObjectModule,
    function: &Function,
    id: FuncId,
    shared: Shared<'_>,
    emitted: &Emitted,
) -> Result<Body, Diagnostics> {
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
    if let FunctionAbi::Private { .. } = function.abi {
        emitted.stats.borrow_mut().specialized_entries += 1;
    }
    let check = emit::function(generator, function, shared.module)?;
    let private = matches!(function.abi, FunctionAbi::Private { .. });
    Ok(Body {
        context,
        check,
        private,
    })
}

/// Defines the emitted `body` of the function `name` as `id`; returns its
/// CLIF text.
fn define_body(
    object: &mut ObjectModule,
    id: FuncId,
    name: &str,
    body: &mut Body,
    emitted: &mut Emitted,
) -> Result<String, Diagnostics> {
    let clif = body.context.func.display().to_string();
    runtime_imports::define(object, id, &mut body.context, &mut emitted.imports)
        .map_err(|error| single(format!("define_function {name}: {error}")))?;
    Ok(clif)
}
