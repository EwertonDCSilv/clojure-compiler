//! AST → IR lowering of whole programs (#499, D42): the bridge between
//! `clojure-analyzer` and the backend-neutral `clojure-ir`, testable without
//! Cranelift.
//!
//! [`lower_program`] lowers values and control flow: literals, locals, `do`,
//! `let`, `if`, `loop`, `recur`, `throw`, method parameters and arity dispatch,
//! and `main`. Every other construct is an error naming the issue that owns
//! its lowering ([`lowering_owner`]); nothing is left silently unlowered. The
//! lowering performs no optimization.
//!
//! [`descriptor`] catalogs every concrete primitive operation (#500, D44–D45):
//! its arity, result fact, minimum effects, error class, and the path the direct
//! backend takes. [`PRIMITIVES`] lists the operations. No lowering consumes the
//! catalog yet.
//!
//! # Examples
//!
//! ```
//! use clojure_analyzer::{Ast, Program};
//! use clojure_ir_lower::lower_program;
//!
//! let program = Program {
//!     functions: Vec::new(),
//!     main_body: vec![Ast::Int(1)],
//!     main_local_count: 0,
//!     global_count: 0,
//! };
//! let module = lower_program(&program).unwrap();
//! assert_eq!(module.main.map(|id| id.0), Some(0));
//! ```

mod constants;
mod coverage;
mod error;
mod expression;
mod function;
mod primitives;

pub use coverage::lowering_owner;
pub use error::{LowerError, LowerErrorKind};
pub use primitives::{
    descriptor, Control, ErrorClass, FastPath, PrimArity, PrimDescriptor, PrimPath, PrimResult,
    PRIMITIVES,
};

use clojure_analyzer::Program;
use clojure_ir::{verify_module, Module, VerifyOptions};

/// Lowers `program` into a verified [`Module`]: one function per analyzer
/// function, in order, then `main`.
///
/// # Errors
///
/// The first [`LowerError`]; no partial module is returned (D43). A module
/// the verifier rejects is [`LowerErrorKind::Invalid`], a lowering defect.
pub fn lower_program(program: &Program) -> Result<Module, LowerError> {
    let mut module = Module {
        global_count: program.global_count,
        ..Module::default()
    };
    for function in &program.functions {
        let lowered = function::lower_function(function, &mut module)?;
        module.add_function(lowered);
    }
    let main = function::lower_main(&program.main_body, &mut module)?;
    module.main = Some(module.add_function(main));
    verify_module(&module, VerifyOptions::default()).map_err(|error| LowerError {
        function: String::from("módulo"),
        kind: LowerErrorKind::Invalid(error.to_string()),
        span: None,
    })?;
    Ok(module)
}
