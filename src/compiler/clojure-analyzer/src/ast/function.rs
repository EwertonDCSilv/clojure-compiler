//! Function-level structures of the backend AST ([`Function`], [`FnMethod`],
//! [`Dispatch`]) and the analyzed [`Program`]. Split from `ast.rs` to keep that
//! module within its size limit.

use super::Ast;
use clojure_span::Span;

/// One fixed or variadic arity of a function.
#[derive(Debug, Clone)]
pub struct FnMethod {
    /// Fixed parameter names in source order.
    pub params: Vec<String>,
    /// Optional variadic rest parameter.
    pub rest: Option<String>,
    /// Analyzed method body.
    pub body: Ast,
    /// Optimizer-only facts; the analyzer initializes this conservatively.
    pub optimization: MethodOptimization,
    /// Source arity form, or the whole `fn` form of a single-arity function;
    /// `None` for a method the compiler synthesized.
    pub span: Option<Span>,
}

/// Proven method facts consumed only by optional native optimization.
#[derive(Debug, Clone, Default)]
pub struct MethodOptimization {
    /// Parameters proven fixnums at every non-escaping direct call site.
    pub proven_fixnum_params: Vec<bool>,
    /// Whether every normal return from the method is a fixnum.
    pub proven_fixnum_return: bool,
    /// Whether the method may use the isolated raw-fixnum direct-call ABI.
    ///
    /// The optimizer sets this only when the target does not escape, every
    /// observed direct call has the same fixed arity and proven fixnum
    /// arguments, and every normal return is a fixnum.
    pub specialized_fixnum_abi: bool,
}

impl FnMethod {
    /// An arity with conservative optimization facts, from the form at `span`.
    pub fn new(params: Vec<String>, rest: Option<String>, body: Ast, span: Option<Span>) -> Self {
        FnMethod {
            params,
            rest,
            body,
            optimization: MethodOptimization::default(),
            span,
        }
    }

    /// Returns the parameter slots occupied by this arity.
    pub fn nslots(&self) -> usize {
        self.params.len() + self.rest.is_some() as usize
    }
}

/// Top-level code-generation unit.
#[derive(Debug, Clone)]
pub struct Function {
    /// Linkage symbol, including generated lambda names.
    pub name: String,
    /// One or more arities; at most one is variadic and it has greatest arity.
    pub methods: Vec<FnMethod>,
    /// Maximum local slots over all arities, excluding the implicit `self`.
    pub local_count: u32,
    /// Whether the function reads captures through the implicit `self`.
    pub is_lambda: bool,
    /// Dispatch strategy; dispatch stubs have no method bodies.
    pub dispatch: Dispatch,
    /// Source `fn`, `defn` or method form; `None` for a synthesized function.
    pub span: Option<Span>,
}

impl Function {
    /// A function of `methods` without dispatch, from the source form at `span`.
    pub fn of_methods(
        name: String,
        methods: Vec<FnMethod>,
        local_count: u32,
        is_lambda: bool,
        span: Option<Span>,
    ) -> Self {
        Function {
            name,
            methods,
            local_count,
            is_lambda,
            dispatch: Dispatch::None,
            span,
        }
    }

    /// A body-less top-level stub that dispatches through `dispatch`, from the
    /// form at `span`.
    pub fn stub(name: String, dispatch: Dispatch, span: Option<Span>) -> Self {
        Function {
            name,
            methods: Vec::new(),
            local_count: 0,
            is_lambda: false,
            dispatch,
            span,
        }
    }
}

/// Runtime dispatch strategy for a top-level symbol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dispatch {
    /// Ordinary function with directly compiled methods.
    None,
    /// Protocol dispatch via `lookup(method_id, type_key(arg0))`.
    Protocol {
        /// Protocol method identifier shared with the implementations.
        mid: i64,
        /// JVM message prefix for a receiver without an implementation, up to
        /// the receiver's class name (#1057), for example
        /// `No implementation of method: :m of protocol: #'user/P found for class: `.
        missing: String,
    },
    /// Multimethod dispatch via a registered dispatch function and `:default`.
    Multi(i64),
}

/// The JVM's `IllegalArgumentException` message for protocol method `method`
/// of protocol `protocol` in namespace `ns`, up to the receiver's class name,
/// which the compiled core appends at run time (#1057).
pub(crate) fn missing_method_message(ns: &str, protocol: &str, method: &str) -> String {
    format!(
        "No implementation of method: :{method} of protocol: #'{ns}/{protocol} found for class: "
    )
}

/// Complete analyzer output consumed by native code generation.
#[derive(Debug, Clone)]
pub struct Program {
    /// Top-level definitions and generated lambda functions.
    pub functions: Vec<Function>,
    /// Initialization and top-level expressions, in source order.
    pub main_body: Vec<Ast>,
    /// Local slots required by the synthesized native entry point.
    pub main_local_count: u32,
    /// Number of top-level `def` globals; each owns a permanent GC root slot.
    pub global_count: u32,
}
