//! Constructors of the backend AST nodes that carry a source span: calls
//! ([`Ast::Call`], [`Ast::CallValue`], [`Ast::Apply`], #493), `fn` values
//! ([`Ast::MakeFn`]) and definitions ([`Ast::DefGlobal`], #1405). Split from
//! `ast.rs` to keep that module within its size limit.

use super::{Ast, Callee};
use clojure_span::Span;

impl Ast {
    /// A direct call of `callee` with `args`, from the source form at `span`.
    pub fn call(callee: Callee, args: Vec<Ast>, span: Option<Span>) -> Ast {
        Ast::Call { callee, args, span }
    }

    /// An indirect call of the value of `f` with `args`, from the form at `span`.
    pub fn call_value(f: Ast, args: Vec<Ast>, span: Option<Span>) -> Ast {
        Ast::CallValue {
            f: Box::new(f),
            args,
            span,
        }
    }

    /// `(apply f fixed... coll)`, from the source form at `span`.
    pub fn apply(f: Ast, fixed: Vec<Ast>, coll: Ast, span: Option<Span>) -> Ast {
        Ast::Apply {
            f: Box::new(f),
            fixed,
            coll: Box::new(coll),
            span,
        }
    }

    /// A closure over the lambda `lambda` with `captures`, from the `fn` form at
    /// `span`.
    pub fn make_fn(lambda: String, arity: usize, captures: Vec<Ast>, span: Option<Span>) -> Ast {
        Ast::MakeFn {
            lambda,
            arity,
            captures,
            span,
        }
    }

    /// The definition of global slot `index` as `value`, from the form at `span`.
    pub fn def_global(index: u32, value: Ast, span: Option<Span>) -> Ast {
        Ast::DefGlobal {
            index,
            value: Box::new(value),
            span,
        }
    }
}
