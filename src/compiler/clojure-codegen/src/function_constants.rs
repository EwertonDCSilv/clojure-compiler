//! Function values kept in the constant cache (#480).
//!
//! A function reference used as a value (`Ast::FnRef`) and a capture-free `fn`
//! literal passed directly to a compiled-core function that only calls it (see
//! [`crate::constants::hides_function_argument`]) are built once by
//! `cljn_make_fn` and kept in a `cljn_const_cache` slot. Later evaluations load
//! the slot instead of allocating a `Fn` object. A function reference therefore
//! keeps one identity, as on the JVM, where `(identical? f f)` is true. A `fn`
//! literal anywhere else, or one with captures, still builds a new object at
//! each evaluation. GC: a cached value is a permanent root of the cache.

use crate::constants::hides_function_argument;
use crate::{CValue, FnGen};
use clojure_analyzer::Ast;
use clojure_diagnostics::Diagnostic;
use cranelift_codegen::ir::{types, InstBuilder};

impl FnGen<'_> {
    /// Loads the cached value of top-level function `name` used as a value and
    /// pushes it as a temporary root, like every value-producing form.
    pub(crate) fn gen_fn_ref(&mut self, name: &str) -> CValue {
        // INVARIANT: the analyzer emits `FnRef` only for functions it declared,
        // and every declared function has an entry in `fn_ids`.
        let (_, arity) = self.fn_ids[name];
        let value = self.function_constant(name, arity);
        self.gc_push_val(value);
        value
    }

    /// Evaluates argument `arg` of a direct call to `callee` into one root slot.
    /// A capture-free `fn` literal becomes a cached constant when `callee` never
    /// exposes its function argument.
    ///
    /// # Errors
    ///
    /// Propagates operand lowering failures.
    pub(crate) fn spill_call_arg(&mut self, callee: &str, arg: &Ast) -> Result<CValue, Diagnostic> {
        match arg {
            Ast::MakeFn {
                lambda,
                arity,
                captures,
                ..
            } if captures.is_empty() && hides_function_argument(callee) => {
                let value = self.function_constant(lambda, *arity);
                self.gc_push_val(value);
                Ok(value)
            }
            _ => self.spill_arg(arg),
        }
    }

    /// Loads, or builds and caches, the capture-free value of generated
    /// function `function` with callable `arity`. Builds a fresh value at each
    /// evaluation once the cache is full. Does not push the result.
    pub(crate) fn function_constant(&mut self, function: &str, arity: usize) -> CValue {
        let Some(id) = self.next_const.function(function) else {
            return self.build_function(function, arity);
        };
        self.cached_constant(id, |gen| gen.build_function(function, arity))
    }

    /// Builds a new zero-capture `Fn` object for `function`.
    fn build_function(&mut self, function: &str, arity: usize) -> CValue {
        // INVARIANT: `function` names a declared top-level function or lifted
        // lambda, and every one has an entry in `fn_ids`.
        let (id, _) = self.fn_ids[function];
        let code = self.func_addr(id);
        let arity = self.builder.ins().iconst(types::I64, arity as i64);
        let no_captures = self.builder.ins().iconst(types::I64, 0);
        self.call3(self.rt.make_fn, code, arity, no_captures)
    }
}
