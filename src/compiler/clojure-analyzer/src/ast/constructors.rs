//! Constructors of the backend AST call nodes ([`Ast::Call`], [`Ast::CallValue`]
//! and [`Ast::Apply`]) with their source span (#493). Split from `ast.rs` to keep
//! that module within its size limit.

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
}
