//! The runtime symbols a compiled object imports (#1207).
//!
//! [`declare_runtime`](crate::runtime_abi::declare_runtime) declares every C
//! runtime entry point in each object, so a declaration does not mean a use.
//! A function's IR names what it calls or addresses: its external functions
//! and its symbol global values. [`define`] defines a function and records,
//! through [`RuntimeImports::record`], each imported symbol it names. The
//! sorted set is the input of the link plan
//! ([`crate::runtime_modules::link_plan`]), which selects the runtime modules
//! and platform libraries the program needs.

use cranelift_codegen::ir::{ExternalName, Function, GlobalValueData, UserExternalName};
use cranelift_codegen::Context;
use cranelift_module::{DataId, FuncId, Linkage, Module, ModuleError};
use cranelift_object::ObjectModule;
use std::collections::BTreeSet;

/// The namespace of function names in `ExternalName::User`, as
/// `cranelift_module` assigns it; data objects use namespace 1.
const FUNCTION_NAMESPACE: u32 = 0;

/// The imported symbols the defined functions refer to.
#[derive(Debug, Default)]
pub(crate) struct RuntimeImports(BTreeSet<String>);

impl RuntimeImports {
    /// Records the imported symbols that `func` calls or addresses.
    pub(crate) fn record(&mut self, module: &ObjectModule, func: &Function) {
        let external = func.dfg.ext_funcs.values().map(|data| &data.name);
        let globals = func.global_values.values().filter_map(|data| match data {
            GlobalValueData::Symbol { name, .. } => Some(name),
            _ => None,
        });
        for name in external.chain(globals) {
            let ExternalName::User(reference) = name else {
                continue;
            };
            let user = &func.params.user_named_funcs()[*reference];
            if let Some(symbol) = imported_name(module, user) {
                self.0.insert(symbol);
            }
        }
    }

    /// The recorded symbols, sorted.
    pub(crate) fn into_sorted(self) -> Vec<String> {
        self.0.into_iter().collect()
    }
}

/// The name of the imported function or data object that `user` names, or
/// `None` for a symbol the object defines.
fn imported_name(module: &ObjectModule, user: &UserExternalName) -> Option<String> {
    let declarations = module.declarations();
    let (linkage, name) = if user.namespace == FUNCTION_NAMESPACE {
        let declaration = declarations.get_function_decl(FuncId::from_u32(user.index));
        (declaration.linkage, &declaration.name)
    } else {
        let declaration = declarations.get_data_decl(DataId::from_u32(user.index));
        (declaration.linkage, &declaration.name)
    };
    (linkage == Linkage::Import).then(|| name.clone()).flatten()
}

/// Defines function `id` from `ctx` and records the symbols it imports.
///
/// # Errors
///
/// As [`Module::define_function`], boxed; nothing is recorded then.
pub(crate) fn define(
    module: &mut ObjectModule,
    id: FuncId,
    ctx: &mut Context,
    imports: &mut RuntimeImports,
) -> Result<(), Box<ModuleError>> {
    #[cfg(test)]
    record_clif(&ctx.func);
    module.define_function(id, ctx).map_err(Box::new)?;
    imports.record(module, &ctx.func);
    Ok(())
}

#[cfg(test)]
thread_local! {
    /// The CLIF text of each function [`define`] receives on this thread
    /// while [`capture_clif`] runs.
    static CLIF: std::cell::RefCell<Option<Vec<String>>> = const { std::cell::RefCell::new(None) };
}

/// Appends the CLIF text of `func`, as emitted before Cranelift optimizes it,
/// when a [`capture_clif`] is running on this thread.
#[cfg(test)]
fn record_clif(func: &Function) {
    CLIF.with(|clif| {
        if let Some(texts) = clif.borrow_mut().as_mut() {
            texts.push(func.display().to_string());
        }
    });
}

/// Runs `compile` and returns its result with the CLIF text of every function
/// it defined, in definition order (`main` is last), so a test can check the
/// instructions the code generator emits.
#[cfg(test)]
pub(crate) fn capture_clif<T>(compile: impl FnOnce() -> T) -> (T, Vec<String>) {
    CLIF.with(|clif| *clif.borrow_mut() = Some(Vec::new()));
    let result = compile();
    let texts = CLIF.with(|clif| clif.borrow_mut().take());
    (result, texts.unwrap_or_default())
}

#[cfg(test)]
#[path = "../tests/unit/runtime_imports/mod.rs"]
mod tests;
